//! O MacBar: a dock e a barra do topo, com as janelas numa linha so dele.
pub mod ajustes; pub mod avisos; pub mod bandeja; pub mod desenhos; pub mod dock; pub mod estado; pub mod icones; pub mod nomes; pub mod painel; pub mod pilha; pub mod previas; pub mod programas; pub mod redes; pub mod som; pub mod topo;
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
        let d = [topo::abrir(), dock::abrir()];
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); peca::drenar(); }
        for d in d.into_iter().flatten() { let _ = DestroyWindow(d.h()); }
        APOIO.store(0, SeqCst);
    }
}
pub fn fechar() { if aberto() { unsafe { let _ = PostMessageW(Some(Jan(APOIO.load(SeqCst)).h()), WM_CLOSE, Default::default(), Default::default()); } } }
/// O cartao de um painel: sombra, fundo e contorno.
pub fn fundo(d: &Tela, a: crate::tela::Area, raio: f32) {
    use crate::tela::{area, tinta};
    let claro = ajustes::claro();
    for i in 0..14 { let f = 18.0 - i as f32 * 1.3; d.cheio(area(a.x - f, a.y - f + 6.0, a.w + f * 2.0, a.h + f * 2.0 - 4.0), raio + f, tinta(if claro { 0x04000000 } else { 0x08000000 })); }
    d.cheio(a, raio, tinta(if claro { 0xFFEBEBEE } else { 0xFF252527 }));
    d.contorno(a, raio, tinta(if claro { 0x30000000 } else { 0x48FFFFFF }), 1.0);
}
/// Enquanto o nosso iniciar nao existe, abre o do Windows.
pub fn tecla_iniciar() { teclar(&[VK_LWIN]); }
pub fn com_win(t: VIRTUAL_KEY) { teclar(&[VK_LWIN, t]); }
/// Aperta em ordem e solta ao contrario.
fn teclar(v: &[VIRTUAL_KEY]) {
    let t = |k: &VIRTUAL_KEY, f| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: *k, dwFlags: f, ..Default::default() } } };
    let todas: Vec<INPUT> = v.iter().map(|k| t(k, KEYBD_EVENT_FLAGS(0))).chain(v.iter().rev().map(|k| t(k, KEYEVENTF_KEYUP))).collect();
    unsafe { SendInput(&todas, size_of::<INPUT>() as i32); }
}
/// Com os icones e os ajustes da pessoa, sem gravar nada.
pub fn fotos(destino: &str, claro: bool, k: f32) -> windows::core::Result<()> {
    ajustes::SO_LER.store(true, SeqCst);
    ajustes::abrir();
    let tema = || ajustes::mudar("Theme", crate::json::J::Txt(if claro { "Light" } else { "Dark" }.into()));
    tema();
    let _ = std::fs::create_dir_all(destino);
    let tom = if claro { "claro" } else { "escuro" };
    dock::fotos(destino, k, tom)?;
    topo::fotos(destino, k, tom)?;
    // A barra le os ajustes de novo no fim das dela.
    tema();
    painel::fotos(destino, k, tom)?;
    pilha::fotos(destino, k, tom)?;
    previas::fotos(destino, k, tom, icones::ler(&programas::explorer(), "MacFiles", 96))
}
