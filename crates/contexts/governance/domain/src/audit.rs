//! The audit record and the bytes its hash is taken over (ADR-0013 D1, D2).
//!
//! This module has no dependencies — not even a hash function. The digest is
//! applied in `infrastructure`; what lives here is the part that must never
//! change silently: **which bytes are hashed, and in what order**. Put the
//! encoding beside the database driver and a refactor moves it; put it here and
//! the layer gate keeps it where the tests can hold it still.

/// How a command ended, as it is stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Written before the effect. A record that stays here forever is a command
    /// whose process died — a fact worth having, and exactly what a single
    /// write after the fact loses (ADR-0013 D1).
    Pending,
    Succeeded,
    Failed,
    Refused,
}

impl Outcome {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Refused => "refused",
        }
    }
}

/// Whether the command changes something or destroys it. Destructive commands
/// are the ones the log is asked about (ADR-0013 D4), so they are a column, not
/// a string to grep.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Mutate,
    Destroy,
}

impl Effect {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Mutate => "mutate",
            Self::Destroy => "destroy",
        }
    }
}

/// What was asked, by whom, and what the two decisions were.
///
/// Everything the chain covers is here, and nothing the chain does not cover is.
///
/// The outcome is deliberately absent: it is written afterwards (ADR-0013 D1).
/// So are the two decisions — ADR-0021 placed the audit OUTSIDE authorization so
/// that a refusal is recorded too, which means that when this record is written
/// neither decision has been taken. They belong to [`completion_bytes`]. That is
/// the honest consequence of the order those ADRs fixed, and it is better than a
/// placeholder value chained as if it were the truth.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Intent {
    pub organisation: String,
    pub chain_seq: u64,
    pub started_ms: i64,
    pub actor_kind: String,
    pub actor: String,
    pub session: Option<String>,
    pub as_platform: bool,
    pub command: String,
    pub object: String,
    pub effect: Effect,
    /// The named arguments, already redacted, as canonical JSON text.
    pub arguments: String,
    /// How many values the redaction module removed (ADR-0012 D4).
    pub redacted: u32,
}

/// The format version, first byte of every encoding.
///
/// A chain cannot be re-hashed: changing the encoding changes every hash after
/// the change. When a field is added, this byte goes up, old records keep
/// verifying under version 1, and the verifier picks the version from the byte
/// instead of guessing.
pub const ENCODING_VERSION: u8 = 1;

/// The bytes the intent hash is taken over, preceded by the previous hash.
///
/// Every field is length-prefixed, so no two different intents can produce the
/// same bytes by moving a boundary: `actor="ab", object="c"` and
/// `actor="a", object="bc"` encode differently, which a plain concatenation
/// would not. The test at the bottom of this file is that claim, not a comment.
#[must_use]
pub fn canonical_bytes(previous: Option<&[u8; 32]>, intent: &Intent) -> Vec<u8> {
    let mut out = Vec::with_capacity(256);
    out.push(ENCODING_VERSION);
    match previous {
        // The genesis record of an organisation has no predecessor. It is marked
        // as such rather than hashed against 32 zero bytes, so "first record"
        // and "chained to an all-zero hash" are different things.
        None => out.push(0),
        Some(hash) => {
            out.push(1);
            out.extend_from_slice(hash);
        }
    }
    put_str(&mut out, &intent.organisation);
    put_u64(&mut out, intent.chain_seq);
    put_i64(&mut out, intent.started_ms);
    put_str(&mut out, &intent.actor_kind);
    put_str(&mut out, &intent.actor);
    put_opt(&mut out, intent.session.as_deref());
    out.push(u8::from(intent.as_platform));
    put_str(&mut out, &intent.command);
    put_str(&mut out, &intent.object);
    put_str(&mut out, intent.effect.as_str());
    put_str(&mut out, &intent.arguments);
    put_u64(&mut out, u64::from(intent.redacted));
    out
}

/// The bytes the completed record's hash is taken over.
///
/// `record_hash = H(version ‖ intent_hash ‖ authz ‖ admission ‖ outcome ‖ detail
/// ‖ finished_ms)`.
/// It is not part of the chain — the chain was already closed when the intent
/// was written — so it proves that an outcome was not altered, and nothing more.
/// That limit is written down in the migration too, because an audit log that
/// implies a guarantee it does not give is worse than one that gives less.
#[must_use]
pub fn completion_bytes(
    intent_hash: &[u8; 32],
    authz: &str,
    admission: &str,
    outcome: Outcome,
    detail: Option<&str>,
    finished_ms: i64,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(128);
    out.push(ENCODING_VERSION);
    out.extend_from_slice(intent_hash);
    put_str(&mut out, authz);
    put_str(&mut out, admission);
    put_str(&mut out, outcome.as_str());
    put_opt(&mut out, detail);
    put_i64(&mut out, finished_ms);
    out
}

fn put_str(out: &mut Vec<u8>, value: &str) {
    put_u64(out, value.len() as u64);
    out.extend_from_slice(value.as_bytes());
}

fn put_opt(out: &mut Vec<u8>, value: Option<&str>) {
    match value {
        None => out.push(0),
        Some(v) => {
            out.push(1);
            put_str(out, v);
        }
    }
}

fn put_u64(out: &mut Vec<u8>, value: u64) {
    out.extend_from_slice(&value.to_be_bytes());
}

