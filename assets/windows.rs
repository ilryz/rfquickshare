//! Windows application resources shared by the two packaged executables.
use std::{env, fs, path::PathBuf, process::Command};

fn compiler() -> PathBuf {
    if let Some(rc) = env::var_os("RC") {
        return rc.into();
    }
    // A normal PowerShell session usually doesn't have SDK tools on PATH.
    let kits = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap_or_default())
        .join(r"Windows Kits\10\bin");
    fs::read_dir(kits)
        .into_iter()
        .flatten()
        .flatten()
        .map(|dir| dir.path().join(r"x64\rc.exe"))
        .filter(|rc| rc.is_file())
        .max()
        .unwrap_or_else(|| "rc.exe".into())
}

pub fn embed(assets: &str, bin: &str, description: &str) {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-env-changed=RC");
    println!("cargo:rerun-if-changed={assets}/quick-share.ico");
    println!("cargo:rerun-if-changed={assets}/windows.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    // Use relative names so rc.exe can build from a checkout with non-ASCII paths.
    fs::copy(
        PathBuf::from(assets).join("quick-share.ico"),
        out.join("app.ico"),
    )
    .unwrap();
    let major = env!("CARGO_PKG_VERSION_MAJOR");
    let minor = env!("CARGO_PKG_VERSION_MINOR");
    let patch = env!("CARGO_PKG_VERSION_PATCH");
    let rc = format!(
        r#"101 ICON "app.ico"
1 VERSIONINFO
FILEVERSION {major},{minor},{patch},0
PRODUCTVERSION {major},{minor},{patch},0
FILETYPE 1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "FileDescription", "{description}\0"
      VALUE "FileVersion", "{major}.{minor}.{patch}.0\0"
      VALUE "ProductVersion", "{major}.{minor}.{patch}\0"
      VALUE "OriginalFilename", "{bin}.exe\0"
      VALUE "ProductName", "Quick Share for RustyFiles\0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    );
    fs::write(out.join("app.rc"), rc).unwrap();
    let status = Command::new(compiler())
        .args(["/nologo", "/foapp.res", "app.rc"])
        .current_dir(&out)
        .status()
        .expect("Install the Windows SDK or set RC to its rc.exe path");
    assert!(
        status.success(),
        "Cannot compile Windows application resources"
    );
    println!(
        "cargo:rustc-link-arg-bin={bin}={}",
        out.join("app.res").display()
    );
}
