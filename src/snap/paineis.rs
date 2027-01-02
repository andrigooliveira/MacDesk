//! O que fica por cima da tela: a miniatura, os avisos, a contagem, a imagem fixada, a tela inicial e as faixas de controle.
use super::ajustes::{self, num, txt};
use super::app::{self, Jeito};
use super::galeria::{self, Tiro};
use super::gravador::Gravacao;
use super::icones::*;
use super::imagem::{Copia, Imagem, copiar};
use super::peca::*;
use super::rolagem::Rolagem;
use super::tomada::{self, Monitor, alt, larg};
use super::vidro::Vidro;
use super::{atalhos, icones};
use crate::idioma::{tr, trf};
use crate::janela::Fazer;
use crate::menu::{Item, item, risco};
use crate::tela::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::Ordering::SeqCst;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

const BRANCO: Tinta = tinta(0xFFFFFFFF);
const VERMELHO: Tinta = tinta(0xFFFF453A);
fn anima() -> bool { let mut b = windows::core::BOOL(1); unsafe { let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut b as *mut _ as *mut _), Default::default()); } b.as_bool() }
fn miolo(w: f32, h: f32) -> Area { area(HALO, HALO, w - HALO * 2.0, h - HALO * 2.0) }
/// O vidro acompanha o que passa atras.
const OLHAR: usize = 50;
fn olhar(j: Jan, v: &mut Vidro, raio: f32) { if v.olhar(j.miolo(), raio, j.k()) { j.redesenhar(); } }

// ---- Aviso ----

struct Aviso { icone: &'static str, titulo: String, nota: String, v: Vidro, desde: Instant, saindo: bool }
thread_local! { static AVISO: Cell<isize> = const { Cell::new(0) }; }
/// Um aviso curto embaixo, no meio, que some sozinho.
pub fn avisar(icone: &'static str, titulo: &str, nota: &str, m: Option<Monitor>) {
    let m = m.unwrap_or_else(tomada::sob_o_mouse);
    let nota = nota.split_whitespace().collect::<Vec<_>>().join(" ");
    let Ok(d) = Tela::nova(true) else { return };
    let w = d.medida(titulo, 13.0, true).max(d.medida(&nota, 12.0, false)).min(380.0).ceil() + 28.0 + 10.0 + 6.0 + 24.0 + 2.0;
    let r = painel_em(&m, w + HALO * 2.0, 52.0 + HALO * 2.0, |r, l, a| (r.left + (larg(r) - l) / 2, r.bottom - a - ((24.0 - HALO) * m.k) as i32));
    Jan(AVISO.get()).fechar();
    let a = Aviso { icone, titulo: titulo.into(), nota, v: Vidro::default(), desde: Instant::now(), saindo: false };
    if let Ok(j) = abrir(Molde { onde: r, k: m.k, passa: true, ..Default::default() }, a) { AVISO.set(j.0); j.forca(0.0); j.avisar(OLHAR); j.mostrar(false); j.tempo(1, 15); j.tempo(2, 2600); j.tempo(OLHAR, 120); }
}
impl Peca for Aviso {
    fn pintar(&mut self, d: &Tela, w: f32, h: f32) {
        let (t, a) = (ajustes::tema(), miolo(w, h));
        fundo(d, a, 22.0, Some(&self.v));
        d.colorido(self.icone, area(a.x + 12.0, a.y + 12.0, 28.0, 28.0));
        let (x, l) = (a.x + 50.0, a.w - 60.0);
        if self.nota.is_empty() { d.texto(&self.titulo, area(x, a.y, l, a.h), 13.0, true, Lado::Esq, t.texto); }
        else { d.texto(&self.titulo, area(x, a.y + 8.0, l, 18.0), 13.0, true, Lado::Esq, t.texto); d.texto(&self.nota, area(x, a.y + 26.0, l, 17.0), 12.0, false, Lado::Esq, t.fraco); }
    }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        let p = |ms: f32| if anima() { (self.desde.elapsed().as_secs_f32() * 1000.0 / ms).min(1.0) } else { 1.0 };
        match e {
            E::Tempo(OLHAR) => olhar(j, &mut self.v, 22.0),
            E::Tempo(1) if self.saindo => { let f = p(240.0); j.forca(1.0 - f); if f >= 1.0 { j.parar(1); j.fechar(); } }
            E::Tempo(1) => { let f = p(140.0); j.forca(f); if f >= 1.0 { j.parar(1); } }
            E::Tempo(2) => { j.parar(2); (self.saindo, self.desde) = (true, Instant::now()); j.tempo(1, 15); }
            _ => return false,
        }
        true
    }
}

// ---- Contagem ----

struct Contagem { falta: u32, v: Vidro, depois: Option<Box<dyn FnOnce()>> }
/// Conta em voz alta e so entao segue, com a contagem ja fora da tela.
pub fn contar(m: Monitor, segundos: u32, depois: Box<dyn FnOnce()>) {
    let r = painel_em(&m, 114.0 + HALO * 2.0, 114.0 + HALO * 2.0, |r, l, a| (r.left + (larg(r) - l) / 2, r.bottom - a - ((80.0 - HALO) * m.k) as i32));
    if let Ok(j) = abrir(Molde { onde: r, k: m.k, passa: true, ..Default::default() }, Contagem { falta: segundos, v: Vidro::default(), depois: Some(depois) }) { j.avisar(OLHAR); j.pintar_ja(); j.mostrar(false); j.tempo(1, 1000); j.tempo(OLHAR, 120); }
}
impl Peca for Contagem {
    fn pintar(&mut self, d: &Tela, w: f32, h: f32) { let a = miolo(w, h); fundo(d, a, 30.0, Some(&self.v)); d.texto(&self.falta.max(1).to_string(), a, 54.0, true, Lado::Meio, ajustes::tema().texto); }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Tempo(OLHAR) => olhar(j, &mut self.v, 30.0),
            E::Tempo(1) if self.falta > 1 => { self.falta -= 1; j.redesenhar(); }
            // O Windows leva um instante para tirar a janela da tela.
            E::Tempo(1) => { j.parar(1); unsafe { let _ = ShowWindow(j.h(), SW_HIDE); } j.tempo(2, 80); }
            E::Tempo(2) => { j.parar(2); j.fechar(); if let Some(f) = self.depois.take() { adiar(f); } }
            _ => return false,
        }
        true
    }
}

