//! The **console API** surface — the only surface a browser touches.
//!
//! Composes each context's `interface` layer onto HTTP. Session authentication
//! (ADR-0004 D3, cookie-borne), the scope check (ADR-0005 D3) and the live spine
//! (ADR-0008) all terminate here. It serves the compiled dxjs console as an asset
//! of the binary (ADR-0009 D2), so there is no CORS to configure.
//!
//! A surface composes module interfaces; a module's `interface` layer adapts that
//! module to a transport. Two jobs, two words — ADR-0020 D3.
