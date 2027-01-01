//! Icone e versao dentro do exe, com o rc.exe do Windows SDK. Sem bibliotecas de fora.
use std::path::{Path, PathBuf};
use std::process::Command;

fn rc() -> Option<PathBuf> {
    let base = PathBuf::from(std::env::var_os("ProgramFiles(x86)")?).join(r"Windows Kits\10\bin");
    let mut v: Vec<_> = std::fs::read_dir(base).ok()?.flatten().map(|d| d.path().join(r"x64\rc.exe")).filter(|p| p.exists()).collect();
    v.sort();
    v.pop()
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    for i in ["logo", "task", "tv", "view", "snap", "files", "bar"] { println!("cargo:rerun-if-changed=assets/{i}.ico"); }
    let versao = std::env::var("CARGO_PKG_VERSION").unwrap();
    let saida = std::env::var("OUT_DIR").unwrap();
    let icone = Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("assets").display().to_string().replace('\\', "/");
    let n = format!("{},0", versao.replace('.', ","));
    let texto = format!(r#"1 ICON "{icone}/logo.ico"
2 ICON "{icone}/task.ico"
3 ICON "{icone}/tv.ico"
4 ICON "{icone}/view.ico"
5 ICON "{icone}/snap.ico"
6 ICON "{icone}/files.ico"
7 ICON "{icone}/bar.ico"
1 VERSIONINFO
FILEVERSION {n}
PRODUCTVERSION {n}
FILETYPE 1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "FileDescription", "MacDesk"
      VALUE "ProductName", "MacDesk"
      VALUE "OriginalFilename", "MacDesk.exe"
      VALUE "FileVersion", "{versao}"
      VALUE "ProductVersion", "{versao}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0409, 1200
  END
END
"#);
    let (entrada, res) = (Path::new(&saida).join("app.rc"), Path::new(&saida).join("app.res"));
    std::fs::write(&entrada, texto).unwrap();
    let Some(rc) = rc() else { println!("cargo:warning=rc.exe nao encontrado: o exe fica sem icone"); return };
    let s = Command::new(rc).arg("/nologo").arg("/fo").arg(&res).arg(&entrada).status().expect("rc.exe nao abriu");
    assert!(s.success(), "rc.exe falhou");
    println!("cargo:rustc-link-arg-bins={}", res.display());
    // O instalador roda da pasta de Downloads: as bibliotecas so podem vir do System32, nunca de um arquivo ao lado.
    println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
}