// ---- Miniatura ----

const LARGO: f32 = 216.0; const ALTO: f32 = 150.0; const FOLGA: f32 = 12.0; const MAIS: usize = 4;
const SURGIR: usize = 1; const ACENDER: usize = 2; const SAIR: usize = 3; const VOLTOU: usize = 4; const LEVOU: usize = 5; const DESCANSAR: usize = 6;
/// Onde cada cartao esta: o tamanho do miolo e o lugar da janela, em pontos.
struct Posto { j: Jan, m: Monitor, w: f32, h: f32, casa: (i32, i32), desvio: f32, saindo: bool, amostra: bool }
thread_local! { static PILHA: RefCell<Vec<Posto>> = const { RefCell::new(vec![]) }; }
#[derive(Clone, Copy, PartialEq)]
enum Cb { Fechar, Lixo, Fixar, Editar, Copiar, Salvar }
pub struct Cartao { tiro: Tiro, m: Monitor, foto: Imagem, bmp: Option<ID2D1Bitmap>, bot: Botoes<Cb>, luz: f32, dentro: bool, preso: Option<(f32, f32)>, levando: bool, saindo: bool, amostra: bool, desde: Instant }
fn na_esquerda() -> bool { txt("Corner").ends_with("Left") }
pub fn ha_cartao() -> bool { PILHA.with_borrow(|p| !p.is_empty()) }
/// Do tamanho do cartao, na densidade pedida.
fn reduzida(i: &Imagem, densidade: f64) -> Imagem {
    let (w, h, l, a) = (i.w as f64, i.h as f64, LARGO as f64 * densidade, ALTO as f64 * densidade);
    // Uma captura com rolagem e muito alta: a parte de cima basta.
    let teto = w * 1.6;
    if h > teto * 2.0 { return i.recortar(0, 0, i.w as i32, teto as i32).reduzir((l / w).min(1.0)); }
    i.reduzir((l / w).max(a / h).min(1.0))
}
pub fn cartao(tiro: &Tiro, i: &Imagem, m: Monitor) { mostrar_cartao(tiro.clone(), i, m, false); }
fn novo_cartao(tiro: Tiro, i: &Imagem, m: Monitor, amostra: bool) -> (Cartao, f32, f32) {
    // A forma da captura, sem ficar fina demais para caber os botoes.
    let f = (LARGO / i.w as f32).min(ALTO / i.h as f32);
    let (w, h) = ((i.w as f32 * f).clamp(164.0, LARGO), (i.h as f32 * f).clamp(88.0, ALTO));
    (Cartao { tiro, m, foto: reduzida(i, 2.0), bmp: None, bot: Botoes::default(), luz: 0.0, dentro: false, preso: None, levando: false, saindo: false, amostra, desde: Instant::now() }, w, h)
}
fn mostrar_cartao(tiro: Tiro, i: &Imagem, m: Monitor, amostra: bool) {
    let (c, w, h) = novo_cartao(tiro, i, m, amostra);
    let k = m.k * num("Scale") as f32;
    let velhos: Vec<Jan> = PILHA.with_borrow(|p| { let v: Vec<Jan> = p.iter().filter(|c| !c.saindo).map(|c| c.j).collect(); v[..(v.len() + 1).saturating_sub(MAIS)].to_vec() });
    for j in velhos { j.avisar(SAIR); }
    let r = RECT { left: m.livre.left, top: m.livre.top, right: m.livre.left + ((w + HALO * 2.0) * k).ceil() as i32, bottom: m.livre.top + ((h + HALO * 2.0) * k).ceil() as i32 };
    let Ok(j) = abrir(Molde { onde: r, k, ..Default::default() }, c) else { return };
    PILHA.with_borrow_mut(|p| p.push(Posto { j, m, w, h, casa: (0, 0), desvio: if na_esquerda() { -50.0 } else { 50.0 }, saindo: false, amostra }));
    j.forca(0.0);
    arrumar();
    j.mostrar(false);
    j.tempo(SURGIR, 10);
    j.avisar(DESCANSAR);
}
/// A mais nova fica no canto e empurra as outras, em cada monitor.
fn arrumar() {
    let (canto, e) = (txt("Corner"), num("Scale") as f32);
    PILHA.with_borrow_mut(|p| {
        let mut usado: Vec<(isize, f32)> = vec![];
        for c in p.iter_mut().rev() {
            let (s, r) = (c.m.k, c.m.livre);
            let i = usado.iter().position(|u| u.0 == c.m.h).unwrap_or_else(|| { usado.push((c.m.h, 0.0)); usado.len() - 1 });
            let (w, h, f) = ((c.w + HALO * 2.0) * e * s, (c.h + HALO * 2.0) * e * s, (16.0 - HALO * e) * s);
            let x = if canto.ends_with("Left") { r.left as f32 + f } else { r.right as f32 - w - f };
            let y = if canto.starts_with("Top") { r.top as f32 + f + usado[i].1 } else { r.bottom as f32 - h - f - usado[i].1 };
            usado[i].1 += (c.h * e + FOLGA) * s;
            c.casa = (x.round() as i32, y.round() as i32);
            c.j.mover(c.casa.0 + (c.desvio * s) as i32, c.casa.1);
        }
    });
}
fn deslizar(j: Jan, f: f32) { PILHA.with_borrow_mut(|p| if let Some(c) = p.iter_mut().find(|c| c.j == j) { c.desvio = f; j.mover(c.casa.0 + (f * c.m.k) as i32, c.casa.1); }); }
/// Mudaram o tamanho, o canto ou os cantos redondos.
pub fn acertar_cartoes() {
    let e = num("Scale") as f32;
    PILHA.with_borrow(|p| for c in p { let k = c.m.k * e; c.j.escala(k); let (j, w, h) = (c.j, ((c.w + HALO * 2.0) * k).ceil() as i32, ((c.h + HALO * 2.0) * k).ceil() as i32); adiar(move || unsafe { let _ = SetWindowPos(j.h(), None, 0, 0, w, h, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE); }); c.j.redesenhar(); c.j.avisar(DESCANSAR); });
    arrumar();
}
/// Um cartao de mentira para os Ajustes.
pub fn amostra() {
    if let Some(j) = PILHA.with_borrow(|p| p.iter().find(|c| c.amostra && !c.saindo).map(|c| c.j)) { j.avisar(DESCANSAR); return; }
    if let Some(i) = degrade(432, 280) { mostrar_cartao(Tiro::de_mentira(), &i, tomada::sob_o_mouse(), true); }
}
pub fn degrade(w: u32, h: u32) -> Option<Imagem> { Imagem::desenhar(w, h, false, |d| d.ladrilho(area(0.0, 0.0, w as f32, h as f32), 0.0, (0xFF5CC8FF, 0xFF7B46D6))) }
impl Cartao {
    fn descansar(&self, j: Jan) { j.parar(SAIR); let s = num("Seconds"); if !self.dentro && !self.levando && !self.saindo && s > 0.0 { j.tempo(SAIR, (s * 1000.0) as u32); } }
    fn sair(&mut self, j: Jan) { j.parar(SAIR); if self.saindo { return; } (self.saindo, self.desde) = (true, Instant::now()); PILHA.with_borrow_mut(|p| if let Some(c) = p.iter_mut().find(|c| c.j == j) { c.saindo = true; }); j.tempo(SURGIR, 10); }
    fn fazer(&mut self, j: Jan, b: Cb) {
        let (t, m) = (self.tiro.clone(), self.m);
        match b {
            Cb::Fechar => {}
            _ if self.amostra => return,
            Cb::Lixo => adiar(move || app::apagar(&t)),
            Cb::Fixar => adiar(move || fixar(t, m, None)),
            Cb::Editar => adiar(move || app::editar(t, None)),
            Cb::Copiar => app::copiar_tiro(t, m),
            Cb::Salvar => adiar(move || if t.salvo { app::ver_na_pasta(t) } else { app::salvar(t, m) }),
        }
        self.sair(j);
    }
}
impl Peca for Cartao {
    fn pintar(&mut self, d: &Tela, w: f32, h: f32) {
        let (a, r) = (miolo(w, h), num("Rounding") as f32);
        fundo(d, a, r, None);
        if self.bmp.is_none() { self.bmp = d.imagem(self.foto.w, self.foto.h, &self.foto.p); }
        if let Some(b) = &self.bmp {
            let k = (a.w / self.foto.w as f32).min(a.h / self.foto.h as f32);
            let (l, q) = (self.foto.w as f32 * k, self.foto.h as f32 * k);
            let justa = (l - a.w).abs() < 1.5 && (q - a.h).abs() < 1.5;
            d.retrato(b, if justa { a } else { area(a.x + (a.w - l) / 2.0, a.y + (a.h - q) / 2.0, l, q) }, if justa { r } else { 0.0 }, 1.0);
        }
        let (mx, my) = (a.x + a.w / 2.0, a.y + a.h / 2.0);
        if self.tiro.filme && self.luz < 1.0 { tocar(d, mx, my, 20.0); }
        if self.luz > 0.0 {
            let f = self.luz;
            d.cheio(a, r, Tinta { a: 0.55 * f, ..tinta(0xFF000000) });
            let mut v = vec![(Cb::Fechar, FECHAR, "Fechar", 0, 0), (Cb::Lixo, LIXO, "Mover para a Lixeira", 1, 0)];
            if !self.tiro.filme { v.extend([(Cb::Fixar, FIXAR, "Fixar na tela", 0, 1), (Cb::Editar, LAPIS, "Editar", 1, 1)]); }
            let mut bot = vec![];
            for (b, i, n, x, y) in v {
                let q = area(if x == 0 { a.x + 6.0 } else { a.x + a.w - 34.0 }, if y == 0 { a.y + 6.0 } else { a.y + a.h - 34.0 }, 28.0, 28.0);
                d.cheio(q, 14.0, Tinta { a: if self.bot.sobre == Some(b) { f } else { 0.85 * f }, ..BRANCO });
                if f > 0.4 { d.colorido(i, area(q.x + 5.5, q.y + 5.5, 17.0, 17.0)); }
                bot.push((q, b, tr(n)));
            }
            for (n, (b, t)) in [(Cb::Copiar, "Copiar"), (Cb::Salvar, if self.tiro.salvo { "Ver na pasta" } else { "Salvar" })].into_iter().enumerate() {
                let t = tr(t);
                let l = (d.medida(t, 12.0, true).ceil() + 26.0).min(a.w - 12.0);
                let q = area((mx - l / 2.0).round(), my - 26.0 + n as f32 * 27.0, l, 23.0);
                d.cheio(q, 11.5, Tinta { a: if self.bot.sobre == Some(b) { f } else { 0.9 * f }, ..BRANCO });
                d.texto(t, q, 12.0, true, Lado::Meio, Tinta { a: f, ..tinta(0xFF1D1D1F) });
                bot.push((q, b, ""));
            }
            self.bot.v = bot;
        }
    }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Move(x, y) => {
                // So a imagem conta: a sombra em volta tambem recebe o mouse, e sair por ela deixava o cartao parado.
                let (r, k) = (j.lugar(), j.k());
                let d = miolo(larg(r) as f32 / k, alt(r) as f32 / k).tem(x, y);
                if d != self.dentro { self.dentro = d; j.tempo(ACENDER, 12); self.descansar(j); }
                if self.bot.mover(x, y) { j.redesenhar(); }
                if let Some(p) = self.preso.filter(|_| self.bot.preso.is_none() && !self.levando && !self.amostra) {
                    if (x - p.0).abs() >= 5.0 || (y - p.1).abs() >= 5.0 {
                        (self.preso, self.levando) = (None, true);
                        j.parar(SAIR);
                        let t = self.tiro.clone();
                        adiar(move || { t.esperar(); j.avisar(if arrastar(j, &t.caminho) { LEVOU } else { VOLTOU }); });
                    }
                }
            }
            E::Saiu => { self.dentro = false; self.bot.sair(); j.tempo(ACENDER, 12); self.descansar(j); }
            E::Desce(x, y, _) => { if self.luz > 0.5 { self.bot.descer(x, y); } self.preso = Some((x, y)); }
            E::Sobe(x, y) => { let clicou = self.preso.take().is_some(); let havia = self.bot.preso.is_some(); if let Some(b) = self.bot.subir(x, y) { self.fazer(j, b); } else if clicou && !havia && self.dentro && !self.amostra { self.fazer(j, Cb::Editar); } }
            E::Tempo(SURGIR) => {
                let t = self.desde.elapsed().as_secs_f32() * 1000.0 / if self.saindo { 180.0 } else { 280.0 };
                let t = if anima() { t.min(1.0) } else { 1.0 };
                let longe = if na_esquerda() { -50.0 } else { 50.0 };
                j.forca(if self.saindo { 1.0 - t } else { t });
                deslizar(j, longe * if self.saindo { t.powi(3) } else { (1.0 - t).powi(3) });
                if t >= 1.0 { j.parar(SURGIR); if self.saindo { j.fechar(); } }
            }
            E::Tempo(ACENDER) => { let alvo = self.dentro as u8 as f32; self.luz = if self.luz < alvo { (self.luz + 0.15).min(1.0) } else { (self.luz - 0.15).max(0.0) }; if self.luz == alvo { j.parar(ACENDER); } j.redesenhar(); }
            E::Tempo(SAIR | LEVOU) => self.sair(j),
            E::Tempo(VOLTOU) => { self.levando = false; self.descansar(j); }
            E::Tempo(DESCANSAR) => { self.descansar(j); j.redesenhar(); }
            E::Cru(WM_DESTROY, ..) => { PILHA.with_borrow_mut(|p| p.retain(|c| c.j != j)); adiar(arrumar); }
            _ => return false,
        }
        true
    }
    fn cursor(&self) -> PCWSTR { IDC_HAND }
    fn dica(&self) -> Option<(String, Area)> { self.bot.dica() }
}

