//! As janelas de um programa, ao vivo, em cartoes acima da dock. Parar o mouse em um deles abre a visao grande.
//! Quem desenha a janela dentro da outra e o proprio Windows, por cima de tudo: o titulo e o contorno ficam em volta.
use super::icones::{self, Icone};
use super::{CASA, ajustes, programas};
use crate::files::alheias::h;
use crate::snap::peca::{self, Botoes, E, Jan, Modo, Molde, Peca};
use crate::snap::tomada::{Monitor, larg};
use crate::tela::*;
use std::cell::RefCell;
use std::sync::Arc;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;

const DENTRO: f32 = 6.0; const VAO: f32 = 8.0; const TITULO: f32 = 32.0; const MAIOR: f32 = 240.0; const MENOR: f32 = 130.0; const MARGEM: f32 = 12.0; const ESPERA: usize = 1;
struct Aberta { chave: String, janelas: Vec<isize>, j: Jan, area: RECT, espelhos: Vec<isize> }
struct Grande { de: isize, j: Jan, espelho: isize }
thread_local! { static ABERTA: RefCell<Option<Aberta>> = const { RefCell::new(None) }; static GRANDE: RefCell<Option<Grande>> = const { RefCell::new(None) }; }
pub fn dona() -> Option<String> { ABERTA.with_borrow(|a| a.as_ref().map(|a| a.chave.clone())) }
pub fn fechar() { fechar_grande(); if let Some(a) = ABERTA.take() { for e in a.espelhos { soltar(e); } a.j.fechar(); } }
/// O mouse esta na previa, ou no caminho entre ela e a dock?
pub fn segura(p: POINT, caminho: i32) -> bool { ABERTA.with_borrow(|a| a.as_ref().is_some_and(|a| p.x >= a.area.left - 8 && p.x < a.area.right + 8 && p.y >= a.area.top - 8 && p.y < a.area.bottom + caminho)) }

/// Liga uma janela a outra e diz a medida da imagem. Vale para as minimizadas: o Windows guarda a ultima imagem delas.
pub fn espelhar(em: Jan, de: isize) -> Option<(isize, i32, i32)> {
    unsafe {
        let e = DwmRegisterThumbnail(em.h(), h(de)).ok()?;
        let t = DwmQueryThumbnailSourceSize(e).unwrap_or_default();
        // Uma que ja abriu minimizada so tem a barrinha de titulo.
        if t.cx > 0 && t.cy > if programas::minimizada(de) { 48 } else { 0 } { return Some((e, t.cx, t.cy)); }
        soltar(e);
        None
    }
}
/// O pedaco da tela que a imagem de uma janela ocupa, e quantos pontos da imagem ha em cada ponto dele.
pub fn medir(n: isize, w: i32, a: i32, r: RECT) -> (RECT, f32, f32) {
    if (w, a) == (larg(r), r.bottom - r.top) { return (r, 1.0, 1.0); }
    // Em muitas janelas a imagem vem sem a borda invisivel de redimensionar.
    let q = programas::quadro(n);
    if w == larg(q) { return (q, 1.0, 1.0); }
    // Com dois monitores a area de trabalho diz ter o tamanho de um so, mas a imagem segue a janela.
    if ["Progman", "WorkerW", "MacDesk.Area"].contains(&crate::files::alheias::classe(n).as_str()) { return (r, 1.0, 1.0); }
    (r, w as f32 / larg(r).max(1) as f32, a as f32 / (r.bottom - r.top).max(1) as f32)
}
pub fn soltar(e: isize) { unsafe { let _ = DwmUnregisterThumbnail(e); } }
pub fn situar(e: isize, onde: RECT, parte: Option<RECT>, forca: u8) { let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_OPACITY | DWM_TNP_VISIBLE | if parte.is_some() { DWM_TNP_RECTSOURCE } else { 0 }, rcDestination: onde, rcSource: parte.unwrap_or_default(), opacity: forca, fVisible: true.into(), ..Default::default() }; unsafe { let _ = DwmUpdateThumbnailProperties(e, &p); } }
/// Onde a imagem fica no cartao e que pedaco dela aparece: de proporcao parecida, preenche cortando a sobra; bem diferente, cabe inteira.
pub fn encaixar(w: i32, a: i32, l: f32, c: f32) -> (Area, RECT) {
    let (wf, af) = (w as f32, a as f32);
    let (cabe, cobre) = ((l / wf).min(c / af), (l / wf).max(c / af));
    if cobre / cabe > 1.2 { return (area((l - wf * cabe) / 2.0, (c - af * cabe) / 2.0, wf * cabe, af * cabe), RECT { left: 0, top: 0, right: w, bottom: a }); }
    let (x, y) = (w.min((l / cobre).round() as i32), a.min((c / cobre).round() as i32));
    // Corta embaixo, nunca o topo.
    (area(0.0, 0.0, l, c), RECT { left: (w - x) / 2, top: 0, right: (w - x) / 2 + x, bottom: y })
}
/// Quantos cartoes cabem e a largura da imagem de cada um.
fn repartir(n: usize, livre: f32) -> (usize, f32) { let q = n.min((((livre + VAO) / (MENOR + 2.0 * DENTRO + VAO)) as usize).max(1)); (q, ((livre + VAO) / q as f32 - 2.0 * DENTRO - VAO).clamp(MENOR, MAIOR).floor()) }

