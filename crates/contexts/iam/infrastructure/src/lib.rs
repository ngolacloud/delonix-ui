//! `iam` · the `infrastructure` layer.
//!
//! **Context:** organisations, teams, projects, roles, memberships, API keys — ADR-0004, ADR-0005
//!
//! **Layer rule:** Repository implementations and outbound adapters. Depends on `application` and `domain`; never on `interface`.
//!
//! Enforced by `scripts/layer_gate.py` (ADR-0020 D4) and, once the framework is
//! wired in slice 0.3, by `cargo seiva lint` as well.
//!
//! Slice 1.1 fills it: [`roles`] reads what a caller holds and implements the
//! `ScopeCheck` port with the decision from `iam/domain`.

#![forbid(unsafe_code)]

pub mod roles;

pub use roles::PostgresRoles;
