//! Abrir as fotos e os videos aqui com dois cliques. O Windows so deixa a propria pessoa escolher: registramos o app e abrimos a pagina certa.
use super::arquivos::{FOTOS, VIDEOS};
use crate::ajustes::{TESTE, de_largo, largo};
use std::path::Path;
use std::sync::atomic::Ordering::SeqCst;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;
use windows::core::{PCWSTR, w};

// Os nomes de sempre: a escolha que a pessoa ja fez no Windows aponta para eles.
const FOTO: &str = "ImageViewer.Image";
const VIDEO: &str = "MacView.Video";
/// Se as fotos ja abrem aqui. Na duvida, sim: melhor nao insistir.
pub fn e_o_padrao() -> bool {
    ["jpg", "png"].iter().all(|e| unsafe {
        let (mut b, mut n) = ([0u16; 260], 260);
        let r = AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_PROGID, PCWSTR(largo(&format!(".{e}")).as_ptr()), None, Some(windows::core::PWSTR(b.as_mut_ptr())), &mut n);
        r.is_ok() && de_largo(&b).eq_ignore_ascii_case(FOTO)
    })
}
fn escrever(chave: &str, nome: &str, v: &str) -> bool {
    let d = largo(v);
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(largo(chave).as_ptr()), PCWSTR(largo(nome).as_ptr()), REG_SZ.0, Some(d.as_ptr() as *const _), d.len() as u32 * 2).is_ok() }
}
const CLASSES: [(&str, &str, u32); 2] = [(FOTO, "Arquivo de imagem", 72), (VIDEO, "Arquivo de vídeo", 23)];
/// O que abre um tipo nosso, sempre com este programa.
fn registrar(id: &str, nome: &str, figura: u32, eu: &Path) -> bool {
    let (c, abrir, icone) = (format!(r"Software\Classes\{id}"), format!("\"{}\" --ver \"%1\"", eu.display()), format!("\"{}\",3", eu.display()));
    let mut ok = true;
    for (chave, valor, v) in [(c.clone(), "", nome.to_string()), (c.clone(), "FriendlyTypeName", nome.into()), (format!(r"{c}\DefaultIcon"), "", format!(r"C:\Windows\System32\imageres.dll,-{figura}")), (format!(r"{c}\Application"), "ApplicationName", "MacView".into()), (format!(r"{c}\Application"), "ApplicationIcon", icone), (format!(r"{c}\shell\open\command"), "", abrir)] { ok &= escrever(&chave, valor, &v); }
    ok
}
fn ler(raiz: HKEY, chave: &str, nome: &str) -> Option<String> { let (mut b, mut n) = ([0u16; 1024], 2048u32); unsafe { RegGetValueW(raiz, PCWSTR(largo(chave).as_ptr()), PCWSTR(largo(nome).as_ptr()), RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n)) }.is_ok().then(|| de_largo(&b)) }
/// O programa de um comando: o que esta entre aspas ou, sem elas, ate o primeiro ".exe".
fn programa(c: &str) -> &str { let c = c.trim(); if let Some(r) = c.strip_prefix('"') { return r.split('"').next().unwrap_or(r); } c.to_ascii_lowercase().find(".exe").map_or(c, |i| &c[..i + 4]) }
fn quebrada(comando: Option<&str>, existe: impl Fn(&str) -> bool) -> bool { comando.is_none_or(|c| !existe(programa(c))) }
/// Ao iniciar: a pessoa ja escolheu o nosso para fotos ou videos, mas o programa mudou de lugar ou a classe sumiu. Refaz so as classes; a escolha dela fica.
pub fn renovar() {
    if TESTE.load(SeqCst) { return; }
    let Ok(eu) = std::env::current_exe() else { return };
    let mut mudou = false;
    for (id, nome, figura) in CLASSES {
        let tipos: &[&str] = if id == FOTO { &FOTOS } else { &VIDEOS };
        let escolhido = tipos.iter().any(|e| ["UserChoice", r"UserChoiceLatest\ProgId"].iter().any(|u| ler(HKEY_CURRENT_USER, &format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.{e}\{u}"), "ProgId").is_some_and(|p| p.eq_ignore_ascii_case(id))));
        if escolhido && quebrada(ler(HKEY_CLASSES_ROOT, &format!(r"{id}\shell\open\command"), "").as_deref(), |p| Path::new(p).is_file()) { mudou |= registrar(id, nome, figura, &eu); }
    }
    if mudou { unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None); } }
}
/// So a pedido da pessoa, e so na conta dela.
pub fn escolher() -> bool {
    if TESTE.load(SeqCst) { return true; }
    let Ok(eu) = std::env::current_exe() else { return false };
    let icone = format!("\"{}\",3", eu.display());
    let mut ok = true;
    for (id, nome, figura) in CLASSES { ok &= registrar(id, nome, figura, &eu); }
    let cap = r"Software\MacView\Capabilities";
    for (n, v) in [("ApplicationName", "MacView"), ("ApplicationDescription", "Visualizador leve de fotos e vídeos, com o jeito do Mac."), ("ApplicationIcon", &icone)] { ok &= escrever(cap, n, v); }
    for (e, id) in FOTOS.iter().map(|e| (e, FOTO)).chain(VIDEOS.iter().map(|e| (e, VIDEO))) {
        ok &= escrever(&format!(r"{cap}\FileAssociations"), &format!(".{e}"), id);
        escrever(&format!(r"Software\Classes\.{e}\OpenWithProgids"), id, "");
    }
    ok &= escrever(r"Software\RegisteredApplications", "MacView", cap);
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
        ShellExecuteW(None, w!("open"), w!("ms-settings:defaultapps?registeredAppUser=MacView"), None, None, windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL);
    }
    ok
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn so_refaz_a_que_nao_abre() {
        assert_eq!(programa(r#""C:\a b\MacDesk.exe" --ver "%1""#), r"C:\a b\MacDesk.exe");
        assert_eq!(programa(r"C:\a b\Mac.EXE --ver %1"), r"C:\a b\Mac.EXE");
        assert!(quebrada(None, |_| true) && quebrada(Some("x.exe"), |_| false) && !quebrada(Some("x.exe %1"), |p| p == "x.exe"));
    }
}