// ---- Fixada ----

/// Uma captura que flutua por cima de tudo. A roda muda o tamanho, Ctrl com a roda a transparencia, e dois cliques fecham.
struct Fixada { tiro: Tiro, i: Rc<Imagem>, base: f32, zoom: f32, forca: f32, preso: Option<(i32, i32, RECT)>, bmp: Option<(f32, ID2D1Bitmap)> }
const BORDA: f32 = 16.0;
pub fn fixar(tiro: Tiro, m: Monitor, i: Option<Rc<Imagem>>) {
    if i.is_none() { tiro.esperar(); }
    let Some(i) = i.or_else(|| Imagem::abrir(&tiro.caminho).map(Rc::new)) else { return avisar(ATENCAO, tr("Não deu para abrir a imagem"), &tiro.nome(), Some(m)) };
    // Do tamanho que tinha na tela, sem passar de dois tercos dela.
    let base = (1.0 / m.k).min(larg(m.livre) as f32 * 0.66 / m.k / i.w as f32).min(alt(m.livre) as f32 * 0.66 / m.k / i.h as f32);
    let r = painel_em(&m, i.w as f32 * base + BORDA * 2.0, i.h as f32 * base + BORDA * 2.0, |r, l, a| (r.left + (larg(r) - l) / 2, r.top + (alt(r) - a) / 2));
    if let Ok(j) = abrir(Molde { onde: r, k: m.k, foco: true, oculta: false, ..Default::default() }, Fixada { tiro, i, base, zoom: 1.0, forca: 1.0, preso: None, bmp: None }) { j.pintar_ja(); j.mostrar(true); }
}
impl Fixada {
    fn crescer(&mut self, j: Jan, zoom: f32, x: f32, y: f32) {
        let k = j.k();
        // Uma janela grande demais ocuparia memoria a toa.
        let teto = (8000.0 / (self.i.w.max(self.i.h) as f32 * self.base * k)).max(1.0);
        let antes = self.zoom;
        self.zoom = zoom.clamp(0.15, 5.0f32.min(teto));
        let (r, f) = (j.lugar(), self.zoom / antes - 1.0);
        let (l, a) = (((self.i.w as f32 * self.base * self.zoom + BORDA * 2.0) * k).ceil() as i32, ((self.i.h as f32 * self.base * self.zoom + BORDA * 2.0) * k).ceil() as i32);
        // Cresce em volta do mouse.
        let (x, y) = (r.left - ((x - BORDA) * f * k).round() as i32, r.top - ((y - BORDA) * f * k).round() as i32);
        j.por(RECT { left: x, top: y, right: x + l, bottom: y + a });
    }
}
impl Peca for Fixada {
    fn pintar(&mut self, d: &Tela, w: f32, h: f32) {
        let a = area(BORDA, BORDA, w - BORDA * 2.0, h - BORDA * 2.0);
        d.sombra(a, 10.0);
        let real = a.w * d.escala() / self.i.w as f32;
        if self.bmp.as_ref().is_none_or(|b| (b.0 - real).abs() > 0.002) { let r = if real < 0.95 { self.i.reduzir(real as f64) } else { (*self.i).clone() }; self.bmp = d.imagem(r.w, r.h, &r.p).map(|b| (real, b)); }
        if let Some((_, b)) = &self.bmp { d.retrato(b, a, 10.0, 1.0); }
    }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Desce(_, _, true) => j.fechar(),
            E::Desce(..) => { let p = tomada::mouse(); self.preso = Some((p.x, p.y, j.lugar())); unsafe { let _ = SetForegroundWindow(j.h()); } }
            E::Move(..) => if let Some((x, y, r)) = self.preso { let p = tomada::mouse(); j.mover(r.left + p.x - x, r.top + p.y - y); },
            E::Sobe(..) => self.preso = None,
            E::Roda(n, x, y) => if teclas().0 { self.forca = (self.forca + n.signum() * 0.1).clamp(0.2, 1.0); j.forca(self.forca); } else { self.crescer(j, self.zoom * 1.1f32.powf(n), x, y); },
            E::Tecla(VK_ESCAPE) => j.fechar(),
            E::Tecla(VK_C) if teclas().0 => { copiar(j.0, Copia::Foto(&self.i)); }
            E::Direito(x, y) => { let (t, i) = (self.tiro.clone(), self.i.clone()); adiar(move || {
                let f = |icone, t: &'static str, n| item(icone, tr(t), false, Fazer::Escolha(n));
                match menu(vec![f(COPIAR, "Copiar", 1), f(LAPIS, "Editar", 2), f(AREA, "Tamanho original", 3), risco(), f(FECHAR, "Fechar", 4)]) { Some(1) => { copiar(j.0, Copia::Foto(&i)); } Some(2) => app::editar(t, Some(i)), Some(3) => j.avisar(3), Some(4) => j.fechar(), _ => {} }
            }); let _ = (x, y); }
            E::Tempo(3) => { self.forca = 1.0; j.forca(1.0); self.crescer(j, 1.0, BORDA, BORDA); }
            _ => return false,
        }
        true
    }
    fn cursor(&self) -> PCWSTR { IDC_SIZEALL }
}

