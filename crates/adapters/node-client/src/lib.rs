//! `delonix.node.v1` — the only crate in this workspace that knows the engine.
//!
//! Owns the generated gRPC stubs from `proto/delonix/node/v1` (69 RPCs across
//! compute, infra, node, storage and operations), the REST fallback, the mTLS
//! identity, contract-version negotiation (ADR-0003 D4), retry and circuit
//! breaking, and the mapping of the engine's `DX-CDNN` codes to this product's
//! errors.
//!
//! **No other crate may import the generated types** (ADR-0002 D4): contexts see
//! this product's own domain types, so when the contract moves, one crate
//! recompiles.
