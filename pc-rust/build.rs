use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn find_rc_exe() -> Option<PathBuf> {
    if let Ok(status) = Command::new("rc.exe").arg("/?").output() {
        if status.status.success() || !status.stdout.is_empty() || !status.stderr.is_empty() {
            return Some(PathBuf::from("rc.exe"));
        }
    }

    let roots = [
        Path::new(r"D:\Windows Kits\10\bin"),
        Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin"),
    ];
    let mut candidates = Vec::new();
    for root in roots {
        if let Ok(entries) = std::fs::read_dir(root) {
            for entry in entries.flatten() {
                let candidate = entry.path().join("x64").join("rc.exe");
                if candidate.is_file() {
                    candidates.push(candidate);
                }
            }
        }
    }
    candidates.sort();
    candidates.pop()
}

fn main() {
    println!("cargo:rerun-if-changed=assets/minidrop.rc");
    println!("cargo:rerun-if-changed=assets/app.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let rc = find_rc_exe().expect("Windows SDK rc.exe not found to embed minidrop.rc icon");
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let res_path = out_dir.join("minidrop.res");

    let status = Command::new(rc)
        .args(["/nologo", "/fo"])
        .arg(&res_path)
        .arg("assets/minidrop.rc")
        .status()
        .expect("failed to execute rc.exe");

    assert!(status.success(), "rc.exe failed to compile assets/minidrop.rc");
    println!("cargo:rustc-link-arg-bins={}", res_path.display());
}
