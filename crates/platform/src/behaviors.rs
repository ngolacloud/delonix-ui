//! The four behaviors Seiva has no opinion about.
//!
//! Each is a `CommandHandler` that wraps another one — Seiva's shape (ADR 0020
//! there), so the chain is typed, monomorphised, and has no runtime registry to
//! forget to register something in.

use crate::{
    Admission, AuditRecord, AuditSink, Caller, Completion, Decision, Described, Outcome, ScopeCheck,
};
use seiva_cqrs::{Command, CommandHandler};
use seiva_ports::PortResult;

/// The two decisions as the audit stores them. `not reached` is not the same as
/// `deny`: a command refused for having no identity never asked the authorizer,
/// and recording a denial it never made would be a lie in the log.
const ALLOW: &str = "allow";
const NOT_REACHED: &str = "not reached";

/// What a refusal looks like coming out of the bus.
#[derive(Debug, thiserror::Error)]
pub enum Refused {
    #[error("no authenticated caller")]
    NoIdentity,
    #[error("forbidden by {rule}: {reason}")]
    Forbidden { rule: &'static str, reason: String },
    #[error("not admitted by {rule}: {reason}")]
    NotAdmitted { rule: &'static str, reason: String },
}

// ---------------------------------------------------------------------------

/// Step 1 — there is an authenticated caller, or nothing happens.
///
/// Authentication itself is the surface's job (ADR-0004 D3): by the time a
/// command reaches the bus, the identity is established or it is absent. This
/// behavior exists so that "absent" is a refusal at the outermost edge rather
/// than a `None` that each later step has to remember to handle.
pub struct RequireIdentity<H> {
    inner: H,
    caller: Option<Caller>,
}

impl<H> RequireIdentity<H> {
    pub fn new(inner: H, caller: Option<Caller>) -> Self {
        Self { inner, caller }
    }
}

impl<C, H> CommandHandler<C> for RequireIdentity<H>
where
    C: Command,
    H: CommandHandler<C>,
{
    async fn handle(&self, cmd: C) -> PortResult<C::Output> {
        match &self.caller {
            Some(_) => self.inner.handle(cmd).await,
            None => Err(Box::new(Refused::NoIdentity) as _),
        }
    }
}

// ---------------------------------------------------------------------------

/// Step 2 — ADR-0005 D3. Fail closed: a check that errors is a denial, never a
/// pass. A permission system whose outage opens the door is not a permission
/// system.
pub struct Authorize<H, S> {
    inner: H,
    check: S,
    caller: Caller,
}

impl<H, S> Authorize<H, S> {
    pub fn new(inner: H, check: S, caller: Caller) -> Self {
        Self {
            inner,
            check,
            caller,
        }
    }
}

impl<C, H, S> CommandHandler<C> for Authorize<H, S>
where
    C: Command + Described,
    H: CommandHandler<C>,
    S: ScopeCheck,
{
    async fn handle(&self, cmd: C) -> PortResult<C::Output> {
        let what = cmd.descriptor();
        let decision = self
            .check
            .decide(&self.caller, &what)
            .await
            // The error is swallowed on purpose: the caller learns it was
            // refused, not why the checker was unhappy, and the detail belongs
            // in the audit record and the server log.
            .unwrap_or_else(|e| Decision::deny("authz.unavailable", e.to_string()));
        match decision {
            Decision::Allow => self.inner.handle(cmd).await,
            Decision::Deny { rule, reason } => {
                Err(Box::new(Refused::Forbidden { rule, reason }) as _)
            }
        }
    }
}

// ---------------------------------------------------------------------------

/// Step 4 — ADR-0014. Independent of who is asking: *may this run here at all?*
///
/// Its no-op implementation (slice 0.3) allows everything and is replaced in
/// slice 3.1. The position in the chain is what matters now: putting it in later
/// would mean threading it through every call site that already exists.
pub struct Admit<H, A> {
    inner: H,
    admission: A,
    caller: Caller,
}

impl<H, A> Admit<H, A> {
    pub fn new(inner: H, admission: A, caller: Caller) -> Self {
        Self {
            inner,
            admission,
            caller,
        }
    }
}

impl<C, H, A> CommandHandler<C> for Admit<H, A>
where
    C: Command + Described,
    H: CommandHandler<C>,
    A: Admission,
{
    async fn handle(&self, cmd: C) -> PortResult<C::Output> {
        let what = cmd.descriptor();
        let decision = self
            .admission
            .admit(&self.caller, &what)
            .await
            .unwrap_or_else(|e| Decision::deny("admission.unavailable", e.to_string()));
        match decision {
            Decision::Allow => self.inner.handle(cmd).await,
            Decision::Deny { rule, reason } => {
                Err(Box::new(Refused::NotAdmitted { rule, reason }) as _)
            }
        }
    }
}

// ---------------------------------------------------------------------------

/// Step 5 — ADR-0013 D1, and the reason ADR-0021 exists.
///
/// `begin` writes the record with outcome `pending` and commits **on its own**,
/// before the inner chain opens the command's transaction. `finish` patches the
/// outcome afterwards. A handler that panics, or a process killed between the
/// two, leaves `pending` behind — which is the state an incident review needs
/// and the one a write-after-the-fact loses.
///
/// This is why `Audit` sits OUTSIDE `Transactional` and not inside it. Inside,
/// the rollback that follows a failed handler would erase the very record that
/// says it was attempted.
pub struct Audit<H, S> {
    inner: H,
    sink: S,
    caller: Caller,
}

impl<H, S> Audit<H, S> {
    pub fn new(inner: H, sink: S, caller: Caller) -> Self {
        Self {
            inner,
            sink,
            caller,
        }
    }
}

impl<C, H, S> CommandHandler<C> for Audit<H, S>
where
    C: Command + Described,
    H: CommandHandler<C>,
    S: AuditSink,
{
    async fn handle(&self, cmd: C) -> PortResult<C::Output> {
        let record = AuditRecord {
            caller: self.caller.clone(),
            what: cmd.descriptor(),
        };
        // An audit sink that is down stops the command. That is the deliberate
        // trade of ADR-0013: an action nobody can account for does not happen
        // here. Availability of the sink is therefore an operational concern
        // with an alert (ADR-0017 D3), not a reason to make it best-effort.
        let id = self.sink.begin(&record).await?;

        let result = self.inner.handle(cmd).await;

        // A refusal and a failure are different facts, and an auditor asks
        // different questions of them: `Refused` is somebody who was not allowed,
        // `Failed` is something that broke. Collapsing them would make "who tried
        // to delete production" unanswerable.
        //
        // The two decisions are read off the refusal rather than reported by the
        // steps that took them: the chain is typed, so the variant IS the step,
        // and a separate channel for "what Authorize decided" would be a second
        // source of truth for the same fact.
        let completion = match &result {
            Ok(_) => Completion {
                outcome: Outcome::Succeeded,
                authz: ALLOW.into(),
                admission: ALLOW.into(),
                detail: None,
            },
            Err(e) => match e.downcast_ref::<Refused>() {
                Some(Refused::NoIdentity) => Completion {
                    outcome: Outcome::Refused,
                    authz: NOT_REACHED.into(),
                    admission: NOT_REACHED.into(),
                    detail: Some(e.to_string()),
                },
                Some(Refused::Forbidden { rule, .. }) => Completion {
                    outcome: Outcome::Refused,
                    authz: format!("deny:{rule}"),
                    admission: NOT_REACHED.into(),
                    detail: Some(e.to_string()),
                },
                Some(Refused::NotAdmitted { rule, .. }) => Completion {
                    outcome: Outcome::Refused,
                    authz: ALLOW.into(),
                    admission: format!("deny:{rule}"),
                    detail: Some(e.to_string()),
                },
                // Not a refusal: both gates passed and the work itself broke.
                None => Completion {
                    outcome: Outcome::Failed,
                    authz: ALLOW.into(),
                    admission: ALLOW.into(),
                    detail: Some(e.to_string()),
                },
            },
        };
        // A failure to patch the outcome must not turn a successful command into
        // a reported failure: the record stays `pending`, which is visible and
        // queryable, and the error is surfaced to the operator by the sink's own
        // lag metric rather than by lying to the caller.
        let _ = self.sink.finish(&id, &completion).await;

        result
    }
}
