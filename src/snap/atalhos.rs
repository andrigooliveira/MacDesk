//! Os atalhos que valem no Windows inteiro. Sem gancho de teclado: o app so fica sabendo das teclas que registrou.
use super::ajustes::{por, txt};
use super::app::Jeito;
use super::peca::apoio;
use crate::ajustes::{TESTE, largo};
use crate::idioma::{tr, trf};
use crate::json::J;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use windows::Win32::Foundation::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

/// Nos ajustes fica gravado como "modificadores,tecla".
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Atalho { pub mods: u32, pub tecla: u32 }
pub const PRINT: Atalho = Atalho { mods: 0, tecla: 0x2C };
pub const TODOS: [(&str, Jeito); 8] = [("KeyArea", Jeito::Area), ("KeyWindow", Jeito::Janela), ("KeyScreen", Jeito::Tela), ("KeyBar", Jeito::Barra), ("KeyRecord", Jeito::Gravar), ("KeyText", Jeito::Texto), ("KeyScroll", Jeito::Rolar), ("KeyRepeat", Jeito::Repetir)];
const ID_PRINT: i32 = 9; const PROVA: i32 = 100;
// Os Ajustes leem de outra linha.
static RECUSADOS: Mutex<Vec<&'static str>> = Mutex::new(vec![]); static PARADOS: AtomicBool = AtomicBool::new(false);

impl Atalho {
    pub fn ler(t: &str) -> Atalho { t.split_once(',').and_then(|(m, k)| Some(Atalho { mods: m.parse().ok()?, tecla: k.parse().ok()? })).unwrap_or_default() }
    pub fn escrever(self) -> String { format!("{},{}", self.mods, self.tecla) }
    pub fn vazio(self) -> bool { self.tecla == 0 }
    /// Uma tecla de escrever sozinha pararia de funcionar em todos os programas. Valem F1 a F24, Pause, Print Screen, Scroll Lock, Menu e as de midia.
    pub fn seguro(self) -> bool { self.mods & 11 != 0 || matches!(self.tecla, 0x70..=0x87 | 0x13 | 0x2C | 0x91 | 0x5D | 0xA6..=0xB7) }
    fn registrar(self, id: i32) -> bool { !self.vazio() && self.seguro() && unsafe { RegisterHotKey(Some(HWND(apoio() as *mut _)), id, HOT_KEY_MODIFIERS(self.mods) | MOD_NOREPEAT, self.tecla).is_ok() } }
    pub fn nome(self) -> String {
        if self.vazio() { return tr("Nenhum").into(); }
        let mut t = String::new();
        for (b, n) in [(8, "Win+"), (2, "Ctrl+"), (1, "Alt+"), (4, "Shift+")] { if self.mods & b != 0 { t += n; } }
        t + &tecla(self.tecla)
    }
}
fn tecla(k: u32) -> String {
    match k { 0x20 => return tr("Espaço").into(), 0x13 => return "Pause".into(), 0x2C => return "PrtSc".into(), _ => {} }
    unsafe {
        // Pontuacao e acentos: o simbolo da tecla, porque o Windows chama algumas de "GRAVE". O bit alto so avisa que e um acento.
        if (0xBA..=0xE2).contains(&k) { if let Some(c) = char::from_u32(MapVirtualKeyW(k, MAPVK_VK_TO_CHAR) & 0xFFFF).filter(|c| *c > ' ') { return c.to_string(); } }
        let longe = matches!(k, 0x21..=0x2E | 0x5D | 0x6F);
        let mut b = [0u16; 64];
        let n = GetKeyNameTextW((MapVirtualKeyW(k, MAPVK_VK_TO_VSC) << 16) as i32 | if longe { 1 << 24 } else { 0 }, &mut b);
        if n > 0 { String::from_utf16_lossy(&b[..n as usize]) } else { trf("Tecla {0}", &[&k.to_string()]) }
    }
}
pub fn de(nome: &str) -> Atalho { Atalho::ler(&txt(nome)) }
/// O que aparece ao lado do jeito nos menus; vazio se nao ha atalho valendo.
pub fn texto(j: Jeito) -> String { TODOS.iter().find(|t| t.1 == j).filter(|t| !recusado(t.0)).map(|t| de(t.0)).filter(|a| !a.vazio()).map_or(String::new(), |a| a.nome()) }
pub fn recusado(nome: &str) -> bool { RECUSADOS.lock().unwrap().iter().any(|n| *n == nome) }
pub fn usado(a: Atalho) -> bool { a == PRINT && txt("KeyPrint") != "Off" || TODOS.iter().any(|t| de(t.0) == a) }
pub fn registrar() {
    if apoio() == 0 { return; }
    let h = Some(HWND(apoio() as *mut _));
    let mut r = vec![];
    // No ensaio, as teclas seguem com quem ja as tem.
    let vale = !PARADOS.load(SeqCst) && !TESTE.load(SeqCst);
    for (i, (n, _)) in TODOS.iter().enumerate() {
        unsafe { let _ = UnregisterHotKey(h, i as i32 + 1); }
        if vale && !de(n).vazio() && !de(n).registrar(i as i32 + 1) { r.push(*n); }
    }
    unsafe { let _ = UnregisterHotKey(h, ID_PRINT); }
    if vale && txt("KeyPrint") != "Off" && !PRINT.registrar(ID_PRINT) { r.push("KeyPrint"); }
    *RECUSADOS.lock().unwrap() = r;
}
/// Enquanto a pessoa escolhe um, senao o proprio atalho dispararia a captura.
pub fn pausar(sim: bool) { PARADOS.store(sim, SeqCst); registrar(); }
pub fn qual(id: usize) -> Option<Jeito> { if id == ID_PRINT as usize { return Some(match txt("KeyPrint").as_str() { "Bar" => Jeito::Barra, "Screen" => Jeito::Tela, _ => Jeito::Area }); } TODOS.get(id.checked_sub(1)?).map(|t| t.1) }
/// Guarda um novo. O erro e o que dizer a pessoa.
pub fn trocar(nome: &str, a: Atalho) -> Result<(), String> {
    if a == de(nome) { return Ok(()); }
    if !a.vazio() {
        if !a.seguro() { return Err(tr("Junte com Ctrl, Alt ou Win").into()); }
        if a == PRINT { tomar_print(true); }
        if usado(a) || !a.registrar(PROVA) { return Err(trf("{0} já está em uso", &[&a.nome()])); }
        unsafe { let _ = UnregisterHotKey(Some(HWND(apoio() as *mut _)), PROVA); }
    }
    por(nome, J::Txt(a.escrever()));
    Ok(())
}
/// A mesma chave que as Configuracoes do Windows mudam em Acessibilidade, Teclado: com ela ligada, a Ferramenta de Captura fica com a tecla.
pub fn tomar_print(nosso: bool) {
    if TESTE.load(SeqCst) { return; }
    unsafe {
        let v = (!nosso) as u32;
        let _ = RegSetKeyValueW(HKEY_CURRENT_USER, w!("Control Panel\\Keyboard"), w!("PrintScreenKeyForSnippingEnabled"), REG_DWORD.0, Some(&v as *const _ as *const _), 4);
        // Para o Windows reler sem precisar sair da conta.
        let _ = SendNotifyMessageW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(0));
    }
}

