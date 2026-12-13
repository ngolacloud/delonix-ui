//! Kubernetes, for environments of kind `kubernetes` (ADR-0003 D1).
//!
//! Watches with a `resourceVersion` resume cursor, feeding the same snapshot-then-
//! delta contract as everything else on the live spine (ADR-0008 D2). Helm release
//! lifecycle lands here in slice 4.6 (ADR-0018 D2); rendering stays sandboxed with
//! no network and no credentials (ADR-0006 D5).
