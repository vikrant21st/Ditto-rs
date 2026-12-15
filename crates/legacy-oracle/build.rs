use std::path::PathBuf;

fn main() {
    let crate_dir = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let repository_root = crate_dir.join("../..");
    let sqlite_dir = repository_root.join("src/sqlite");

    println!(
        "cargo:rerun-if-changed={}",
        sqlite_dir.join("sqlite3mc_amalgamation.c").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        sqlite_dir.join("sqlite3mc_amalgamation.h").display()
    );
    println!("cargo:rerun-if-changed=src/legacy_oracle.cpp");

    cc::Build::new()
        .cpp(true)
        .include(&sqlite_dir)
        .file("src/legacy_oracle.cpp")
        .compile("ditto_legacy_oracle");

    cc::Build::new()
        .include(&sqlite_dir)
        .file(sqlite_dir.join("sqlite3mc_amalgamation.c"))
        .warnings(false)
        .compile("ditto_legacy_sqlite");
}
