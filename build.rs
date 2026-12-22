use std::{env, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=src/apple.m");
    let obj = format!("{}/apple.o", env::var("OUT_DIR").unwrap());
    let mut clang = Command::new("xcrun");
    clang.arg("clang");
    if env::var_os("CARGO_FEATURE_INSPECT_ONLY").is_some() {
        clang.arg("-DNTE_INSPECT_ONLY=1");
    }
    assert!(clang
        .args([
            "-Wall",
            "-Wextra",
            "-Werror",
            "-fobjc-arc",
            "-fblocks",
            "-mmacosx-version-min=14.0",
            "-c",
            "src/apple.m",
            "-o",
            &obj
        ])
        .status()
        .unwrap()
        .success());
    println!("cargo:rustc-link-arg={obj}");
    for fw in [
        "AppKit",
        "Foundation",
        "ScreenCaptureKit",
        "Vision",
        "CoreGraphics",
        "ImageIO",
        "ApplicationServices",
    ] {
        println!("cargo:rustc-link-lib=framework={fw}");
    }
    println!("cargo:rustc-link-lib=objc");
}
