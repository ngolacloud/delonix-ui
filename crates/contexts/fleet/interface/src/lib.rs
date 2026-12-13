//! `fleet` · the `interface` layer.
//!
//! **Context:** environments, agents, reach, node inventory, health — ADR-0003, ADR-0017
//!
//! **Layer rule:** Adapts this module to a transport, holding the facade value. Depends on its own `facade` and `application` — NEVER on `domain` or `infrastructure`.
//!
//! Enforced by `scripts/layer_gate.py` (ADR-0020 D4) and, once the framework is
//! wired in slice 0.3, by `cargo seiva lint` as well.
//!
//! Empty by design: slice 0.1 builds the fences, not the code they constrain.
