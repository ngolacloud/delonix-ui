//! `finops` · the `domain` layer.
//!
//! **Context:** the quantity ledger, the price book, allocations, budgets, recommendations — ADR-0010, ADR-0011
//!
//! **Layer rule:** Entities, invariants and the repository port. Depends on NOTHING — not on the framework, not on its own facade. If this crate grows a dependency, the layer gate refuses it.
//!
//! Enforced by `scripts/layer_gate.py` (ADR-0020 D4) and, once the framework is
//! wired in slice 0.3, by `cargo seiva lint` as well.
//!
//! Empty by design: slice 0.1 builds the fences, not the code they constrain.
