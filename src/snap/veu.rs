//! A escolha na tela: ela congela, um veu cobre cada monitor e a pessoa aponta o que quer. Em um deles, a barra com todos os jeitos.
use super::ajustes::{self, num, por, sim, txt};
use super::icones::*;
use super::imagem::{Copia, Imagem, copiar};
use super::peca::*;
use super::tomada::{self, Aberta, Monitor, alt, larg, tem};
use crate::json::J;
use crate::menu::{Item, item, risco};
use crate::janela::Fazer;
use crate::tela::*;
use std::cell::RefCell;
use std::rc::Rc;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

/// Na ordem dos botoes da barra.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pega { Tela, Janela, Area, GravarTela, GravarArea, Rolar, Texto }
impl Pega {
    pub fn de_area(self) -> bool { matches!(self, Pega::Area | Pega::GravarArea | Pega::Rolar | Pega::Texto) }
    pub fn grava(self) -> bool { matches!(self, Pega::GravarTela | Pega::GravarArea) }
}
#[derive(Clone)]
pub struct Escolha { pub pega: Pega, pub mon: Monitor, pub area: RECT, pub janela: Option<Aberta>, pub foto: Rc<Imagem> }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Bot { Cancelar, Jeito(Pega), Opcoes, Vai }
struct Veu { mon: Monitor, foto: Rc<Imagem>, area: Option<Area>, jan: Jan }
type Fim = Box<dyn FnOnce(Option<Escolha>)>;
pub struct Sessao { pega: Pega, barra: bool, janelas: Vec<Aberta>, veus: Vec<Veu>, principal: usize,
    /// Em que monitor, e onde nele, em pontos.
    mouse: Option<(usize, f32, f32)>,
    /// De 0 a 7: alca; 8: mover; 9: nova.
    alca: Option<usize>, comeco: (f32, f32), antes: Option<Area>, espaco: bool, copiou: bool, menu: bool, bot: Botoes<Bot>, fim: Option<Fim> }
thread_local! { static ULTIMA: RefCell<Option<RECT>> = const { RefCell::new(None) }; }

/// As oito alcas: cima, meio e baixo, da esquerda para a direita.
pub fn alcas(r: Area) -> [(f32, f32); 8] { let (x, y, d, b) = (r.x + r.w / 2.0, r.y + r.h / 2.0, r.x + r.w, r.y + r.h); [(r.x, r.y), (x, r.y), (d, r.y), (r.x, y), (d, y), (r.x, b), (x, b), (d, b)] }
pub fn entre(a: (f32, f32), b: (f32, f32)) -> Area { area(a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs()) }
/// Puxa uma alca; passar do outro lado vira o retangulo.
pub fn esticar(r: Area, alca: usize, d: (f32, f32), menor: f32) -> Area {
    let (mut e, mut t, mut di, mut b) = (r.x, r.y, r.x + r.w, r.y + r.h);
    if [0, 3, 5].contains(&alca) { e += d.0; }
    if [2, 4, 7].contains(&alca) { di += d.0; }
    if alca <= 2 { t += d.1; }
    if (5..=7).contains(&alca) { b += d.1; }
    if (di - e).abs() < menor { if [0, 3, 5].contains(&alca) { e = di - menor; } else { di = e + menor; } }
    if (b - t).abs() < menor { if alca <= 2 { t = b - menor; } else { b = t + menor; } }
    entre((e, t), (di, b))
}
fn inteiro(r: Area) -> Area { let (x, y) = (r.x.round(), r.y.round()); area(x, y, (r.x + r.w).round() - x, (r.y + r.h).round() - y) }
fn dentro(r: Area, w: f32, h: f32) -> Area { inteiro(area(r.x.clamp(0.0, (w - r.w).max(0.0)), r.y.clamp(0.0, (h - r.h).max(0.0)), r.w, r.h)) }
fn comum(a: Area, w: f32, h: f32) -> Area { entre((a.x.max(0.0), a.y.max(0.0)), ((a.x + a.w).min(w), (a.y + a.h).min(h))) }
pub fn ponteiro_da_alca(a: usize) -> PCWSTR { match a { 0 | 7 => IDC_SIZENWSE, 2 | 5 => IDC_SIZENESW, 1 | 6 => IDC_SIZENS, 3 | 4 => IDC_SIZEWE, _ => IDC_SIZEALL } }

