//! The audit log against a real PostgreSQL: the chain, the write-before-effect,
//! and the four things the application role must not be able to do.
//!
//! `#[ignore]`d because it needs a database. A missing `DELONIX_UI_OWNER_URL`
//! here is a failure, never a skip — the test was asked to run.
//!
//!   DELONIX_UI_OWNER_URL=postgres://delonix_ui_owner:change-me-owner@127.0.0.1:55901/db \
//!   DELONIX_UI_APP_URL=postgres://delonix_ui_app:change-me-app@127.0.0.1:55901/db \
//!     cargo test -p delonix-ui-governance-infrastructure -- --ignored

use delonix_ui_governance_infrastructure::PostgresAudit;
use delonix_ui_platform::{
    AuditRecord, AuditSink, Caller, CallerKind, Completion, Descriptor, Effect, Outcome,
};
use delonix_ui_postgres::Db;
use uuid::Uuid;

/// Which layer refused, by SQLSTATE.
///
/// Two layers guard the log and they overlap on purpose, so an assertion of
/// "it failed" proves only that ONE of them is awake. Removing the trigger and
/// re-running must turn a privilege refusal into a trigger refusal and back —
/// and it does not, unless the test reads the code.
///
/// `42501` insufficient_privilege: the column grant.
/// `23000` integrity_constraint_violation: the trigger.
fn sqlstate(error: &sqlx::Error) -> String {
    error
        .as_database_error()
        .and_then(|e| e.code())
        .map(|c| c.to_string())
        .unwrap_or_else(|| format!("not a database error: {error}"))
}

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| {
        panic!("{name} is unset. This test was asked to run, so a missing database is a failure.")
    })
}

fn caller(organisation: Uuid) -> Caller {
    Caller::new(
        CallerKind::User,
        "walter",
        organisation.to_string(),
        "session-1",
    )
}

fn descriptor(name: &'static str, effect: Effect) -> Descriptor {
    Descriptor::new(name, "environment/casa-lab", effect)
        .with("name", "casa-lab")
        .with("force", "true")
}

async fn seed(db: &Db) -> Uuid {
    let id = Uuid::new_v4();
    let mut tx = db.platform_tx().await.expect("platform tx");
    sqlx::query(
        "INSERT INTO organisations (id, slug, name, status, created_ms, updated_ms)
         VALUES ($1, $2, 'org', 'active', 0, 0)",
    )
    .bind(id)
    .bind(format!("org-{}", &id.to_string()[..8]))
    .execute(&mut *tx)
    .await
    .expect("seed organisation");
    tx.commit().await.expect("commit seed");
    id
}

