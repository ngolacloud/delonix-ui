//! A command describes itself, or it cannot be dispatched.
//!
//! Authorization (ADR-0005 D3), admission (ADR-0014) and audit (ADR-0013) all
//! need the same three facts about a command: what it is, what object it acts
//! on, and whether it destroys something. Rust has no reflection, and guessing
//! from a type name is how a renamed struct silently loses a permission check.
//! So every command states them, and the trait bound is what makes forgetting
//! impossible: the pipeline takes `C: Described`, so a command that does not
//! describe itself does not compile.

use seiva_cqrs::Command;

/// What a command does to the world. The pipeline treats these differently:
/// `Destroy` requires an explicit grant and a re-authentication (ADR-0005 D5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Changes state, reversibly.
    Mutate,
    /// Destroys something that cannot be brought back by re-running anything:
    /// an environment, a volume with data, a backup, an organisation's data key.
    Destroy,
}

/// The three facts, plus the arguments worth writing down.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Descriptor {
    /// A stable name, in the engine's vocabulary where one exists (ADR-0001 D4):
    /// `container.restart`, `environment.delete`, `pricebook.rate.set`.
    pub name: &'static str,
    /// The object path this acts on, within the caller's organisation:
    /// `project/atlas/environment/ao-luanda-1/namespace/web`. The authorization
    /// check resolves this; a path it cannot resolve is a denial, not a pass.
    pub object: String,
    pub effect: Effect,
    /// Named arguments for the audit record. Values that look like secrets are
    /// redacted by the sink, not here — one redactor, one test suite
    /// (ADR-0012 D4).
    pub arguments: Vec<(&'static str, String)>,
}

impl Descriptor {
    pub fn new(name: &'static str, object: impl Into<String>, effect: Effect) -> Self {
        Self {
            name,
            object: object.into(),
            effect,
            arguments: Vec::new(),
        }
    }

    #[must_use]
    pub fn with(mut self, key: &'static str, value: impl Into<String>) -> Self {
        self.arguments.push((key, value.into()));
        self
    }

    pub fn is_destructive(&self) -> bool {
        self.effect == Effect::Destroy
    }
}

/// Implemented by every command in this product.
pub trait Described: Command {
    fn descriptor(&self) -> Descriptor;
}

/// The answer a check gives. Refusal carries its reason, because "forbidden"
/// with no reason is the error that generates a support ticket, and because the
/// reason is what the audit record stores.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Deny { rule: &'static str, reason: String },
}

impl Decision {
    pub fn deny(rule: &'static str, reason: impl Into<String>) -> Self {
        Self::Deny {
            rule,
            reason: reason.into(),
        }
    }
    pub fn is_allowed(&self) -> bool {
        matches!(self, Self::Allow)
    }
}
