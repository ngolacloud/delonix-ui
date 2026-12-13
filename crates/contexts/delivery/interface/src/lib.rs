//! `delivery` · the `interface` layer.
//!
//! **Context:** stacks, Git sources, templates, catalog, revisions, drift, Compose import, Helm releases — ADR-0006, ADR-0014 D4, ADR-0018
//!
//! **Layer rule:** Adapts this module to a transport, holding the facade value. Depends on its own `facade` and `application` — NEVER on `domain` or `infrastructure`.
//!
//! Enforced by `scripts/layer_gate.py` (ADR-0020 D4) and, once the framework is
//! wired in slice 0.3, by `cargo seiva lint` as well.
//!
//! Empty by design: slice 0.1 builds the fences, not the code they constrain.
