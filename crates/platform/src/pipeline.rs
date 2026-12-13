//! Composing the chain, once, so that no call site composes its own.
//!
//! A pipeline is built **per request**, because three of its behaviors need the
//! caller (ADR-0021 D3) and Seiva's `Transactional` needs the tenant scope. The
//! cost is one small struct per command; the benefit is that the caller cannot
//! be swapped between two steps of the same dispatch.
//!
//! The order is ADR-0021 D1 and is not a parameter. A builder that let a call
//! site reorder or drop a step would be a way to dispatch a command without
//! authorization, spelled as configuration.

use crate::behaviors::{Admit, Audit, Authorize, RequireIdentity};
use crate::{Admission, AuditSink, Caller, Described, ScopeCheck};
use seiva_cqrs::{Command, CommandHandler, Instrument, Transactional, Validate, Validated};
use seiva_ports::{PortResult, Scope, UnitOfWork};

/// Everything the bus needs that is not the command itself.
pub struct Bus<S, A, K, U> {
    scope_check: S,
    admission: A,
    audit: K,
    uow: U,
}

impl<S, A, K, U> Bus<S, A, K, U>
where
    S: ScopeCheck + Clone,
    A: Admission + Clone,
    K: AuditSink + Clone,
    U: UnitOfWork + Clone,
{
    pub fn new(scope_check: S, admission: A, audit: K, uow: U) -> Self {
        Self {
            scope_check,
            admission,
            audit,
            uow,
        }
    }

    /// Dispatches one command on behalf of `caller`.
    ///
    /// `caller` is an `Option` and not a `Caller` because the absence of an
    /// identity has to reach the bus to be refused *and recorded as refused*.
    /// Making it impossible to express would push that refusal out to every
    /// surface, where it would be written four times and forgotten once.
    pub async fn send<C, H>(
        &self,
        caller: Option<Caller>,
        handler: H,
        cmd: C,
    ) -> PortResult<C::Output>
    where
        // Two obligations, both at compile time: a command says what it is
        // (ADR-0021 D3) and says what well-formed means for it (Seiva's
        // `Validated`). Neither can be forgotten, because a command that
        // forgets does not satisfy the bound.
        C: Command + Described + Validated,
        H: CommandHandler<C>,
    {
        // Without an identity there is no organisation, so there is no scope to
        // open a transaction under and nobody to attribute the attempt to. The
        // refusal is the outermost step and nothing else runs.
        let Some(caller) = caller else {
            return RequireIdentity::new(handler, None).handle(cmd).await;
        };

        let scope = Scope::tenant(caller.organisation())
            .unwrap_or(Scope::Global)
            // A platform caller is the audited cross-tenant case (ADR-0004 D5);
            // everyone else is constrained to their own organisation.
            .pipe_platform(caller.is_platform());

        // Audit wraps everything that can refuse. The first draft of this chain
        // had it inside `Authorize`, and a forbidden attempt therefore left no
        // record at all — which is the one thing an audit log exists for. The
        // log is meant to contain attempts that never happened (ADR-0013 D1).
        let inner = Transactional::new(handler, self.uow.clone(), scope);
        let admitted = Admit::new(inner, self.admission.clone(), caller.clone());
        let validated = Validate::new(admitted);
        let authorized = Authorize::new(validated, self.scope_check.clone(), caller.clone());
        let audited = Audit::new(authorized, self.audit.clone(), caller.clone());
        let identified = RequireIdentity::new(audited, Some(caller));
        let traced = Instrument::new(identified);

        traced.handle(cmd).await
    }
}

/// A tiny extension so the scope line above reads as one thought.
trait ScopeExt {
    fn pipe_platform(self, platform: bool) -> Self;
}

impl ScopeExt for Scope {
    fn pipe_platform(self, platform: bool) -> Self {
        if platform {
            Scope::Global
        } else {
            self
        }
    }
}
