//! The permission table, and the resolution that turns a command into a
//! decision. ADR-0005 D1, D3, D5.
//!
//! This module has no dependencies — not on the framework, not on the database,
//! not on our own facade. That is the layer rule (ADR-0020), and here it is also
//! the point: the one decision that, if it is wrong, loses a customer's
//! infrastructure to another customer should be readable, and provable, without
//! a database or a web server anywhere near it.
//!
//! Three rules shape every function below, and all three are tested:
//!
//!   1. **The empty union is denial.** No roles, no permission (ADR-0005 D1).
//!   2. **A permission that is not in the table does not exist.** A command name
//!      with no mapping is denied, not waved through (ADR-0005 D3).
//!   3. **A path that cannot be resolved is a denial**, never a pass
//!      (ADR-0005 D3, seiva ADR-0019).

use core::fmt;

/// The five roles of ADR-0005 D5. There is no sixth, and there is no custom
/// role: a permission matrix a customer can edit is a matrix nobody can reason
/// about, and it is where privilege escalation hides.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Role {
    Viewer,
    Developer,
    Operator,
    ProjectAdmin,
    OrganisationOwner,
}

impl Role {
    /// Every role, for the exhaustive tests and for the UI.
    pub const ALL: [Role; 5] = [
        Role::Viewer,
        Role::Developer,
        Role::Operator,
        Role::ProjectAdmin,
        Role::OrganisationOwner,
    ];

    /// The name as the database stores it (`team_project_roles.role`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Role::Viewer => "viewer",
            Role::Developer => "developer",
            Role::Operator => "operator",
            Role::ProjectAdmin => "project_admin",
            Role::OrganisationOwner => "organisation_owner",
        }
    }

    /// Parse a stored role. Unknown text is `None` and the caller must treat it
    /// as no role at all — a row written by a future version of this product
    /// must not become a wildcard in this one.
    pub fn parse(text: &str) -> Option<Role> {
        Role::ALL.into_iter().find(|r| r.as_str() == text)
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What a caller may do. Fixed in code (ADR-0005 D5).
///
/// The list is deliberately coarse: one permission per *kind of power*, not one
/// per endpoint. An endpoint-shaped permission list grows with the API and stops
/// being reviewable, which is the state every system with a thousand permissions
/// is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Permission {
    /// Read everything in scope, logs and cost included (ADR-0005 D5, viewer).
    /// Never a secret, in any form — there is no permission for that, by
    /// design, and ADR-0014 D5 is why.
    Read,
    /// Deploy and manage workloads in the granted namespaces.
    WorkloadDeploy,
    /// Open a terminal *into a container* (ADR-0007 D4). Separate from
    /// [`Permission::EngineRepl`] because they are different blast radii.
    ContainerTerminal,
    /// Nodes, networks, storage, images, restarts, backups: the environment
    /// itself, short of deleting it.
    EnvironmentOperate,
    /// The typed delonix REPL (ADR-0007 D1–D3).
    EngineRepl,
    /// Grants inside the project: the four project roles, on one project.
    AccessGrant,
    /// Grants at the organisation level (ADR-0024 D3) — including the
    /// organisation owner itself, which is why it is separate from
    /// [`Permission::AccessGrant`] and why only the owner carries it. A project
    /// administrator who could write this would be able to appoint themselves.
    AccessGrantOrganisation,
    /// Price-book allocation for the project (ADR-0011 D3).
    CostAllocate,
    /// Templates and the catalog (ADR-0014 D4).
    TemplateManage,
    /// Register an environment, change its transport (ADR-0003).
    EnvironmentRegister,
    /// Bind the identity provider (ADR-0004).
    IdentityBind,
    /// The price book itself: rates and validity windows (ADR-0011 D2).
    PriceBookManage,
    /// Billing.
    BillingManage,

    // --- Destructive. Never granted by a role (ADR-0005 D5). ---------------
    /// Delete an environment.
    EnvironmentDelete,
    /// Delete a volume that holds data.
    VolumeDestroy,
    /// Delete the organisation.
    OrganisationDelete,
    /// Rotate the organisation's data key.
    DataKeyRotate,
}

impl Permission {
    pub const ALL: [Permission; 17] = [
        Permission::Read,
        Permission::WorkloadDeploy,
        Permission::ContainerTerminal,
        Permission::EnvironmentOperate,
        Permission::EngineRepl,
        Permission::AccessGrant,
        Permission::AccessGrantOrganisation,
        Permission::CostAllocate,
        Permission::TemplateManage,
        Permission::EnvironmentRegister,
        Permission::IdentityBind,
        Permission::PriceBookManage,
        Permission::BillingManage,
        Permission::EnvironmentDelete,
        Permission::VolumeDestroy,
        Permission::OrganisationDelete,
        Permission::DataKeyRotate,
    ];

