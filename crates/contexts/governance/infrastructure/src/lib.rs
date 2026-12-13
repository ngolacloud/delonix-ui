//! `governance` · the `infrastructure` layer.
//!
//! **Context:** policy, admission, registry rules, audit, SIEM sinks, backup destinations — ADR-0013, ADR-0014, ADR-0019
//!
//! **Layer rule:** Adapters: the database, the engine client, the outside world. The only layer that may name an adapter crate.
//!
//! Enforced by `scripts/layer_gate.py` (ADR-0020 D4) and by `cargo seiva lint`.

pub mod audit;

pub use audit::PostgresAudit;