impl Sessao {
    fn nova(pega: Pega, barra: bool, telas: Vec<(Monitor, Rc<Imagem>)>, janelas: Vec<Aberta>, p: (i32, i32)) -> Sessao {
        let principal = telas.iter().position(|t| tem(t.0.area, p.0, p.1)).unwrap_or(0);
        let mouse = telas.get(principal).map(|t| (principal, (p.0 - t.0.area.left) as f32, (p.1 - t.0.area.top) as f32));
        let mut s = Sessao { pega, barra, janelas, veus: telas.into_iter().map(|(mon, foto)| Veu { mon, foto, area: None, jan: Jan(0) }).collect(), principal, mouse, alca: None, comeco: (0.0, 0.0), antes: None, espaco: false, copiou: false, menu: false, bot: Botoes::default(), fim: None };
        s.preparar();
        s
    }
    /// So a area de gravar fica na tela com alcas, ate a pessoa confirmar. As outras valem ao soltar o mouse.
    fn ajusta(&self) -> bool { self.barra && self.pega == Pega::GravarArea }
    fn medida(&self, i: usize) -> (f32, f32) { let r = self.veus[i].mon.area; (larg(r) as f32, alt(r) as f32) }
    fn com_area(&self, i: usize) -> Option<Area> { self.veus[i].area.filter(|a| a.w >= 3.0 && a.h >= 3.0) }
    /// A area de gravar ja comeca com a ultima selecao; as outras, sem nenhuma.
    fn preparar(&mut self) {
        for v in &mut self.veus { v.area = None; }
        if !self.ajusta() { return; }
        let u = ULTIMA.with_borrow(|u| *u);
        for (i, v) in self.veus.iter_mut().enumerate() {
            let m = v.mon.area;
            v.area = match u {
                Some(u) if tem(m, u.left, u.top) && u.right <= m.right && u.bottom <= m.bottom => Some(area((u.left - m.left) as f32, (u.top - m.top) as f32, larg(u) as f32, alt(u) as f32)),
                None if i == self.principal => { let (w, h) = (larg(m) as f32, alt(m) as f32); Some(inteiro(area(w * 0.25, h * 0.25, w * 0.5, h * 0.4))) }
                _ => None,
            };
        }
    }
    fn usar(&mut self, p: Pega) { let antes = self.ajusta(); self.pega = p; if antes != self.ajusta() || !p.de_area() { self.preparar(); } self.redesenhar(); }
    fn redesenhar(&self) { for v in &self.veus { v.jan.redesenhar(); } }
    fn na_barra(&self) -> bool { self.bot.sobre.is_some() || self.mouse.is_some_and(|(i, x, y)| i == self.principal && self.alca.is_none() && self.barra && { let k = self.veus[i].mon.k; let (w, h) = self.medida(i); barra_em(self.bot.v.last().map_or(0.0, |b| b.0.x + b.0.w + 13.0) - self.bot.v.first().map_or(0.0, |b| b.0.x - 10.0), w / k, h / k).tem(x / k, y / k) }) }
    fn sob_o_mouse(&self) -> Option<&Aberta> { let (i, x, y) = self.mouse?; let m = self.veus[i].mon.area; self.janelas.iter().find(|w| tem(w.area, m.left + x as i32, m.top + y as i32)) }
    fn pode(&self) -> bool { self.pega != Pega::Janela && (!self.pega.de_area() || (0..self.veus.len()).any(|i| self.com_area(i).is_some())) }
    /// O botao da barra: usa a selecao feita ou o monitor em que esta.
    fn confirmar(&mut self, i: usize) {
        if matches!(self.pega, Pega::Tela | Pega::GravarTela) { let v = &self.veus[i]; let e = Escolha { pega: self.pega, mon: v.mon, area: v.mon.area, janela: None, foto: v.foto.clone() }; return self.acabar(Some(e)); }
        if !self.pega.de_area() { return; }
        let Some((i, a)) = (0..self.veus.len()).find_map(|i| Some((i, self.com_area(i)?))) else { return };
        let v = &self.veus[i];
        let r = RECT { left: v.mon.area.left + a.x as i32, top: v.mon.area.top + a.y as i32, right: v.mon.area.left + (a.x + a.w) as i32, bottom: v.mon.area.top + (a.y + a.h) as i32 };
        ULTIMA.with_borrow_mut(|u| *u = Some(r));
        self.acabar(Some(Escolha { pega: self.pega, mon: v.mon, area: r, janela: None, foto: v.foto.clone() }));
    }
    pub fn acabar(&mut self, e: Option<Escolha>) {
        let Some(f) = self.fim.take() else { return };
        for v in &self.veus { v.jan.fechar(); }
        adiar(move || f(e));
    }
    /// A alca sob o mouse: so existe ao gravar uma area, quando a selecao fica na tela.
    fn alca_em(&self, i: usize, x: f32, y: f32) -> Option<usize> {
        if !self.ajusta() || self.alca == Some(9) { return None; }
        let (a, perto) = (self.com_area(i)?, 9.0 * self.veus[i].mon.k);
        alcas(a).iter().position(|p| (p.0 - x).abs() <= perto && (p.1 - y).abs() <= perto).or(a.tem(x, y).then_some(8))
    }
    fn apertar(&mut self, i: usize, x: f32, y: f32, dupla: bool) {
        self.mouse = Some((i, x, y));
        let v = &self.veus[i];
        if self.pega == Pega::Janela {
            if let Some(w) = self.sob_o_mouse().cloned() { let e = Escolha { pega: self.pega, mon: v.mon, area: w.area, janela: Some(w), foto: v.foto.clone() }; self.acabar(Some(e)); }
            return;
        }
        if !self.pega.de_area() { return self.confirmar(i); }
        if dupla && self.ajusta() && self.com_area(i).is_some_and(|a| a.tem(x, y)) { return self.confirmar(i); }
        self.alca = Some(self.alca_em(i, x, y).unwrap_or(9));
        (self.comeco, self.antes) = ((x, y), v.area);
        // So um monitor tem selecao por vez.
        if self.alca == Some(9) { for v in &mut self.veus { v.area = None; } }
        self.redesenhar();
    }
    fn puxar(&mut self, i: usize, x: f32, y: f32, shift: bool, alt: bool) {
        let (mx, my) = self.mouse.filter(|m| m.0 == i).map_or((0.0, 0.0), |m| (x - m.1, y - m.2));
        self.copiou &= mx == 0.0 && my == 0.0;
        self.mouse = Some((i, x, y));
        let (w, h) = self.medida(i);
        let d = (x - self.comeco.0, y - self.comeco.1);
        match self.alca {
            Some(9) if self.espaco => if let Some(a) = self.veus[i].area { self.comeco = (self.comeco.0 + mx, self.comeco.1 + my); self.veus[i].area = Some(dentro(area(a.x + mx, a.y + my, a.w, a.h), w, h)); },
            Some(9) => {
                let d = if shift { let l = d.0.abs().max(d.1.abs()); (if d.0 < 0.0 { -l } else { l }, if d.1 < 0.0 { -l } else { l }) } else { d };
                let (c, f) = (self.comeco, (self.comeco.0 + d.0, self.comeco.1 + d.1));
                self.veus[i].area = Some(inteiro(comum(entre(if alt { (c.0 - d.0, c.1 - d.1) } else { c }, f), w, h)));
            }
            Some(8) => if let Some(a) = self.antes { self.veus[i].area = Some(dentro(area(a.x + d.0, a.y + d.1, a.w, a.h), w, h)); },
            Some(q) => if let Some(a) = self.antes { self.veus[i].area = Some(inteiro(comum(esticar(a, q, d, 8.0), w, h))); },
            None => {}
        }
        self.redesenhar();
    }
    fn soltar(&mut self, i: usize) {
        let Some(q) = self.alca.take() else { return };
        self.espaco = false;
        // Foi so um clique.
        if q == 9 && self.com_area(i).is_none() { self.veus[i].area = if self.ajusta() { self.antes } else { None }; }
        else if q == 9 && !self.ajusta() { return self.confirmar(i); }
        self.redesenhar();
    }
    fn tecla(&mut self, i: usize, t: VIRTUAL_KEY, shift: bool) -> bool {
        let p = if shift { 10.0 } else { 1.0 };
        let d = match t { VK_LEFT => (-p, 0.0), VK_RIGHT => (p, 0.0), VK_UP => (0.0, -p), VK_DOWN => (0.0, p), _ => (0.0, 0.0) };
        match t {
            VK_ESCAPE => self.acabar(None),
            VK_RETURN => self.confirmar(i),
            VK_SPACE if self.alca == Some(9) => self.espaco = true,
            VK_SPACE if self.pega == Pega::Area => self.usar(Pega::Janela),
            VK_SPACE if self.pega == Pega::Janela => self.usar(Pega::Area),
            VK_C => if let Some((n, x, y)) = self.mouse { copiar(self.veus[n].jan.0, Copia::Texto(&self.cor(n, x, y))); self.copiou = true; self.redesenhar(); },
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN => {
                let (w, h) = self.medida(i);
                if let Some(a) = self.com_area(i).filter(|_| self.ajusta()) { self.veus[i].area = Some(dentro(area(a.x + d.0, a.y + d.1, a.w, a.h), w, h)); self.redesenhar(); }
                else if let Some((n, x, y)) = self.mouse { let m = self.veus[n].mon.area; unsafe { let _ = SetCursorPos(m.left + (x + d.0) as i32, m.top + (y + d.1) as i32); } }
            }
            VK_MENU | VK_F10 => {}
            _ => return false,
        }
        true
    }
    fn cor(&self, i: usize, x: f32, y: f32) -> String { let c = self.veus[i].foto.ponto(x as i32, y as i32); format!("#{:02X}{:02X}{:02X}", c.0, c.1, c.2) }
}

