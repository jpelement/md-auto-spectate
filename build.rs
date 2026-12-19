use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=app.manifest");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let res_obj = out_dir.join("app_res.o");

    let status = Command::new("windres")
        .args([
            "-I",
            ".",
            "-i",
            "app.rc",
            "-O",
            "coff",
            "-o",
            res_obj.to_str().expect("invalid OUT_DIR path"),
        ])
        .status()
        .expect("failed to execute windres");

    assert!(status.success(), "windres failed with status: {}", status);
    println!("cargo:rustc-link-arg-bins={}", res_obj.display());
}
