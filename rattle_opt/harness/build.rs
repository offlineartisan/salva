use std::path::PathBuf;

fn main() {
    let lib_dir = if let Ok(dir) = std::env::var("SALVA_RATTLE_LIB_DIR") {
        PathBuf::from(dir)
    } else {
        let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
        manifest_dir.parent().unwrap().join("build")
    };
    println!("cargo:rustc-link-search=native={}", lib_dir.display());
    println!("cargo:rustc-link-lib=dylib=salva_rattle");
    println!("cargo:rustc-link-arg=-Wl,-rpath,{}", lib_dir.display());
    println!(
        "cargo:rerun-if-changed={}/libsalva_rattle.so",
        lib_dir.display()
    );
}