/// Onde a barra fica: embaixo, no meio.
fn barra_em(l: f32, w: f32, h: f32) -> Area { area(((w - l) / 2.0).round(), h - 86.0 - 62.0, l, 62.0) }
struct Pano { s: Rc<RefCell<Sessao>>, i: usize, foto: Option<ID2D1Bitmap>, fosco: Option<(Area, Option<ID2D1Bitmap>)> }
const BRANCO: Tinta = tinta(0xFFFFFFFF);
const ESCURO: Tinta = tinta(0xD81E1E20);
fn etiqueta(d: &Tela, t: &str, a: Area) { d.cheio(a, a.h / 2.0, ESCURO); d.texto(t, a, 12.0, true, Lado::Meio, BRANCO); }

impl Pano {
    fn lupa(&self, d: &Tela, s: &Sessao, x: f32, y: f32, w: f32, h: f32) {
        const TAM: f32 = 120.0; const CELAS: i32 = 15;
        let v = &s.veus[self.i];
        let k = v.mon.k;
        let (mx, my) = (x / k, y / k);
        let c = area(if mx + 22.0 + TAM > w { mx - 22.0 - TAM } else { mx + 22.0 }, if my + 22.0 + TAM + 34.0 > h { my - 22.0 - TAM - 34.0 } else { my + 22.0 }, TAM, TAM);
        let cela = TAM / CELAS as f32;
        let (px, py) = ((x as i32).min(v.foto.w as i32 - 1), (y as i32).min(v.foto.h as i32 - 1));
        no_circulo(d, c, || {
            d.cheio(c, 0.0, tinta(0xFF000000));
            // So as celas que existem na foto: perto da borda, o resto fica preto.
            for n in 0..CELAS { for m in 0..CELAS {
                let (a, b) = (px - CELAS / 2 + m, py - CELAS / 2 + n);
                if a < 0 || b < 0 || a >= v.foto.w as i32 || b >= v.foto.h as i32 { continue; }
                let q = v.foto.ponto(a, b);
                d.cheio(area(c.x + m as f32 * cela, c.y + n as f32 * cela, cela + 0.3, cela + 0.3), 0.0, tinta(0xFF000000 | (q.0 as u32) << 16 | (q.1 as u32) << 8 | q.2 as u32));
            } }
            for n in 1..CELAS { let f = n as f32 * cela; d.cheio(area(c.x + f - 0.25, c.y, 0.5, TAM), 0.0, tinta(0x28808080)); d.cheio(area(c.x, c.y + f - 0.25, TAM, 0.5), 0.0, tinta(0x28808080)); }
            let m = area(c.x + (CELAS / 2) as f32 * cela, c.y + (CELAS / 2) as f32 * cela, cela, cela);
            d.contorno(m.folga(1.25), 0.0, tinta(0xFF000000), 2.5);
            d.contorno(m.folga(0.6), 0.0, BRANCO, 1.25);
        });
        elipse(d, c, None, Some((tinta(0x80000000), 4.0)));
        elipse(d, c, None, Some((BRANCO, 2.0)));
        let cor = s.cor(self.i, x, y);
        let t = if s.copiou { format!("{cor} copiado") } else if v.area.is_none_or(|a| a.w < 3.0) { format!("{x:.0}, {y:.0}  {cor}") } else { cor.clone() };
        let l = d.medida(&t, 11.5, true) + 34.0;
        let e = area(c.x + (TAM - l) / 2.0, c.y + TAM + 8.0, l, 24.0);
        d.cheio(e, 12.0, ESCURO);
        d.bola(e.x + 14.0, e.y + 12.0, 6.0, BRANCO);
        d.bola(e.x + 14.0, e.y + 12.0, 5.0, tinta(ajustes::cor(&cor)));
        d.texto(&t, area(e.x + 24.0, e.y, e.w - 26.0, 24.0), 11.5, true, Lado::Esq, BRANCO);
    }
    fn barra(&mut self, d: &Tela, w: f32, h: f32) {
        let t = ajustes::tema();
        let mut s = self.s.borrow_mut();
        let vai = if s.pega.grava() { "Gravar" } else if s.pega == Pega::Texto { "Copiar" } else { "Capturar" };
        let (lo, lv) = (d.medida("Opções", 13.0, false).ceil() + 46.0, d.medida(vai, 13.0, false).ceil() + 32.0);
        const JEITOS: [(Pega, &str, &str); 7] = [(Pega::Tela, TELA, "Capturar a tela inteira"), (Pega::Janela, FOTO_JANELA, "Capturar uma janela"), (Pega::Area, AREA, "Capturar uma área"), (Pega::GravarTela, GRAVAR_TELA, "Gravar a tela inteira"), (Pega::GravarArea, GRAVAR_AREA, "Gravar uma área"), (Pega::Rolar, ROLAR, "Capturar com rolagem"), (Pega::Texto, LER, "Copiar o texto de uma área")];
        let b = barra_em(10.0 + 40.0 + 13.0 * 4.0 + 46.0 * 7.0 + 4.0 + lo + 8.0 + lv + 13.0, w, h);
        // O fundo fosco: a foto esta parada, entao basta borrar uma vez o pedaco de tras.
        if self.fosco.as_ref().is_none_or(|f| f.0 != b) {
            let k = s.veus[self.i].mon.k;
            let i = tem_vidro().then(|| { let r = s.veus[self.i].foto.recortar((b.x * k) as i32, (b.y * k) as i32, (b.w * k) as i32, (b.h * k) as i32).fosca(30.0 * k as f64); d.imagem(r.w, r.h, &r.p) }).flatten();
            self.fosco = Some((b, i));
        }
        for i in 0..14 { let f = 18.0 - i as f32 * 1.3; d.cheio(area(b.x - f, b.y - f + 6.0, b.w + f * 2.0, b.h + f * 2.0 - 4.0), 22.0 + f, tinta(0x08000000)); }
        match self.fosco.as_ref().and_then(|f| f.1.as_ref()) { Some(i) => { d.retrato(i, b, 22.0, 1.0); d.cheio(b, 22.0, Tinta { a: 0.72, ..t.menu }); } None => d.cheio(b, 22.0, t.menu) }
        d.contorno(b, 22.0, t.borda, 1.0);
        let mut v = vec![];
        let (mut x, y) = (b.x + 10.0, b.y + 10.0);
        let mut bota = |x: &mut f32, l: f32, b: Bot, dica: &'static str| { let a = area(*x, y, l, 42.0); *x += l; v.push((a, b, dica)); a };
        let risca = |x: &mut f32| { d.cheio(area(*x + 6.0, y + 7.0, 1.0, 28.0), 0.0, t.sobre); *x += 13.0; };
        let a = bota(&mut x, 40.0, Bot::Cancelar, "Cancelar");
        ferramenta(d, &t, a, FECHAR, 21.0, false, s.bot.sobre == Some(Bot::Cancelar));
        for (n, (p, icone, dica)) in JEITOS.into_iter().enumerate() {
            if [0, 3, 5].contains(&n) { risca(&mut x); }
            let a = bota(&mut x, 46.0, Bot::Jeito(p), dica);
            ferramenta(d, &t, area(a.x + 1.0, a.y, a.w - 2.0, a.h), icone, 27.0, s.pega == p, s.bot.sobre == Some(Bot::Jeito(p)));
        }
        risca(&mut x);
        x += 4.0;
        let a = bota(&mut x, lo, Bot::Opcoes, "");
        let a = area(a.x, a.y + 5.0, a.w, 32.0);
        d.cheio(a, 16.0, if s.bot.sobre == Some(Bot::Opcoes) || s.menu { t.aberto } else { t.sobre });
        d.texto("Opções", area(a.x + 15.0, a.y, a.w - 30.0, a.h), 13.0, false, Lado::Esq, t.texto);
        d.simbolo("\u{E70D}", area(a.x + a.w - 26.0, a.y + 1.0, 14.0, a.h), 9.0, t.fraco);
        x += 8.0;
        let pode = s.pode();
        let a = bota(&mut x, lv, Bot::Vai, "");
        pilula(d, &t, area(a.x, a.y + 5.0, a.w, 32.0), vai, Some(t.destaque), s.bot.sobre == Some(Bot::Vai), pode);
        s.bot.v = v;
    }
}
impl Peca for Pano {
    fn pintar(&mut self, d: &Tela, w: f32, h: f32) {
        let tudo = area(0.0, 0.0, w, h);
        if self.foto.is_none() { let s = self.s.borrow(); let f = &s.veus[self.i].foto; self.foto = d.imagem(f.w, f.h, &f.p); }
        if let Some(b) = &self.foto { let t = unsafe { b.GetSize() }; ampliado(d, b, area(0.0, 0.0, t.width, t.height), tudo); }
        let com_barra = {
            let s = self.s.borrow();
            let v = &s.veus[self.i];
            let k = v.mon.k;
            let destaque = ajustes::tema().destaque;
            let aqui = s.mouse.filter(|m| m.0 == self.i).map(|m| (m.1, m.2));
            let (na_barra, puxa) = (s.na_barra(), s.alca == Some(9));
            let (pw, ph) = s.medida(self.i);
            let (mut buraco, mut pinta, mut nome) = (None, false, String::new());
            if s.pega.de_area() { buraco = v.area.filter(|a| a.w > 0.0 && a.h > 0.0); if let Some(a) = s.com_area(self.i) { nome = format!("{:.0} × {:.0}", a.w, a.h); } }
            else if aqui.is_some() && !na_barra {
                pinta = true;
                if s.pega == Pega::Janela { match s.sob_o_mouse() { Some(w) => { let r = w.area; let m = v.mon.area; buraco = Some(comum(area((r.left - m.left) as f32, (r.top - m.top) as f32, larg(r) as f32, alt(r) as f32), pw, ph)); nome = w.titulo.clone(); } None => pinta = false } }
                else { buraco = Some(area(0.0, 0.0, pw, ph)); }
            }
            let sombra = Tinta { a: if s.barra || s.pega != Pega::Area || s.com_area(self.i).is_some() { 0.42 } else { 0.18 }, ..tinta(0xFF000000) };
            match buraco.map(|b| area(b.x / k, b.y / k, b.w / k, b.h / k)) {
                None => d.cheio(tudo, 0.0, sombra),
                Some(b) => {
                    for a in [area(0.0, 0.0, w, b.y), area(0.0, b.y + b.h, w, h - b.y - b.h), area(0.0, b.y, b.x, b.h), area(b.x + b.w, b.y, w - b.x - b.w, b.h)] { if a.w > 0.0 && a.h > 0.0 { d.cheio(a, 0.0, sombra); } }
                    let fino = 1.0 / k;
                    if pinta { d.cheio(b, 0.0, Tinta { a: 0.235, ..destaque }); d.contorno(b, 0.0, destaque, 3.0); }
                    else { d.contorno(b.folga(fino * 2.0), 0.0, tinta(0x70000000), fino); d.contorno(b.folga(fino), 0.0, BRANCO, fino); }
                    if s.ajusta() && !puxa && !pinta { for p in alcas(b) { d.bola(p.0, p.1, 5.75, tinta(0x60000000)); d.bola(p.0, p.1, 5.0, BRANCO); } }
                    if !nome.is_empty() {
                        let l = d.medida(&nome, 12.0, true).min(420.0) + 20.0;
                        // Embaixo da selecao; sem lugar, dentro dela. Em janela, no meio.
                        let y = if pinta { b.y + (b.h - 24.0) / 2.0 } else if b.y + b.h + 36.0 < h { b.y + b.h + 10.0 } else { b.y + b.h - 34.0 };
                        etiqueta(d, &nome, area((b.x + (b.w - l) / 2.0).clamp(4.0, (w - l - 4.0).max(4.0)), y, l, 24.0));
                    }
                }
            }
            if let Some((x, y)) = aqui.filter(|_| s.pega.de_area() && sim("Magnifier") && !na_barra && (puxa || !s.ajusta()) && !s.espaco) { self.lupa(d, &s, x, y, w, h); }
            // Enquanto se puxa, a selecao pode passar por baixo dela.
            s.barra && self.i == s.principal && !puxa
        };
        if com_barra { self.barra(d, w, h); }
    }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        let i = self.i;
        let ponto = |s: &Sessao, x: f32, y: f32| { let (w, h) = s.medida(i); let k = s.veus[i].mon.k; ((x * k).round().clamp(0.0, w), (y * k).round().clamp(0.0, h)) };
        let (_, shift, alt_) = teclas();
        if matches!(e, E::Placa) { (self.foto, self.fosco) = (None, None); return true; }
        // A pessoa foi para outro programa: sem o teclado, Esc nao funcionaria e o veu ficaria preso.
        // Vem antes da sessao: o Windows avisa do foco no meio de um clique em outro veu, com ela em uso.
        if matches!(e, E::Foco(false)) { j.tempo(1, 60); return true; }
        let Ok(mut s) = self.s.try_borrow_mut() else { return false };
        if s.fim.is_none() { return true; }
        match e {
            E::Move(x, y) => {
                let com = s.barra && i == s.principal && s.alca.is_none();
                if com { s.bot.mover(x, y); } else { s.bot.sair(); }
                let p = ponto(&s, x, y);
                s.puxar(i, p.0, p.1, shift, alt_);
            }
            E::Desce(x, y, dupla) => {
                if unsafe { GetForegroundWindow() } != j.h() { unsafe { let _ = SetForegroundWindow(j.h()); } }
                if s.barra && i == s.principal { if s.bot.descer(x, y).is_some() { return true; } if s.na_barra() { return true; } }
                let p = ponto(&s, x, y);
                s.apertar(i, p.0, p.1, dupla);
            }
            E::Sobe(x, y) => match s.bot.subir(x, y) {
                Some(Bot::Cancelar) => s.acabar(None),
                Some(Bot::Jeito(p)) => s.usar(p),
                Some(Bot::Vai) => if s.pode() { s.confirmar(i); },
                Some(Bot::Opcoes) => { s.menu = true; j.redesenhar(); let q = self.s.clone(); adiar(move || opcoes(q)); }
                None => s.soltar(i),
            },
            E::Direito(..) => if !s.na_barra() { s.acabar(None); },
            E::Saiu => { s.bot.sair(); if s.alca.is_none() { s.mouse = None; } s.redesenhar(); }
            E::Tecla(t) => return s.tecla(i, t, shift),
            E::Solta(VK_SPACE) => s.espaco = false,
            E::Tempo(1) => { j.parar(1); if !s.menu && !nossa_na_frente() { s.acabar(None); } }
            E::Fechar => s.acabar(None),
            _ => return false,
        }
        true
    }
    fn cursor(&self) -> PCWSTR {
        let Ok(s) = self.s.try_borrow() else { return IDC_CROSS };
        if s.na_barra() { return IDC_ARROW; }
        if !s.pega.de_area() { return IDC_HAND; }
        s.mouse.and_then(|(i, x, y)| s.alca.filter(|a| *a < 9).or_else(|| s.alca_em(i, x, y))).map_or(IDC_CROSS, ponteiro_da_alca)
    }
    fn dica(&self) -> Option<(String, Area)> { let s = self.s.try_borrow().ok()?; if s.menu { None } else { s.bot.dica() } }
}
fn nossa_na_frente() -> bool { unsafe { GetWindowThreadProcessId(GetForegroundWindow(), None) == GetCurrentThreadId() } }

