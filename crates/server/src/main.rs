//! The binary: wiring, configuration, migrations. No domain logic lives here.
//!
//! One process class, three surfaces (ADR-0020 D3), stateless so that any replica
//! may serve any request and run any job (ADR-0015 D4).

fn main() {
    // Slice 0.1 builds the workspace and its fences. There is nothing to serve yet,
    // and saying so plainly beats a binary that starts and listens to nothing.
    eprintln!(
        "delonix-ui {} — skeleton only (slice 0.1). No surface is served yet; see docs/BUILD-ORDER.md.",
        env!("CARGO_PKG_VERSION")
    );
    std::process::exit(78); // EX_CONFIG: configured to do nothing, deliberately.
}
