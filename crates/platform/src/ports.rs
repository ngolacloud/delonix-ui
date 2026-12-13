//! The ports the pipeline needs. Implemented in `governance` and `iam`
//! (slices 1.1 and 3.x); here they are traits, so the bus is testable with
//! doubles and so this crate depends on no context.

use crate::{Caller, Decision, Descriptor};
use async_trait::async_trait;
use seiva_ports::PortResult;

/// ADR-0005 D3: the single place a permission decision is taken.
#[async_trait]
pub trait ScopeCheck: Send + Sync {
    async fn decide(&self, caller: &Caller, what: &Descriptor) -> PortResult<Decision>;
}

/// ADR-0014: what may run here at all, independent of who is asking.
#[async_trait]
pub trait Admission: Send + Sync {
    async fn admit(&self, caller: &Caller, what: &Descriptor) -> PortResult<Decision>;
}

/// How a command ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Succeeded,
    Failed,
    /// Refused before the handler ran: by authorization, by admission, or by
    /// there being no authenticated caller.
    Refused,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordId(pub String);

#[derive(Clone, Debug)]
pub struct AuditRecord {
    pub caller: Caller,
    pub what: Descriptor,
}

/// How a record is closed.
///
/// The two decisions travel here rather than in [`AuditRecord`] because of where
/// ADR-0021 put this behavior: the audit wraps authorization, so that a refusal
/// is recorded at all, which means neither decision exists when the record is
/// written. They are part of the completion, and the storage hashes them there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Completion {
    pub outcome: Outcome,
    /// The authorization decision and the rule that produced it, as text:
    /// `allow`, or `deny:<rule>`. `not reached` when an earlier step refused.
    pub authz: String,
    /// The admission decision, same shape (ADR-0014).
    pub admission: String,
    /// The error, for a refusal or a failure. Never for a success.
    pub detail: Option<String>,
}

/// ADR-0013 D1/D2: append-only, hash-chained, written **before** the effect.
///
/// The two methods are separate because the record outlives the thing it
/// records: `begin` commits on its own, so a handler that panics or a process
/// that dies still leaves `pending` behind — which is a fact worth having, and
/// exactly what a single write after the fact loses.
///
/// An implementation therefore **must not** join the caller's transaction. See
/// ADR-0021 D2; the pipeline enforces the position, the implementation has to
/// honour the isolation.
#[async_trait]
pub trait AuditSink: Send + Sync {
    async fn begin(&self, record: &AuditRecord) -> PortResult<RecordId>;
    async fn finish(&self, id: &RecordId, completion: &Completion) -> PortResult<()>;
}
