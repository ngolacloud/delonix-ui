//! PostgreSQL: the pool, the migrator, and the only place the tenant context is
//! set (ADR-0002 D3, ADR-0005 D4).
//!
//! Reached by each context's `infrastructure` layer and by the composition root;
//! it reaches nothing in this workspace.

use sqlx::{postgres::PgPoolOptions, Executor, PgPool, Postgres, Transaction};
use uuid::Uuid;

/// The advisory lock the migrator takes, so that rolling replicas starting at the
/// same moment do not race each other through the same migration (ADR-0015 D5).
/// An arbitrary constant, written down once: `delonix-ui migrations`.
const MIGRATION_LOCK: i64 = 0x_4458_5549_4D49_4752;

static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("../../../migrations");

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("database: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("migrations: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
}

#[derive(Clone, Debug)]
pub struct Db(PgPool);

impl Db {
    /// Connects as the **application** role — never as the owner, and never as a
    /// superuser. The row-level security of ADR-0005 D4 is only worth anything
    /// because the identity on this pool cannot step over it.
    pub async fn connect(url: &str, max_connections: u32) -> Result<Self, DbError> {
        let pool = PgPoolOptions::new()
            .max_connections(max_connections)
            .connect(url)
            .await?;
        Ok(Self(pool))
    }

    pub fn pool(&self) -> &PgPool {
        &self.0
    }

    /// Runs the migrations under an advisory lock, as the **owner** role: a
    /// separate URL, used for this and nothing else.
    pub async fn migrate(owner_url: &str) -> Result<(), DbError> {
        let pool = PgPoolOptions::new()
            .max_connections(1)
            .connect(owner_url)
            .await?;
        let mut conn = pool.acquire().await?;
        sqlx::query("SELECT pg_advisory_lock($1)")
            .bind(MIGRATION_LOCK)
            .execute(&mut *conn)
            .await?;
        let result = MIGRATOR.run(&mut *conn).await;
        // Released explicitly, and before the result is examined: a failed
        // migration that keeps the lock blocks every other replica for ever.
        let _ = sqlx::query("SELECT pg_advisory_unlock($1)")
            .bind(MIGRATION_LOCK)
            .execute(&mut *conn)
            .await;
        result?;
        Ok(())
    }

    /// Opens a transaction scoped to one organisation.
    ///
    /// The scope is set with `set_config(..., true)` — the function form of
    /// `SET LOCAL` — because **`SET LOCAL` takes no bind parameters**. Building
    /// the statement by formatting the uuid into a string would work, and would
    /// put a value from the session into SQL text; the function form keeps it a
    /// parameter. A `Uuid` could not carry an injection today, but the rule is
    /// the rule, and the next value scoped this way may be a string.
    ///
    /// `LOCAL` is the other half: the setting dies with the transaction, so a
    /// pooled connection cannot carry one request's organisation into the next.
    pub async fn tenant_tx(
        &self,
        organisation: Uuid,
    ) -> Result<Transaction<'_, Postgres>, DbError> {
        let mut tx = self.0.begin().await?;
        sqlx::query("SELECT set_config('delonix_ui.organisation', $1::text, true)")
            .bind(organisation)
            .execute(&mut *tx)
            .await?;
        Ok(tx)
    }

    /// Opens a transaction with the platform escape on (ADR-0004 D5).
    ///
    /// Every caller of this is a place a platform administrator reaches across
    /// an organisation's boundary, and every one of them must already have
    /// written the audit record that says so.
    pub async fn platform_tx(&self) -> Result<Transaction<'_, Postgres>, DbError> {
        let mut tx = self.0.begin().await?;
        tx.execute("SELECT set_config('delonix_ui.platform', 'on', true)")
            .await?;
        Ok(tx)
    }
}