pub fn cabeca(t: &str) -> Item { Item { inativo: true, ..item("", t, false, Fazer::Nada) } }
fn opcoes(s: Rc<RefCell<Sessao>>) {
    let grava = s.borrow().pega.grava();
    let i = |icone, t: &str, marcado, n| item(icone, t, marcado, Fazer::Escolha(n));
    let mut v = if grava {
        let gif = txt("Movie") == "Gif";
        vec![cabeca("Formato"), i(FILME, "Vídeo (MP4)", !gif, 1), i(FOTO, "GIF, sem som", gif, 2), risco(), cabeca("Som"), i(SOM, "Som do computador", sim("RecordSound"), 3), i(MICROFONE, "Microfone", sim("RecordMic"), 4), risco(), cabeca("Opções"), i(CURSOR, "Mostrar o cursor", sim("RecordCursor"), 5)]
    } else {
        let n = num("Delay") as u32;
        vec![cabeca("Temporizador"), i(RELOGIO, "Nenhum", n == 0, 10), i(TIMER, "3 segundos", n == 3, 13), i(TIMER, "5 segundos", n == 5, 15), i(TIMER, "10 segundos", n == 10, 20), risco(), cabeca("Opções"), i(COPIAR, "Copiar ao capturar", sim("AutoCopy"), 6), i(FOTO, "Mostrar a miniatura", sim("ShowCard"), 7), i(CURSOR, "Mostrar o cursor", sim("Cursor"), 8)]
    };
    v.extend([risco(), i(PASTA, "Guardar em…", false, 30), i(TECLADO, "Atalhos…", false, 31), i(AJUSTE, "Ajustes…", false, 32)]);
    let r = menu(v);
    let troca = |c: &str| por(c, J::Sim(!sim(c)));
    match r {
        Some(n @ (1 | 2)) => por("Movie", J::Txt(if n == 1 { "Mp4" } else { "Gif" }.into())),
        Some(3) => troca("RecordSound"), Some(4) => troca("RecordMic"), Some(5) => troca("RecordCursor"),
        Some(6) => troca("AutoCopy"), Some(7) => troca("ShowCard"), Some(8) => troca("Cursor"),
        Some(n @ 10..=20) => por("Delay", J::Num(n as f64 - 10.0)),
        // Os ajustes abririam atras do veu: a escolha termina antes.
        Some(n @ 30..=32) => { s.borrow_mut().acabar(None); adiar(move || super::opcoes::abrir([1, 5, 0][n - 30])); }
        _ => {}
    }
    let dono = { let mut s = s.borrow_mut(); s.menu = false; s.redesenhar(); s.veus.get(s.principal).filter(|_| s.fim.is_some()).map(|v| v.jan) };
    // Com a sessao solta: dar o foco avisa a janela na hora.
    if let Some(j) = dono { j.mostrar(true); }
}

