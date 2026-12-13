//! Who is acting. Established at the surface, never read from a request body.

use std::fmt;

/// The four kinds of caller this product has, and there is no fifth (ADR-0004 D4,
/// ADR-0019 D1). A new kind is an ADR, because each one is a way in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallerKind {
    /// A person, through a browser session.
    User,
    /// A key held by CI or a script.
    ApiKey,
    /// Another of our own products, through client credentials.
    ServiceAccount,
    /// An inbound deploy webhook: one target, one verb (ADR-0019 D1).
    Webhook,
}

/// An authenticated caller.
///
/// There is deliberately no `Caller::anonymous()` and no `Default`. A pipeline
/// that cannot name who is acting refuses the command (ADR-0005 D3, fail closed),
/// and the way to express that here is `Option<Caller>` at the edge — not a
/// sentinel value that every later check has to remember to test for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caller {
    kind: CallerKind,
    /// The subject: a user id, a key id, a client id, a webhook id.
    subject: String,
    /// The organisation this caller acts in, as established by the session —
    /// never as sent by the client (ADR-0005 D2).
    organisation: String,
    /// The session or token this call belongs to, for revocation and for audit.
    session: String,
    /// Set when a platform administrator is acting inside someone else's
    /// organisation under a time-boxed grant (ADR-0004 D5). It is carried here so
    /// that the audit record cannot be written without it.
    on_behalf_of_platform: bool,
}

impl Caller {
    pub fn new(
        kind: CallerKind,
        subject: impl Into<String>,
        organisation: impl Into<String>,
        session: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            subject: subject.into(),
            organisation: organisation.into(),
            session: session.into(),
            on_behalf_of_platform: false,
        }
    }

    #[must_use]
    pub fn as_platform(mut self) -> Self {
        self.on_behalf_of_platform = true;
        self
    }

    pub fn kind(&self) -> CallerKind {
        self.kind
    }
    pub fn subject(&self) -> &str {
        &self.subject
    }
    pub fn organisation(&self) -> &str {
        &self.organisation
    }
    pub fn session(&self) -> &str {
        &self.session
    }
    pub fn is_platform(&self) -> bool {
        self.on_behalf_of_platform
    }
}

impl fmt::Display for Caller {
    /// Deliberately not the session: a caller ends up in log lines, and a session
    /// identifier in a log is a credential in a log.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}({}@{})", self.kind, self.subject, self.organisation)
    }
}
