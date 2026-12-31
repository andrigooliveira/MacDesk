//! O MacBar: a dock e a barra do topo, com as janelas numa linha so dele.
pub mod ajustes; pub mod desenhos; pub mod dock; pub mod icones; pub mod nomes; pub mod programas;
use crate::snap::peca::{self, Casa, E, Jan, Modo, Molde, Peca};
use crate::tela::Tela;
use std::sync::atomic::{AtomicIsize, Ordering::SeqCst};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CASA: Casa = Casa { classe: "MacBar.Janela", icone: 1, claro: ajustes::claro, tema: ajustes::tema };
static APOIO: AtomicIsize = AtomicIsize::new(0);
/// De outra linha para a das janelas. Falso se o MacBar ja fechou.
pub fn entregar(f: Box<dyn FnOnce() + Send>) -> bool { peca::entregar_a(APOIO.load(SeqCst), f) }
pub fn aberto() -> bool { APOIO.load(SeqCst) != 0 }
struct Anfitria;
impl Peca for Anfitria { fn pintar(&mut self, _: &Tela, _: f32, _: f32) {} fn evento(&mut self, _: Jan, e: E) -> bool { if let E::Fechar = e { unsafe { PostQuitMessage(0); } return true; } false } }
/// O laco do modulo.
pub fn abrir() {
    if aberto() { return; }
    unsafe {
        ajustes::abrir();
        let Ok(a) = peca::abrir(Molde { modo: Modo::Nada, oculta: false, titulo: "MacBar Anfitria".into(), casa: CASA, ..Default::default() }, Anfitria) else { return };
        APOIO.store(a.0, SeqCst);
        let d = dock::abrir();
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); peca::drenar(); }
        if let Some(d) = d { let _ = DestroyWindow(d.h()); }
        APOIO.store(0, SeqCst);
    }
}
pub fn fechar() { if aberto() { unsafe { let _ = PostMessageW(Some(Jan(APOIO.load(SeqCst)).h()), WM_CLOSE, Default::default(), Default::default()); } } }
/// Enquanto o nosso iniciar nao existe, abre o do Windows.
pub fn tecla_iniciar() {
    let t = |f| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_LWIN, dwFlags: f, ..Default::default() } } };
    unsafe { SendInput(&[t(KEYBD_EVENT_FLAGS(0)), t(KEYEVENTF_KEYUP)], size_of::<INPUT>() as i32); }
}
/// Com os icones e os ajustes da pessoa, sem gravar nada.
pub fn fotos(destino: &str, claro: bool, k: f32) -> windows::core::Result<()> {
    ajustes::SO_LER.store(true, SeqCst);
    ajustes::abrir();
    ajustes::mudar("Theme", crate::json::J::Txt(if claro { "Light" } else { "Dark" }.into()));
    let _ = std::fs::create_dir_all(destino);
    dock::fotos(destino, k, if claro { "claro" } else { "escuro" })
}