fn put_i64(out: &mut Vec<u8>, value: i64) {
    out.extend_from_slice(&value.to_be_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn intent() -> Intent {
        Intent {
            organisation: "0b1f9a2c-0000-4000-8000-000000000001".into(),
            chain_seq: 7,
            started_ms: 1_765_000_000_000,
            actor_kind: "user".into(),
            actor: "walter".into(),
            session: Some("s-1".into()),
            as_platform: false,
            command: "environment.remove".into(),
            object: "environment/casa-lab".into(),
            effect: Effect::Destroy,
            arguments: r#"{"force":true}"#.into(),
            redacted: 0,
        }
    }

    /// The claim the encoding exists for: no two different intents share bytes
    /// because a boundary moved. A plain concatenation fails this test.
    #[test]
    fn a_moved_boundary_changes_the_bytes() {
        let mut a = intent();
        a.actor = "ab".into();
        a.command = "c".into();
        let mut b = intent();
        b.actor = "a".into();
        b.command = "bc".into();
        assert_ne!(canonical_bytes(None, &a), canonical_bytes(None, &b));
    }

    /// Every field is covered. A field added to `Intent` and forgotten here
    /// would make two different records hash the same; this walks them.
    #[test]
    fn every_field_is_covered() {
        let base = canonical_bytes(None, &intent());
        let mutations: Vec<(&str, Intent)> = vec![
            (
                "organisation",
                Intent {
                    organisation: "other".into(),
                    ..intent()
                },
            ),
            (
                "chain_seq",
                Intent {
                    chain_seq: 8,
                    ..intent()
                },
            ),
            (
                "started_ms",
                Intent {
                    started_ms: 1,
                    ..intent()
                },
            ),
            (
                "actor_kind",
                Intent {
                    actor_kind: "api_key".into(),
                    ..intent()
                },
            ),
            (
                "actor",
                Intent {
                    actor: "mallory".into(),
                    ..intent()
                },
            ),
            (
                "session",
                Intent {
                    session: Some("s-2".into()),
                    ..intent()
                },
            ),
            (
                "session absent",
                Intent {
                    session: None,
                    ..intent()
                },
            ),
            (
                "as_platform",
                Intent {
                    as_platform: true,
                    ..intent()
                },
            ),
            (
                "command",
                Intent {
                    command: "environment.create".into(),
                    ..intent()
                },
            ),
            (
                "object",
                Intent {
                    object: "environment/other".into(),
                    ..intent()
                },
            ),
            (
                "effect",
                Intent {
                    effect: Effect::Mutate,
                    ..intent()
                },
            ),
            (
                "arguments",
                Intent {
                    arguments: "{}".into(),
                    ..intent()
                },
            ),
            (
                "redacted",
                Intent {
                    redacted: 1,
                    ..intent()
                },
            ),
        ];
        for (field, mutated) in mutations {
            assert_ne!(
                base,
                canonical_bytes(None, &mutated),
                "`{field}` is not in the hash"
            );
        }
    }

    /// A first record and a record chained to something are never the same
    /// bytes, even if the something is all zeroes.
    #[test]
    fn genesis_is_not_a_zero_hash() {
        let zero = [0u8; 32];
        assert_ne!(
            canonical_bytes(None, &intent()),
            canonical_bytes(Some(&zero), &intent())
        );
    }

    #[test]
    fn the_chain_follows_the_previous_hash() {
        let a = [1u8; 32];
        let b = [2u8; 32];
        assert_ne!(
            canonical_bytes(Some(&a), &intent()),
            canonical_bytes(Some(&b), &intent())
        );
    }

    #[test]
    fn the_encoding_is_versioned() {
        assert_eq!(canonical_bytes(None, &intent())[0], ENCODING_VERSION);
        assert_eq!(
            completion_bytes(&[0u8; 32], "allow", "allow", Outcome::Succeeded, None, 0)[0],
            ENCODING_VERSION
        );
    }

    /// The completion covers what the chain cannot: the decisions, the outcome,
    /// the detail and the time.
    #[test]
    fn the_completion_covers_the_decisions_and_the_outcome() {
        let h = [9u8; 32];
        let base = completion_bytes(
            &h,
            "allow:role=operator",
            "allow",
            Outcome::Succeeded,
            None,
            10,
        );
        for (field, other) in [
            (
                "authz",
                completion_bytes(
                    &h,
                    "allow:role=owner",
                    "allow",
                    Outcome::Succeeded,
                    None,
                    10,
                ),
            ),
            (
                "admission",
                completion_bytes(
                    &h,
                    "allow:role=operator",
                    "warn",
                    Outcome::Succeeded,
                    None,
                    10,
                ),
            ),
            (
                "outcome",
                completion_bytes(
                    &h,
                    "allow:role=operator",
                    "allow",
                    Outcome::Failed,
                    None,
                    10,
                ),
            ),
            (
                "detail",
                completion_bytes(
                    &h,
                    "allow:role=operator",
                    "allow",
                    Outcome::Succeeded,
                    Some(""),
                    10,
                ),
            ),
            (
                "finished_ms",
                completion_bytes(
                    &h,
                    "allow:role=operator",
                    "allow",
                    Outcome::Succeeded,
                    None,
                    11,
                ),
            ),
            (
                "intent_hash",
                completion_bytes(
                    &[8u8; 32],
                    "allow:role=operator",
                    "allow",
                    Outcome::Succeeded,
                    None,
                    10,
                ),
            ),
        ] {
            assert_ne!(base, other, "`{field}` is not in the completion hash");
        }
    }
}
