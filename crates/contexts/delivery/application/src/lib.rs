//! `delivery` · the `application` layer.
//!
//! **Context:** stacks, Git sources, templates, catalog, revisions, drift, Compose import, Helm releases — ADR-0006, ADR-0014 D4, ADR-0018
//!
//! **Layer rule:** Use cases. Implements the facade trait, maps domain results to facade DTOs, and holds the technical ports (`UnitOfWork`, `EventPublisher`, `Clock`). Depends on `domain` and its own `facade`.
//!
//! Enforced by `scripts/layer_gate.py` (ADR-0020 D4) and, once the framework is
//! wired in slice 0.3, by `cargo seiva lint` as well.
//!
//! Empty by design: slice 0.1 builds the fences, not the code they constrain.
