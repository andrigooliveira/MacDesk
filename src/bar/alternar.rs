//! O nosso Alt+Tab: as janelas abertas, ao vivo, da usada ha menos tempo para a mais antiga. Soltar o Alt escolhe.
use super::icones::{self, Icone};
use super::{CASA, ajustes, missao, previas, programas};
use crate::snap::peca::{self, E, Jan, Modo, Molde, Peca};
use crate::snap::tomada::{Monitor, alt, larg, sob_o_mouse};
use crate::tela::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

const DENTRO: f32 = 6.0; const VAO: f32 = 10.0; const TITULO: f32 = 32.0; const BEIRA: f32 = 14.0;
/// Um toque rapido troca de janela sem mostrar nada.
const ESPERA: usize = 1; const VIGIA: usize = 2;
#[derive(Clone)]
struct Uma { n: isize, titulo: String, sem: bool }
#[derive(Clone, Copy, PartialEq, Debug)]
struct Grade { colunas: usize, l: f32, cabem: usize }
thread_local! {
    static ABERTA: RefCell<Option<(Jan, Vec<isize>)>> = const { RefCell::new(None) };
    static LISTA: RefCell<Vec<Uma>> = const { RefCell::new(vec![]) };
    static QUAL: Cell<usize> = const { Cell::new(0) };
    static ICONES: RefCell<HashMap<isize, Arc<Icone>>> = RefCell::default();
}
fn alta(l: f32) -> f32 { TITULO + (l * 0.5625).round() + DENTRO }
/// Os cartoes maiores que couberem; com janelas demais, as mais antigas ficam de fora.
fn repartir(n: usize, w: f32, h: f32) -> Grade {
    let (w, h) = (w * 0.86 - 2.0 * BEIRA, h * 0.8 - 2.0 * BEIRA);
    let mut g = Grade { colunas: 1, l: 120.0, cabem: 1 };
    for l in [240.0f32, 216.0, 192.0, 168.0, 144.0, 120.0] {
        let colunas = (((w + VAO) / (l + 2.0 * DENTRO + VAO)) as usize).max(1);
        let filas = (((h + VAO) / (alta(l) + VAO)) as usize).max(1);
        g = Grade { colunas: colunas.min(n.max(1)), l, cabem: (colunas * filas).min(n) };
        if colunas * filas >= n { break; }
    }
    g
}
impl Grade {
    fn cartao(&self, i: usize) -> Area {
        let (x, y, l) = (i % self.colunas, i / self.colunas, self.l + 2.0 * DENTRO);
        // A ultima fileira fica no meio.
        let falta = if y == (self.cabem - 1) / self.colunas { self.colunas - ((self.cabem - 1) % self.colunas + 1) } else { 0 };
        area(BEIRA + x as f32 * (l + VAO) + falta as f32 * (l + VAO) / 2.0, BEIRA + y as f32 * (alta(self.l) + VAO), l, alta(self.l))
    }
    fn tamanho(&self) -> (f32, f32) { let f = self.cabem.div_ceil(self.colunas).max(1) as f32; (BEIRA * 2.0 + self.colunas as f32 * (self.l + 2.0 * DENTRO + VAO) - VAO, BEIRA * 2.0 + f * (alta(self.l) + VAO) - VAO) }
}
fn passo(de: usize, n: i32, total: usize) -> usize { (de as i32 + n).rem_euclid(total.max(1) as i32) as usize }