// ---- Tela inicial ----

const PAG: f32 = 348.0;
#[derive(Clone, Copy, PartialEq)]
enum Bi { Jeito(Jeito), Pasta, Ajustes, Foto(usize) }
pub struct Inicial { v: Vidro, bot: Botoes<Bi>, tiros: Vec<Tiro>, fotos: Arc<Mutex<Vec<Option<Imagem>>>>, bmps: Vec<Option<ID2D1Bitmap>>, preso: Option<(f32, f32)>, menu: bool, fechando: bool }
const JEITOS: [(Jeito, &str, &str); 8] = [(Jeito::Area, AREA, "Área"), (Jeito::Janela, FOTO_JANELA, "Janela"), (Jeito::Tela, TELA, "Tela"), (Jeito::Barra, BARRA, "Barra"), (Jeito::Gravar, GRAVAR_AREA, "Gravar"), (Jeito::Rolar, ROLAR, "Rolagem"), (Jeito::Texto, LER, "Texto"), (Jeito::Repetir, REPETIR, "Repetir")];
impl Inicial {
    pub fn nova() -> Inicial { let tiros: Vec<Tiro> = galeria::todos().into_iter().filter(|s| std::path::Path::new(&s.caminho).exists()).take(9).collect(); let n = tiros.len(); Inicial { v: Vidro::default(), bot: Botoes::default(), tiros, fotos: Arc::new(Mutex::new(vec![None; n])), bmps: vec![None; n], preso: None, menu: false, fechando: false } }
    pub fn medida(&self) -> (f32, f32) { let n = self.tiros.len().div_ceil(3); (PAG + 24.0 + HALO * 2.0, 24.0 + 162.0 + 8.0 + 10.0 + 32.0 + if n == 0 { 28.0 } else { n as f32 * 78.0 } + HALO * 2.0) }
    /// As miniaturas chegam depois, para a tela abrir na hora.
    pub fn carregar(&self, j: Jan) {
        let (t, f) = (self.tiros.clone(), self.fotos.clone());
        crate::casa::linha("snap", move || {
            unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
            for (n, t) in t.iter().enumerate() {
                t.esperar();
                let i = crate::casco::so_miniatura(&t.caminho, 256).map(|(w, h, p)| Imagem { w, h, alfa: true, p }).or_else(|| if t.filme { None } else { Imagem::abrir(&t.caminho).map(|i| reduzida(&i, 1.5)) });
                f.lock().unwrap()[n] = i;
                if !na_linha(move || j.redesenhar()) { return; }
            }
        });
    }
    fn sair(&mut self, j: Jan) { if !self.fechando { self.fechando = true; j.fechar(); } }
}
impl Peca for Inicial {
    fn pintar(&mut self, d: &Tela, w: f32, h: f32) {
        let (t, a) = (ajustes::tema(), miolo(w, h));
        fundo(d, a, 24.0, Some(&self.v));
        let (x, y) = (a.x + 12.0, a.y + 12.0);
        let mut v = vec![];
        let l = (PAG + 8.0) / 4.0;
        for (n, (j, i, nome)) in JEITOS.into_iter().enumerate() {
            let q = area(x + (n % 4) as f32 * l, y + (n / 4) as f32 * 85.0, l - 8.0, 77.0);
            d.cheio(q, 14.0, if self.bot.sobre == Some(Bi::Jeito(j)) { t.aberto } else { t.cartao });
            d.colorido(i, area(q.x + (q.w - 32.0) / 2.0, q.y + 12.0, 32.0, 32.0));
            d.texto(tr(nome), area(q.x, q.y + 49.0, q.w, 18.0), 12.0, false, Lado::Meio, t.texto);
            v.push((q, Bi::Jeito(j), ""));
        }
        let g = area(x, y + 170.0, PAG, a.y + a.h - 12.0 - y - 170.0);
        d.cheio(g, 16.0, t.cartao);
        d.texto(tr("Recentes"), area(g.x + 12.0, g.y + 5.0, 150.0, 30.0), 13.0, true, Lado::Esq, t.texto);
        let lj = d.medida(tr("Ajustes…"), 12.5, false).ceil() + 40.0;
        let q = area(g.x + g.w - 6.0 - lj, g.y + 5.0, lj, 30.0);
        if self.bot.sobre == Some(Bi::Ajustes) { d.cheio(q, 9.0, t.sobre); }
        d.colorido(AJUSTE, area(q.x + 8.0, q.y + 6.0, 18.0, 18.0));
        d.texto(tr("Ajustes…"), area(q.x + 32.0, q.y, lj - 34.0, 30.0), 12.5, false, Lado::Esq, t.texto);
        v.push((q, Bi::Ajustes, ""));
        let q = area(q.x - 34.0, q.y, 32.0, 30.0);
        ferramenta(d, &t, q, PASTA, 18.0, false, self.bot.sobre == Some(Bi::Pasta));
        v.push((q, Bi::Pasta, tr("Abrir pasta")));
        if self.tiros.is_empty() { d.texto(tr("Suas capturas aparecem aqui"), area(g.x + 12.0, g.y + 36.0, g.w - 24.0, 22.0), 12.5, false, Lado::Esq, t.fraco); }
        { let f = self.fotos.lock().unwrap(); for (b, i) in self.bmps.iter_mut().zip(f.iter()) { if b.is_none() { *b = i.as_ref().and_then(|i| d.imagem(i.w, i.h, &i.p)); } } }
        let l = (g.w - 10.0) / 3.0;
        for (n, s) in self.tiros.iter().enumerate() {
            let q = area(g.x + 5.0 + (n % 3) as f32 * l, g.y + 37.0 + (n / 3) as f32 * 78.0, l, 78.0);
            if self.bot.sobre == Some(Bi::Foto(n)) { d.cheio(q, 12.0, t.aberto); }
            let f = q.folga(-3.0);
            d.cheio(f, 9.0, t.sobre);
            if let Some(b) = &self.bmps[n] { d.preencher(b, f, 9.0); }
            if s.filme { tocar(d, f.x + f.w / 2.0, f.y + f.h / 2.0, 14.0); }
            v.push((q, Bi::Foto(n), ""));
        }
        self.bot.v = v;
    }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Tempo(OLHAR) => olhar(j, &mut self.v, 24.0),
            E::Move(x, y) => {
                if self.bot.mover(x, y) { j.redesenhar(); }
                if let (Some(p), Some(Bi::Foto(n))) = (self.preso, self.bot.preso) { if (x - p.0).hypot(y - p.1) >= 5.0 { (self.preso, self.bot.preso, self.menu) = (None, None, true); let c = self.tiros[n].caminho.clone(); adiar(move || { arrastar(j, &c); j.avisar(7); }); } }
            }
            E::Saiu => if self.bot.sair() { j.redesenhar(); },
            E::Desce(x, y, _) => { self.bot.descer(x, y); self.preso = Some((x, y)); }
            E::Sobe(x, y) => { self.preso = None; if let Some(b) = self.bot.subir(x, y) { self.sair(j); match b { Bi::Jeito(m) => app::depois(m), Bi::Pasta => app::abrir_pasta(), Bi::Ajustes => adiar(|| super::opcoes::abrir(0)), Bi::Foto(n) => { let t = self.tiros[n].clone(); adiar(move || app::editar(t, None)); } } } }
            E::Direito(x, y) => if let Some(Bi::Foto(n)) = self.bot.em(x, y) { let t = self.tiros[n].clone(); self.menu = true; adiar(move || { if menu_do_tiro(t) { j.avisar(8); } else { j.avisar(7); } }); },
            E::Tempo(7) => { self.menu = false; j.mostrar(true); }
            E::Tempo(8) => self.sair(j),
            E::Foco(false) => if !self.menu { self.sair(j); },
            E::Tecla(VK_ESCAPE) => self.sair(j),
            _ => return false,
        }
        true
    }
    fn cursor(&self) -> PCWSTR { if self.bot.sobre.is_some() { IDC_HAND } else { IDC_ARROW } }
    fn dica(&self) -> Option<(String, Area)> { if let Some(Bi::Jeito(m)) = self.bot.sobre { let t = atalhos::texto(m); return (!t.is_empty()).then(|| (t, self.bot.onde(Bi::Jeito(m)).unwrap_or(area(0.0, 0.0, 0.0, 0.0)))); } if let Some(Bi::Foto(n)) = self.bot.sobre { return Some((self.tiros[n].nome(), self.bot.onde(Bi::Foto(n))?)); } self.bot.dica() }
}
/// Verdadeiro se a pessoa escolheu algo.
fn menu_do_tiro(t: Tiro) -> bool {
    let i = |icone, t: &'static str, n| item(icone, tr(t), false, Fazer::Escolha(n));
    let mut v: Vec<Item> = vec![];
    if !t.filme { v.push(i(LAPIS, "Editar", 1)); }
    v.push(i(COPIAR, "Copiar", 2));
    if !t.filme { v.push(i(FIXAR, "Fixar na tela", 3)); }
    if !t.salvo { v.push(i(SALVAR, "Salvar", 4)); }
    v.extend([i(PASTA, "Ver na pasta", 5), risco(), i(LIXO, "Mover para a Lixeira", 6)]);
    let m = tomada::sob_o_mouse();
    match menu(v) { Some(1) => app::editar(t, None), Some(2) => app::copiar_tiro(t, m), Some(3) => fixar(t, m, None), Some(4) => app::salvar(t, m), Some(5) => app::ver_na_pasta(t), Some(6) => app::apagar(&t), _ => return false }
    true
}
pub fn inicial() -> Option<Jan> {
    let p = Inicial::nova();
    let (w, h) = p.medida();
    let (m, c) = (tomada::sob_o_mouse(), tomada::mouse());
    let r = painel_em(&m, w, h, |r, l, a| { let f = ((HALO - 8.0) * m.k) as i32; ((c.x - l / 2).clamp(r.left - f, (r.right - l + f).max(r.left - f)), r.bottom - a + f) });
    let f = Inicial { tiros: p.tiros.clone(), fotos: p.fotos.clone(), bmps: vec![None; p.tiros.len()], ..Inicial::nova() };
    let j = abrir(Molde { onde: r, k: m.k, foco: true, ..Default::default() }, f).ok()?;
    p.carregar(j);
    j.avisar(OLHAR);
    j.pintar_ja();
    j.mostrar(true);
    j.tempo(OLHAR, 120);
    Some(j)
}