/// Abre um veu em cada monitor. `fim` recebe a escolha, ou nada se a pessoa desistiu.
pub fn abrir(pega: Pega, barra: bool, fim: Fim) -> Option<Rc<RefCell<Sessao>>> {
    let janelas = tomada::janelas();
    // Todos os monitores antes de qualquer janela nossa abrir.
    let telas: Vec<(Monitor, Rc<Imagem>)> = tomada::monitores().into_iter().filter_map(|m| Some((m, Rc::new(tomada::pegar(m.area, false)?)))).collect();
    abrir_em(telas, janelas, pega, barra, fim)
}
fn abrir_em(telas: Vec<(Monitor, Rc<Imagem>)>, janelas: Vec<Aberta>, pega: Pega, barra: bool, fim: Fim) -> Option<Rc<RefCell<Sessao>>> {
    if telas.is_empty() { return None; }
    let p = tomada::mouse();
    let s = Rc::new(RefCell::new(Sessao::nova(pega, barra, telas, janelas, (p.x, p.y))));
    s.borrow_mut().fim = Some(fim);
    let (n, principal) = { let s = s.borrow(); (s.veus.len(), s.principal) };
    for i in 0..n {
        let m = s.borrow().veus[i].mon;
        let Ok(j) = super::peca::abrir(Molde { onde: m.area, k: m.k, modo: Modo::Placa, foco: true, ..Default::default() }, Pano { s: s.clone(), i, foto: None, fosco: None }) else { continue };
        s.borrow_mut().veus[i].jan = j;
        // So aparece ja desenhado.
        j.cloaca(true);
        j.mostrar(false);
        j.pintar_ja();
        j.cloaca(false);
    }
    let j = s.borrow().veus[principal].jan;
    j.mostrar(true);
    Some(s)
}