    /// Requires an explicit grant *and* a re-authentication at the moment of the
    /// act (ADR-0005 D5). No role carries one, which the table test asserts for
    /// every role × every destructive permission.
    pub const fn is_destructive(self) -> bool {
        matches!(
            self,
            Permission::EnvironmentDelete
                | Permission::VolumeDestroy
                | Permission::OrganisationDelete
                | Permission::DataKeyRotate
        )
    }

    /// Where the permission is decided. An organisation-level permission is not
    /// about one project, so a path that names a project is not what resolves
    /// it — see [`Scope`].
    pub const fn scope(self) -> Scope {
        match self {
            Permission::AccessGrantOrganisation
            | Permission::EnvironmentRegister
            | Permission::IdentityBind
            | Permission::PriceBookManage
            | Permission::BillingManage
            | Permission::OrganisationDelete
            | Permission::DataKeyRotate => Scope::Organisation,
            _ => Scope::Project,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Permission::Read => "read",
            Permission::WorkloadDeploy => "workload.deploy",
            Permission::ContainerTerminal => "container.terminal",
            Permission::EnvironmentOperate => "environment.operate",
            Permission::EngineRepl => "engine.repl",
            Permission::AccessGrant => "access.grant",
            Permission::AccessGrantOrganisation => "access.grant.organisation",
            Permission::CostAllocate => "cost.allocate",
            Permission::TemplateManage => "template.manage",
            Permission::EnvironmentRegister => "environment.register",
            Permission::IdentityBind => "identity.bind",
            Permission::PriceBookManage => "pricebook.manage",
            Permission::BillingManage => "billing.manage",
            Permission::EnvironmentDelete => "environment.delete",
            Permission::VolumeDestroy => "volume.destroy",
            Permission::OrganisationDelete => "organisation.delete",
            Permission::DataKeyRotate => "datakey.rotate",
        }
    }
}

impl fmt::Display for Permission {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Which level of ADR-0005 D1 a permission is decided at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Organisation,
    Project,
}

/// **The table.** ADR-0005 D5, in code, where it can be read in one sitting.
///
/// **The technical ladder nests; the administrative roles are orthogonal.** That
/// is ADR-0024 D1, and it is what this table already said before the ADR did —
/// `where_the_table_already_nests` prints the reticulum it forms:
///
/// ```text
/// viewer ⊂ developer ⊂ operator          the technical ladder
/// project_admin      ∩ operator           = { read }
/// organisation_owner ∩ operator           = { read }
/// project_admin      ∩ organisation_owner = { read }
/// ```
///
/// Reading is the floor of the whole table, not an alternative to the rest: D5
/// spells it out only for the viewer, but a literal reading would leave an
/// organisation owner unable to see their own fleet. Above that floor, the
/// ladder nests because an operator who could not deploy would be an operator
/// who cannot restart anything, and the two administrative roles do not, because
/// a project administrator's job is grants and cost — making that job carry
/// `environment.operate` over nodes, networks and storage widens the blast
/// radius of the person who does the paperwork.
///
/// Somebody who needs two sets holds two roles, and the union gives them both:
/// see [`Role::PROJECT_FULL_CONTROL`], which is that answer named.
///
/// Destructive permissions appear in no row at all. That is D5's "never implied
/// by a role", and it is asserted for all four of them against all five roles.
const fn grants(role: Role) -> &'static [Permission] {
    match role {
        Role::Viewer => &[Permission::Read],
        Role::Developer => &[
            Permission::Read,
            Permission::WorkloadDeploy,
            Permission::ContainerTerminal,
        ],
        Role::Operator => &[
            Permission::Read,
            Permission::WorkloadDeploy,
            Permission::ContainerTerminal,
            Permission::EnvironmentOperate,
            Permission::EngineRepl,
        ],
        Role::ProjectAdmin => &[
            Permission::Read,
            Permission::AccessGrant,
            Permission::CostAllocate,
            Permission::TemplateManage,
        ],
        Role::OrganisationOwner => &[
            Permission::Read,
            Permission::AccessGrantOrganisation,
            Permission::EnvironmentRegister,
            Permission::IdentityBind,
            Permission::PriceBookManage,
            Permission::BillingManage,
        ],
    }
}

impl Role {
    /// Does this role, on its own, carry this permission?
    pub fn carries(self, permission: Permission) -> bool {
        grants(self).contains(&permission)
    }