// ---- Faixas de controle ----

/// O contorno em volta da area em uso. Os cliques passam por ele, e as capturas nao o veem.
struct Contorno(Tinta);
impl Peca for Contorno { fn pintar(&mut self, d: &Tela, w: f32, h: f32) { d.contorno(area(0.0, 0.0, w, h), 0.0, self.0, 2.0); } }
pub fn contorno(r: RECT, k: f32, vermelho: bool) -> Jan {
    let f = (2.0 * k).ceil() as i32;
    let j = abrir(Molde { onde: RECT { left: r.left - f, top: r.top - f, right: r.right + f, bottom: r.bottom + f }, k, passa: true, ..Default::default() }, Contorno(if vermelho { VERMELHO } else { ajustes::tema().destaque })).unwrap_or(Jan(0));
    j.pintar_ja();
    j.mostrar(false);
    j
}
/// Embaixo da area, em cima ou, sem lugar, dentro.
fn perto(a: RECT, m: &Monitor, w: f32, h: f32) -> RECT {
    painel_em(m, w, h, |r, l, b| {
        let (f, g) = ((HALO * m.k) as i32, (10.0 * m.k) as i32);
        let mut y = a.bottom + g - f;
        if y + b - f > r.bottom { y = a.top - g - b + f; }
        if y + f < r.top { y = a.bottom.min(r.bottom) - g - b + f; }
        ((a.left + (larg(a) - l) / 2).clamp(r.left - f, (r.right - l + f).max(r.left - f)), y)
    })
}
#[derive(Clone, Copy, PartialEq)]
enum Bf { Pausar, Descartar, Parar }
enum Que { Gravar(Arc<Gravacao>), Rolar(Arc<Rolagem>) }
pub struct Faixa { q: Que, v: Vidro, bot: Botoes<Bf> }
fn relogio(s: f64) -> String { let s = s as u64; if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }
/// O botao e o texto mudam de tamanho com a lingua.
fn largo_da_faixa(q: &Que) -> f32 {
    let (minimo, botao) = if matches!(q, Que::Gravar(_)) { (246.0, tr("Parar")) } else { (296.0, tr("Concluir")) };
    let Ok(d) = Tela::nova(true) else { return minimo };
    let resto = if matches!(q, Que::Gravar(_)) { 170.0 } else { d.medida(&trf("Rolando a página… {0} px", &["99999"]), 13.0, true).ceil() + 24.0 };
    (resto + d.medida(botao, 13.0, false).ceil() + 41.0).max(minimo)
}
fn faixa(q: Que, a: RECT, m: Monitor) -> Jan {
    let w = largo_da_faixa(&q);
    let r = perto(a, &m, w + HALO * 2.0, 50.0 + HALO * 2.0);
    let j = abrir(Molde { onde: r, k: m.k, ..Default::default() }, Faixa { q, v: Vidro::default(), bot: Botoes::default() }).unwrap_or(Jan(0));
    // Parada: olhar o que passa atras gastaria o tempo da gravacao.
    j.avisar(OLHAR);
    j.pintar_ja();
    j.mostrar(false);
    j.tempo(1, 200);
    j
}
pub fn faixa_de_gravar(g: Arc<Gravacao>) -> Jan { let (a, m) = (g.area, g.mon); faixa(Que::Gravar(g), a, m) }
pub fn faixa_de_rolar(r: Arc<Rolagem>, a: RECT, m: Monitor) -> Jan { faixa(Que::Rolar(r), a, m) }
impl Peca for Faixa {
    fn pintar(&mut self, d: &Tela, w: f32, h: f32) {
        let (t, a) = (ajustes::tema(), miolo(w, h));
        fundo(d, a, 24.0, Some(&self.v));
        let y = a.y + 8.0;
        let mut v = vec![];
        let grava = matches!(self.q, Que::Gravar(_));
        let texto = if grava { tr("Parar") } else { tr("Concluir") };
        let l = d.medida(texto, 13.0, false).ceil() + 32.0;
        let q = area(a.x + a.w - 9.0 - l, y + 1.0, l, 32.0);
        pilula(d, &t, q, texto, Some(if grava { VERMELHO } else { t.destaque }), self.bot.sobre == Some(Bf::Parar), true);
        v.push((q, Bf::Parar, ""));
        match &self.q {
            Que::Gravar(g) => {
                d.bola(a.x + 21.0, a.y + 25.0, 5.0, Tinta { a: if g.em_pausa() { 0.3 } else { 1.0 }, ..VERMELHO });
                d.texto(&relogio(g.passou()), area(a.x + 34.0, a.y, 62.0, a.h), 13.0, true, Lado::Esq, t.texto);
                for (n, (b, i, nome)) in [(Bf::Pausar, if g.em_pausa() { TOCAR } else { PAUSA }, if g.em_pausa() { "Continuar" } else { "Pausar" }), (Bf::Descartar, LIXO, "Descartar a gravação")].into_iter().enumerate() {
                    let p = area(q.x - 78.0 + n as f32 * 36.0, y, 34.0, 34.0);
                    ferramenta(d, &t, p, i, 22.0, false, self.bot.sobre == Some(b));
                    v.push((p, b, tr(nome)));
                }
            }
            Que::Rolar(r) => { let n = r.altura.load(SeqCst); d.texto(&if n == 0 { tr("Rolando a página…").to_string() } else { trf("Rolando a página… {0} px", &[&n.to_string()]) }, area(a.x + 16.0, a.y, q.x - a.x - 20.0, a.h), 13.0, true, Lado::Esq, t.texto); }
        }
        self.bot.v = v;
    }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Tempo(OLHAR) => olhar(j, &mut self.v, 24.0),
            E::Tempo(1) => j.redesenhar(),
            E::Move(x, y) => if self.bot.mover(x, y) { j.redesenhar(); },
            E::Saiu => if self.bot.sair() { j.redesenhar(); },
            E::Desce(x, y, _) => { self.bot.descer(x, y); }
            E::Sobe(x, y) => { match (self.bot.subir(x, y), &self.q) { (Some(Bf::Pausar), Que::Gravar(g)) => g.pausar(), (Some(Bf::Descartar), Que::Gravar(g)) => g.desistir(), (Some(Bf::Parar), Que::Gravar(g)) => g.terminar(), (Some(Bf::Parar), Que::Rolar(r)) => r.parar.store(true, SeqCst), _ => {} } j.redesenhar(); }
            _ => return false,
        }
        true
    }
    fn dica(&self) -> Option<(String, Area)> { self.bot.dica() }
}