// ---- O Win+Shift+S ----

/* O Windows nao deixa registrar essa combinacao: ele abre o endereco "ms-screenclip", e quem atende e o programa padrao para ele.
   O MacSnap se oferece aqui, e so a pessoa pode escolhe-lo, nas Configuracoes. Os nomes sao os mesmos do app separado. */
const ID: &str = "MacSnap.Recorte";
pub fn recorte_nosso() -> bool {
    use windows::Win32::UI::Shell::*;
    unsafe { let mut b = [0u16; 260]; let mut n = 260; AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_PROGID, w!("ms-screenclip"), None, Some(windows::core::PWSTR(b.as_mut_ptr())), &mut n).is_ok() && crate::ajustes::de_largo(&b) == ID }
}
fn gravar(chave: &str, nome: &str, valor: &str) { let (c, n, v) = (largo(chave), largo(nome), largo(valor)); unsafe { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(c.as_ptr()), PCWSTR(n.as_ptr()), REG_SZ.0, Some(v.as_ptr() as *const _), v.len() as u32 * 2); } }
/// Poe este programa como o MacSnap que o Windows conhece. A escolha da pessoa nao muda.
pub fn oferecer() {
    if TESTE.load(SeqCst) { return; }
    let Ok(e) = std::env::current_exe() else { return };
    let (e, c, h) = (e.display(), format!("Software\\Classes\\{ID}"), "Software\\MacSnap\\Capabilities");
    gravar(&c, "", "MacSnap");
    gravar(&c, "URL Protocol", "");
    gravar(&format!("{c}\\DefaultIcon"), "", &format!("\"{e}\",-5"));
    // O endereco nao vem junto: qualquer pagina poderia escreve-lo.
    gravar(&format!("{c}\\shell\\open\\command"), "", &format!("\"{e}\" --recorte"));
    for (n, v) in [("ApplicationName", "MacSnap"), ("ApplicationDescription", "MacSnap"), ("ApplicationIcon", &format!("\"{e}\",-5"))] { gravar(h, n, v); }
    gravar(&format!("{h}\\URLAssociations"), "ms-screenclip", ID);
    gravar("Software\\RegisteredApplications", "MacSnap", h);
    unsafe { windows::Win32::UI::Shell::SHChangeNotify(windows::Win32::UI::Shell::SHCNE_ASSOCCHANGED, windows::Win32::UI::Shell::SHCNF_IDLIST, None, None); }
}
/// So a pessoa pode escolher: abre a pagina das Configuracoes onde se faz isso.
pub fn escolher_recorte() { if TESTE.load(SeqCst) { return; } oferecer(); crate::casco::abrir("ms-settings:defaultapps?registeredAppUser=MacSnap"); }
/// Se o Windows ja nos conhece por outro endereco, passa para este programa.
pub fn acertar_recorte() { if recorte_nosso() { oferecer(); } }

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn atalhos_vao_e_voltam() {
        for t in ["5,52", "0,19", "0,0"] { assert_eq!(Atalho::ler(t).escrever(), t); }
        assert_eq!(Atalho::ler("x"), Atalho::default());
        assert!(!Atalho { mods: 4, tecla: 65 }.seguro() && Atalho { mods: 0, tecla: 0x13 }.seguro() && Atalho { mods: 1, tecla: 65 }.seguro());
        assert_eq!(Atalho { mods: 7, tecla: 0x34 }.nome(), "Ctrl+Alt+Shift+4");
        assert_eq!(PRINT.nome(), "PrtSc");
    }
}