    /// What this role carries, for the UI and for the tests.
    pub fn permissions(self) -> &'static [Permission] {
        grants(self)
    }

    /// May this role be granted on a *project* (ADR-0024 D2)?
    ///
    /// Derived from the table rather than listed: a role may be granted at a
    /// level only if every permission it carries is decided at that level or
    /// below. The organisation owner carries billing, so granting it on one
    /// project would be granting billing on one project — which is not a thing
    /// — and under a grant that flows downward it would be granting billing
    /// outright. `team_project_roles`' `CHECK` says the same in SQL, and
    /// `every_role_name_is_in_the_migrations_check` holds the two together.
    pub fn grantable_on_project(self) -> bool {
        grants(self)
            .iter()
            .all(|p| matches!(p.scope(), Scope::Project))
    }

    /// Every role may be granted on the organisation: "viewer of everything we
    /// run" is a real grant, and so is "project administrator of every project".
    /// Kept as a function, and not merely assumed, so that the day a role is
    /// added the question is asked of it too.
    pub fn grantable_on_organisation(self) -> bool {
        let _ = self;
        true
    }

    /// Full control of one project, named (ADR-0024 D1).
    ///
    /// Non-nesting roles have a cost, and this is it measured: nobody holds
    /// every project-level power with one role, so the console writes these two
    /// rows rather than inventing a sixth role that quietly means both. Two
    /// grants in the audit log is a more honest record than one grant that has
    /// to be expanded by whoever reads it.
    ///
    /// `project_full_control_is_exactly_the_project_powers` asserts this covers
    /// every non-destructive project-scoped permission, and nothing beyond.
    pub const PROJECT_FULL_CONTROL: [Role; 2] = [Role::Operator, Role::ProjectAdmin];
}

/// The union of a set of roles — and the empty union is denial (ADR-0005 D1).
pub fn union_carries(roles: &[Role], permission: Permission) -> bool {
    roles.iter().any(|r| r.carries(permission))
}

// ---------------------------------------------------------------------------
// The object path
// ---------------------------------------------------------------------------

/// What a command acts on, resolved within the caller's organisation.
///
/// The grammar is closed. Anything else does not parse, and a path that does not
/// parse is a denial — not a fallback to the organisation, which is the mistake
/// that turns a typo into a privilege.
///
/// ```text
/// organisation
/// project/<slug>
/// project/<slug>/environment/<slug>
/// project/<slug>/environment/<slug>/namespace/<name>
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ObjectPath {
    /// The organisation itself: billing, identity binding, the price book.
    Organisation,
    Project {
        project: String,
    },
    Environment {
        project: String,
        environment: String,
    },
    Namespace {
        project: String,
        environment: String,
        namespace: String,
    },
}

/// A slug as the database spells it: the same expression as the `CHECK` on
/// `projects.slug`, so a path cannot name something the database could not hold.
fn is_slug(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() < 3 || bytes.len() > 40 {
        return false;
    }
    let ok = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
    if !ok(bytes[0]) || !ok(bytes[bytes.len() - 1]) {
        return false;
    }
    bytes.iter().all(|&b| ok(b) || b == b'-')
}

/// A Kubernetes-ish namespace name: the engine's vocabulary, not ours, so it is
/// checked for shape and length and nothing more.
fn is_namespace(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 63
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

impl ObjectPath {
    pub fn parse(path: &str) -> Option<ObjectPath> {
        let parts: Vec<&str> = path.split('/').collect();
        match parts.as_slice() {
            ["organisation"] => Some(ObjectPath::Organisation),
            ["project", p] if is_slug(p) => Some(ObjectPath::Project {
                project: (*p).to_owned(),
            }),
            ["project", p, "environment", e] if is_slug(p) && is_slug(e) => {
                Some(ObjectPath::Environment {
                    project: (*p).to_owned(),
                    environment: (*e).to_owned(),
                })
            }
            ["project", p, "environment", e, "namespace", n]
                if is_slug(p) && is_slug(e) && is_namespace(n) =>
            {
                Some(ObjectPath::Namespace {
                    project: (*p).to_owned(),
                    environment: (*e).to_owned(),
                    namespace: (*n).to_owned(),
                })
            }
            _ => None,
        }
    }

    /// The project this path belongs to, if any. `None` is the organisation
    /// root, and it is not a wildcard: an organisation-scoped path cannot
    /// satisfy a project-scoped permission, and the other way round.
    pub fn project(&self) -> Option<&str> {
        match self {
            ObjectPath::Organisation => None,
            ObjectPath::Project { project }
            | ObjectPath::Environment { project, .. }
            | ObjectPath::Namespace { project, .. } => Some(project),
        }
    }
}

// ---------------------------------------------------------------------------
// The decision
// ---------------------------------------------------------------------------

/// What the caller holds, as the database answered it: the roles granted on the
/// project the path names, and the roles granted on the organisation itself.
///
/// The second field was called `organisation_wide` in slice 1.1 and held
/// something else — the union of the caller's roles across *every project* in
/// the organisation, because the model had no organisation-level grant to read.
/// The rename is deliberate: the old name described a reading that let a role
/// granted on one project answer an organisation-level question, which was a
/// privilege escalation inside a tenant (ADR-0024 D2, and the migration
/// `20261214120000_organisation_grants.sql` says how it was reachable). A field
/// whose meaning changes should not keep its name, or the next reader trusts an
/// old understanding.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Held {
    /// Granted on the project this path belongs to.
    pub on_project: Vec<Role>,
    /// Granted on the organisation — and therefore on everything inside it.
    pub on_organisation: Vec<Role>,
}