pub fn fotos(destino: &str, k: f32) -> windows::core::Result<()> {
    let m = Monitor { h: 0, area: RECT { left: 0, top: 0, right: 1920, bottom: 1080 }, livre: RECT { left: 0, top: 0, right: 1920, bottom: 1040 }, k };
    let i = degrade(1200, 780).unwrap();
    for (nome, luz, w, h, filme) in [("cartao", 0.0, 1200, 780, false), ("cartao-sobre", 1.0, 1200, 780, false), ("cartao-fino", 1.0, 200, 900, false), ("cartao-video", 0.0, 1200, 780, true)] {
        let (mut c, a, b) = novo_cartao(Tiro { filme, salvo: true, ..Tiro::de_mentira() }, &degrade(w, h).unwrap(), m, false);
        c.luz = luz;
        foto(&format!("{destino}\\{nome}.bmp"), &mut c, a + HALO * 2.0, b + HALO * 2.0, k, 0xFF808890)?;
    }
    let mut a = Aviso { icone: icones::CERTO, titulo: tr("Captura copiada").into(), nota: "Captura 2026-12-31 10.20.30.png".into(), v: Vidro::default(), desde: Instant::now(), saindo: false };
    foto(&format!("{destino}\\aviso.bmp"), &mut a, 300.0 + HALO * 2.0, 52.0 + HALO * 2.0, k, 0xFF808890)?;
    foto(&format!("{destino}\\contagem.bmp"), &mut Contagem { falta: 3, v: Vidro::default(), depois: None }, 114.0 + HALO * 2.0, 114.0 + HALO * 2.0, k, 0xFF808890)?;
    let mut p = Inicial { tiros: vec![Tiro::de_mentira(), Tiro { filme: true, ..Tiro::de_mentira() }, Tiro::de_mentira(), Tiro::de_mentira()], fotos: Arc::new(Mutex::new(vec![Some(i.reduzir(0.2)), Some(i.reduzir(0.2)), None, Some(i.reduzir(0.2))])), bmps: vec![None; 4], ..Inicial::nova() };
    p.bot.sobre = Some(Bi::Jeito(Jeito::Janela));
    let (w, h) = p.medida();
    foto(&format!("{destino}\\inicial.bmp"), &mut p, w, h, k, 0xFF808890)?;
    let g = Arc::new(Gravacao::nova(m.area, m, String::new(), false, 30, false, false, false));
    let q = Que::Gravar(g.clone());
    foto(&format!("{destino}\\faixa.bmp"), &mut Faixa { q: Que::Gravar(g), v: Vidro::default(), bot: Botoes::default() }, largo_da_faixa(&q) + HALO * 2.0, 50.0 + HALO * 2.0, k, 0xFF808890)?;
    let q = Que::Rolar(Arc::new(Rolagem { altura: 12840.into(), ..Default::default() }));
    let w = largo_da_faixa(&q);
    foto(&format!("{destino}\\faixa-rolar.bmp"), &mut Faixa { q, v: Vidro::default(), bot: Botoes::default() }, w + HALO * 2.0, 50.0 + HALO * 2.0, k, 0xFF808890)
}

