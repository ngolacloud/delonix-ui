//! Tenant A against tenant B, against a real PostgreSQL. ADR-0005 D6.
//!
//! This is the test the ADR calls a release gate. The shape it takes here is
//! "the same question, asked inside two organisations, must get two answers" —
//! and the fixture is built so that every string a caller could influence is
//! **identical** between the two: the same project slug, the same team slug, the
//! same subject. If isolation came from the names, these tests would pass while
//! proving nothing.
//!
//! `#[ignore]`d because it needs a database. A missing URL here is a failure,
//! never a skip — the test was asked to run.
//!
//!   DELONIX_UI_OWNER_URL=postgres://delonix_ui_owner:change-me-owner@127.0.0.1:55903/db \
//!   DELONIX_UI_APP_URL=postgres://delonix_ui_app:change-me-app@127.0.0.1:55903/db \
//!     cargo test -p delonix-ui-iam-infrastructure -- --ignored

use delonix_ui_iam_domain::authz::{decide, Held, Permission, Refusal, Role};
use delonix_ui_iam_infrastructure::PostgresRoles;
use delonix_ui_platform::{Caller, CallerKind, Decision, Descriptor, Effect, ScopeCheck};
use delonix_ui_postgres::Db;
use uuid::Uuid;

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| {
        panic!("{name} is unset. This test was asked to run, so a missing database is a failure.")
    })
}

/// The deliberately identical names. Nothing distinguishes the two tenants
/// except which organisation the transaction is scoped to.
const SUBJECT: &str = "walter@example.test";
const PROJECT: &str = "atlas";
const TEAM: &str = "platform";

struct Tenant {
    organisation: Uuid,
    user: Uuid,
}

/// One organisation, with a user in a team that holds `role` on a project named
/// `PROJECT`. Seeded by the owner under the platform policy, because creating an
/// organisation is a platform transaction (ADR-0004 D5) and the application role
/// deliberately cannot do it.
async fn seed(owner: &Db, role: Role, project_status: &str, user_status: &str) -> Tenant {
    let organisation = Uuid::new_v4();
    let user = Uuid::new_v4();
    let team = Uuid::new_v4();
    let project = Uuid::new_v4();
    let mut tx = owner.platform_tx().await.expect("platform tx");

    sqlx::query(
        "INSERT INTO organisations (id, slug, name, status, created_ms, updated_ms)
         VALUES ($1, $2, 'org', 'active', 0, 0)",
    )
    .bind(organisation)
    .bind(format!("org-{}", &organisation.to_string()[..8]))
    .execute(&mut *tx)
    .await
    .expect("organisation");

    sqlx::query(
        "INSERT INTO users (id, organisation_id, subject, email, display_name, status,
                            created_ms, updated_ms)
         VALUES ($1, $2, $3, 'w@example.test', 'Walter', $4, 0, 0)",
    )
    .bind(user)
    .bind(organisation)
    .bind(SUBJECT)
    .bind(user_status)
    .execute(&mut *tx)
    .await
    .expect("user");

    sqlx::query(
        "INSERT INTO teams (id, organisation_id, slug, name, created_ms, updated_ms)
         VALUES ($1, $2, $3, 'Platform', 0, 0)",
    )
    .bind(team)
    .bind(organisation)
    .bind(TEAM)
    .execute(&mut *tx)
    .await
    .expect("team");

    sqlx::query(
        "INSERT INTO projects (id, organisation_id, slug, name, status, created_ms, updated_ms)
         VALUES ($1, $2, $3, 'Atlas', $4, 0, 0)",
    )
    .bind(project)
    .bind(organisation)
    .bind(PROJECT)
    .bind(project_status)
    .execute(&mut *tx)
    .await
    .expect("project");

    sqlx::query(
        "INSERT INTO team_members (organisation_id, team_id, user_id, added_ms)
         VALUES ($1, $2, $3, 0)",
    )
    .bind(organisation)
    .bind(team)
    .bind(user)
    .execute(&mut *tx)
    .await
    .expect("membership");

    sqlx::query(
        "INSERT INTO team_project_roles
             (organisation_id, team_id, project_id, role, granted_ms, granted_by)
         VALUES ($1, $2, $3, $4, 0, $5)",
    )
    .bind(organisation)
    .bind(team)
    .bind(project)
    .bind(role.as_str())
    .bind(user)
    .execute(&mut *tx)
    .await
    .expect("grant");

    tx.commit().await.expect("commit seed");
    Tenant { organisation, user }
}

