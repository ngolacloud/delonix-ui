//! Git sources for GitOps (ADR-0006).
//!
//! Every URL resolved on a user's behalf passes the egress guard (seiva ADR-0045):
//! private ranges, loopback, link-local and cloud metadata are refused, after DNS
//! resolution and after every redirect. Credentials are envelope-encrypted
//! (seiva ADR-0049) and never leave the server.
