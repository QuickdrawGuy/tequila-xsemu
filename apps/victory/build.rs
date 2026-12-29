use sha2::{Digest, Sha256};
use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    let root = dunce::canonicalize(
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("../.."),
    )
    .unwrap();
    // Include every tracked source input, including the native renderer and
    // launcher assets, while excluding generated build/cache directories.
    let tracked = Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(&root)
        .output()
        .expect("cannot enumerate Tequila's tracked build inputs");
    assert!(tracked.status.success(), "cannot read Tequila's source inventory");
    let tracked = String::from_utf8(tracked.stdout).expect("non-UTF-8 source file name");
    for name in tracked.split('\0').filter(|name| !name.is_empty()) {
        println!("cargo:rerun-if-changed={}", root.join(name).display());
    }
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=DXC");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    assert_eq!(env::var("TARGET").unwrap(), "x86_64-pc-windows-msvc");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let profile = out.ancestors().nth(3).expect("unexpected Cargo OUT_DIR");
    let mut target = profile.parent().expect("missing target directory");
    if target
        .file_name()
        .is_some_and(|n| n == "x86_64-pc-windows-msvc")
    {
        target = target.parent().unwrap();
    }
    // A short, separate target directory prevents nested Cargo target locks and
    // avoids extending XSEmu's already long source checkout path.
    let native_target = target.join("tequila-build");
    let status = Command::new("powershell.exe")
        // A parent PowerShell 7 session exports its own module directories.
        // Let Windows PowerShell restore its standard 5.1 module search path.
        .env_remove("PSModulePath")
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(root.join("xsemu/build-native.ps1"))
        .arg("-TargetDir")
        .arg(&native_target)
        .current_dir(&root)
        .status()
        .expect("could not start Tequila's original release build");
    assert!(
        status.success(),
        "Tequila's original release build failed: {status}"
    );
    let package = dunce::canonicalize(root.join("dist/tequila-win64.zip"))
        .expect("Tequila's release script did not produce its portable package");
    let digest = format!("{:x}", Sha256::digest(fs::read(&package).unwrap()));
    fs::write(
        out.join("payload.rs"),
        format!(
            "pub static ARCHIVE: &[u8] = include_bytes!({:?});\npub const SHA256: &str = {:?};\n",
            package.to_str().unwrap(),
            digest,
        ),
    )
    .unwrap();
}