/// Why a command was refused. The rule is a stable string: it goes into the
/// audit record (ADR-0013) and into the support ticket.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The command name has no permission in the table.
    UnknownCommand,
    /// The object path does not parse.
    UnresolvablePath,
    /// The permission is decided at a different level than the path names.
    WrongLevel,
    /// Destructive, and no role carries one.
    DestructiveWithoutGrant,
    /// The union of the caller's roles does not carry the permission. Includes
    /// the empty union.
    NotCarried,
}

impl Refusal {
    /// The rule name recorded in the audit log, as `deny:<rule>`.
    pub const fn rule(self) -> &'static str {
        match self {
            Refusal::UnknownCommand => "authz.unknown-command",
            Refusal::UnresolvablePath => "authz.unresolvable-path",
            Refusal::WrongLevel => "authz.wrong-level",
            Refusal::DestructiveWithoutGrant => "authz.destructive-without-grant",
            Refusal::NotCarried => "authz.not-carried",
        }
    }

    pub const fn reason(self) -> &'static str {
        match self {
            Refusal::UnknownCommand => "this command has no permission in the table (ADR-0005 D3)",
            Refusal::UnresolvablePath => "the object path does not resolve",
            Refusal::WrongLevel => "the object named is not where this permission is decided",
            Refusal::DestructiveWithoutGrant => {
                "destructive actions need an explicit grant and a re-authentication (ADR-0005 D5)"
            }
            Refusal::NotCarried => "no role held here carries this permission",
        }
    }
}

/// The one check (ADR-0005 D3), as a pure function.
///
/// `required` comes from the command registry; `path` is the descriptor's object
/// string; `held` is what the repository found for this caller **inside the
/// session's organisation** — this function never sees an organisation id,
/// because it is not its job to compare one, and a function that cannot compare
/// tenants cannot confuse them.
pub fn decide(required: Permission, path: &str, held: &Held) -> Result<(), Refusal> {
    let object = ObjectPath::parse(path).ok_or(Refusal::UnresolvablePath)?;

    if required.is_destructive() {
        return Err(Refusal::DestructiveWithoutGrant);
    }

    // **A grant flows down the hierarchy, never up** (ADR-0024 D2). ADR-0005 D1
    // draws four levels, "each a strict subset of the one above", and this is
    // that sentence as code: a role held on the organisation answers for every
    // project in it, and a role held on a project answers for nothing above it.
    //
    // The upward direction is the one that was wrong, and it was wrong in the
    // repository rather than here — slice 1.1 filled the organisation list from
    // the projects. Both halves are now asserted: the downward flow by
    // `an_organisation_grant_reaches_the_projects_under_it`, the refusal to
    // climb by `roles_on_one_project_do_not_answer_for_the_organisation`.
    match (required.scope(), object.project()) {
        (Scope::Organisation, None) => {
            if union_carries(&held.on_organisation, required) {
                Ok(())
            } else {
                Err(Refusal::NotCarried)
            }
        }
        (Scope::Project, Some(_)) => {
            if union_carries(&held.on_project, required)
                || union_carries(&held.on_organisation, required)
            {
                Ok(())
            } else {
                Err(Refusal::NotCarried)
            }
        }
        _ => Err(Refusal::WrongLevel),
    }
}

// ---------------------------------------------------------------------------
// The command registry
// ---------------------------------------------------------------------------

/// Every command this product has, and the permission it needs.
///
/// Empty until slice 1.5 adds the first command. It is not a placeholder: the
/// lookup below is what makes "a permission that is not in the table does not
/// exist" true, and `scripts/authz_gate.py` reads this array and refuses a
/// `Descriptor::new("name", …)` anywhere in the workspace whose name is missing
/// from it. The gate is the thing that keeps this honest as commands arrive.
pub const COMMANDS: &[(&str, Permission)] = &[];

/// The permission a command needs, or `None` — which the caller must treat as a
/// denial (ADR-0005 D3).
pub fn permission_for(command: &str) -> Option<Permission> {
    COMMANDS
        .iter()
        .find(|(name, _)| *name == command)
        .map(|(_, p)| *p)
}

// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// ADR-0005 D5, transcribed. Written out in full rather than derived from
    /// `grants`, because a test that computes the table from the table proves
    /// only that the function is a function.
    const EXPECTED: &[(Role, &[Permission])] = &[
        (Role::Viewer, &[Permission::Read]),
        (
            Role::Developer,
            &[
                Permission::Read,
                Permission::WorkloadDeploy,
                Permission::ContainerTerminal,
            ],
        ),
        (
            Role::Operator,
            &[
                Permission::Read,
                Permission::WorkloadDeploy,
                Permission::ContainerTerminal,
                Permission::EnvironmentOperate,
                Permission::EngineRepl,
            ],
        ),
        (
            Role::ProjectAdmin,
            &[
                Permission::Read,
                Permission::AccessGrant,
                Permission::CostAllocate,
                Permission::TemplateManage,
            ],
        ),
        (
            Role::OrganisationOwner,
            &[
                Permission::Read,
                Permission::AccessGrantOrganisation,
                Permission::EnvironmentRegister,
                Permission::IdentityBind,
                Permission::PriceBookManage,
                Permission::BillingManage,
            ],
        ),
    ];

    #[test]
    fn the_table_is_exactly_adr_0005_d5() {
        // Every role against every permission: eighty answers, none inferred.
        for (role, expected) in EXPECTED {
            for permission in Permission::ALL {
                let want = expected.contains(&permission);
                assert_eq!(
                    role.carries(permission),
                    want,
                    "{role} × {permission}: expected {want}",
                );
            }
        }
        assert_eq!(EXPECTED.len(), Role::ALL.len(), "a role is missing a row");
    }

    #[test]
    fn no_role_carries_a_destructive_permission() {
        for role in Role::ALL {
            for permission in Permission::ALL.into_iter().filter(|p| p.is_destructive()) {
                assert!(
                    !role.carries(permission),
                    "{role} carries the destructive {permission} — ADR-0005 D5 says never by role",
                );
            }
        }
    }

    #[test]
    fn every_role_reads() {
        // The viewer row is the floor, not an alternative: an owner who cannot
        // see their own fleet is a table transcribed too literally.
        for role in Role::ALL {
            assert!(role.carries(Permission::Read), "{role} cannot read");
        }
    }

    #[test]
    fn the_empty_union_is_denial() {
        let nothing = Held::default();
        for permission in Permission::ALL {
            let path = match permission.scope() {
                Scope::Organisation => "organisation",
                Scope::Project => "project/atlas",
            };
            assert_eq!(
                decide(permission, path, &nothing),
                Err(if permission.is_destructive() {
                    Refusal::DestructiveWithoutGrant
                } else {
                    Refusal::NotCarried
                }),
                "{permission} was not denied to a caller holding nothing",
            );
        }
    }

    #[test]
    fn a_destructive_permission_is_refused_even_to_the_owner() {
        let owner = Held {
            on_project: vec![Role::OrganisationOwner],
            on_organisation: vec![Role::OrganisationOwner],
        };
        for permission in Permission::ALL.into_iter().filter(|p| p.is_destructive()) {
            assert_eq!(
                decide(permission, "organisation", &owner),
                Err(Refusal::DestructiveWithoutGrant),
                "{permission}",
            );
            assert_eq!(
                decide(permission, "project/atlas", &owner),
                Err(Refusal::DestructiveWithoutGrant),
                "{permission}",
            );
        }
    }

    #[test]
    fn an_unknown_command_has_no_permission() {
        assert_eq!(permission_for("container.restart"), None);
        assert_eq!(permission_for(""), None);
        // And the registry is consistent with itself: no name twice, every
        // permission it names is a real one.
        for (i, (name, _)) in COMMANDS.iter().enumerate() {
            assert!(
                !COMMANDS[..i].iter().any(|(other, _)| other == name),
                "{name} is registered twice",
            );
        }
    }

    #[test]
    fn a_path_that_does_not_parse_is_a_denial() {
        // Each of these was chosen because a looser parser would accept it and
        // resolve it to something wider than it says.
        for bad in [
            "",
            "/",
            "organisation/",
            "organisations",
            "project",
            "project/",
            "project//environment/x",
            "project/atlas/environment",
            "project/atlas/environment/ao-luanda-1/namespace",
            "project/atlas/environment/ao-luanda-1/namespace/web/extra",
            "project/ATLAS",          // upper case is not a slug
            "project/-atlas",         // a slug does not start with a dash
            "project/at",             // too short for the database's CHECK
            "project/atlas/env/ao-1", // not the word the grammar uses
            "../project/atlas",
            "project/atlas/environment/ao-luanda-1/namespace/WEB",
        ] {
            assert_eq!(ObjectPath::parse(bad), None, "{bad:?} should not parse");
            let held = Held {
                on_project: vec![Role::Operator],
                on_organisation: vec![Role::OrganisationOwner],
            };
            assert_eq!(
                decide(Permission::Read, bad, &held),
                Err(Refusal::UnresolvablePath),
                "{bad:?} was not refused even though it does not parse",
            );
        }
    }

    #[test]
    fn the_paths_that_do_parse() {
        assert_eq!(
            ObjectPath::parse("organisation"),
            Some(ObjectPath::Organisation)
        );
        assert_eq!(
            ObjectPath::parse("project/atlas").unwrap().project(),
            Some("atlas")
        );
        assert_eq!(
            ObjectPath::parse("project/atlas/environment/ao-luanda-1"),
            Some(ObjectPath::Environment {
                project: "atlas".into(),
                environment: "ao-luanda-1".into()
            })
        );
        assert_eq!(
            ObjectPath::parse("project/atlas/environment/ao-luanda-1/namespace/web"),
            Some(ObjectPath::Namespace {
                project: "atlas".into(),
                environment: "ao-luanda-1".into(),
                namespace: "web".into()
            })
        );
        // The organisation root is not a project, and that is load-bearing.
        assert_eq!(ObjectPath::parse("organisation").unwrap().project(), None);
    }

    #[test]
    fn a_level_cannot_be_satisfied_by_another_level() {
        let everything = Held {
            on_project: Role::ALL.to_vec(),
            on_organisation: Role::ALL.to_vec(),
        };
        // An organisation-scoped permission against a project path.
        assert_eq!(
            decide(Permission::BillingManage, "project/atlas", &everything),
            Err(Refusal::WrongLevel),
        );
        // And a project-scoped one against the organisation root.
        assert_eq!(
            decide(Permission::WorkloadDeploy, "organisation", &everything),
            Err(Refusal::WrongLevel),
        );
    }

    #[test]
    fn roles_on_one_project_do_not_answer_for_the_organisation() {
        // The gap recorded on `Held`: these are two different lists, and the
        // project one must not be read for an organisation-level question.
        let project_only = Held {
            on_project: vec![Role::OrganisationOwner],
            on_organisation: Vec::new(),
        };
        assert_eq!(
            decide(Permission::BillingManage, "organisation", &project_only),
            Err(Refusal::NotCarried),
        );
        let wide = Held {
            on_project: Vec::new(),
            on_organisation: vec![Role::OrganisationOwner],
        };
        assert_eq!(
            decide(Permission::BillingManage, "organisation", &wide),
            Ok(())
        );
        // ... and the organisation list does not answer for a project either.
        assert_eq!(
            decide(Permission::WorkloadDeploy, "project/atlas", &wide),
            Err(Refusal::NotCarried),
        );
    }

    #[test]
    fn a_viewer_may_read_and_nothing_else() {
        let viewer = Held {
            on_project: vec![Role::Viewer],
            on_organisation: vec![Role::Viewer],
        };
        assert_eq!(decide(Permission::Read, "project/atlas", &viewer), Ok(()));
        for permission in Permission::ALL
            .into_iter()
            .filter(|p| *p != Permission::Read)
        {
            let path = match permission.scope() {
                Scope::Organisation => "organisation",
                Scope::Project => "project/atlas",
            };
            assert!(
                decide(permission, path, &viewer).is_err(),
                "a viewer was allowed {permission}",
            );
        }
    }

    #[test]
    fn role_names_round_trip() {
        for role in Role::ALL {
            assert_eq!(Role::parse(role.as_str()), Some(role));
        }
        // A row written by a later version must not become a wildcard here.
        assert_eq!(Role::parse("superuser"), None);
        assert_eq!(Role::parse(""), None);
        assert_eq!(Role::parse("VIEWER"), None);
    }

    #[test]
    fn every_role_name_is_in_the_migrations_check() {
        // Three copies of the role names exist: this enum, the CHECK on
        // `team_organisation_roles`, and the CHECK on `team_project_roles`.
        // The enum is not the law — the database is — so this reads both files
        // and proves the enum agrees with them, including the *difference*
        // between the two CHECKs, which is ADR-0024 D2 in SQL.
        fn check_body<'a>(sql: &'a str, after: &str) -> &'a str {
            sql.split(after)
                .nth(1)
                .unwrap_or_else(|| panic!("the CHECK after {after:?} moved — update this test"))
                .split("))")
                .next()
                .unwrap()
        }
        fn names(body: &str) -> Vec<&str> {
            body.split('\'').skip(1).step_by(2).collect()
        }
        let read = |file: &str| {
            std::fs::read_to_string(format!(
                "{}/../../../../migrations/{file}",
                env!("CARGO_MANIFEST_DIR")
            ))
            .unwrap_or_else(|_| panic!("{file} is not where this test expects it"))
        };
        let grants_sql = read("20261214120000_organisation_grants.sql");

        // The organisation table takes every role this enum knows, and no more.
        let on_org = names(check_body(
            &grants_sql,
            "role            text NOT NULL CHECK (role IN (",
        ));
        let mut expected_org: Vec<&str> = Role::ALL
            .iter()
            .filter(|r| r.grantable_on_organisation())
            .map(|r| r.as_str())
            .collect();
        let mut got_org = on_org.clone();
        got_org.sort_unstable();
        expected_org.sort_unstable();
        assert_eq!(got_org, expected_org, "team_organisation_roles' CHECK");
        assert_eq!(on_org.len(), 5, "a role was added or removed on one side");

        // The project table takes only the roles whose every permission is
        // decided at the project level — which is why the organisation owner is
        // absent from it, and why the escalation of slice 1.1 cannot be written.
        let on_project = names(check_body(
            &grants_sql,
            "ADD CONSTRAINT team_project_roles_role_check\n    CHECK (role IN (",
        ));
        let mut expected_project: Vec<&str> = Role::ALL
            .iter()
            .filter(|r| r.grantable_on_project())
            .map(|r| r.as_str())
            .collect();
        let mut got_project = on_project.clone();
        got_project.sort_unstable();
        expected_project.sort_unstable();
        assert_eq!(got_project, expected_project, "team_project_roles' CHECK");
        assert!(
            !on_project.contains(&Role::OrganisationOwner.as_str()),
            "the organisation owner is grantable on a project again — \
             that is the escalation ADR-0024 D2 closed",
        );

        // And the original CHECK is still the one this narrows, so a reader of
        // the first migration is not left believing the wider list.
        let tenancy = read("20261214003000_tenancy.sql");
        assert!(
            tenancy.contains("'project_admin', 'organisation_owner')),"),
            "the tenancy migration's CHECK moved — the narrowing above may now \
             be narrowing something else",
        );
    }

    #[test]
    fn permission_names_are_unique_and_stable() {
        // The names end up in audit records and in support tickets, so a
        // collision would merge two different powers in the record.
        for (i, permission) in Permission::ALL.into_iter().enumerate() {
            for other in Permission::ALL.into_iter().skip(i + 1) {
                assert_ne!(
                    permission.as_str(),
                    other.as_str(),
                    "{permission:?} and {other:?} share a name",
                );
            }
        }
        assert_eq!(Permission::ALL.len(), 17);
    }
    /// ADR-0024 D1, printed rather than claimed. The shape this asserts is the
    /// one the answer to Q1 is built on: a technical ladder that nests, and two
    /// administrative roles that meet everything else only at `read`.
    #[test]
    fn where_the_table_already_nests() {
        let subset = |a: Role, b: Role| a.permissions().iter().all(|p| b.carries(*p));

        // The ladder, in order.
        assert!(subset(Role::Viewer, Role::Developer));
        assert!(subset(Role::Developer, Role::Operator));
        assert!(!subset(Role::Operator, Role::Developer));

        // The administrative roles are not on it, in either direction.
        for admin in [Role::ProjectAdmin, Role::OrganisationOwner] {
            for rung in [Role::Developer, Role::Operator] {
                assert!(!subset(rung, admin), "{rung} ⊂ {admin}");
                assert!(!subset(admin, rung), "{admin} ⊂ {rung}");
            }
            // ... and each meets the ladder only at the floor.
            let shared: Vec<Permission> = admin
                .permissions()
                .iter()
                .copied()
                .filter(|p| Role::Operator.carries(*p))
                .collect();
            assert_eq!(shared, vec![Permission::Read], "{admin} ∩ operator");
        }

        // Nor are the two administrative roles on one ladder together.
        assert!(!subset(Role::ProjectAdmin, Role::OrganisationOwner));
        assert!(!subset(Role::OrganisationOwner, Role::ProjectAdmin));
    }

    /// ADR-0024 D1: the two roles the console writes for "full control of this
    /// project" cover every project power, and reach nothing above the project.
    #[test]
    fn project_full_control_is_exactly_the_project_powers() {
        let held = Held {
            on_project: Role::PROJECT_FULL_CONTROL.to_vec(),
            on_organisation: Vec::new(),
        };
        for permission in Permission::ALL {
            let allowed = match permission.scope() {
                Scope::Project => decide(permission, "project/atlas", &held).is_ok(),
                Scope::Organisation => decide(permission, "organisation", &held).is_ok(),
            };
            let should = permission.scope() == Scope::Project && !permission.is_destructive();
            assert_eq!(allowed, should, "{permission} under full project control");
        }

        // And it is minimal: drop either role and something is lost.
        for dropped in Role::PROJECT_FULL_CONTROL {
            let rest: Vec<Role> = Role::PROJECT_FULL_CONTROL
                .into_iter()
                .filter(|r| *r != dropped)
                .collect();
            let thinner = Held {
                on_project: rest,
                on_organisation: Vec::new(),
            };
            let lost = Permission::ALL.into_iter().any(|p| {
                p.scope() == Scope::Project
                    && !p.is_destructive()
                    && decide(p, "project/atlas", &thinner).is_err()
            });
            assert!(lost, "{dropped} adds nothing — the preset is not minimal");
        }
    }

    /// ADR-0024 D2, the downward half: a role granted on the organisation
    /// answers for every project in it. Without this an organisation owner
    /// could not read their own fleet, which is the thing "every role reads"
    /// exists to prevent.
    #[test]
    fn an_organisation_grant_reaches_the_projects_under_it() {
        let owner = Held {
            on_project: Vec::new(),
            on_organisation: vec![Role::OrganisationOwner],
        };
        assert_eq!(decide(Permission::Read, "project/atlas", &owner), Ok(()));
        assert_eq!(
            decide(
                Permission::Read,
                "project/atlas/environment/casa-lab/namespace/default",
                &owner
            ),
            Ok(())
        );
        // It reaches down, and it carries only what the role carries: the owner
        // is still not an operator anywhere.
        assert_eq!(
            decide(Permission::EnvironmentOperate, "project/atlas", &owner),
            Err(Refusal::NotCarried),
        );

        // An operator granted across the organisation operates every project.
        let fleet = Held {
            on_project: Vec::new(),
            on_organisation: vec![Role::Operator],
        };
        assert_eq!(
            decide(Permission::EnvironmentOperate, "project/atlas", &fleet),
            Ok(())
        );
        // ... and still reaches nothing at the organisation itself.
        assert_eq!(
            decide(Permission::BillingManage, "organisation", &fleet),
            Err(Refusal::NotCarried),
        );
    }

    /// ADR-0024 D2 and D3 together: the escalation slice 1.1 shipped with, and
    /// why it cannot be walked any more.
    ///
    /// The path was: a project administrator holds `access.grant`, writes an
    /// `organisation_owner` row on their own project, and the repository folded
    /// every project role into the organisation list. Two independent things
    /// now stop it, and both are asserted — here for the model, and in
    /// `cross_tenant.rs` for the schema.
    #[test]
    fn a_project_administrator_cannot_reach_the_organisation() {
        // 1. The role is not grantable at the project level at all.
        assert!(!Role::OrganisationOwner.grantable_on_project());
        for role in Role::ALL {
            assert_eq!(
                role.grantable_on_project(),
                role != Role::OrganisationOwner,
                "{role} changed level",
            );
        }

        // 2. Even held on a project, it answers no organisation question — the
        //    upward direction does not exist.
        let as_if = Held {
            on_project: vec![Role::OrganisationOwner],
            on_organisation: Vec::new(),
        };
        for permission in Permission::ALL
            .into_iter()
            .filter(|p| p.scope() == Scope::Organisation)
        {
            assert!(
                decide(permission, "organisation", &as_if).is_err(),
                "a project-level owner reached {permission}",
            );
        }

        // 3. And granting at the organisation needs a permission that only the
        //    organisation owner carries, so a project administrator cannot
        //    appoint one.
        let admin = Held {
            on_project: vec![Role::ProjectAdmin],
            on_organisation: vec![Role::ProjectAdmin],
        };
        assert_eq!(
            decide(Permission::AccessGrantOrganisation, "organisation", &admin),
            Err(Refusal::NotCarried),
        );
        let owner = Held {
            on_project: Vec::new(),
            on_organisation: vec![Role::OrganisationOwner],
        };
        assert_eq!(
            decide(Permission::AccessGrantOrganisation, "organisation", &owner),
            Ok(())
        );
    }

    /// The hole ADR-0024 D3 closes: before it, nobody carried a grant at the
    /// organisation level, so the first project administrator could only come
    /// from the bootstrap and an owner could not appoint anyone.
    #[test]
    fn somebody_can_grant_at_every_level() {
        for scope in [Scope::Project, Scope::Organisation] {
            let granter = Permission::ALL
                .into_iter()
                .find(|p| p.scope() == scope && p.as_str().starts_with("access.grant"));
            let permission = granter.unwrap_or_else(|| panic!("no grant permission at {scope:?}"));
            assert!(
                Role::ALL.into_iter().any(|r| r.carries(permission)),
                "{permission} is carried by no role, so nobody can grant at {scope:?}",
            );
        }
    }
}
