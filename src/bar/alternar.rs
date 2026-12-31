//! O nosso Alt+Tab: as janelas abertas, ao vivo, da usada ha menos tempo para a mais antiga. Soltar o Alt escolhe; Q, W, Delete, o X e o botao do meio fecham a janela marcada.
use super::icones::{self, Icone};
use super::{CASA, ajustes, missao, previas, programas};
use crate::snap::peca::{self, E, Jan, Modo, Molde, Peca};
use crate::snap::tomada::{Monitor, alt, larg, sob_o_mouse};
use crate::tela::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

const DENTRO: f32 = 6.0; const VAO: f32 = 10.0; const TITULO: f32 = 32.0; const BEIRA: f32 = 14.0;
/// Um toque rapido troca de janela sem mostrar nada.
const ESPERA: usize = 1; const VIGIA: usize = 2; const APRONTAR: usize = 3;
/// Passado isto, o programa nao fechou: deve estar perguntando algo.
const PACIENCIA: Duration = Duration::from_secs(3);
#[derive(Clone)]
struct Uma { n: isize, titulo: String, sem: bool, /** Pediram para fechar. */ saindo: Option<Instant> }
/// A imagem ao vivo de uma janela, e o tamanho dela.
#[derive(Clone, Copy)]
struct Viva { n: isize, e: isize, w: i32, a: i32 }
#[derive(Clone, Copy, PartialEq, Debug)]
struct Grade { colunas: usize, l: f32, cabem: usize }
thread_local! {
    static ABERTA: RefCell<Option<(Jan, Vec<Viva>)>> = const { RefCell::new(None) };
    static GRADE: Cell<(Grade, Option<Monitor>)> = const { Cell::new((Grade { colunas: 1, l: 120.0, cabem: 1 }, None)) };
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
    let v: Vec<Uma> = v.into_iter().take(g.cabem).map(|n| Uma { n, titulo: programas::titulo(n), sem: false, saindo: None }).collect();
    ICONES.with_borrow_mut(|q| q.retain(|n, _| crate::files::alheias::viva(*n)));
    // Se a da frente nao e de um programa, como a area de trabalho, a primeira ja e uma troca.
    let nela = v[0].n == unsafe { GetForegroundWindow().0 as isize };
    QUAL.set(if nela || n < 0 { passo(0, n, v.len()) } else { 0 });
    let onde = lugar(&g, &mon);
    LISTA.set(v);
    GRADE.set((g, Some(mon)));
    let Ok(j) = peca::abrir(Molde { titulo: "MacBar Janelas".into(), onde, k: mon.k, modo: Modo::Placa, leve: true, oculta: false, casa: CASA, ..Default::default() }, Troca { solto: 0, sobre: None }) else { return };
    previas::redonda(j);
    ABERTA.set(Some((j, vec![])));
    j.tempo(APRONTAR, 10); j.tempo(ESPERA, 120); j.tempo(VIGIA, 100);
}
fn lugar(g: &Grade, m: &Monitor) -> RECT { let (w, h) = g.tamanho(); let (w, h) = ((w * m.k).ceil() as i32, (h * m.k).ceil() as i32); let (x, y) = ((m.area.left + m.area.right - w) / 2, (m.area.top + m.area.bottom - h) / 2); RECT { left: x, top: y, right: x + w, bottom: y + h } }
/// As imagens e os icones, e entao a janela aparece.
fn mostrar() {
    let Some(j) = ABERTA.with_borrow(|a| a.as_ref().map(|a| a.0)) else { return };
    let (v, k) = (LISTA.with_borrow(|v| v.clone()), j.k());
    for (i, u) in v.iter().enumerate() {
        let Some((e, w, a)) = previas::espelhar(j, u.n) else { LISTA.with_borrow_mut(|v| v[i].sem = true); continue };
        ABERTA.with_borrow_mut(|b| if let Some(b) = b { b.1.push(Viva { n: u.n, e, w, a }); });
    }
    situar(k);
    // Desenhada antes de aparecer: as imagens o Windows poe na hora, e os nomes chegariam depois.
    j.pintar_ja();
    j.mostrar(false);
    crate::casco::em_outra_linha(move || for u in v { let c = programas::chave(u.n); if let Some(i) = icones::ler(&c, &programas::nome(&c), 96) { if !super::entregar(Box::new(move || if let Some(j) = ABERTA.with_borrow(|a| a.as_ref().map(|a| a.0)) { ICONES.with_borrow_mut(|v| v.insert(u.n, i)); j.redesenhar(); })) { return; } } });
}
/// Cada imagem no cartao da janela dela.
fn situar(k: f32) {
    let g = GRADE.get().0;
    let v = ABERTA.with_borrow(|a| a.as_ref().map(|a| a.1.clone())).unwrap_or_default();
    for q in v {
        let Some((i, saindo)) = LISTA.with_borrow(|v| v.iter().position(|u| u.n == q.n).map(|i| (i, v[i].saindo.is_some()))) else { continue };
        let c = g.cartao(i);
        let (o, parte) = previas::encaixar(q.w, q.a, g.l, (g.l * 0.5625).round());
        let (x, y) = (c.x + DENTRO + o.x, c.y + TITULO + o.y);
        previas::situar(q.e, RECT { left: (x * k).round() as i32, top: (y * k).round() as i32, right: ((x + o.w) * k).round() as i32, bottom: ((y + o.h) * k).round() as i32 }, Some(parte), if saindo { 90 } else { 255 });
    }
}
pub fn fechar() { if let Some((j, e)) = ABERTA.take() { for q in e { previas::soltar(q.e); } j.fechar(); } LISTA.take(); }
/// Pede para a janela marcada fechar, e a lista continua.
pub fn encerrar() { if let Some(n) = LISTA.with_borrow(|v| v.get(QUAL.get()).map(|u| u.n)) { encerrar_esta(n); } }
fn encerrar_esta(n: isize) {
    let Some(j) = ABERTA.with_borrow(|a| a.as_ref().map(|a| a.0)) else { return };
    let novo = LISTA.with_borrow_mut(|v| v.iter_mut().find(|u| u.n == n && u.saindo.is_none()).map(|u| u.saindo = Some(Instant::now())).is_some());
    if novo { programas::encerrar(n); situar(j.k()); j.redesenhar(); }
}
/// Qual fica marcada quando as de `foram` saem: a mesma, ou a que tomou o lugar dela.
fn marcada(qual: usize, foram: &[usize], total: usize) -> usize { (qual - foram.iter().filter(|i| **i < qual).count()).min((total - foram.len()).saturating_sub(1)) }
/// Tira as que ja fecharam e junta os cartoes. Quem ficou perguntando algo volta ao normal.
fn conferir() {
    let Some(j) = ABERTA.with_borrow(|a| a.as_ref().map(|a| a.0)) else { return };
    // Fechar para muitos programas e so se esconder perto do relogio.
    let foram: Vec<usize> = LISTA.with_borrow(|v| v.iter().enumerate().filter(|(_, u)| !crate::files::alheias::viva(u.n) || u.saindo.is_some() && !programas::e_programa(u.n)).map(|x| x.0).collect());
    let cansou = LISTA.with_borrow_mut(|v| v.iter_mut().filter(|u| u.saindo.is_some_and(|q| q.elapsed() > PACIENCIA)).map(|u| u.saindo = None).count()) > 0;
    if foram.is_empty() { if cansou { situar(j.k()); j.redesenhar(); } return; }
    let total = LISTA.with_borrow(|v| v.len());
    QUAL.set(marcada(QUAL.get(), &foram, total));
    LISTA.with_borrow_mut(|v| for i in foram.iter().rev() { v.remove(*i); });
    let ficam: Vec<isize> = LISTA.with_borrow(|v| v.iter().map(|u| u.n).collect());
    if ficam.is_empty() { return fechar(); }
    ABERTA.with_borrow_mut(|a| if let Some(a) = a { a.1.retain(|q| { let fica = ficam.contains(&q.n); if !fica { previas::soltar(q.e); } fica }); });
    let Some(mon) = GRADE.get().1 else { return };
    let g = repartir(ficam.len(), larg(mon.area) as f32 / mon.k, alt(mon.area) as f32 / mon.k);
    GRADE.set((g, Some(mon)));
    j.por(lugar(&g, &mon));
    situar(j.k());
}
pub fn escolher() { let n = LISTA.with_borrow(|v| v.get(QUAL.get()).map(|u| u.n)); fechar(); if let Some(n) = n { programas::trazer(n); } }

