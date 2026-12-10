extern crate cmake;
use cmake::Config;

use std::env;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn main() {
    if !Path::new("osqp/README.md").exists() {
        let _ = Command::new("git")
            .args(&["submodule", "update", "--init", "--recursive"])
            .status();
    }

    // Try to make c_int the same size as the target pointer width (i.e. 32 or 64 bits)
    println!("cargo:rustc-check-cfg=cfg(osqp_dlong)");
    let dlong_enabled = match &*env::var("CARGO_CFG_TARGET_POINTER_WIDTH").unwrap() {
        "64" => {
            println!("cargo:rustc-cfg=osqp_dlong");
            "ON"
        }
        "32" => "OFF",
        other => panic!(
            "{} bit targets are not supported. If you want this feature please file a bug.",
            other
        ),
    };

    // Build OSQP in its source directory, using a unique build directory to avoid
    // cmake crate's "home dir change" detection on Windows
    let out_dir = env::var("OUT_DIR").unwrap();
    let src_dir = Path::new("osqp");

    // Use a unique build directory name to avoid cmake crate's cached state issues
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let build_dir = Path::new(&out_dir).join(format!("build_{}", timestamp));
    let build_dir_str = build_dir.to_str().unwrap();

    fs::create_dir_all(&build_dir).expect("failed to create OSQP build directory in `OUT_DIR`");

    let mut cfg = Config::new(src_dir);
    cfg.define("OSQP_ENABLE_INTERRUPT", "OFF");
    cfg.define("OSQP_USE_FLOAT", "OFF");
    cfg.define("OSQP_USE_LONG", dlong_enabled);
    cfg.define("OSQP_ENABLE_PRINTING", "ON");
    cfg.define("OSQP_ENABLE_PROFILING", "ON");
    cfg.define("OSQP_BUILD_UNITTESTS", "OFF");
    // Ensure build outputs are always in `build_dir` whichever generator CMake uses
    cfg.define("CMAKE_ARCHIVE_OUTPUT_DIRECTORY", build_dir_str);
    cfg.define("CMAKE_ARCHIVE_OUTPUT_DIRECTORY_DEBUG", build_dir_str);
    cfg.define("CMAKE_ARCHIVE_OUTPUT_DIRECTORY_RELEASE", build_dir_str);
    cfg.define("CMAKE_ARCHIVE_OUTPUT_DIRECTORY_MINSIZEREL", build_dir_str);
    cfg.define(
        "CMAKE_ARCHIVE_OUTPUT_DIRECTORY_RELWITHDEBINFO",
        build_dir_str,
    );
    cfg.build_target("osqpstatic");

    // Fix for Visual Studio 2026 detection bug in cmake 0.1.28
    // Explicitly set generator to Visual Studio 17 2022 for MSVC targets
    let target = env::var("TARGET").unwrap_or_default();
    if target.contains("pc-windows-msvc") {
        cfg.generator("Visual Studio 17 2022");
    }

    cfg.build();

    println!("cargo:rustc-link-search=native={}", build_dir_str);
    println!("cargo:rustc-link-lib=static=osqpstatic");
}
