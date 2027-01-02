//! O que o MacDesk lembra: as escolhas da pessoa e o lugar de cada icone.
use crate::idioma::tr;
use crate::itens::Ordem;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use windows::Win32::System::Registry::*;
use windows::core::PCWSTR;

/// Ensaio: ajustes a parte, e nada muda no computador.
pub static TESTE: AtomicBool = AtomicBool::new(false);

pub fn largo(t: &str) -> Vec<u16> { t.encode_utf16().chain([0]).collect() }
pub fn de_largo(t: &[u16]) -> String { String::from_utf16_lossy(&t[..t.iter().position(|c| *c == 0).unwrap_or(t.len())]) }

pub fn numero(chave: &str, nome: &str) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, PCWSTR(largo(chave).as_ptr()), PCWSTR(largo(nome).as_ptr()), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as *mut _), Some(&mut n)).is_ok().then_some(v) }
}
/// Nas fotos de ensaio: 1 claro, 2 escuro, zero o do Windows.
pub static TOM: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
pub fn tema_claro() -> bool { match TOM.load(SeqCst) { 1 => return true, 2 => return false, _ => {} } numero(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme") == Some(1) }

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
fn resposta() -> std::path::PathBuf { Ajustes::pasta().join("inicio.txt") }
fn de_resposta(t: &str) -> Option<bool> { match t.trim() { "1" => Some(true), "0" => Some(false), _ => None } }
/// O que a pessoa respondeu sobre abrir com o Windows. Quem ja estava no inicio antes de haver a pergunta ja disse que sim.
pub fn escolheu_inicio() -> Option<bool> {
    if TESTE.load(SeqCst) { return Some(true); }
    let r = std::fs::read_to_string(resposta()).ok().and_then(|t| de_resposta(&t));
    if r.is_none() && crate::task::inicio::abre_junto("MacDesk") { responder(true); return Some(true); }
    r
}
pub fn abre_com_windows() -> bool { escolheu_inicio() == Some(true) }
fn responder(sim: bool) { let _ = std::fs::create_dir_all(Ajustes::pasta()); let _ = std::fs::write(resposta(), if sim { "1" } else { "0" }); }
pub fn escolher_inicio(sim: bool) { if !TESTE.load(SeqCst) { responder(sim); abrir_junto(sim); } }
/// Desinstalado: se voltar, pergunta de novo.
pub fn esquecer_inicio() { if !TESTE.load(SeqCst) { abrir_junto(false); let _ = std::fs::remove_file(resposta()); } }
pub fn perguntar_inicio() {
    if escolheu_inicio().is_some() { return; }
    crate::aviso::mostrar(tr(PERGUNTA.0), tr(PERGUNTA.1), vec![crate::aviso::faz(tr("Abrir junto"), || escolher_inicio(true)), crate::aviso::faz(tr("Agora não"), || escolher_inicio(false))]);
}
pub const PERGUNTA: (&str, &str) = ("Abrir o MacDesk com o Windows?", "Ele fica no lugar do Explorer assim que você ligar o PC.");
/// Abrir com o Windows, so com o sim da pessoa. Sem isso, depois de reiniciar, volta a area do Windows.
pub fn abrir_junto(ligar: bool) {
    if TESTE.load(SeqCst) || ligar && !abre_com_windows() { return; }
    let (c, v) = (largo(RUN), largo("MacDesk"));
    unsafe {
        if !ligar { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(c.as_ptr()), PCWSTR(v.as_ptr())); return; }
        let Ok(app) = std::env::current_exe() else { return };
        let l = largo(&format!("\"{}\" --iniciar", app.display()));
        let _ = RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(c.as_ptr()), PCWSTR(v.as_ptr()), REG_SZ.0, Some(l.as_ptr() as *const _), l.len() as u32 * 2);
    }
}

/// Um app que virou modulo nao abre mais sozinho. Diz se ele abria.
pub fn tirar_do_inicio(app: &str) -> bool { !TESTE.load(SeqCst) && unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(largo(RUN).as_ptr()), PCWSTR(largo(app).as_ptr())).is_ok() } }

