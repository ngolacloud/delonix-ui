//! The binary: wiring, configuration, migrations. No domain logic lives here.
//!
//! One process class, three surfaces (ADR-0020 D3), stateless so that any replica
//! may serve any request and run any job (ADR-0015 D4).

use std::process::ExitCode;

const USAGE: &str = "\
delonix-ui — the operator control plane

  delonix-ui --migrate     apply pending migrations and exit
  delonix-ui               serve (not yet: see docs/BUILD-ORDER.md)

Environment:
  DELONIX_UI_OWNER_URL     connection string for the OWNER role (migrations only)
  DELONIX_UI_DATABASE_URL  connection string for the APPLICATION role (serving)

The two are deliberately different identities: the role that serves must not be
able to change the schema, and the role that migrates must not serve. Neither is
a superuser — ADR-0005 D4 rests on that.
";

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--migrate") => migrate().await,
        Some("--help" | "-h") => {
            print!("{USAGE}");
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("delonix-ui: unknown argument `{other}`\n\n{USAGE}");
            ExitCode::from(64) // EX_USAGE
        }
        None => {
            // Slice 0.2 wires the database and nothing else. Saying so beats a
            // binary that starts, listens to nothing, and looks healthy.
            eprintln!(
                "delonix-ui {} — no surface is served yet (slice 0.2). \
                 Try --migrate, or see docs/BUILD-ORDER.md.",
                env!("CARGO_PKG_VERSION")
            );
            ExitCode::from(78) // EX_CONFIG
        }
    }
}

async fn migrate() -> ExitCode {
    let Ok(url) = std::env::var("DELONIX_UI_OWNER_URL") else {
        eprintln!("delonix-ui --migrate: DELONIX_UI_OWNER_URL is unset.\n\n{USAGE}");
        return ExitCode::from(78);
    };
    match delonix_ui_postgres::Db::migrate(&url).await {
        Ok(()) => {
            eprintln!("delonix-ui: migrations applied");
            ExitCode::SUCCESS
        }
        // No silent failure, and no half-truth: the reason goes to the operator,
        // not only to a log nobody is reading at 03:00.
        Err(e) => {
            eprintln!("delonix-ui: migrations failed: {e}");
            ExitCode::FAILURE
        }
    }
}