fn no_x(c: Area) -> Area { area(c.x + c.w - 28.0, c.y + 4.0, 24.0, 24.0) }
/// O cartao neste ponto, e se e no X dele.
fn em(x: f32, y: f32) -> Option<(usize, bool)> { let g = GRADE.get().0; (0..g.cabem).find(|i| g.cartao(*i).tem(x, y)).map(|i| (i, no_x(g.cartao(i)).tem(x, y))) }
fn dela(i: usize) -> Option<isize> { LISTA.with_borrow(|v| v.get(i).map(|u| u.n)) }
struct Troca { /** Quantas vezes seguidas o Alt estava solto. */ solto: u32, /** O cartao sob o mouse, e se e no X. */ sobre: Option<(usize, bool)> }
impl Peca for Troca {
    fn pintar(&mut self, d: &Tela, w: f32, h: f32) {
        let t = ajustes::tema();
        let a = area(0.0, 0.0, w, h);
        if !super::vidro::fundo(d, a, 8.0, super::vidro::Papel::Previa) { d.cheio(a, 0.0, tinta(if ajustes::claro() { 0xFFEBEBEE } else { 0xFF252527 })); }
        LISTA.with_borrow(|v| for (i, u) in v.iter().enumerate() {
            let c = GRADE.get().0.cartao(i);
            let (este, x) = (i == QUAL.get(), self.sobre.filter(|s| s.0 == i));
            d.cheio(c, 9.0, if este { t.aberto } else { t.sobre });
            if este { d.contorno(c, 9.0, t.destaque, 3.0); }
            let q = ICONES.with_borrow(|v| v.get(&u.n).cloned());
            if let Some(q) = &q { icones::por(d, q, area(c.x + 9.0, c.y + 7.0, 18.0, 18.0), if u.saindo.is_some() { 0.4 } else { 1.0 }); if u.sem { icones::por(d, q, area(c.x + c.w / 2.0 - 26.0, c.y + TITULO + (c.h - TITULO) / 2.0 - 30.0, 52.0, 52.0), 1.0); } }
            d.texto(&u.titulo, area(c.x + 34.0, c.y, c.w - 66.0, TITULO), 12.0, este, Lado::Esq, if u.saindo.is_some() { t.fraco } else { t.texto });
            if este || x.is_some() {
                let (b, nele) = (no_x(c), x.is_some_and(|x| x.1));
                if nele { d.cheio(b, 12.0, tinta(0xFFD13438)); }
                d.simbolo("\u{E8BB}", b, 9.0, if nele { tinta(0xFFFFFFFF) } else { t.texto });
            }
        });
    }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            // Criar a placa de desenho leva dezenas de milissegundos: enquanto se espera, ja fica feito.
            E::Tempo(APRONTAR) => { j.parar(APRONTAR); peca::adiar(move || if j.viva() { j.pintar_ja(); }); }
            E::Tempo(ESPERA) => { j.parar(ESPERA); peca::adiar(mostrar); }
            E::Move(x, y) => { let s = em(x, y); if std::mem::replace(&mut self.sobre, s) != s { j.redesenhar(); } }
            E::Saiu => if self.sobre.take().is_some() { j.redesenhar(); },
            // O aviso de que o Alt foi solto pode se perder, como quando a janela da frente e de um administrador.
            E::Tempo(VIGIA) => { self.solto = if unsafe { GetAsyncKeyState(VK_MENU.0 as i32) } < 0 { 0 } else { self.solto + 1 }; if self.solto >= 3 { peca::adiar(escolher); } else { peca::adiar(conferir); } }
            E::Desce(x, y, _) => match em(x, y) { Some((i, true)) => if let Some(n) = dela(i) { peca::adiar(move || encerrar_esta(n)); }, Some((i, false)) => { QUAL.set(i); peca::adiar(escolher); } None => {} },
            E::Meio(x, y) => if let Some(n) = em(x, y).and_then(|x| dela(x.0)) { peca::adiar(move || encerrar_esta(n)); },
            _ => return false,
        }
        true
    }
}
/// Sem as miniaturas, que so o Windows desenha: no lugar delas fica o icone.
pub fn fotos(destino: &str, k: f32, tom: &str) -> windows::core::Result<()> {
    let g = repartir(5, 1100.0, 900.0);
    LISTA.set(["Documentos", "Uma janela de nome comprido que não cabe no cartão", "Conversa", "Projeto", "Música"].iter().enumerate().map(|(i, t)| Uma { n: i as isize, titulo: t.to_string(), sem: true, saindo: (i == 3).then(Instant::now) }).collect());
    if let Some(i) = icones::ler(&programas::explorer(), "MacFiles", 96) { ICONES.with_borrow_mut(|v| for n in 0..5 { v.insert(n, i.clone()); }); }
    QUAL.set(1);
    GRADE.set((g, None));
    let (w, h) = g.tamanho();
    peca::foto(&format!("{destino}\\alternar-{tom}.bmp"), &mut Troca { solto: 0, sobre: Some((2, true)) }, w, h, k, 0)?;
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
    #[test] fn a_marcada_depois_de_fechar() {
        // A do meio, a ultima, uma antes da marcada, e todas.
        assert_eq!([marcada(1, &[1], 4), marcada(3, &[3], 4), marcada(2, &[0], 4), marcada(1, &[0, 1], 2), marcada(0, &[2], 3)], [1, 2, 1, 0, 0]);
    }
    /// Quanto custa o primeiro desenho, que agora acontece antes de a janela aparecer. Nada aparece na tela.
    #[test] #[ignore] fn tempo_do_primeiro_desenho() {
        LISTA.set((0..6).map(|n| Uma { n, titulo: format!("Janela {n}"), sem: true, saindo: None }).collect());
        let g = repartir(6, 2560.0, 1440.0); GRADE.set((g, None));
        let (w, h) = g.tamanho();
        let j = peca::abrir(Molde { onde: RECT { left: 0, top: 0, right: w as i32, bottom: h as i32 }, k: 1.0, modo: Modo::Placa, leve: true, casa: CASA, ..Default::default() }, Troca { solto: 0, sobre: None }).unwrap();
        for v in ["primeiro", "segundo"] { let q = Instant::now(); j.pintar_ja(); println!("{v}: {:?}", q.elapsed()); }
        j.fechar(); peca::drenar();
    }
    #[test] fn da_a_volta() { assert_eq!([passo(0, 1, 3), passo(2, 1, 3), passo(0, -1, 3), passo(0, 1, 1), passo(0, 1, 0)], [1, 0, 2, 0, 0]); }
}