#[derive(Clone, Copy, PartialEq)]
enum A { Janela(isize), Fechar(isize) }
struct Previa { v: Vec<(isize, String, bool)>, icone: Option<Arc<Icone>>, l: f32, b: Botoes<A>, mon: Monitor, topo: i32 }
impl Previa {
    fn alta(&self) -> f32 { TITULO + (self.l * 0.5625).round() + DENTRO }
    fn cartao(&self, i: usize) -> Area { area(DENTRO + i as f32 * (self.l + 2.0 * DENTRO + VAO), DENTRO, self.l + 2.0 * DENTRO, self.alta()) }
}
/// Mostra as janelas do programa com o centro em `x`, terminando em `base`, em pontos da tela. As mesmas janelas: nada se refaz.
pub fn abrir(chave: &str, mut janelas: Vec<isize>, icone: Option<Arc<Icone>>, mon: Monitor, x: i32, base: i32) {
    // Em ordem fixa, para nao trocarem de lugar quando uma ganha o foco.
    janelas.sort();
    if ABERTA.with_borrow(|a| a.as_ref().is_some_and(|a| a.chave == chave && a.janelas == janelas)) { return; }
    fechar();
    if janelas.is_empty() { return; }
    let k = mon.k;
    let livre = larg(mon.area) as f32 / k - 2.0 * MARGEM - 2.0 * DENTRO;
    let (n, l) = repartir(janelas.len(), livre);
    let mut p = Previa { v: janelas.iter().take(n).map(|n| (*n, programas::titulo(*n), false)).collect(), icone, l, b: Botoes::default(), mon, topo: 0 };
    let ultimo = p.cartao(n - 1);
    let (w, a) = (((ultimo.x + ultimo.w + DENTRO) * k).ceil() as i32, ((ultimo.y + ultimo.h + DENTRO) * k).ceil() as i32);
    let m = (MARGEM * k) as i32;
    let e = (x - w / 2).clamp(mon.area.left + m, (mon.area.right - m - w).max(mon.area.left + m));
    let onde = RECT { left: e, top: base - a, right: e + w, bottom: base };
    p.topo = onde.top;
    let Ok(j) = janela(p.v.iter().map(|v| v.0).collect(), onde, k, p, l) else { return };
    ABERTA.set(Some(Aberta { chave: chave.into(), janelas, j: j.0, area: onde, espelhos: j.1 }));
}
fn janela(v: Vec<isize>, onde: RECT, k: f32, mut p: Previa, l: f32) -> windows::core::Result<(Jan, Vec<isize>)> {
    // A miniatura precisa da janela, e o desenho precisa saber quem nao tem miniatura: uma janela vazia responde antes.
    let vazia = peca::abrir(Molde { modo: Modo::Nada, oculta: false, casa: CASA, ..Default::default() }, Nada)?;
    for (n, q) in v.iter().zip(&mut p.v) { match espelhar(vazia, *n) { Some((e, ..)) => soltar(e), None => q.2 = true } }
    vazia.fechar();
    let cartoes: Vec<Area> = (0..v.len()).map(|i| p.cartao(i)).collect();
    let j = peca::abrir(Molde { titulo: "MacBar Prévias".into(), onde, k, modo: Modo::Placa, leve: true, oculta: false, casa: CASA, ..Default::default() }, p)?;
    redonda(j);
    let mut e = vec![];
    for (n, c) in v.iter().zip(cartoes) {
        let Some((q, w, a)) = espelhar(j, *n) else { continue };
        let (o, parte) = encaixar(w, a, l, (l * 0.5625).round());
        let (x, y) = (c.x + DENTRO + o.x, c.y + TITULO + o.y);
        situar(q, RECT { left: (x * k).round() as i32, top: (y * k).round() as i32, right: ((x + o.w) * k).round() as i32, bottom: ((y + o.h) * k).round() as i32 }, Some(parte), 255);
        e.push(q);
    }
    j.mostrar(false);
    Ok((j, e))
}
struct Nada;
impl Peca for Nada { fn pintar(&mut self, _: &Tela, _: f32, _: f32) {} }
pub fn redonda(j: Jan) { crate::tela::sem_borda(j.h()); let v = DWMWCP_ROUND; unsafe { let _ = DwmSetWindowAttribute(j.h(), DWMWA_WINDOW_CORNER_PREFERENCE, &v as *const _ as *const _, 4); } }

