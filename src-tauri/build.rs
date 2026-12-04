fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=src/macos_lifecycle.m");
        println!("cargo:rerun-if-changed=src/macos_backup.m");
        cc::Build::new()
            .file("src/macos_lifecycle.m")
            .file("src/macos_backup.m")
            .flag("-fobjc-arc")
            .compile("invispod_macos_lifecycle");
        println!("cargo:rustc-link-lib=framework=AppKit");
        println!("cargo:rustc-link-lib=framework=UniformTypeIdentifiers");
    }
    tauri_build::build()
}
