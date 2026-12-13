//! This product's **MCP** surface — fleet-shaped, tenant-scoped, Read and Propose only.
//!
//! Distinct from the engine's own MCP, which stays local and tenancy-free
//! (delonix ADR-0025). Every call carries a real identity (ADR-0004), is scope
//! filtered (ADR-0005 D3) and passes the redaction boundary (ADR-0012 D4, after
//! delonix ADR-0128).
//!
//! **There is no Disruptive tool on this surface** (ADR-0012 D3): a model's output
//! is a typed proposal, and a person converts it into a command.
