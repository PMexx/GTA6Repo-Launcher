use std::path::PathBuf;

fn main() {
    if std::env::var_os("CARGO_FEATURE_PROXY_DLL").is_some() {
        let manifest_dir =
            PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
        let def_path = manifest_dir.join("winmm_proxy.def");
        println!("cargo:rerun-if-changed={}", def_path.display());
        println!("cargo:rustc-cdylib-link-arg=/DEF:{}", def_path.display());
    }
}
