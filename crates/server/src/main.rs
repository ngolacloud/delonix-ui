//! The binary: wiring, configuration, migrations. No domain logic lives here.
//!
//! One process class, three surfaces (ADR-0020 D3), stateless so that any replica
//! may serve any request and run any job (ADR-0015 D4).

use std::process::ExitCode;

const USAGE: &str = "\
delonix-ui — the operator control plane

  delonix-ui --migrate     apply pending migrations and exit
  delonix-ui --serve       serve the console surface
  delonix-ui               the same as --serve

Environment:
  DELONIX_UI_OWNER_URL     connection string for the OWNER role (migrations only)
  DELONIX_UI_DATABASE_URL  connection string for the APPLICATION role (serving)
  DELONIX_UI_LISTEN        address to bind, default 127.0.0.1:8750

The two are deliberately different identities: the role that serves must not be
able to change the schema, and the role that migrates must not serve. Neither is
a superuser — ADR-0005 D4 rests on that.
";

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--migrate") => migrate().await,
        Some("--serve") | None => serve().await,
        Some("--help" | "-h") => {
            print!("{USAGE}");
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("delonix-ui: unknown argument `{other}`\n\n{USAGE}");
            ExitCode::from(64) // EX_USAGE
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

/// Bind and serve the console surface.
///
/// The default bind address is loopback, not `0.0.0.0`: a process that listens
/// on every interface the moment it starts is a decision, and it should be the
/// operator's. The container image and the Pod manifest pass
/// `DELONIX_UI_LISTEN=0.0.0.0:8750` explicitly (ADR-0015 D1, D2).
async fn serve() -> ExitCode {
    let listen = std::env::var("DELONIX_UI_LISTEN").unwrap_or_else(|_| "127.0.0.1:8750".into());
    let listener = match tokio::net::TcpListener::bind(&listen).await {
        Ok(listener) => listener,
        Err(e) => {
            eprintln!("delonix-ui: cannot bind {listen}: {e}");
            return ExitCode::from(74); // EX_IOERR
        }
    };
    if !delonix_ui_surface_api::console::is_present() {
        // Serve anyway — `/healthz` still answers and the asset routes return a
        // 503 that names the cause — but say it once, loudly, at startup.
        eprintln!("delonix-ui: warning: this binary carries no console bundle");
    }
    eprintln!(
        "delonix-ui {}: serving on {listen}",
        env!("CARGO_PKG_VERSION")
    );
    match axum::serve(listener, delonix_ui_surface_api::router()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("delonix-ui: server stopped: {e}");
            ExitCode::FAILURE
        }
    }
}
