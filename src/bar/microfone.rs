//! Qual programa esta usando o microfone, pelo mesmo registro que o Windows mostra em Privacidade. Nada e gravado nem ouvido.
use super::icones::{self, Icone};
use super::{busca, programas, som};
use crate::ajustes::{de_largo, largo};
use std::sync::Arc;
use windows::Win32::Foundation::*;
use windows::Win32::System::Registry::*;
use windows::core::{PCWSTR, PWSTR};

#[derive(Clone)]
pub struct Quem { pub chave: String, pub nome: String, pub icone: Option<Arc<Icone>> }
const LOJA: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";
fn dentro(chave: &str) -> Vec<String> {
    let (c, mut k) = (largo(chave), HKEY::default());
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(c.as_ptr()), None, KEY_READ, &mut k) != ERROR_SUCCESS { return vec![]; }
        let v = (0..).map_while(|i| { let (mut b, mut n) = ([0u16; 260], 260); (RegEnumKeyExW(k, i, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None) == ERROR_SUCCESS).then(|| de_largo(&b)) }).collect();
        let _ = RegCloseKey(k);
        v
    }
}
fn hora(chave: &str, nome: &str) -> Option<u64> { let (c, n, mut v, mut l) = (largo(chave), largo(nome), 0u64, 8u32); unsafe { (RegGetValueW(HKEY_CURRENT_USER, PCWSTR(c.as_ptr()), PCWSTR(n.as_ptr()), RRF_RT_REG_QWORD, None, Some(&mut v as *mut _ as *mut _), Some(&mut l)) == ERROR_SUCCESS).then_some(v) } }
/// O Windows zera a hora do fim enquanto o uso dura.
fn em_uso(chave: &str) -> bool { hora(chave, "LastUsedTimeStart").is_some_and(|h| h != 0) && hora(chave, "LastUsedTimeStop") == Some(0) }
fn abertos() -> Vec<String> {
    windows_core::link!("kernel32.dll" "system" fn K32EnumProcesses(ids: *mut u32, cabe: u32, usou: *mut u32) -> i32);
    let (mut v, mut n) = (vec![0u32; 4096], 0u32);
    if unsafe { K32EnumProcesses(v.as_mut_ptr(), 4096 * 4, &mut n) } == 0 { return vec![]; }
    v.truncate(n as usize / 4);
    v.into_iter().filter(|p| *p > 4).map(som::exe_de).filter(|e| !e.is_empty()).collect()
}
/// Fora da linha das janelas. Um programa que travou deixa a marca acesa: so vale se ele ainda estiver aberto.
pub fn quem(antes: Option<&Quem>) -> Option<Quem> {
    let classicos = format!("{LOJA}\\NonPackaged");
    let da_loja: Vec<String> = dentro(LOJA).into_iter().filter(|f| f != "NonPackaged" && em_uso(&format!("{LOJA}\\{f}"))).collect();
    let soltos: Vec<String> = dentro(&classicos).into_iter().filter(|f| em_uso(&format!("{classicos}\\{f}"))).map(|f| f.replace('#', "\\")).collect();
    if da_loja.is_empty() && soltos.is_empty() { return None; }
    let v = abertos();
    let achou = da_loja.iter().find_map(|f| {
        let pasta = format!("\\windowsapps\\{}_", f.rsplit_once('_')?.0.to_lowercase());
        if !v.iter().any(|e| e.to_lowercase().contains(&pasta)) { return None; }
        let mut a = busca::apps(); if a.is_empty() { a = busca::ler_apps(); }
        // Sem lugar no menu Iniciar, e parte do proprio Windows.
        let c = format!("{}!", f.to_lowercase());
        a.iter().find(|a| a.a.chave.to_lowercase().starts_with(&c)).map(|a| (a.a.chave.clone(), a.a.nome.clone()))
    }).or_else(|| soltos.iter().find(|s| v.iter().any(|e| e.eq_ignore_ascii_case(s))).map(|s| { let c = programas::normal(s); let n = programas::nome(&c); (c, n) }))?;
    if let Some(a) = antes.filter(|a| a.chave == achou.0) { return Some(a.clone()); }
    let icone = icones::ler(&achou.0, &achou.1, 64);
    Some(Quem { chave: achou.0, nome: achou.1, icone })
}

#[cfg(test)]
mod testes {
    use super::*;
    /// So le.
    #[test] fn le_deste_computador() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let c = std::time::Instant::now();
        let q = quem(None);
        println!("microfone em uso: {}, {} us; {} processos", q.is_some(), c.elapsed().as_micros(), abertos().len());
        assert!(!dentro(LOJA).is_empty() && abertos().len() > 5);
    }
}