#[tokio::test]
#[ignore = "needs a database: run it in the db job, or with -- --ignored"]
async fn the_log_chains_is_written_before_the_effect_and_cannot_be_rewritten() {
    let owner_url = env("DELONIX_UI_OWNER_URL");
    let app_url = env("DELONIX_UI_APP_URL");

    Db::migrate(&owner_url).await.expect("migrate");
    let owner = Db::connect(&owner_url, 2).await.expect("connect owner");
    let organisation = seed(&owner).await;

    // Everything the product does goes through the APPLICATION role. Running
    // this against the owner would prove nothing about the privileges, which are
    // half of what ADR-0013 D2 promises.
    let app = Db::connect(&app_url, 4).await.expect("connect app");
    let sink = PostgresAudit::new(app.clone());

    // --- written before the effect -----------------------------------------
    let first = sink
        .begin(&AuditRecord {
            caller: caller(organisation),
            what: descriptor("environment.remove", Effect::Destroy),
        })
        .await
        .expect("begin");

    // Visible from a DIFFERENT transaction before anything was finished: the
    // sink committed on its own, so a handler that now panics still leaves this
    // behind (ADR-0013 D1, ADR-0021 D2).
    {
        let mut tx = app.tenant_tx(organisation).await.expect("tx");
        let (outcome, authz, hash): (String, Option<String>, Option<Vec<u8>>) = sqlx::query_as(
            "SELECT outcome, authz, record_hash FROM audit_records WHERE chain_seq = 1",
        )
        .fetch_one(&mut *tx)
        .await
        .expect("the pending record is committed and visible");
        assert_eq!(outcome, "pending");
        assert!(
            authz.is_none(),
            "a decision was recorded before it was taken"
        );
        assert!(
            hash.is_none(),
            "a record hash exists before the record is complete"
        );
    }

    // --- the chain ----------------------------------------------------------
    let second = sink
        .begin(&AuditRecord {
            caller: caller(organisation),
            what: descriptor("environment.update", Effect::Mutate),
        })
        .await
        .expect("begin second");

    {
        let mut tx = app.tenant_tx(organisation).await.expect("tx");
        let rows: Vec<(i64, Option<Vec<u8>>, Vec<u8>)> = sqlx::query_as(
            "SELECT chain_seq, previous_hash, intent_hash FROM audit_records ORDER BY chain_seq",
        )
        .fetch_all(&mut *tx)
        .await
        .expect("read the chain");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].0, 1);
        assert!(rows[0].1.is_none(), "the first record has a predecessor");
        assert_eq!(rows[1].0, 2, "the sequence is gapless");
        assert_eq!(
            rows[1].1.as_deref(),
            Some(rows[0].2.as_slice()),
            "record two is not chained to record one",
        );
        assert_ne!(
            rows[0].2, rows[1].2,
            "two different intents hashed the same"
        );
    }

    // --- the completion -----------------------------------------------------
    sink.finish(
        &first,
        &Completion {
            outcome: Outcome::Refused,
            authz: "deny:rbac.role".into(),
            admission: "not reached".into(),
            detail: Some("forbidden by rbac.role: a viewer may not remove an environment".into()),
        },
    )
    .await
    .expect("finish");

    let record_hash = {
        let mut tx = app.tenant_tx(organisation).await.expect("tx");
        let (outcome, authz, admission, hash): (String, String, String, Vec<u8>) = sqlx::query_as(
            "SELECT outcome, authz, admission, record_hash FROM audit_records WHERE chain_seq = 1",
        )
        .fetch_one(&mut *tx)
        .await
        .expect("read the completed record");
        assert_eq!(outcome, "refused");
        assert_eq!(authz, "deny:rbac.role");
        assert_eq!(admission, "not reached");
        assert_eq!(hash.len(), 32);
        hash
    };

    // --- completing twice is refused ---------------------------------------
    let again = sink
        .finish(
            &first,
            &Completion {
                outcome: Outcome::Succeeded,
                authz: "allow".into(),
                admission: "allow".into(),
                detail: None,
            },
        )
        .await;
    assert!(
        again.is_err(),
        "an audit record was completed a second time"
    );
    {
        let mut tx = app.tenant_tx(organisation).await.expect("tx");
        let (outcome, hash): (String, Vec<u8>) =
            sqlx::query_as("SELECT outcome, record_hash FROM audit_records WHERE chain_seq = 1")
                .fetch_one(&mut *tx)
                .await
                .expect("read again");
        assert_eq!(outcome, "refused", "the refused outcome was overwritten");
        assert_eq!(hash, record_hash, "the record hash changed under a refusal");
    }

    // --- the intent is immutable, by PRIVILEGE ------------------------------
    // Asserted by code, not by "it failed": the trigger below would also refuse
    // this, so a bare `is_err()` stays green with the column grant wide open.
    // That is not hypothetical — this test passed with `GRANT UPDATE` on every
    // column until it started reading the SQLSTATE.
    for column in [
        "actor = 'somebody-else'",
        "command = 'environment.list'",
        "chain_seq = 99",
    ] {
        let mut tx = app.tenant_tx(organisation).await.expect("tx");
        let error = sqlx::query(&format!("UPDATE audit_records SET {column}"))
            .execute(&mut *tx)
            .await
            .expect_err("the application role rewrote the recorded intent");
        assert_eq!(
            sqlstate(&error),
            "42501",
            "`{column}` was refused, but not by the column privilege"
        );
    }

    // --- nothing is ever deleted, by PRIVILEGE ------------------------------
    {
        let mut tx = app.tenant_tx(organisation).await.expect("tx");
        let error = sqlx::query("DELETE FROM audit_records")
            .execute(&mut *tx)
            .await
            .expect_err("the application role deleted an audit record");
        assert_eq!(
            sqlstate(&error),
            "42501",
            "the delete was refused, but not by privilege"
        );
    }

    // --- and by TRIGGER, for anyone the privileges do not stop --------------
    // The owner has every privilege on its own tables, so this is the layer that
    // has to hold for it. Run as the owner on purpose: a guard that only
    // constrains the role it was written for is half a guard.
    {
        let mut tx = owner.tenant_tx(organisation).await.expect("tx");
        let error = sqlx::query("UPDATE audit_records SET actor = 'the owner'")
            .execute(&mut *tx)
            .await
            .expect_err("the owner rewrote the recorded intent");
        assert_eq!(
            sqlstate(&error),
            "23000",
            "the owner was refused, but not by the trigger"
        );
    }
    {
        let mut tx = owner.tenant_tx(organisation).await.expect("tx");
        let error = sqlx::query("DELETE FROM audit_records")
            .execute(&mut *tx)
            .await
            .expect_err("the owner deleted an audit record");
        assert_eq!(
            sqlstate(&error),
            "23000",
            "the owner's delete was refused, but not by the trigger"
        );
    }

    // --- another organisation sees nothing (ADR-0013 D6) --------------------
    let other = seed(&owner).await;
    {
        let mut tx = app.tenant_tx(other).await.expect("tx");
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_records")
            .fetch_one(&mut *tx)
            .await
            .expect("count");
        assert_eq!(n, 0, "one organisation read another's audit log");
    }

    // The second record is still pending: nothing completed it, and that is the
    // state an incident review wants to find.
    sink.finish(
        &second,
        &Completion {
            outcome: Outcome::Succeeded,
            authz: "allow".into(),
            admission: "allow".into(),
            detail: None,
        },
    )
    .await
    .expect("finish second");
}