fn fechar_grande() { if let Some(g) = GRANDE.take() { soltar(g.espelho); g.j.fechar(); } }
/// A janela inteira, sem passar do tamanho real, no espaco acima dos cartoes. Nao a traz para a frente.
fn abrir_grande(de: isize, mon: Monitor, base: i32) {
    if GRANDE.with_borrow(|g| g.as_ref().is_some_and(|g| g.de == de)) || dona().is_none() { return; }
    fechar_grande();
    let Ok(j) = peca::abrir(Molde { titulo: "MacBar Visão".into(), onde: RECT { left: mon.area.left, top: mon.area.top, right: mon.area.left + 1, bottom: mon.area.top + 1 }, k: mon.k, modo: Modo::Placa, leve: true, passa: true, oculta: false, casa: CASA, ..Default::default() }, Nada) else { return };
    let Some((e, w, a)) = espelhar(j, de) else { return j.fechar() };
    let r = grande(w, a, mon, base);
    situar(e, RECT { left: 0, top: 0, right: larg(r), bottom: r.bottom - r.top }, None, 255);
    redonda(j);
    unsafe { use windows::Win32::UI::WindowsAndMessaging::*; let _ = SetWindowPos(j.h(), None, r.left, r.top, larg(r), r.bottom - r.top, SWP_NOACTIVATE | SWP_NOZORDER); }
    GRANDE.set(Some(Grande { de, j, espelho: e }));
    j.mostrar(false);
}
fn grande(w: i32, a: i32, mon: Monitor, base: i32) -> RECT {
    let m = 16.0 * mon.k;
    let topo = mon.area.top as f32 + 28.0 * mon.k + m;
    let (lx, ly) = (larg(mon.area) as f32 - 2.0 * m, (base as f32 - m - topo).max(1.0));
    let f = (lx / w as f32).min(ly / a as f32).min(1.0);
    let (l, c) = (((w as f32 * f) as i32).max(1), ((a as f32 * f) as i32).max(1));
    let (x, y) = (mon.area.left + (larg(mon.area) - l) / 2, (topo + (ly - c as f32) / 2.0) as i32);
    RECT { left: x, top: y, right: x + l, bottom: y + c }
}
impl Peca for Previa {
    fn pintar(&mut self, d: &Tela, w: f32, h: f32) {
        let t = ajustes::tema();
        let a = area(0.0, 0.0, w, h);
        if !super::vidro::fundo(d, a, 8.0, super::vidro::Papel::Previa) { d.cheio(a, 0.0, tinta(if ajustes::claro() { 0xFFEBEBEE } else { 0xFF252527 })); }
        let mut b = vec![];
        for (i, (n, titulo, sem)) in self.v.iter().enumerate() {
            let c = self.cartao(i);
            let sobre = matches!(self.b.sobre, Some(A::Janela(x) | A::Fechar(x)) if x == *n);
            d.cheio(c, 9.0, if sobre { t.aberto } else { t.sobre });
            if sobre { d.contorno(c, 9.0, t.destaque, 2.0); }
            if let Some(q) = &self.icone { icones::por(d, q, area(c.x + 9.0, c.y + 7.0, 18.0, 18.0), 1.0); if *sem { icones::por(d, q, area(c.x + c.w / 2.0 - 26.0, c.y + TITULO + (c.h - TITULO) / 2.0 - 30.0, 52.0, 52.0), 1.0); } }
            d.texto(titulo, area(c.x + 34.0, c.y, c.w - 66.0, TITULO), 12.0, false, Lado::Esq, t.texto);
            let x = area(c.x + c.w - 28.0, c.y + 4.0, 24.0, 24.0);
            if self.b.sobre == Some(A::Fechar(*n)) { d.cheio(x, 12.0, tinta(0xFFD13438)); }
            d.simbolo("\u{E8BB}", x, 9.0, if self.b.sobre == Some(A::Fechar(*n)) { tinta(0xFFFFFFFF) } else { t.texto });
            b.push((c, A::Janela(*n), "")); b.push((x, A::Fechar(*n), ""));
        }
        self.b.v = b;
    }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Move(x, y) => if self.b.mover(x, y) {
                j.redesenhar();
                if let Some(A::Janela(n)) = self.b.sobre.filter(|_| ajustes::sim("WindowPeek")) {
                    let espera = ajustes::num("PeekDelay") as u32;
                    // Com uma aberta, passar para a vizinha troca na hora.
                    if espera == 0 || GRANDE.with_borrow(|g| g.is_some()) { let (m, t) = (self.mon, self.topo); peca::adiar(move || abrir_grande(n, m, t)); } else { j.tempo(ESPERA, espera); }
                } else { j.parar(ESPERA); }
            },
            E::Tempo(ESPERA) => { j.parar(ESPERA); if let Some(A::Janela(n)) = self.b.sobre { let (m, t) = (self.mon, self.topo); peca::adiar(move || abrir_grande(n, m, t)); } }
            E::Saiu => { self.b.sair(); j.parar(ESPERA); peca::adiar(fechar_grande); j.redesenhar(); }
            E::Desce(x, y, _) => { self.b.descer(x, y); }
            E::Sobe(x, y) => match self.b.subir(x, y) { Some(A::Janela(n)) => peca::adiar(move || { fechar(); programas::trazer(n); }), Some(A::Fechar(n)) => programas::encerrar(n), None => {} },
            E::Meio(x, y) => if let Some(A::Janela(n) | A::Fechar(n)) = self.b.em(x, y) { programas::encerrar(n); },
            _ => return false,
        }
        true
    }
}
pub fn fotos(destino: &str, k: f32, tom: &str, icone: Option<Arc<Icone>>) -> windows::core::Result<()> {
    let r = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
    let mut p = Previa { v: vec![(1, "Projeto do site, versão final com todas as páginas".into(), true), (2, "Sem título".into(), true)], icone, l: 240.0, b: Botoes { sobre: Some(A::Fechar(2)), ..Default::default() }, mon: Monitor { h: 0, area: r, livre: r, k: 1.0 }, topo: 0 };
    let c = p.cartao(1);
    peca::foto(&format!("{destino}\\previas-{tom}.bmp"), &mut p, c.x + c.w + DENTRO, c.y + c.h + DENTRO, k, 0)
}
#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn a_imagem_no_cartao() {
        // Parecida: preenche, cortando so dos lados ou embaixo.
        let (a, p) = encaixar(1920, 1040, 240.0, 135.0);
        assert!(a.w == 240.0 && a.h == 135.0 && p.top == 0 && p.bottom == 1040 && p.left > 0);
        // Em pe: inteira e centrada.
        let (a, p) = encaixar(400, 900, 240.0, 135.0);
        assert!((a.h - 135.0).abs() < 0.01 && a.x > 80.0 && p.right == 400 && p.bottom == 900);
        assert_eq!(repartir(2, 1880.0), (2, 240.0));
        let (n, l) = repartir(40, 1880.0);
        assert!(n < 40 && l >= MENOR && n as f32 * (l + 2.0 * DENTRO + VAO) - VAO <= 1880.0);
    }
    #[test] fn a_visao_grande_cabe() {
        let r = RECT { left: 1920, top: 0, right: 3840, bottom: 1080 };
        let g = grande(1920, 1040, Monitor { h: 0, area: r, livre: r, k: 1.0 }, 800);
        assert!(g.left >= 1936 && g.right <= 3824 && g.top >= 44 && g.bottom <= 784, "{g:?}");
        let g = grande(300, 200, Monitor { h: 0, area: r, livre: r, k: 1.0 }, 800);
        assert_eq!((larg(g), g.bottom - g.top), (300, 200));
    }
}