/// Abre, ou passa para a seguinte.
pub fn andar(n: i32) {
    if let Some(j) = ABERTA.with_borrow(|a| a.as_ref().map(|a| a.0)).filter(|j| j.viva()) { QUAL.set(passo(QUAL.get(), n, LISTA.with_borrow(|v| v.len()))); j.redesenhar(); return; }
    if missao::aberto() { return; }
    super::iniciar::fechar(); super::painel::fechar(); previas::fechar();
    let v = programas::abertas();
    if v.is_empty() { return; }
    let mon = sob_o_mouse();
    let g = repartir(v.len(), larg(mon.area) as f32 / mon.k, alt(mon.area) as f32 / mon.k);
    let v: Vec<Uma> = v.into_iter().take(g.cabem).map(|n| Uma { n, titulo: programas::titulo(n), sem: false }).collect();
    // Se a da frente nao e de um programa, como a area de trabalho, a primeira ja e uma troca.
    let nela = v[0].n == unsafe { GetForegroundWindow().0 as isize };
    QUAL.set(if nela || n < 0 { passo(0, n, v.len()) } else { 0 });
    let onde = lugar(&g, &mon);
    LISTA.set(v);
    let Ok(j) = peca::abrir(Molde { titulo: "MacBar Janelas".into(), onde, k: mon.k, modo: Modo::Placa, oculta: false, casa: CASA, ..Default::default() }, Troca { g, solto: 0 }) else { return };
    previas::redonda(j);
    ABERTA.set(Some((j, vec![])));
    j.tempo(ESPERA, 120); j.tempo(VIGIA, 100);
}
fn lugar(g: &Grade, m: &Monitor) -> RECT { let (w, h) = g.tamanho(); let (w, h) = ((w * m.k).ceil() as i32, (h * m.k).ceil() as i32); let (x, y) = ((m.area.left + m.area.right - w) / 2, (m.area.top + m.area.bottom - h) / 2); RECT { left: x, top: y, right: x + w, bottom: y + h } }
/// As imagens e os icones, e entao a janela aparece.
fn mostrar(g: Grade) {
    let Some(j) = ABERTA.with_borrow(|a| a.as_ref().map(|a| a.0)) else { return };
    let (v, k) = (LISTA.with_borrow(|v| v.clone()), j.k());
    for (i, u) in v.iter().enumerate() {
        let Some((q, w, a)) = previas::espelhar(j, u.n) else { LISTA.with_borrow_mut(|v| v[i].sem = true); continue };
        let c = g.cartao(i);
        let (o, parte) = previas::encaixar(w, a, g.l, (g.l * 0.5625).round());
        let (x, y) = (c.x + DENTRO + o.x, c.y + TITULO + o.y);
        previas::situar(q, RECT { left: (x * k).round() as i32, top: (y * k).round() as i32, right: ((x + o.w) * k).round() as i32, bottom: ((y + o.h) * k).round() as i32 }, Some(parte), 255);
        ABERTA.with_borrow_mut(|a| if let Some(a) = a { a.1.push(q); });
    }
    j.mostrar(false);
    crate::casco::em_outra_linha(move || for u in v { let c = programas::chave(u.n); if let Some(i) = icones::ler(&c, &programas::nome(&c), 96) { if !super::entregar(Box::new(move || if let Some(j) = ABERTA.with_borrow(|a| a.as_ref().map(|a| a.0)) { ICONES.with_borrow_mut(|v| v.insert(u.n, i)); j.redesenhar(); })) { return; } } });
}
pub fn fechar() { if let Some((j, e)) = ABERTA.take() { for e in e { previas::soltar(e); } j.fechar(); } LISTA.take(); ICONES.with_borrow_mut(|v| v.clear()); }
pub fn escolher() { let n = LISTA.with_borrow(|v| v.get(QUAL.get()).map(|u| u.n)); fechar(); if let Some(n) = n { programas::trazer(n); } }

