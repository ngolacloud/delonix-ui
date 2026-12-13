//! The audit log, in PostgreSQL (ADR-0013 D1, D2, D6).
//!
//! The shape of the thing: `begin` opens **its own transaction**, takes the
//! organisation's chain head under a row lock, writes the record as `pending`
//! and commits. `finish` patches the outcome in a second transaction. Neither
//! joins the caller's transaction — ADR-0021 D2 — because a rollback that erases
//! the record of the attempt is not an audit log.

use async_trait::async_trait;
use delonix_ui_governance_domain::audit::Outcome as StoredOutcome;
use delonix_ui_governance_domain::audit::{canonical_bytes, completion_bytes, Effect, Intent};
use delonix_ui_platform::{
    AuditRecord, AuditSink, Completion, Effect as CommandEffect, Outcome, RecordId,
};
use delonix_ui_postgres::Db;
use seiva_ports::PortResult;
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum AuditError {
    #[error("the audit log is unreachable: {0}")]
    Unreachable(#[from] sqlx::Error),
    #[error("the caller's organisation is not an identifier: {0}")]
    Organisation(String),
    #[error("audit record id is not an identifier: {0}")]
    BadId(String),
    #[error("audit record {0} was not found, or belongs to another organisation")]
    Missing(Uuid),
    #[error("the arguments could not be encoded: {0}")]
    Arguments(#[from] serde_json::Error),
}

/// The audit sink over PostgreSQL.
pub struct PostgresAudit {
    db: Db,
}

impl PostgresAudit {
    #[must_use]
    pub const fn new(db: Db) -> Self {
        Self { db }
    }
}

fn now_ms() -> i64 {
    // A clock that went backwards is not a reason to drop an audit record; the
    // record carries the time the node believed, and the sequence carries the
    // order, which is the thing the chain actually guarantees.
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

fn digest(bytes: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher.finalize().into()
}

/// The named arguments as canonical JSON: keys sorted, so the same command
/// always hashes the same way regardless of the order a call site happened to
/// add them in. `serde_json::Map` is a `BTreeMap` unless `preserve_order` is on,
/// and this crate does not turn it on — the sorting is the default, and the test
/// below is what says so.
fn arguments_json(pairs: &[(&'static str, String)]) -> Result<String, AuditError> {
    let map: serde_json::Map<String, serde_json::Value> = pairs
        .iter()
        .map(|(k, v)| ((*k).to_string(), serde_json::Value::String(v.clone())))
        .collect();
    Ok(serde_json::to_string(&serde_json::Value::Object(map))?)
}

#[async_trait]
impl AuditSink for PostgresAudit {
    async fn begin(&self, record: &AuditRecord) -> PortResult<RecordId> {
        let organisation = Uuid::parse_str(record.caller.organisation())
            .map_err(|_| AuditError::Organisation(record.caller.organisation().to_string()))?;

        let mut tx = self.db.tenant_tx(organisation).await?;

        // One row, one lock: taking the next sequence number and reading the
        // previous hash is a single statement, so two commands in the same
        // organisation serialise here. That is what makes the sequence gapless
        // and the chain single-threaded, without locking the log itself.
        sqlx::query("INSERT INTO audit_chain (organisation) VALUES ($1) ON CONFLICT DO NOTHING")
            .bind(organisation)
            .execute(&mut *tx)
            .await
            .map_err(AuditError::from)?;
        let (chain_seq, previous): (i64, Option<Vec<u8>>) = sqlx::query_as(
            "UPDATE audit_chain SET next_seq = next_seq + 1 \
             WHERE organisation = $1 RETURNING next_seq - 1, head_hash",
        )
        .bind(organisation)
        .fetch_one(&mut *tx)
        .await
        .map_err(AuditError::from)?;

        let previous: Option<[u8; 32]> = previous.and_then(|v| v.try_into().ok());
        let intent = Intent {
            organisation: organisation.to_string(),
            chain_seq: u64::try_from(chain_seq).unwrap_or(0),
            started_ms: now_ms(),
            actor_kind: kind_of(&record.caller).to_string(),
            actor: record.caller.subject().to_string(),
            session: Some(record.caller.session().to_string()),
            as_platform: record.caller.is_platform(),
            command: record.what.name.to_string(),
            object: record.what.object.clone(),
            effect: match record.what.effect {
                CommandEffect::Destroy => Effect::Destroy,
                CommandEffect::Mutate => Effect::Mutate,
            },
            arguments: arguments_json(&record.what.arguments)?,
            redacted: 0,
        };
        let intent_hash = digest(&canonical_bytes(previous.as_ref(), &intent));

        let id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO audit_records (id, organisation, chain_seq, started_ms, actor_kind, \
             actor, session, as_platform, command, object, effect, arguments, redacted, \
             previous_hash, intent_hash, outcome) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12::jsonb, $13, $14, $15, \
             'pending')",
        )
        .bind(id)
        .bind(organisation)
        .bind(chain_seq)
        .bind(intent.started_ms)
        .bind(&intent.actor_kind)
        .bind(&intent.actor)
        .bind(intent.session.as_deref())
        .bind(intent.as_platform)
        .bind(&intent.command)
        .bind(&intent.object)
        .bind(intent.effect.as_str())
        .bind(&intent.arguments)
        .bind(i32::try_from(intent.redacted).unwrap_or(i32::MAX))
        .bind(previous.map(|h| h.to_vec()))
        .bind(intent_hash.to_vec())
        .execute(&mut *tx)
        .await
        .map_err(AuditError::from)?;

        sqlx::query("UPDATE audit_chain SET head_hash = $2 WHERE organisation = $1")
            .bind(organisation)
            .bind(intent_hash.to_vec())
            .execute(&mut *tx)
            .await
            .map_err(AuditError::from)?;

        // Committed here, before the handler runs. Everything after this point
        // can fail and the attempt is still on the record.
        tx.commit().await.map_err(AuditError::from)?;
        Ok(RecordId(format!("{organisation}:{id}")))
    }

    async fn finish(&self, id: &RecordId, completion: &Completion) -> PortResult<()> {
        let (organisation, record) = split(id)?;
        let mut tx = self.db.tenant_tx(organisation).await?;

        // The intent hash is read back rather than carried in memory: the
        // completion hash has to be over what the LOG says the intent was, not
        // over what this process remembers it as.
        let (intent_hash,): (Vec<u8>,) =
            sqlx::query_as("SELECT intent_hash FROM audit_records WHERE id = $1")
                .bind(record)
                .fetch_optional(&mut *tx)
                .await
                .map_err(AuditError::from)?
                .ok_or(AuditError::Missing(record))?;
        let intent_hash: [u8; 32] = intent_hash
            .try_into()
            .map_err(|_| AuditError::Missing(record))?;

        let stored = match completion.outcome {
            Outcome::Succeeded => StoredOutcome::Succeeded,
            Outcome::Failed => StoredOutcome::Failed,
            Outcome::Refused => StoredOutcome::Refused,
        };
        let finished_ms = now_ms();
        let record_hash = digest(&completion_bytes(
            &intent_hash,
            &completion.authz,
            &completion.admission,
            stored,
            completion.detail.as_deref(),
            finished_ms,
        ));

        sqlx::query(
            "UPDATE audit_records SET outcome = $2, authz = $3, admission = $4, detail = $5, \
             finished_ms = $6, record_hash = $7 WHERE id = $1",
        )
        .bind(record)
        .bind(stored.as_str())
        .bind(&completion.authz)
        .bind(&completion.admission)
        .bind(completion.detail.as_deref())
        .bind(finished_ms)
        .bind(record_hash.to_vec())
        .execute(&mut *tx)
        .await
        .map_err(AuditError::from)?;

        tx.commit().await.map_err(AuditError::from)?;
        Ok(())
    }
}

/// `<organisation>:<record>` — the id carries its organisation so that `finish`
/// can open the right tenant transaction without a lookup that would itself
/// need a scope.
fn split(id: &RecordId) -> Result<(Uuid, Uuid), AuditError> {
    let (left, right) =
        id.0.split_once(':')
            .ok_or_else(|| AuditError::BadId(id.0.clone()))?;
    let organisation = Uuid::parse_str(left).map_err(|_| AuditError::BadId(id.0.clone()))?;
    let record = Uuid::parse_str(right).map_err(|_| AuditError::BadId(id.0.clone()))?;
    Ok((organisation, record))
}

fn kind_of(caller: &delonix_ui_platform::Caller) -> &'static str {
    use delonix_ui_platform::CallerKind;
    match caller.kind() {
        CallerKind::User => "user",
        CallerKind::ApiKey => "api_key",
        CallerKind::ServiceAccount => "service_account",
        CallerKind::Webhook => "webhook",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arguments_are_canonical_whatever_order_they_arrived_in() {
        let a = arguments_json(&[("force", "true".into()), ("name", "web".into())]).unwrap();
        let b = arguments_json(&[("name", "web".into()), ("force", "true".into())]).unwrap();
        assert_eq!(a, b, "the same command hashed two ways");
        assert_eq!(a, r#"{"force":"true","name":"web"}"#);
    }

    #[test]
    fn an_id_without_its_organisation_is_refused() {
        assert!(split(&RecordId("not-an-id".into())).is_err());
        assert!(split(&RecordId(format!("{}:nope", Uuid::nil()))).is_err());
        let organisation = Uuid::new_v4();
        let record = Uuid::new_v4();
        assert_eq!(
            split(&RecordId(format!("{organisation}:{record}"))).unwrap(),
            (organisation, record)
        );
    }
}