/// Onde um icone foi posto: o monitor, a coluna contada da direita e a linha.
#[derive(Clone, PartialEq, Debug)]
pub struct Guardado { pub monitor: String, pub col: i32, pub lin: i32 }

pub const TAMANHOS: [(u32, &str); 4] = [(48, "Pequenos"), (64, "Médios"), (80, "Grandes"), (104, "Enormes")];

#[derive(Clone, PartialEq, Debug)]
pub struct Ajustes { pub ligada: bool, pub pilhas: bool, pub tamanho: u32, pub ordem: Ordem, pub lugares: HashMap<String, Guardado> }
impl Default for Ajustes { fn default() -> Self { Ajustes { ligada: false, pilhas: false, tamanho: 64, ordem: Ordem::Nome, lugares: HashMap::new() } } }

impl Ajustes {
    pub fn texto(&self) -> String {
        let app = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
        // O programa e se esta ligada vao para o MacBar.
        let mut s = format!("programa={app}\nligada={}\npilhas={}\ntamanho={}\nordem={}\n", self.ligada as u8, self.pilhas as u8, self.tamanho, self.ordem as u8);
        let mut v: Vec<_> = self.lugares.iter().collect();
        v.sort_by(|a, b| a.0.cmp(b.0));
        for (k, g) in v { s += &format!("lugar={}|{}|{}|{k}\n", g.col, g.lin, g.monitor); }
        s
    }
    /// Linha que nao se entende fica no valor padrao.
    pub fn ler(t: &str) -> Ajustes {
        let mut a = Ajustes::default();
        for (k, v) in t.lines().filter_map(|l| l.split_once('=')) {
            match k {
                "ligada" => a.ligada = v == "1",
                "pilhas" => a.pilhas = v == "1",
                "tamanho" => if let Some(n) = v.parse().ok().filter(|n| TAMANHOS.iter().any(|t| t.0 == *n)) { a.tamanho = n; },
                "ordem" => a.ordem = Ordem::de(v.parse().unwrap_or(0)),
                "lugar" => {
                    let p: Vec<&str> = v.splitn(4, '|').collect();
                    if let [c, l, m, k] = p[..] { if let (Ok(col), Ok(lin)) = (c.parse(), l.parse()) { if col >= 0 && lin >= 0 { a.lugares.insert(k.into(), Guardado { monitor: m.into(), col, lin }); } } }
                }
                _ => {}
            }
        }
        a
    }
    pub fn pasta() -> PathBuf { if TESTE.load(SeqCst) { std::env::temp_dir().join("MacDesk-teste") } else { PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("MacDesk") } }
    pub fn abrir() -> Ajustes { Ajustes::ler(&std::fs::read_to_string(Self::pasta().join("area.txt")).unwrap_or_default()) }
    /// Escreve ao lado e troca: uma queda no meio nao perde os lugares.
    pub fn guardar(&self) {
        let p = Self::pasta();
        let _ = std::fs::create_dir_all(&p);
        if std::fs::write(p.join("area.novo"), self.texto()).is_ok() { let _ = std::fs::rename(p.join("area.novo"), p.join("area.txt")); }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn resposta_do_inicio() { assert_eq!(["1", "0\n", "", "x"].map(de_resposta), [Some(true), Some(false), None, None]); }
    #[test] fn vao_e_voltam() {
        let mut a = Ajustes { ligada: true, pilhas: true, tamanho: 80, ordem: Ordem::Data, ..Default::default() };
        a.lugares.insert(r"c:\a = b.txt".into(), Guardado { monitor: r"\\?\DISPLAY#X#{1}".into(), col: 3, lin: 9 });
        assert_eq!(Ajustes::ler(&a.texto()), a);
        assert_eq!(Ajustes::ler("lixo\ntamanho=7\nlugar=1|x|m|k\nlugar=-1|2|m|k\nlugar=1"), Ajustes::default());
    }
}