async fn connect() -> (Db, PostgresRoles) {
    Db::migrate(&env("DELONIX_UI_OWNER_URL"))
        .await
        .expect("migrate");
    let owner = Db::connect(&env("DELONIX_UI_OWNER_URL"), 2)
        .await
        .expect("owner pool");
    let app = Db::connect(&env("DELONIX_UI_APP_URL"), 2)
        .await
        .expect("app pool");
    (owner, PostgresRoles::new(app))
}

/// The heart of ADR-0005 D6: the same subject, the same project slug, and the
/// answer depends only on which organisation the transaction is scoped to.
#[tokio::test]
#[ignore = "needs a database"]
async fn the_same_question_in_two_organisations_gets_two_answers() {
    let (owner, roles) = connect().await;
    let a = seed(&owner, Role::Operator, "active", "active").await;
    let b = seed(&owner, Role::Viewer, "active", "active").await;

    let in_a = roles
        .held(a.organisation, SUBJECT, Some(PROJECT))
        .await
        .expect("held in A");
    let in_b = roles
        .held(b.organisation, SUBJECT, Some(PROJECT))
        .await
        .expect("held in B");

    assert_eq!(in_a.on_project, vec![Role::Operator]);
    assert_eq!(in_b.on_project, vec![Role::Viewer]);

    // And the decision follows: the operator deploys, the viewer does not —
    // with the same subject and the same path.
    let path = format!("project/{PROJECT}");
    assert_eq!(decide(Permission::WorkloadDeploy, &path, &in_a), Ok(()));
    assert_eq!(
        decide(Permission::WorkloadDeploy, &path, &in_b),
        Err(Refusal::NotCarried),
    );
}

/// The cross-tenant case proper: B's rows are invisible inside A, so a caller
/// who exists in B and not in A holds nothing in A — and the reason is the
/// database, not a filter somebody remembered to write.
#[tokio::test]
#[ignore = "needs a database"]
async fn another_organisations_grants_are_invisible() {
    let (owner, roles) = connect().await;
    let a = seed(&owner, Role::Viewer, "active", "active").await;
    let _b = seed(&owner, Role::OrganisationOwner, "active", "active").await;

    // Inside A, the only grant visible is A's own. B seeded an owner with the
    // same subject on a project with the same slug; if any of it leaked, this
    // would be two roles, or the wrong one.
    let in_a = roles
        .held(a.organisation, SUBJECT, Some(PROJECT))
        .await
        .expect("held");
    assert_eq!(in_a.on_project, vec![Role::Viewer]);
    assert_eq!(in_a.organisation_wide, vec![Role::Viewer]);

    // The same, asked of the raw table inside A's transaction: the policy, not
    // the query, is what limits this count — the query has no WHERE at all.
    let mut tx = owner.tenant_tx(a.organisation).await.expect("tenant tx");
    let (count,): (i64,) = sqlx::query_as("SELECT count(*) FROM team_project_roles")
        .fetch_one(&mut *tx)
        .await
        .expect("count");
    tx.rollback().await.expect("rollback");
    assert_eq!(count, 1, "A sees exactly its own grant");
}

/// An organisation that has never been scoped to sees nothing, and an unset
/// context sees nothing either. Fail closed, not fail open.
#[tokio::test]
#[ignore = "needs a database"]
async fn an_organisation_with_no_grants_holds_nothing() {
    let (owner, roles) = connect().await;
    let _a = seed(&owner, Role::Operator, "active", "active").await;
    let empty = Uuid::new_v4();

    let held = roles
        .held(empty, SUBJECT, Some(PROJECT))
        .await
        .expect("held");
    assert_eq!(held, Held::default());
    assert_eq!(
        decide(Permission::Read, &format!("project/{PROJECT}"), &held),
        Err(Refusal::NotCarried),
    );
}

