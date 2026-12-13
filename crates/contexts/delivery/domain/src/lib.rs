//! `delivery` · the `domain` layer.
//!
//! **Context:** stacks, Git sources, templates, catalog, revisions, drift, Compose import, Helm releases — ADR-0006, ADR-0014 D4, ADR-0018
//!
//! **Layer rule:** Entities, invariants and the repository port. Depends on NOTHING — not on the framework, not on its own facade. If this crate grows a dependency, the layer gate refuses it.
//!
//! Enforced by `scripts/layer_gate.py` (ADR-0020 D4) and, once the framework is
//! wired in slice 0.3, by `cargo seiva lint` as well.
//!
//! Empty by design: slice 0.1 builds the fences, not the code they constrain.
