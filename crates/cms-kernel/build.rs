//! The kernel's migrations and schema are read at compile time (`migrations!`, `schema!`), so a new
//! file there has to rebuild the crate.

fn main() {
    println!("cargo::rerun-if-changed=../../database/migrations");
    println!("cargo::rerun-if-changed=../../database/schema");
}
