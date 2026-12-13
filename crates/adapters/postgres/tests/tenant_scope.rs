//! The same claim as `scripts/rls_proof.sql`, made at the Rust boundary: that
//! `tenant_tx` really scopes, and that the scope dies with the transaction so a
//! pooled connection cannot carry it into the next request.
//!
//! Needs a database, and is `#[ignore]`d so that `cargo test --workspace` on a
//! machine without one does not report a green it did not earn. The `db` CI job
//! runs it with `-- --ignored`, where a missing `DELONIX_UI_OWNER_URL` is a
//! failure and not a skip.
//!
//! The first version of this file skipped when the variable was unset and
//! reported `ok. 1 passed`. That is a test that passes hardest exactly when it
//! is least connected to anything.
//!
//!   DELONIX_UI_OWNER_URL=postgres://delonix_ui_owner:change-me-owner@127.0.0.1:55901/delonix_ui_rs \
//!     cargo test -p delonix-ui-postgres

use delonix_ui_postgres::Db;
use uuid::Uuid;

#[tokio::test]
#[ignore = "needs a database: run it in the db job, or with -- --ignored"]
async fn tenant_scope_holds_and_does_not_outlive_its_transaction() {
    let url = std::env::var("DELONIX_UI_OWNER_URL").expect(
        "DELONIX_UI_OWNER_URL is unset. This test was asked to run, so a missing \
         database is a failure, never a skip.",
    );

    Db::migrate(&url).await.expect("migrate");
    let db = Db::connect(&url, 2).await.expect("connect");

    let alfa = Uuid::new_v4();
    let bravo = Uuid::new_v4();
    {
        let mut tx = db.platform_tx().await.expect("platform tx");
        for (id, slug) in [(alfa, "alfa"), (bravo, "bravo")] {
            sqlx::query(
                "INSERT INTO organisations (id, slug, name, status, created_ms, updated_ms)
                 VALUES ($1, $2, $2, 'active', 0, 0)",
            )
            .bind(id)
            .bind(format!("{slug}-{}", &id.to_string()[..8]))
            .execute(&mut *tx)
            .await
            .expect("seed");
        }
        tx.commit().await.expect("commit seed");
    }

    // Scoped to Alfa: exactly one row, and it is Alfa's.
    {
        let mut tx = db.tenant_tx(alfa).await.expect("tenant tx");
        let ids: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM organisations")
            .fetch_all(&mut *tx)
            .await
            .expect("select");
        assert_eq!(
            ids,
            vec![alfa],
            "a tenant transaction must see its own row and no other"
        );
    }

    // A plain transaction on the same pool sees nothing: `SET LOCAL` died with
    // the transaction above. This is the assertion that a per-connection context
    // would fail, and it is the one that matters under load.
    {
        let mut tx = db.pool().begin().await.expect("plain tx");
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM organisations")
            .fetch_one(&mut *tx)
            .await
            .expect("count");
        assert_eq!(n, 0, "the tenant context leaked out of its transaction");
    }

    // The platform escape still sees both, so the test proves scoping rather
    // than an empty table.
    {
        let mut tx = db.platform_tx().await.expect("platform tx");
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM organisations")
            .fetch_one(&mut *tx)
            .await
            .expect("count");
        assert!(
            n >= 2,
            "the seed rows are there: the scoping above was real"
        );
    }
}
