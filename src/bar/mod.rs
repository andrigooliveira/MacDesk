//! O MacBar: a dock e a barra do topo, com as janelas numa linha so dele.
pub mod ajustes; pub mod alternar; pub mod areas; pub mod atalhos; pub mod avisos; pub mod baixar; pub mod bandeja; pub mod banner; pub mod busca; pub mod colar; pub mod copia; pub mod desenhos; pub mod ditado; pub mod dock; mod encaixe; pub mod emojis; pub mod estado; pub mod rapido; pub mod faixa; pub mod genio; mod genio_placa; pub mod icones; pub mod iniciar; pub mod letreiro; pub mod lixeira; pub mod microfone; pub mod missao; pub mod nomes; pub mod opcoes; pub mod original; pub mod painel; pub mod pilha; pub mod previas; pub mod programas; pub mod redes; pub mod sair; pub mod som; pub mod tecla; pub mod timer; pub mod topo; pub mod trocar; pub mod vidro;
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
impl Peca for Anfitria { fn pintar(&mut self, _: &Tela, _: f32, _: f32) {} fn evento(&mut self, _: Jan, e: E) -> bool { match e { E::Fechar => unsafe { PostQuitMessage(0) }, E::Tempo(1) => vidro::olhar(), _ => return false } true } }
/// O relogio do vidro, ligado so enquanto ha algum a vista.
pub fn pulsar(sim: bool) { let j = Jan(APOIO.load(SeqCst)); if j.0 != 0 { if sim { j.tempo(1, vidro::TEMPO); } else { j.parar(1); } } }
/// O laco do modulo.
pub fn abrir() {
    if aberto() { return; }
    unsafe {
        ajustes::abrir();
        let Ok(a) = peca::abrir(Molde { modo: Modo::Nada, oculta: false, titulo: "MacBar Anfitria".into(), casa: CASA, ..Default::default() }, Anfitria) else { return };
        APOIO.store(a.0, SeqCst);
        let d = [topo::abrir(), dock::abrir()];
        // No ensaio, so com `MACDESK_TECLAS`.
        tecla::ligar();
        if !crate::ajustes::TESTE.load(SeqCst) || std::env::var_os("MACDESK_GENIO").is_some() { genio::ligar(); }
        if !crate::ajustes::TESTE.load(SeqCst) { areas::sobraram(); }
        original::ligar();
        banner::ligar();
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); peca::drenar(); }
        tecla::desligar();
        banner::desligar();
        areas::devolver();
        original::desligar();
        genio::desligar();
        for d in d.into_iter().flatten().chain(dock::outras()) { let _ = DestroyWindow(d.h()); }
        APOIO.store(0, SeqCst);
    }
}
pub fn fechar() { if aberto() { unsafe { let _ = PostMessageW(Some(Jan(APOIO.load(SeqCst)).h()), WM_CLOSE, Default::default(), Default::default()); } } }
/// O cartao de um painel: sombra, fundo e contorno.
pub fn fundo(d: &Tela, a: crate::tela::Area, raio: f32) { let c = ajustes::claro(); fundo_de(d, a, raio, c, crate::tela::tinta(if c { 0xFFEBEBEE } else { 0xFF252527 }), vidro::Papel::Painel); }
pub fn fundo_de(d: &Tela, a: crate::tela::Area, raio: f32, claro: bool, cor: crate::tela::Tinta, papel: vidro::Papel) {
    use crate::tela::{area, tinta};
    for i in 0..14 { let f = 18.0 - i as f32 * 1.3; d.cheio(area(a.x - f, a.y - f + 6.0, a.w + f * 2.0, a.h + f * 2.0 - 4.0), raio + f, tinta(if claro { 0x04000000 } else { 0x08000000 })); }
    if vidro::fundo(d, a, raio, papel) { return; }
    d.cheio(a, raio, cor);
    d.contorno(a, raio, tinta(if claro { 0x30000000 } else { 0x48FFFFFF }), 1.0);
}
/// O iniciar do Windows, para quem desligou o nosso.
pub fn tecla_iniciar() { teclar(&[VK_LWIN]); }
pub fn com_win(t: VIRTUAL_KEY) { teclar(&[VK_LWIN, t]); }
/// Aperta em ordem e solta ao contrario.
fn teclar(v: &[VIRTUAL_KEY]) { tecla::mandar(&v.iter().map(|k| (*k, false)).chain(v.iter().rev().map(|k| (*k, true))).collect::<Vec<_>>()); }
/// Com os icones e os ajustes da pessoa, sem gravar nada.
pub fn fotos(destino: &str, claro: bool, k: f32) -> windows::core::Result<()> {
    ajustes::SO_LER.store(true, SeqCst);
    ajustes::abrir();
    let tema = || ajustes::mudar("Theme", crate::json::J::Txt(if claro { "Light" } else { "Dark" }.into()));
    tema();
    let _ = std::fs::create_dir_all(destino);
    let tom = if claro { "claro" } else { "escuro" };
    dock::fotos(destino, k, tom)?;
    genio::fotos(destino, tom)?;
    letreiro::fotos(destino, k, tom)?;
    sair::fotos(destino, k, tom)?;
    topo::fotos(destino, k, tom)?;
    // A barra le os ajustes de novo no fim das dela.
    tema();
    iniciar::fotos(destino, k, tom)?;
    missao::fotos(destino, k, tom)?;
    painel::fotos(destino, k, tom)?;
    pilha::fotos(destino, k, tom)?;
    opcoes::fotos(destino, k, tom)?;
    trocar::fotos(destino, k, tom)?;
    alternar::fotos(destino, k, tom)?;
    colar::fotos(destino, k, tom)?;
    lixeira::fotos(destino, k, tom)?;
    emojis::fotos(destino, k, tom)?;
    rapido::fotos(destino, tom)?;
    banner::fotos(destino, k, tom)?;
    previas::fotos(destino, k, tom, icones::ler(&programas::explorer(), "MacFiles", 96))
}