/// Para as fotos: o que apareceria com esta tela.
pub fn fotos(destino: &str, foto: Imagem, k: f32) -> windows::core::Result<()> {
    let (w, h) = (foto.w as i32, foto.h as i32);
    let m = Monitor { h: 0, area: RECT { left: 0, top: 0, right: w, bottom: h }, livre: RECT { left: 0, top: 0, right: w, bottom: h }, k };
    let foto_ = Rc::new(foto);
    let casos: [(&str, Pega, bool, Option<Area>, (i32, i32)); 5] = [("area", Pega::Area, false, Some(area(300.0, 200.0, 640.0, 380.0)), (940, 580)), ("barra", Pega::Area, true, None, (w / 2, 200)), ("gravar", Pega::GravarArea, true, None, (w / 2, 900)), ("janela", Pega::Janela, true, None, (500, 400)), ("tela", Pega::Tela, true, None, (500, 400))];
    for (nome, p, barra, a, mouse) in casos {
        let j = vec![Aberta { h: 1, area: RECT { left: 200, top: 150, right: 1100, bottom: 700 }, titulo: "Documentos".into(), cheia: false }];
        let mut s = Sessao::nova(p, barra, vec![(m, foto_.clone())], j, mouse);
        if a.is_some() { s.veus[0].area = a; s.alca = Some(9); }
        let mut p = Pano { s: Rc::new(RefCell::new(s)), i: 0, foto: None, fosco: None };
        super::peca::foto(&format!("{destino}\\veu-{nome}.bmp"), &mut p, w as f32 / k, h as f32 / k, k, 0xFF000000)?;
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;
    fn sessao(p: Pega, barra: bool) -> Sessao {
        let m = |x: i32| Monitor { h: 0, area: RECT { left: x, top: 0, right: x + 800, bottom: 600 }, livre: RECT { left: x, top: 0, right: x + 800, bottom: 560 }, k: 1.0 };
        let i = Rc::new(Imagem { w: 800, h: 600, alfa: false, p: vec![7; 800 * 600 * 4] });
        Sessao::nova(p, barra, vec![(m(0), i.clone()), (m(800), i)], vec![Aberta { h: 9, area: RECT { left: 100, top: 100, right: 300, bottom: 300 }, titulo: "x".into(), cheia: false }], (50, 50))
    }
    fn espera(s: &mut Sessao) -> Rc<RefCell<Option<Option<Escolha>>>> { let r = Rc::new(RefCell::new(None)); let q = r.clone(); s.fim = Some(Box::new(move |e| *q.borrow_mut() = Some(e))); r }
    #[test] fn area_vale_ao_soltar() {
        let mut s = sessao(Pega::Area, false);
        let r = espera(&mut s);
        s.apertar(1, 100.0, 120.0, false);
        s.puxar(1, 50.0, 220.0, false, false);
        s.soltar(1);
        drenar();
        let e = r.borrow_mut().take().unwrap().unwrap();
        assert_eq!(e.area, RECT { left: 850, top: 120, right: 900, bottom: 220 });
    }
    #[test] fn clique_sem_arrastar_nao_vale_e_teclas_mudam_a_forma() {
        let mut s = sessao(Pega::Area, false);
        let r = espera(&mut s);
        s.apertar(0, 10.0, 10.0, false);
        s.soltar(0);
        drenar();
        assert!(r.borrow().is_none());
        s.apertar(0, 100.0, 100.0, false);
        s.puxar(0, 130.0, 110.0, true, false);
        assert_eq!(s.veus[0].area, Some(area(100.0, 100.0, 30.0, 30.0)));
        s.puxar(0, 130.0, 110.0, false, true);
        assert_eq!(s.veus[0].area, Some(area(70.0, 90.0, 60.0, 20.0)));
        s.espaco = true;
        s.puxar(0, 140.0, 115.0, false, false);
        assert_eq!(s.veus[0].area, Some(area(80.0, 95.0, 60.0, 20.0)));
    }
    #[test] fn gravar_fica_com_alcas_ate_confirmar() {
        let mut s = sessao(Pega::GravarArea, true);
        let r = espera(&mut s);
        let a = s.com_area(0).unwrap();
        s.apertar(0, a.x, a.y, false);
        assert_eq!(s.alca, Some(0));
        s.puxar(0, a.x + 20.0, a.y + 10.0, false, false);
        s.soltar(0);
        drenar();
        assert!(r.borrow().is_none());
        assert_eq!(s.com_area(0).unwrap(), area(a.x + 20.0, a.y + 10.0, a.w - 20.0, a.h - 10.0));
        s.tecla(0, VK_RETURN, false);
        drenar();
        assert!(r.borrow().as_ref().unwrap().is_some());
    }
    #[test] fn janela_sob_o_mouse() {
        let mut s = sessao(Pega::Janela, false);
        let r = espera(&mut s);
        s.apertar(0, 150.0, 150.0, false);
        drenar();
        assert_eq!(r.borrow_mut().take().unwrap().unwrap().janela.unwrap().h, 9);
    }
    #[test] fn alca_passa_do_outro_lado() { assert_eq!(esticar(area(10.0, 10.0, 20.0, 20.0), 4, (-40.0, 0.0), 8.0), area(-10.0, 10.0, 20.0, 20.0)); }
}