// ---- Pergunta ----

/// A pergunta do Mac: icone em cima, texto no meio e os botoes empilhados. Esc vale o ultimo.
struct Pergunta { dono: Jan, icone: &'static str, titulo: Vec<String>, nota: Vec<String>, botoes: Vec<&'static str>, v: Vidro, bot: Botoes<usize>, f: Option<Box<dyn FnOnce(usize)>> }
fn montar_pergunta(dono: Jan, icone: &'static str, titulo: &str, nota: &str, botoes: &[&'static str], f: Box<dyn FnOnce(usize)>) -> Option<(Pergunta, f32)> {
    let d = Tela::nova(true).ok()?;
    let quebra = |t: &str, tam: f32| if t.is_empty() { vec![] } else { d.quebrar(t, 232.0, tam) };
    let (t, n) = (quebra(titulo, 14.0), quebra(nota, 12.0));
    let h = 18.0 + 52.0 + 12.0 + t.len() as f32 * 19.0 + 4.0 + if n.is_empty() { 0.0 } else { n.len() as f32 * 17.0 + 4.0 } + 8.0 + botoes.len() as f32 * 38.0 + 12.0;
    Some((Pergunta { dono, icone, titulo: t, nota: n, botoes: botoes.to_vec(), v: Vidro::default(), bot: Botoes::default(), f: Some(f) }, h))
}
pub fn perguntar(dono: Jan, icone: &'static str, titulo: &str, nota: &str, botoes: &[&'static str], f: impl FnOnce(usize) + 'static) {
    let Some((p, h)) = montar_pergunta(dono, icone, titulo, nota, botoes, Box::new(f)) else { return };
    let (k, r) = (dono.k(), dono.lugar());
    let (l, a) = (((272.0 + HALO * 2.0) * k).ceil() as i32, ((h + HALO * 2.0) * k).ceil() as i32);
    let (x, y) = (r.left + (larg(r) - l) / 2, r.top + (alt(r) - a) / 2);
    if let Ok(j) = abrir(Molde { onde: RECT { left: x, top: y, right: x + l, bottom: y + a }, k, foco: true, ..Default::default() }, p) { unsafe { let _ = EnableWindow(dono.h(), false); } j.avisar(OLHAR); j.pintar_ja(); j.mostrar(true); }
}
impl Pergunta { fn dizer(&mut self, j: Jan, n: usize) { let Some(f) = self.f.take() else { return }; let d = self.dono; unsafe { let _ = EnableWindow(d.h(), true); } j.fechar(); adiar(move || { if d.viva() { d.mostrar(true); } f(n); }); } }
impl Peca for Pergunta {
    fn pintar(&mut self, d: &Tela, w: f32, h: f32) {
        let (t, a) = (ajustes::tema(), miolo(w, h));
        fundo(d, a, 22.0, Some(&self.v));
        d.colorido(self.icone, area(a.x + (a.w - 52.0) / 2.0, a.y + 18.0, 52.0, 52.0));
        let mut y = a.y + 82.0;
        for l in &self.titulo { d.texto(l, area(a.x + 14.0, y, a.w - 28.0, 19.0), 14.0, true, Lado::Meio, t.texto); y += 19.0; }
        y += 4.0;
        for l in &self.nota { d.texto(l, area(a.x + 14.0, y, a.w - 28.0, 17.0), 12.0, false, Lado::Meio, t.fraco); y += 17.0; }
        let n = self.botoes.len() as f32;
        let y = a.y + a.h - 12.0 - n * 38.0;
        self.bot.v = self.botoes.iter().enumerate().map(|(i, b)| { let q = area(a.x + 18.0, y + i as f32 * 38.0, a.w - 36.0, 32.0); pilula(d, &t, q, b, (i == 0).then_some(t.destaque), self.bot.sobre == Some(i), true); (q, i, "") }).collect();
    }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Tempo(OLHAR) => olhar(j, &mut self.v, 22.0),
            E::Move(x, y) => if self.bot.mover(x, y) { j.redesenhar(); },
            E::Saiu => if self.bot.sair() { j.redesenhar(); },
            E::Desce(x, y, _) => { self.bot.descer(x, y); }
            E::Sobe(x, y) => if let Some(n) = self.bot.subir(x, y) { self.dizer(j, n); },
            E::Tecla(VK_RETURN) => self.dizer(j, 0),
            E::Tecla(VK_ESCAPE) | E::Fechar => { let n = self.botoes.len() - 1; self.dizer(j, n); }
            _ => return false,
        }
        true
    }
}
pub fn foto_da_pergunta(destino: &str, k: f32) -> windows::core::Result<()> {
    let (mut p, h) = montar_pergunta(Jan(0), icones::FOTO, tr("Quer salvar o que você mudou?"), "Captura 2026-12-31 10.20.30.png", &[tr("Salvar"), tr("Não salvar"), tr("Cancelar")], Box::new(|_| {})).unwrap();
    foto(&format!("{destino}\\pergunta.bmp"), &mut p, 272.0 + HALO * 2.0, h + HALO * 2.0, k, 0xFF808890)
}
