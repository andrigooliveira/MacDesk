//! As escolhas da pessoa, no mesmo lugar do registro em que o MacView sempre guardou.
use crate::ajustes::{TESTE, largo, numero, tema_claro};
use std::sync::atomic::Ordering::SeqCst;
use windows::Win32::System::Registry::*;
use windows::core::PCWSTR;

const PASTA: &str = r"Software\MacView\Settings";
/// 0: igual ao Windows. 1: claro. 2: escuro.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Ajustes { pub tema: u32, pub fita: bool, pub volume: u32, pub sem_pergunta: bool }
impl Ajustes {
    pub fn abrir() -> Ajustes {
        let n = |nome, padrao| numero(PASTA, nome).or_else(|| numero(r"Software\ImageViewer\Settings", nome)).unwrap_or(padrao);
        Ajustes { tema: n("Theme", 0).min(2), fita: n("Filmstrip", 1) != 0, volume: n("Volume", 80).min(100), sem_pergunta: n("DefaultPromptDismissed", 0) == 1 }
    }
    pub fn guardar(&self) {
        // No ensaio, as escolhas valem so ate fechar.
        if TESTE.load(SeqCst) { return; }
        for (nome, v) in [("Theme", self.tema), ("Filmstrip", self.fita as u32), ("Volume", self.volume), ("DefaultPromptDismissed", self.sem_pergunta as u32)] {
            unsafe { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(largo(PASTA).as_ptr()), PCWSTR(largo(nome).as_ptr()), REG_DWORD.0, Some(&v as *const u32 as *const _), 4); }
        }
    }
    pub fn claro(&self) -> bool { match self.tema { 1 => true, 2 => false, _ => tema_claro() } }
}