/// Deprovisioning is what SCIM will drive in slice 1.2, and it has to bite here
/// or the directory is advisory.
#[tokio::test]
#[ignore = "needs a database"]
async fn a_user_who_is_not_active_holds_nothing() {
    let (owner, roles) = connect().await;
    for status in ["suspended", "deprovisioned"] {
        let t = seed(&owner, Role::Operator, "active", status).await;
        let held = roles
            .held(t.organisation, SUBJECT, Some(PROJECT))
            .await
            .expect("held");
        assert_eq!(held, Held::default(), "a {status} user still held roles");
    }
}

/// An archived project is not a project you can act on.
#[tokio::test]
#[ignore = "needs a database"]
async fn an_archived_project_yields_no_roles() {
    let (owner, roles) = connect().await;
    let t = seed(&owner, Role::Operator, "archived", "active").await;
    let held = roles
        .held(t.organisation, SUBJECT, Some(PROJECT))
        .await
        .expect("held");
    assert_eq!(held, Held::default());
}

/// The registry is empty today, so every command is refused — and that is the
/// property worth asserting, because it is what makes a new command without a
/// permission a denial instead of a pass (ADR-0005 D3).
#[tokio::test]
#[ignore = "needs a database"]
async fn a_command_with_no_permission_in_the_table_is_refused() {
    let (owner, roles) = connect().await;
    let t = seed(&owner, Role::OrganisationOwner, "active", "active").await;

    let caller = Caller::new(
        CallerKind::User,
        SUBJECT,
        t.organisation.to_string(),
        "session-1",
    );
    let what = Descriptor::new("container.restart", "project/atlas", Effect::Mutate);
    let decision = ScopeCheck::decide(&roles, &caller, &what)
        .await
        .expect("the check answers");
    assert_eq!(
        decision,
        Decision::deny(
            Refusal::UnknownCommand.rule(),
            Refusal::UnknownCommand.reason()
        ),
    );

    // A session with no organisation is refused before any query runs.
    let nameless = Caller::new(CallerKind::User, SUBJECT, "not-a-uuid", "session-1");
    let decision = ScopeCheck::decide(&roles, &nameless, &what)
        .await
        .expect("the check answers");
    assert!(matches!(
        decision,
        Decision::Deny { rule, .. } if rule == "authz.unidentified-organisation"
    ));
}

/// No path, however malformed, becomes an allow — including the one shaped like
/// a traversal.
///
/// Note which rule this asserts, and why. The check looks the command up before
/// it looks at the path, so while `COMMANDS` is empty **every** call is refused
/// as `authz.unknown-command` and the path branch is unreachable from here. That
/// ordering is deliberate: a command authorization has never heard of is not a
/// command with a bad path, it is not a command. The path branch itself is
/// proved in `iam/domain`'s `a_path_that_does_not_parse_is_a_denial`, over the
/// same list of inputs, and this test starts exercising it the day a command is
/// registered — which is exactly when it matters.
#[tokio::test]
#[ignore = "needs a database"]
async fn no_path_ever_becomes_an_allow() {
    let (owner, roles) = connect().await;
    let t = seed(&owner, Role::OrganisationOwner, "active", "active").await;
    let caller = Caller::new(
        CallerKind::User,
        SUBJECT,
        t.organisation.to_string(),
        "session-1",
    );
    for bad in ["", "project", "../project/atlas", "project/atlas/env/x"] {
        let what = Descriptor::new("container.restart", bad, Effect::Mutate);
        let decision = ScopeCheck::decide(&roles, &caller, &what)
            .await
            .expect("the check answers");
        assert!(
            matches!(&decision, Decision::Deny { .. }),
            "{bad:?} was not refused at all — this is the fail-open case",
        );
        assert!(
            matches!(&decision, Decision::Deny { rule, .. }
                     if *rule == Refusal::UnknownCommand.rule()
                     || *rule == Refusal::UnresolvablePath.rule()),
            "{bad:?} was refused for an unexpected reason: {decision:?}",
        );
    }
}

