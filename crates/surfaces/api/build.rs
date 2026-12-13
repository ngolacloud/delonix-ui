// `include_dir!` reads the asset directory at compile time, so cargo has to be
// told to recompile when the bundle changes. Without this, `npm run build`
// followed by `cargo build` serves the previous console and nothing says so.
fn main() {
    println!("cargo:rerun-if-changed=assets");
}
