use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let install_dir = cmake::Config::new("cmake").build();
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os == "macos" {
        println!("cargo:rustc-link-lib=c++");
    } else if target_os == "linux" {
        println!("cargo:rustc-link-lib=stdc++");
    }
    println!(
        "cargo:rustc-link-search=native={}/lib",
        install_dir.display()
    );
    println!("cargo:rustc-link-lib=static=lib_abl_link");

    let output = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is set"));
    fs::copy("src/link_bindings.rs", output.join("link_bindings.rs"))
        .expect("copy checked-in Ableton Link bindings");
    println!("cargo:rerun-if-changed=src/link_bindings.rs");
    println!("cargo:rerun-if-changed=cmake/CMakeLists.txt");
    println!("cargo:rerun-if-changed=link/extensions/abl_link/src/abl_link.cpp");
}
