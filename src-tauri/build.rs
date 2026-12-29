fn main() {
    println!("cargo:rerun-if-changed=tauri.conf.json");
    // Only the Tauri shell needs the codegen/resources step; platform unit tests
    // build with --no-default-features and must not require a frontend dist.
    if std::env::var("CARGO_FEATURE_APP").is_ok() {
        tauri_build::build();
    }
}
