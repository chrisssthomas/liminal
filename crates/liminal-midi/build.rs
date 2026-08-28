fn main() {
    println!("cargo:rerun-if-changed=native/windows_virtual_midi.cpp");
    println!("cargo:rerun-if-changed=native/windows_virtual_midi.h");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest = std::path::PathBuf::from(
        std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is available"),
    );
    let vendor = manifest.join("../../vendor/windows-midi-services");
    let projection = vendor.join("projection");
    let sdk_include = vendor.join("sdk/build/native/include");

    cc::Build::new()
        .cpp(true)
        .file(manifest.join("native/windows_virtual_midi.cpp"))
        .include(manifest.join("native"))
        .include(projection)
        .include(sdk_include)
        .flag_if_supported("/std:c++20")
        .flag_if_supported("/EHsc")
        .flag_if_supported("/permissive-")
        .flag_if_supported("/bigobj")
        .warnings(true)
        .compile("liminal_windows_virtual_midi");

    println!("cargo:rustc-link-lib=runtimeobject");
    println!("cargo:rustc-link-lib=ole32");
}
