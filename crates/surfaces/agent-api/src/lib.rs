//! The **agent** surface — a different port, a different authentication.
//!
//! Agents reach this over mTLS with a certificate issued at registration and
//! renewed by the certificate being renewed (ADR-0003 D3, after delonix ADR-0108).
//! It carries the tunnelled transport (ADR-0003 D2), the metering upload
//! (ADR-0010) and the courier bundles of a disconnected site (ADR-0016).
//!
//! No browser session is ever accepted here, and no agent certificate is ever
//! accepted on the console API.
