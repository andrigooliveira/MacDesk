//! Pastas e discos abrem direto aqui, sem passar pelo Explorer. So no registro da pessoa e so quando ela liga;
//! desligar tira tudo o que foi posto. "explore" fica como esta: e por ele que se abre o Explorer de verdade.
use crate::ajustes::{TESTE, de_largo, largo};
use std::sync::atomic::Ordering::SeqCst;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
use windows::core::PCWSTR;

const CLASSES: &str = "Software\\Classes"; const TIPOS: [&str; 2] = ["Directory", "Drive"]; const ANTES: &str = "MacFiles.Antes";
fn ler(chave: &str, nome: &str) -> Option<String> { let (c, n, mut b, mut t) = (largo(chave), largo(nome), [0u16; 2048], 4096u32); unsafe { RegGetValueW(HKEY_CURRENT_USER, PCWSTR(c.as_ptr()), PCWSTR(n.as_ptr()), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as *mut _), Some(&mut t)) == ERROR_SUCCESS }.then(|| de_largo(&b)) }
fn por(chave: &str, nome: &str, v: &str) -> bool { let (c, n, v) = (largo(chave), largo(nome), largo(v)); unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(c.as_ptr()), PCWSTR(n.as_ptr()), REG_SZ.0, Some(v.as_ptr() as *const _), v.len() as u32 * 2) == ERROR_SUCCESS } }
fn tirar(chave: &str, nome: &str) { let (c, n) = (largo(chave), largo(nome)); unsafe { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(c.as_ptr()), PCWSTR(n.as_ptr())); } }
/// Apaga a chave, mas so se nao houver mais nada nela.
fn apagar_vazia(chave: &str) -> bool {
    let c = largo(chave);
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(c.as_ptr()), None, KEY_READ, &mut k) != ERROR_SUCCESS { return false; }
        let (mut a, mut b) = (0, 0);
        let r = RegQueryInfoKeyW(k, None, None, None, Some(&mut a), None, None, Some(&mut b), None, None, None, None);
        let _ = RegCloseKey(k);
        r == ERROR_SUCCESS && a + b == 0 && RegDeleteKeyW(HKEY_CURRENT_USER, PCWSTR(c.as_ptr())) == ERROR_SUCCESS
    }
}
fn comando() -> String { format!("\"{}\" --pasta \"%1\"", std::env::current_exe().unwrap_or_default().display()) }
fn nosso(c: &str) -> bool { c.to_lowercase().contains("macdesk.exe") }
/// O MacFiles separado da lugar a este; outro explorador, nao.
fn cede(c: &str) -> bool { nosso(c) || c.to_lowercase().contains("macfiles.exe") }

pub fn ligada() -> bool { !TESTE.load(SeqCst) && TIPOS.iter().all(|t| ler(&format!("{CLASSES}\\{t}\\shell\\open\\command"), "") == Some(comando())) }
pub fn ligar(sim: bool) {
    if TESTE.load(SeqCst) { return; }
    for t in TIPOS { let c = format!("{CLASSES}\\{t}"); if sim { por_em(&c, &comando()); } else { tirar_de(&c); } }
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None); }
}
fn por_em(tipo: &str, comando: &str) {
    let (shell, abre) = (format!("{tipo}\\shell"), format!("{tipo}\\shell\\open\\command"));
    if ler(&abre, "").is_some_and(|c| !cede(&c)) { return; }
    if let Some(v) = ler(&shell, "").filter(|v| v != "open") { por(&shell, ANTES, &v); }
    // Sem o DelegateExecute vazio valeria o do Explorer.
    if por(&abre, "", comando) && por(&abre, "DelegateExecute", "") { por(&shell, "", "open"); }
}
fn tirar_de(tipo: &str) {
    let shell = format!("{tipo}\\shell");
    if !ler(&format!("{shell}\\open\\command"), "").is_some_and(|c| nosso(&c)) { return; }
    let c = largo(&format!("{shell}\\open"));
    unsafe { let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(c.as_ptr())); }
    match ler(&shell, ANTES) { Some(v) => { por(&shell, "", &v); tirar(&shell, ANTES); } None => tirar(&shell, "") }
    if apagar_vazia(&shell) { apagar_vazia(tipo); }
}

#[cfg(test)]
mod testes {
    use super::*;
    /// Em uma chave so do teste, longe das de verdade.
    #[test] fn liga_e_desliga_sem_deixar_rastro() {
        let raiz = format!("Software\\MacDesk.Teste.{}", std::process::id());
        let t = format!("{raiz}\\Directory");
        let abre = format!("{t}\\shell\\open\\command");
        let c = "\"C:\\x\\MacDesk.exe\" --pasta \"%1\"";
        por_em(&t, c);
        assert_eq!((ler(&abre, "").as_deref(), ler(&abre, "DelegateExecute").as_deref(), ler(&format!("{t}\\shell"), "").as_deref()), (Some(c), Some(""), Some("open")));
        tirar_de(&t);
        assert_eq!(ler(&format!("{t}\\shell"), ""), None);
        // O que havia antes volta, e outro explorador fica no lugar dele.
        por(&format!("{t}\\shell"), "", "none");
        por_em(&t, c); tirar_de(&t);
        assert_eq!((ler(&format!("{t}\\shell"), "").as_deref(), ler(&format!("{t}\\shell"), ANTES)), (Some("none"), None));
        por(&abre, "", "\"C:\\Outro.exe\" \"%1\"");
        por_em(&t, c); tirar_de(&t);
        assert_eq!(ler(&abre, "").as_deref(), Some("\"C:\\Outro.exe\" \"%1\""));
        por(&abre, "", "\"C:\\MacFiles.exe\" --pasta \"%1\"");
        por_em(&t, c);
        assert_eq!(ler(&abre, "").as_deref(), Some(c));
        let l = largo(&raiz);
        unsafe { let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(l.as_ptr())); }
        assert_eq!(ler(&abre, ""), None);
    }
}