#[cfg(test)]
mod testes_vivos {
    use super::*;
    use std::time::Instant;
    /// Com janelas de verdade, mas pequenas, que nao cobrem a tela: abre, desenha, Esc fecha.
    #[test] #[ignore] fn ensaio_real_do_veu() {
        unsafe { let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
        crate::ajustes::TESTE.store(true, std::sync::atomic::Ordering::SeqCst);
        super::super::ajustes::abrir();
        let t = Instant::now();
        let v: Vec<_> = tomada::monitores().into_iter().map(|m| (m, Rc::new(tomada::pegar(m.area, false).unwrap()))).collect();
        println!("fotografar {} telas: {:?}", v.len(), t.elapsed());
        let t = Instant::now();
        let n = tomada::janelas().len();
        println!("{n} janelas: {:?}", t.elapsed());
        for (m, i) in &v { let t = Instant::now(); let s = i.fosca(24.0 * m.k as f64); println!("fosca {}x{}: {:?}", s.w, s.h, t.elapsed()); }
        let base = v[0].0.livre;
        let telas = (0..2).map(|n| { let x = base.left + 40 + n * 340; let r = RECT { left: x, top: base.bottom - 260, right: x + 320, bottom: base.bottom - 60 }; (Monitor { h: v[0].0.h, area: r, livre: r, k: 1.0 }, Rc::new(v[0].1.recortar(0, 0, 320, 200))) }).collect();
        let acabou = Rc::new(std::cell::Cell::new(false));
        let a = acabou.clone();
        let t = Instant::now();
        let s = abrir_em(telas, vec![], Pega::Area, true, Box::new(move |e| { assert!(e.is_none()); a.set(true); })).unwrap();
        println!("abrir: {:?}", t.elapsed());
        let hs: Vec<_> = s.borrow().veus.iter().map(|v| v.jan).collect();
        assert!(hs.iter().all(|j| j.viva()));
        let t = Instant::now();
        unsafe { let _ = PostMessageW(Some(hs[1].h()), WM_KEYDOWN, windows::Win32::Foundation::WPARAM(27), windows::Win32::Foundation::LPARAM(0)); }
        let mut m = MSG::default();
        while t.elapsed().as_millis() < 1500 && !acabou.get() { unsafe { while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); drenar(); } } std::thread::sleep(std::time::Duration::from_millis(2)); }
        println!("fechar: {:?}", t.elapsed());
        assert!(acabou.get() && hs.iter().all(|j| !j.viva()));
    }
}
