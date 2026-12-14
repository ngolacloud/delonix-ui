//! `iam` · the `domain` layer.
//!
//! **Context:** organisations, teams, projects, roles, memberships, API keys — ADR-0004, ADR-0005
//!
//! **Layer rule:** Entities, invariants and the repository port. Depends on NOTHING — not on the framework, not on its own facade. If this crate grows a dependency, the layer gate refuses it.
//!
//! Enforced by `scripts/layer_gate.py` (ADR-0020 D4) and, once the framework is
//! wired in slice 0.3, by `cargo seiva lint` as well.
//!
//! Slice 1.1 fills it: [`authz`] is the permission table of ADR-0005 D5 and the
//! one check of D3, as pure functions over no dependency at all.

#![forbid(unsafe_code)]

pub mod authz;

pub use authz::{
    decide, permission_for, Held, ObjectPath, Permission, Refusal, Role, Scope, COMMANDS,
};
