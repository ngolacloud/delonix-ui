//! `fleet` · the `facade` layer.
//!
//! **Context:** environments, agents, reach, node inventory, health — ADR-0003, ADR-0017
//!
//! **Layer rule:** The module's INBOUND contract and its DTOs. The only crate another context may depend on (ADR-0020 D2). Implemented in `application` (seiva ADR-0003).
//!
//! Enforced by `scripts/layer_gate.py` (ADR-0020 D4) and, once the framework is
//! wired in slice 0.3, by `cargo seiva lint` as well.
//!
//! Empty by design: slice 0.1 builds the fences, not the code they constrain.
