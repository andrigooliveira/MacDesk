//! Uma plaqueta embaixo da tela, por cima de tudo e sem tirar o foco: em que area se esta, ou o que o ditado ouviu.
use super::{CASA, ajustes, dock};
use crate::snap::peca::{self, E, HALO, Jan, Molde, Peca};
use crate::snap::tomada::Monitor;
use crate::tela::*;
use std::cell::{Cell, RefCell};
use windows::Win32::Foundation::RECT;

const ALTO: f32 = 46.0; const FIM: usize = 1;
/// O simbolo e o texto.
type Dito = (&'static str, String);
thread_local! { static ABERTO: Cell<isize> = const { Cell::new(0) }; static DITO: RefCell<Dito> = const { RefCell::new(("", String::new())) }; static TOQUE: RefCell<Option<fn()>> = const { RefCell::new(None) }; }

/// `fica`: milissegundos ate sumir; zero para ficar ate `calar`. `toque`: o que um clique faz.
pub fn dizer(simbolo: &'static str, texto: &str, largo: f32, fica: u32, toque: Option<fn()>) {
    let Some(m) = dock::principal() else { return };
    DITO.set((simbolo, texto.to_string()));
    TOQUE.set(toque);
    let r = onde(&m, largo);
    let mut j = Jan(ABERTO.get());
    if !j.viva() || { let mut q = RECT::default(); unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::GetWindowRect(j.h(), &mut q); } q.right - q.left != r.right - r.left } {
        calar();
        let Ok(n) = peca::abrir(Molde { titulo: "MacBar Letreiro".into(), onde: r, k: m.k, oculta: false, casa: CASA, ..Default::default() }, Letreiro) else { return };
        ABERTO.set(n.0);
        j = n;
        j.mostrar(false);
    }
    j.redesenhar();
    if fica > 0 { j.tempo(FIM, fica); } else { j.parar(FIM); }
}
pub fn calar() { let j = Jan(ABERTO.take()); if j.viva() { j.fechar(); } }
fn onde(m: &Monitor, largo: f32) -> RECT {
    let p = |v: f32| (v * m.k).round() as i32;
    let (l, a) = (p(largo + HALO * 2.0), p(ALTO + HALO * 2.0));
    let (x, y) = ((m.livre.left + m.livre.right - l) / 2, m.livre.bottom - a - p(40.0 - HALO));
    RECT { left: x, top: y, right: x + l, bottom: y + a }
}
struct Letreiro;
impl Peca for Letreiro {
    fn pintar(&mut self, d: &Tela, w: f32, _: f32) {
        let t = ajustes::tema();
        let c = area(HALO, HALO, w - HALO * 2.0, ALTO);
        super::fundo(d, c, ALTO / 2.0);
        DITO.with_borrow(|(s, x)| { d.simbolo(s, area(c.x + 14.0, c.y, 24.0, ALTO), 17.0, t.texto); d.texto(x, area(c.x + 48.0, c.y + 13.0, c.w - 68.0, 20.0), 13.5, false, Lado::Esq, t.texto); });
    }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Tempo(FIM) => { j.parar(FIM); peca::adiar(calar); }
            E::Sobe(..) => if let Some(f) = TOQUE.with_borrow(|t| *t) { peca::adiar(f); },
            E::Tema => j.redesenhar(),
            _ => return false,
        }
        true
    }
}
pub fn fotos(destino: &str, k: f32, tom: &str) -> windows::core::Result<()> {
    for (n, s, x, l) in [("area", super::areas::FIGURA, "Área 2 de 3", 200.0), ("ditado", super::ditado::FIGURA, "a reunião ficou para as três da tarde", 460.0)] {
        DITO.set((s, x.into()));
        peca::foto(&format!("{destino}\\letreiro-{n}-{tom}.bmp"), &mut Letreiro, l + HALO * 2.0, ALTO + HALO * 2.0, k, if tom == "claro" { 0xFF9AA5B1 } else { 0xFF10202E })?;
    }
    Ok(())
}