/// A membership cannot name a team from one organisation and a user from
/// another: the composite foreign keys refuse it in the database, so the
/// application never has to be careful about it.
#[tokio::test]
#[ignore = "needs a database"]
async fn a_membership_cannot_cross_organisations() {
    let (owner, _roles) = connect().await;
    let a = seed(&owner, Role::Viewer, "active", "active").await;
    let b = seed(&owner, Role::Viewer, "active", "active").await;

    let mut tx = owner.platform_tx().await.expect("platform tx");
    let (team_in_b,): (Uuid,) = sqlx::query_as("SELECT id FROM teams WHERE organisation_id = $1")
        .bind(b.organisation)
        .fetch_one(&mut *tx)
        .await
        .expect("B's team");

    // A's user into B's team, written by the platform role, which the policies
    // do not stop. What stops it is the key.
    let error = sqlx::query(
        "INSERT INTO team_members (organisation_id, team_id, user_id, added_ms)
         VALUES ($1, $2, $3, 0)",
    )
    .bind(b.organisation)
    .bind(team_in_b)
    .bind(a.user)
    .execute(&mut *tx)
    .await
    .expect_err("a cross-organisation membership must be refused");

    let code = error
        .as_database_error()
        .and_then(|e| e.code())
        .map(|c| c.to_string())
        .unwrap_or_default();
    assert_eq!(code, "23503", "expected foreign_key_violation, got {error}");
}

/// The platform escape hatch is a role, not a setting the application can set.
///
/// Measured on 2026-12-14 against the schema as slice 0.2 left it: as
/// `delonix_ui_app`, a single `set_config('delonix_ui.platform','on',true)`
/// turned a transaction that saw one organisation into one that saw every
/// organisation. ADR-0005 D4 promises a layer that does not depend on the
/// application being right, and a switch the application can flip depends on it
/// entirely — one injection, or one careless `set_config` in a query written a
/// year from now, and the second layer is gone.
///
/// `delonix_ui_is_platform()` now needs the setting **and** membership of
/// `delonix_ui_platform`, which the application role does not have. This asserts
/// all four corners, because asserting only the fixed one would pass equally
/// well against a policy that denies everybody.
#[tokio::test]
#[ignore = "needs a database"]
async fn the_application_role_cannot_turn_the_platform_switch_on() {
    let (owner, _roles) = connect().await;
    let a = seed(&owner, Role::Viewer, "active", "active").await;
    let _b = seed(&owner, Role::Viewer, "active", "active").await;

    let app = Db::connect(&env("DELONIX_UI_APP_URL"), 2)
        .await
        .expect("app pool");

    // Counted over `organisations`, deliberately: it is the table the baseline
    // created, so this test fails if the hardening is ever reverted there, not
    // only if it is forgotten on a table slice 1.1 added.
    async fn count(pool: &sqlx::PgPool, setup: &[&str]) -> i64 {
        let mut tx = pool.begin().await.expect("begin");
        for statement in setup {
            // One at a time: a prepared statement carries one command, and
            // joining them with a semicolon is how this test first failed.
            sqlx::query(statement)
                .execute(&mut *tx)
                .await
                .expect("the setting itself is never refused — that is the point");
        }
        let (n,): (i64,) = sqlx::query_as("SELECT count(*) FROM organisations")
            .fetch_one(&mut *tx)
            .await
            .expect("count");
        tx.rollback().await.expect("rollback");
        n
    }

    let scoped = format!(
        "SELECT set_config('delonix_ui.organisation', '{}', true)",
        a.organisation
    );
    let platform = "SELECT set_config('delonix_ui.platform', 'on', true)";

    // Scoped: its own organisation, and only that one.
    assert_eq!(count(app.pool(), &[scoped.as_str()]).await, 1);

    // The switch, on its own: it is now inert, so nothing is in scope at all.
    // Before the fix this was every organisation in the database.
    assert_eq!(
        count(app.pool(), &[platform]).await,
        0,
        "the application role turned the platform switch on",
    );

    // Both at once: still only its own organisation. This is the corner that
    // matters — a caller does not have to choose between the two settings.
    assert_eq!(
        count(app.pool(), &[scoped.as_str(), platform]).await,
        1,
        "the platform switch widened a scoped transaction",
    );

    // And the hatch still works for who it is for: the owner holds the role.
    assert!(
        count(owner.pool(), &[platform]).await >= 2,
        "the platform transaction no longer reaches across organisations — \
         the hatch of ADR-0004 D5 is closed, which is not the fix",
    );
}
