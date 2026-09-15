fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=src/macos_lifecycle.m");
        cc::Build::new()
            .file("src/macos_lifecycle.m")
            .flag("-fobjc-arc")
            .compile("invispod_macos_lifecycle");
        println!("cargo:rustc-link-lib=framework=AppKit");
    }
    tauri_build::build()
}
