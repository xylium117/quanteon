extern crate cmake;
use cmake::Config;

use std::env;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn find_vs_installation() -> Option<std::path::PathBuf> {
    let vswhere_path = format!(
        "{}\\Microsoft Visual Studio\\Installer\\vswhere.exe",
        env::var("ProgramFiles(x86)").ok()?
    );
    let vswhere_path = Path::new(&vswhere_path);
    if !vswhere_path.exists() {
        return None;
    }

    let output = Command::new(vswhere_path)
        .args(&[
            "-latest",
            "-products",
            "*",
            "-requires",
            "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
            "-property",
            "installationPath",
        ])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if path_str.is_empty() {
        return None;
    }

    Some(Path::new(&path_str).to_path_buf())
}

fn setup_vcvars_env() {
    let target = env::var("TARGET").unwrap_or_default();
    if !target.contains("pc-windows-msvc") {
        return;
    }

    if env::var("VCToolsVersion").is_ok() {
        return;
    }

    if let Some(vs_dir) = find_vs_installation() {
        let vcvars_path = vs_dir.join("VC/Auxiliary/Build/vcvarsall.bat");
        if vcvars_path.exists() {
            let output = Command::new("cmd.exe")
                .args(&["/c", &format!("\"{}\" x64 && set", vcvars_path.display())])
                .output()
                .ok();

            if let Some(output) = output {
                for line in String::from_utf8_lossy(&output.stdout).lines() {
                    if let Some(eq_pos) = line.find('=') {
                        let name = &line[..eq_pos];
                        let value = &line[eq_pos + 1..];
                        if matches!(
                            name,
                            "PATH"
                                | "LIB"
                                | "INCLUDE"
                                | "LIBPATH"
                                | "WindowsSdkDir"
                                | "VCToolsVersion"
                                | "VCToolsInstallDir"
                                | "WindowsSDKVersion"
                        ) {
                            env::set_var(name, value);
                        }
                    }
                }
            }
        }
    }
}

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

    // Set up Visual Studio environment if on Windows MSVC
    setup_vcvars_env();

    // Build OSQP using cmake directly to avoid cmake crate's caching issues
    let out_dir = env::var("OUT_DIR").unwrap();
    let src_dir = Path::new("osqp");

    // Use a unique build directory
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let build_dir = Path::new(&out_dir).join(format!("osqp_build_{}", timestamp));
    let build_dir_str = build_dir.to_str().unwrap();
    let install_dir = Path::new(&out_dir).join("install");

    fs::create_dir_all(&build_dir).expect("failed to create OSQP build directory");
    fs::create_dir_all(&install_dir).expect("failed to create OSQP install directory");

    // Configure with cmake
    let target = env::var("TARGET").unwrap_or_default();
    let install_prefix = install_dir.to_string_lossy().to_string();
    let mut cmake_args = vec![
        src_dir.to_str().unwrap(),
        "-B",
        build_dir_str,
        "-DCMAKE_INSTALL_PREFIX=",
        &install_prefix,
        "-DOSQP_ENABLE_INTERRUPT=OFF",
        "-DOSQP_USE_FLOAT=OFF",
        "-DOSQP_USE_LONG=",
        &dlong_enabled,
        "-DOSQP_ENABLE_PRINTING=ON",
        "-DOSQP_ENABLE_PROFILING=ON",
        "-DOSQP_BUILD_UNITTESTS=OFF",
    ];

    if target.contains("pc-windows-msvc") {
        // Use NMake Makefiles generator on Windows
        cmake_args.push("-G");
        cmake_args.push("NMake Makefiles");
    }

    let status = Command::new("cmake")
        .args(&cmake_args)
        .status()
        .expect("failed to run cmake configure");

    if !status.success() {
        panic!("cmake configure failed");
    }

    // Build with cmake
    let mut build_args = vec!["--build", build_dir_str, "--config", "Release"];
    if target.contains("pc-windows-msvc") {
        // For NMake, we can use --target
        build_args.push("--target");
        build_args.push("osqpstatic");
    }

    let status = Command::new("cmake")
        .args(&build_args)
        .status()
        .expect("failed to run cmake build");

    if !status.success() {
        panic!("cmake build failed");
    }

    // Install
    let status = Command::new("cmake")
        .args(&["--install", build_dir_str, "--config", "Release"])
        .status()
        .expect("failed to run cmake install");

    if !status.success() {
        panic!("cmake install failed");
    }

    // Link the static library
    let lib_dir = install_dir.join("lib");
    if lib_dir.exists() {
        println!("cargo:rustc-link-search=native={}", lib_dir.display());
    } else {
        // Fallback to build directory
        println!("cargo:rustc-link-search=native={}", build_dir_str);
    }
    println!("cargo:rustc-link-lib=static=osqpstatic");
}
