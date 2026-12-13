//! The command bus and its pipeline — the only way state changes in this product.
//!
//! ADR-0002 D2 fixed the rule: every mutation is a command, and an HTTP handler
//! validates shape and dispatches, never touching a repository. ADR-0021 fixed
//! the thing that decision left open — **where each behavior sits relative to the
//! transaction boundary**, which is what decides whether an audit record survives
//! a handler that panics halfway through.
//!
//! The chain, outermost first:
//!
//! ```text
//! Trace → RequireIdentity → Authorize → Validate → Admit
//!       → Audit{ Transactional{ Idempotent → handler → outbox } }
//! ```
//!
//! `Trace`, `Validate`, `Transactional` are Seiva's (ADR 0020 there). The four in
//! the middle are this product's, because they encode decisions Seiva has no
//! opinion about: who the caller is (ADR-0004), what they may touch (ADR-0005),
//! what may run here at all (ADR-0014), and what gets written down (ADR-0013).
//!
//! Nothing in this crate knows what a container, an environment or a price is. It
//! is the frame; the contexts are the picture.

#![forbid(unsafe_code)]

pub mod behaviors;
pub mod caller;
pub mod command;
pub mod pipeline;
pub mod ports;

pub use caller::{Caller, CallerKind};
pub use command::{Decision, Described, Descriptor, Effect};
pub use pipeline::Bus;
// Re-exported so a context crate implements them without naming Seiva directly.
pub use ports::{Admission, AuditRecord, AuditSink, Completion, Outcome, RecordId, ScopeCheck};
pub use seiva_cqrs::{Command, CommandHandler, Validated};
