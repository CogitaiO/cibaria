//! Встраивает иконку и версию в `cibaria.exe` на Windows.
//!
//! На Linux/macOS скрипт ничего не делает: `cargo check` и `cargo build` не
//! должны требовать `rc.exe`/`windres`. Ресурсный компилятор вызывается только
//! для target OS Windows; runtime-иконка окна по-прежнему задаётся в
//! `ViewportBuilder::with_icon`.

use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../assets/icon.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() != "windows" {
        return;
    }

    let manifest_dir = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("manifest dir"));
    // Без canonicalize: на Windows он добавляет `\\?\`, который rc.exe не
    // обязан понимать. `..` компилятор ресурсов разрешает сам.
    let icon = manifest_dir.join("../../assets/icon.ico");
    let icon = icon.display().to_string().replace('\\', "/");
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".to_string());
    let numeric: Vec<u16> = version
        .split('.')
        .map(|part| part.parse::<u16>().unwrap_or(0))
        .collect();
    let file_version = format!(
        "{},{},{},0",
        numeric.first().copied().unwrap_or(0),
        numeric.get(1).copied().unwrap_or(0),
        numeric.get(2).copied().unwrap_or(0)
    );

    let resource = format!(
        r#"1 ICON "{icon}"

1 VERSIONINFO
FILEVERSION {file_version}
PRODUCTVERSION {file_version}
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "Cibaria"
      VALUE "FileDescription", "Cibaria - laboratory calculations"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "cibaria"
      VALUE "LegalCopyright", "MIT"
      VALUE "OriginalFilename", "cibaria.exe"
      VALUE "ProductName", "Cibaria"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    );

    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").expect("out dir"));
    let rc_path = out_dir.join("cibaria.rc");
    std::fs::write(&rc_path, resource).expect("write resource script");

    embed_resource::compile(&rc_path, embed_resource::NONE)
        .manifest_optional()
        .expect("compile Windows resources");
}