struct Troca { g: Grade, /** Quantas vezes seguidas o Alt estava solto. */ solto: u32 }
impl Peca for Troca {
    fn pintar(&mut self, d: &Tela, w: f32, h: f32) {
        let t = ajustes::tema();
        let a = area(0.0, 0.0, w, h);
        if !super::vidro::fundo(d, a, 8.0, super::vidro::Papel::Previa) { d.cheio(a, 0.0, tinta(if ajustes::claro() { 0xFFEBEBEE } else { 0xFF252527 })); }
        LISTA.with_borrow(|v| for (i, u) in v.iter().enumerate() {
            let c = self.g.cartao(i);
            let este = i == QUAL.get();
            d.cheio(c, 9.0, if este { t.aberto } else { t.sobre });
            if este { d.contorno(c, 9.0, t.destaque, 3.0); }
            let q = ICONES.with_borrow(|v| v.get(&u.n).cloned());
            if let Some(q) = &q { icones::por(d, q, area(c.x + 9.0, c.y + 7.0, 18.0, 18.0), 1.0); if u.sem { icones::por(d, q, area(c.x + c.w / 2.0 - 26.0, c.y + TITULO + (c.h - TITULO) / 2.0 - 30.0, 52.0, 52.0), 1.0); } }
            d.texto(&u.titulo, area(c.x + 34.0, c.y, c.w - 42.0, TITULO), 12.0, este, Lado::Esq, t.texto);
        });
    }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Tempo(ESPERA) => { j.parar(ESPERA); let g = self.g; peca::adiar(move || mostrar(g)); }
            // O aviso de que o Alt foi solto pode se perder, como quando a janela da frente e de um administrador.
            E::Tempo(VIGIA) => { self.solto = if unsafe { GetAsyncKeyState(VK_MENU.0 as i32) } < 0 { 0 } else { self.solto + 1 }; if self.solto >= 3 { peca::adiar(escolher); } }
            E::Desce(x, y, _) => if let Some(i) = (0..self.g.cabem).find(|i| self.g.cartao(*i).tem(x, y)) { QUAL.set(i); peca::adiar(escolher); },
            _ => return false,
        }
        true
    }
}
/// Sem as miniaturas, que so o Windows desenha: no lugar delas fica o icone.
pub fn fotos(destino: &str, k: f32, tom: &str) -> windows::core::Result<()> {
    let g = repartir(5, 1100.0, 900.0);
    LISTA.set(["Documentos", "Uma janela de nome comprido que não cabe no cartão", "Conversa", "Projeto", "Música"].iter().enumerate().map(|(i, t)| Uma { n: i as isize, titulo: t.to_string(), sem: true }).collect());
    if let Some(i) = icones::ler(&programas::explorer(), "MacFiles", 96) { ICONES.with_borrow_mut(|v| for n in 0..5 { v.insert(n, i.clone()); }); }
    QUAL.set(1);
    let (w, h) = g.tamanho();
    peca::foto(&format!("{destino}\\alternar-{tom}.bmp"), &mut Troca { g, solto: 0 }, w, h, k, 0)?;
    LISTA.take(); ICONES.with_borrow_mut(|v| v.clear());
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn cabem_na_tela() {
        for n in 1..=80 {
            for (w, h) in [(2560.0, 1440.0), (1080.0, 2560.0), (1366.0, 768.0)] {
                let g = repartir(n, w, h);
                let (l, a) = g.tamanho();
                assert!(l <= w && a <= h && g.cabem >= 1 && g.cabem <= n, "{n} {g:?}");
                let v: Vec<Area> = (0..g.cabem).map(|i| g.cartao(i)).collect();
                for (i, c) in v.iter().enumerate() { assert!(c.x >= 0.0 && c.x + c.w <= l + 0.5 && c.y + c.h <= a + 0.5 && v[..i].iter().all(|b| !b.cruza(*c)), "{n} {i}"); }
            }
        }
        assert_eq!(repartir(3, 2560.0, 1440.0), Grade { colunas: 3, l: 240.0, cabem: 3 });
    }
    #[test] fn da_a_volta() { assert_eq!([passo(0, 1, 3), passo(2, 1, 3), passo(0, -1, 3), passo(0, 1, 1), passo(0, 1, 0)], [1, 0, 2, 0, 0]); }
}
