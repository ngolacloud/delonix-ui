//! Reading what a caller holds, and turning the one check of ADR-0005 D3 into a
//! [`ScopeCheck`] the pipeline can use.
//!
//! The decision itself lives in `iam/domain` and knows nothing about SQL. This
//! file does the opposite half: it finds the roles and then gets out of the way.

use async_trait::async_trait;
use delonix_ui_iam_domain::authz::{decide, permission_for, Held, ObjectPath, Role};
use delonix_ui_platform::{Caller, Decision, Descriptor, ScopeCheck};
use delonix_ui_postgres::{Db, DbError};
use seiva_ports::PortResult;
use uuid::Uuid;

/// Roles, read from the database inside a transaction scoped to one
/// organisation.
#[derive(Clone, Debug)]
pub struct PostgresRoles {
    db: Db,
}

impl PostgresRoles {
    pub fn new(db: Db) -> Self {
        Self { db }
    }

    /// What this caller holds: their roles on `project`, and their roles on the
    /// organisation itself.
    ///
    /// Two tables, two questions, and they are deliberately not folded into one
    /// another. Slice 1.1 filled the organisation list from the project grants,
    /// which let a role granted on one project answer an organisation-level
    /// question — the escalation ADR-0024 D2 closed. The downward direction is
    /// not this function's business either: `decide` applies it, so this reads
    /// what was granted and nothing about what it implies.
    ///
    /// The query **does not mention the organisation**. That is not an
    /// oversight, it is the design of ADR-0005 D4: the tenant comes from the
    /// transaction's `SET LOCAL` and the policies apply it, so a scope
    /// forgotten here is caught below instead of being invisible. A query that
    /// also filtered by an organisation id read from the session would make the
    /// two layers one layer wearing two coats.
    pub async fn held(
        &self,
        organisation: Uuid,
        subject: &str,
        project: Option<&str>,
    ) -> Result<Held, DbError> {
        let mut tx = self.db.tenant_tx(organisation).await?;

        // One round trip for both levels. The project grants carry the
        // project's slug; the organisation grants carry no slug at all, and the
        // `NULL` is what tells the two apart below — a literal marker column
        // would be a third thing to keep in step.
        //
        // The joins carry `organisation_id` through on purpose. It is already
        // true of every row the policies let us see, so it changes no result —
        // what it does is make the join keys the same composite keys the
        // foreign keys use, so a future row that somehow mixed organisations
        // could not be joined into a grant.
        let rows: Vec<(String, Option<String>)> = sqlx::query_as(
            r#"
            SELECT r.role, p.slug
              FROM team_project_roles r
              JOIN team_members m
                ON m.team_id = r.team_id
               AND m.organisation_id = r.organisation_id
              JOIN users u
                ON u.id = m.user_id
               AND u.organisation_id = m.organisation_id
              JOIN projects p
                ON p.id = r.project_id
               AND p.organisation_id = r.organisation_id
             WHERE u.subject = $1
               AND u.status = 'active'
               AND p.status = 'active'
             UNION ALL
            SELECT r.role, NULL
              FROM team_organisation_roles r
              JOIN team_members m
                ON m.team_id = r.team_id
               AND m.organisation_id = r.organisation_id
              JOIN users u
                ON u.id = m.user_id
               AND u.organisation_id = m.organisation_id
             WHERE u.subject = $1
               AND u.status = 'active'
            "#,
        )
        .bind(subject)
        .fetch_all(&mut *tx)
        .await?;

        // Read-only, so the transaction is rolled back rather than committed:
        // there is nothing to keep, and a commit here would be a write path
        // that does not exist.
        tx.rollback().await?;

        let mut held = Held::default();
        for (role, slug) in rows {
            // A role this version does not know is not a role. A row written by
            // a later version must never widen what an earlier one allows.
            let Some(role) = Role::parse(&role) else {
                continue;
            };
            match slug {
                // Granted on the organisation.
                None => {
                    if !held.on_organisation.contains(&role) {
                        held.on_organisation.push(role);
                    }
                }
                // Granted on a project — and only the one the caller named.
                // A grant on some other project of the same organisation is
                // read here and then deliberately dropped: it is not what was
                // asked about, and keeping it was the bug.
                Some(slug) => {
                    if project == Some(slug.as_str()) && !held.on_project.contains(&role) {
                        held.on_project.push(role);
                    }
                }
            }
        }
        Ok(held)
    }
}

/// ADR-0005 D3: the single place a permission decision is taken.
#[async_trait]
impl ScopeCheck for PostgresRoles {
    async fn decide(&self, caller: &Caller, what: &Descriptor) -> PortResult<Decision> {
        // Everything that can fail is a denial, and each failure says which one
        // it was. None of them is an error returned to the caller: a check that
        // can answer "I could not tell" is a check that eventually answers it
        // with a 500 and a shrug.
        let Ok(organisation) = caller.organisation().parse::<Uuid>() else {
            return Ok(Decision::deny(
                "authz.unidentified-organisation",
                "the session carries no organisation",
            ));
        };
        let Some(required) = permission_for(what.name) else {
            return Ok(Decision::deny(
                delonix_ui_iam_domain::authz::Refusal::UnknownCommand.rule(),
                delonix_ui_iam_domain::authz::Refusal::UnknownCommand.reason(),
            ));
        };
        let Some(path) = ObjectPath::parse(&what.object) else {
            return Ok(Decision::deny(
                delonix_ui_iam_domain::authz::Refusal::UnresolvablePath.rule(),
                delonix_ui_iam_domain::authz::Refusal::UnresolvablePath.reason(),
            ));
        };

        let held = self
            .held(organisation, caller.subject(), path.project())
            .await?;

        Ok(match decide(required, &what.object, &held) {
            Ok(()) => Decision::Allow,
            Err(refusal) => Decision::deny(refusal.rule(), refusal.reason()),
        })
    }
}
