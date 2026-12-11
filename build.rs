use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let def_path = manifest_dir.join("dinput8.def");
    println!("cargo:rerun-if-changed=dinput8.def");
    println!("cargo:rustc-cdylib-link-arg=/DEF:{}", def_path.display());
}
