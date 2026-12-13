// `sqlx::migrate!` embeds `migrations/` at compile time, and cargo does not know
// that a .sql file outside this crate is an input. Without this, adding a
// migration and rebuilding gives a binary with the old set and no warning.
fn main() {
    println!("cargo:rerun-if-changed=../../../migrations");
}
