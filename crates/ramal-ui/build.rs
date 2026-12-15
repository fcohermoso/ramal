//! The texts are read by a macro, which cargo does not see: without this, a
//! change in `locales/` alone would not be compiled.

fn main() {
    println!("cargo::rerun-if-changed=locales");
}
