//! O MacFiles: o explorador de arquivos, com as janelas numa linha so dele.
pub mod acoes; pub mod alheias; mod canal; pub mod dialogos; pub mod explorer; pub mod ligacao; pub mod ajustes; pub mod apertar; pub mod campo; pub mod escolher; pub mod espiar; pub mod figuras; pub mod guia; pub mod icones; pub mod inflar; pub mod janela; pub mod lista; pub mod lugares; pub mod opcoes; pub mod pasta; pub mod solto; pub mod zip;
use crate::ajustes::TESTE;
use crate::snap::peca::{self, Casa, E, Jan, Modo, Molde, Peca};
use crate::tela::Tela;
use std::sync::atomic::{AtomicIsize, Ordering::SeqCst};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CASA: Casa = Casa { classe: "MacFiles.Janela", icone: 6, claro: ajustes::claro, tema: ajustes::tema };
static APOIO: AtomicIsize = AtomicIsize::new(0);
pub fn apoio() -> isize { APOIO.load(SeqCst) }
/// De outra linha para a das janelas. Falso se o MacFiles ja fechou.
pub fn entregar(f: Box<dyn FnOnce() + Send>) -> bool { peca::entregar_a(apoio(), f) }
pub fn aberto() -> bool { apoio() != 0 }

/// O que se pede de fora: uma pasta, com um item escolhido nela ou nao, ou so ficar de prontidao.
#[derive(Clone, PartialEq, Debug)]
pub enum Pedido { Pasta(String, Option<String>), Fundo }
/// Um caminho vindo de fora: de uma pasta, de um arquivo dentro dela, ou vazio.
pub fn entender(c: &str) -> Pedido {
    let c = c.trim().trim_matches('"');
    // Quem escreve "C:\" entre aspas entrega a ultima aspa junto.
    if c.is_empty() || c == pasta::COMPUTADOR { return Pedido::Pasta(pasta::COMPUTADOR.into(), None); }
    let c = guia::acertar(c);
    if std::path::Path::new(&c).is_dir() || c.to_lowercase().ends_with(".zip") || c.starts_with("\\\\") { return Pedido::Pasta(c, None); }
    match pasta::acima(&c) { Some(p) if std::path::Path::new(&c).exists() => Pedido::Pasta(p, Some(c)), _ => Pedido::Pasta(c, None) }
}
fn atender(p: Pedido) { if let Pedido::Pasta(c, e) = p { janela::mostrar(&c, e); } }

/// No ensaio, so o que tiver este nome e trocado: uma pasta e o que ha nela, ou um programa.
pub static ENSAIO: std::sync::OnceLock<String> = std::sync::OnceLock::new();
fn pode_trocar() -> bool { !TESTE.load(SeqCst) || ENSAIO.get().is_some() }
fn no_ensaio(c: &str) -> bool { ENSAIO.get().is_none_or(|e| c.to_lowercase().starts_with(&e.to_lowercase())) }
/// Uma queda: nada de outro programa pode ficar invisivel.
pub fn socorro() { explorer::socorro(); dialogos::socorro(); }
struct Anfitria;
impl Peca for Anfitria { fn pintar(&mut self, _: &Tela, _: f32, _: f32) {} fn evento(&mut self, _: Jan, e: E) -> bool { if let E::Fechar = e { unsafe { PostQuitMessage(0); } return true; } false } }
/// O laco do modulo. Se ja estiver aberto, so entrega o pedido.
pub fn abrir(p: Pedido) {
    // Dois pedidos juntos: so o primeiro abre, o outro espera por ele.
    static ABRINDO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if ABRINDO.swap(true, SeqCst) { for _ in 0..300 { if aberto() { break; } std::thread::sleep(std::time::Duration::from_millis(10)); } entregar(Box::new(move || atender(p))); return; }
    lacar(p);
    ABRINDO.store(false, SeqCst);
}
fn lacar(p: Pedido) {
    unsafe {
        ajustes::abrir();
        let Ok(j) = peca::abrir(Molde { modo: Modo::Nada, oculta: false, titulo: "MacFiles Anfitria".into(), casa: CASA, ..Default::default() }, Anfitria) else { return };
        APOIO.store(j.0, SeqCst);
        figuras::ligar(entregar);
        // Antes da troca das janelas: dois ao mesmo tempo disputariam a mesma.
        if !TESTE.load(SeqCst) { canal::no_lugar_do_antigo(); }
        explorer::ligar(); dialogos::ligar();
        crate::casa::linha("files", acoes::limpar_passageiros);
        peca::adiar(move || atender(p));
        peca::drenar();
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); peca::drenar(); }
        explorer::desligar(); dialogos::desligar();
        APOIO.store(0, SeqCst);
        ajustes::guardar();
    }
}
/// De outro modulo: abre aqui a janela de escolher, por cima de uma janela dele. Abre o MacFiles se for preciso.
pub fn perguntar(dono: isize, r: windows::Win32::Foundation::RECT, k: f32, e: impl FnOnce() -> escolher::Escolha + Send + 'static, f: impl FnOnce(Vec<String>) + Send + 'static) {
    if !aberto() { crate::casa::linha("files", || abrir(Pedido::Fundo)); }
    crate::casco::em_outra_linha(move || {
        for _ in 0..300 { if aberto() { break; } std::thread::sleep(std::time::Duration::from_millis(10)); }
        let c = crate::casco::pasta_conhecida(&windows::Win32::UI::Shell::FOLDERID_Documents).unwrap_or(pasta::COMPUTADOR.into());
        entregar(Box::new(move || escolher::abrir_sobre(Jan(dono), r, k, &c, e(), f)));
    });
}
/// Uma janela fechou. Sem nenhuma, devolve a memoria e, se nao for para ficar de prontidao, sai.
pub fn fechou() {
    if !janela::todas().is_empty() || opcoes::aberta() { return; }
    figuras::soltar(); guia::esquecer_vistas();
    if TESTE.load(SeqCst) || !crate::casa::ligado("files") { unsafe { PostQuitMessage(0); } }
}
/// Fecha as janelas e sai, mesmo se for para ficar de prontidao.
pub fn encerrar() { for j in janela::todas() { j.fechar(); } unsafe { let _ = PostMessageW(Some(Jan(apoio()).h()), WM_CLOSE, Default::default(), Default::default()); } }
pub fn fechar() { if aberto() { entregar(Box::new(encerrar)); } }

pub fn fotos(destino: &str, claro: bool, k: f32) -> windows::core::Result<()> {
    let tom = if claro { "claro" } else { "escuro" };
    lista::fotos(destino, claro, k)?;
    janela::fotos(destino, claro, k, "C:\\Windows\\Web")?;
    espiar::fotos(destino, tom, k)?;
    opcoes::fotos(destino, tom, k)
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn entende_o_que_vem_de_fora() {
        assert_eq!(entender(""), Pedido::Pasta(pasta::COMPUTADOR.into(), None));
        assert_eq!(entender("C:\""), Pedido::Pasta("C:\\".into(), None));
        assert_eq!(entender("\"C:\\Windows\\\""), Pedido::Pasta("C:\\Windows".into(), None));
        assert_eq!(entender("C:\\Windows\\explorer.exe"), Pedido::Pasta("C:\\Windows".into(), Some("C:\\Windows\\explorer.exe".into())));
    }
}
