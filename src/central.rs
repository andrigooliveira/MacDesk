//! Os Ajustes de tudo, numa janela so: os aplicativos de um lado, as secoes do escolhido no meio e a pagina a direita.
//! Cada aplicativo desenha a propria pagina; as colunas, o fechar e o vai e vem entre eles ficam aqui. A janela tem uma linha so dela.
use crate::ajustes::tema_claro;
use crate::snap::peca::*;
use crate::snap::tomada::{self, alt, larg};
use crate::tela::*;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::SeqCst};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::Graphics::Dwm::{DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

pub const LARGO: f32 = 1107.0; pub const ALTO: f32 = 860.0;
/// Onde comeca a pagina, e onde comecam as linhas dela.
pub const LADO: f32 = 358.0; pub const TOPO: f32 = 62.0; pub const LINHA: f32 = 38.0;
const APPS: f32 = 162.0; const PASSO: f32 = 40.0; const COMECO: f32 = 25.0;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum App { Windows, Desk, Bar, Files, Snap, Tv, Task, View }
use App::*;
/// O nome e o icone de cada um; zero: o desenho do Windows, que nao esta no programa.
pub const TODOS: [(App, &str, usize); 8] = [(Windows, "Windows", 0), (Desk, "MacDesk", 1), (Bar, "MacBar", 7), (Files, "MacFiles", 6), (Snap, "MacSnap", 5), (Tv, "MacTV", 3), (Task, "MacTask", 2), (View, "MacView", 4)];
pub enum Icone { Cor(&'static str), Azulejo(&'static str, (u32, u32)), Simbolo(&'static str) }
pub struct Secao { pub nome: String, pub icone: Icone }
pub fn secao(nome: &str, i: &'static str) -> Secao { Secao { nome: nome.into(), icone: Icone::Cor(i) } }
/// A pagina de um aplicativo: desenha so o que fica a direita de `LADO`.
pub trait Pagina: Peca {
    fn secoes(&self) -> Vec<Secao>;
    fn aba(&self) -> usize;
    fn ir(&mut self, j: Jan, n: usize);
    /// A mao na barra de rolagem: ate onde a pagina desce.
    fn rolar_para(&mut self, _: f32) {}
    /// O que se pediu de fora, na ordem das secoes.
    fn de_fora(&mut self, q: u32) -> usize { q as usize }
}
pub fn tema() -> Tema { let c = tema_claro(); let p = |claro, escuro| tinta(if c { claro } else { escuro }); Tema { fundo: p(0xFFEBEBEE, 0xFF252527), lado: p(0xFFE0E0E3, 0xFF2E2E2F), cartao: p(0xB8FFFFFF, 0x17FFFFFF), ..crate::tela::tema(c) } }
const CASA: Casa = Casa { classe: "MacDesk.Ajustes", icone: 1, claro: tema_claro, tema };

// ---- O que as paginas tem em comum ----

/// Onde comecam e terminam os cartoes.
pub fn margens(w: f32) -> (f32, f32) { (LADO + 24.0, w - 25.0) }
pub fn nome_da_pagina(d: &Tela, t: &Tema, s: &str) { d.texto(s, area(LADO + 24.0, 20.0, 420.0, 30.0), 20.0, true, Lado::Esq, t.texto); }
pub fn titulo(d: &Tela, t: &Tema, s: &str, x: f32, y: &mut f32) { d.texto(s, area(x + 2.0, *y, 500.0, 24.0), 13.0, true, Lado::Esq, t.texto); *y += 28.0; }
pub fn nota(d: &Tela, t: &Tema, s: &str, x: f32, dir: f32, y: &mut f32) { *y -= 8.0; for l in d.quebrar_em(s, dir - x - 8.0, 11.5, 4) { d.texto(&l, area(x + 2.0, *y, dir - x, 18.0), 11.5, false, Lado::Esq, t.fraco); *y += 18.0; } *y += 12.0; }
pub fn cartao(d: &Tela, t: &Tema, a: Area) { d.cheio(a, 12.0, t.cartao); }
/// Uma linha do cartao, com o nome. Devolve onde o que vai a direita termina e o meio dela.
pub fn linha(d: &Tela, t: &Tema, a: Area, n: usize, nome: &str) -> (f32, f32) {
    let y = a.y + 2.0 + n as f32 * LINHA;
    if n > 0 { d.linha(a.x + 12.0, y, a.w - 24.0, t.sobre); }
    d.texto(nome, area(a.x + 12.0, y, a.w - 24.0, LINHA), 13.0, false, Lado::Esq, t.texto);
    (a.x + a.w - 12.0, y + LINHA / 2.0)
}
pub fn rolagem(d: &Tela, t: &Tema, w: f32, h: f32, rolou: f32, sobra: f32) { polegar(d, t, w, TOPO, h - TOPO - 6.0, h - TOPO, rolou, sobra); }
/// A barra de rolagem da pagina: onde corre, o tamanho do pedaco que se pega e ate onde a pagina desce.
#[derive(Clone, Copy)]
struct Trilha { pista: Area, pega: f32, rolou: f32, sobra: f32 }
impl Trilha {
    fn pega_y(&self) -> f32 { self.pista.y + (self.pista.h - self.pega) * (self.rolou / self.sobra).clamp(0.0, 1.0) }
    /// Ate onde a pagina desce com o topo do pedaco aqui.
    fn para(&self, y: f32) -> f32 { ((y - self.pista.y) / (self.pista.h - self.pega).max(1.0)).clamp(0.0, 1.0) * self.sobra }
}
thread_local! { static TRILHA: Cell<Option<Trilha>> = const { Cell::new(None) }; static ACESA: Cell<bool> = const { Cell::new(false) }; }
/// `visto`: quanto da pagina cabe de uma vez.
#[allow(clippy::too_many_arguments)]
pub fn polegar(d: &Tela, t: &Tema, w: f32, y: f32, alto: f32, visto: f32, rolou: f32, sobra: f32) {
    if sobra <= 0.0 { return; }
    let r = Trilha { pista: area(w - 18.0, y, 18.0, alto), pega: (alto * visto / (visto + sobra)).max(36.0), rolou, sobra };
    TRILHA.set(Some(r));
    let l = if ACESA.get() { 9.0 } else { 6.0 };
    d.cheio(area(w - 9.0 - l / 2.0, r.pega_y(), l, r.pega), l / 2.0, if ACESA.get() { t.fraco } else { t.trilho });
}
/// O topo da pagina arrasta a janela, menos em cima do que se clica.
pub fn no_topo(y: f32, livre: bool) -> Zona { if y < 44.0 && livre { Zona::Titulo } else { Zona::Dentro } }

// ---- Abrir ----

static ABERTA: AtomicIsize = AtomicIsize::new(0); static VIVA: AtomicBool = AtomicBool::new(false);
static PEDIDO: Mutex<Option<(App, Option<u32>)>> = Mutex::new(None);
/// A secao em que cada um ficou.
static LEMBRA: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];
static ULTIMO: AtomicU32 = AtomicU32::new(0);
/// De qualquer linha: abre neste aplicativo, ou leva para ele a que ja esta aberta. Sem secao, a de antes.
pub fn abrir(app: App, secao: Option<u32>) { crate::casa::pedir(crate::casa::Pedido::Ajustes(app as u8, secao)); }
/// A casa pede por aqui. Verdadeiro: falta uma linha para a janela.
pub fn atender(app: u8, secao: Option<u32>) -> bool {
    let Some(a) = TODOS.get(app as usize) else { return false };
    *PEDIDO.lock().unwrap() = Some((a.0, secao));
    let j = ABERTA.load(SeqCst);
    if j != 0 && entregar_a(j, Box::new(move || { Jan(j).avisar(IR); trazer(Jan(j)); })) { return false; }
    !VIVA.swap(true, SeqCst)
}
pub fn fechar() { let j = ABERTA.load(SeqCst); if j != 0 { unsafe { let _ = PostMessageW(Some(Jan(j).h()), WM_CLOSE, Default::default(), Default::default()); } } }
/// Algo mudou fora daqui: a pagina deste aplicativo, se for a que se ve, le de novo.
pub fn mudou(app: App) { let j = ABERTA.load(SeqCst); if j != 0 && ULTIMO.load(SeqCst) == app as u32 { entregar_a(j, Box::new(move || Jan(j).avisar(MUDOU))); } }
/// Roda na linha da janela, se ela ainda estiver aberta.
pub fn entregar(f: Box<dyn FnOnce() + Send>) -> bool { entregar_a(ABERTA.load(SeqCst), f) }
pub fn janela() -> Jan { Jan(ABERTA.load(SeqCst)) }
fn trazer(j: Jan) { unsafe { if IsIconic(j.h()).as_bool() { let _ = ShowWindow(j.h(), SW_RESTORE); } } j.mostrar(true); }
const IR: usize = 90; pub const MUDOU: usize = 91; const CABER: usize = 92;
/// O laco da janela, numa linha so dela.
pub fn rodar() {
    unsafe {
        let (app, secao) = PEDIDO.lock().unwrap().take().unwrap_or((Windows, None));
        let m = tomada::sob_o_mouse();
        let (r, k) = medida(m.livre, m.k);
        let _ = k;
        if let Ok(j) = crate::snap::peca::abrir(Molde { titulo: "Ajustes".into(), onde: r, k: m.k, comum: true, fixa: true, modo: Modo::Placa, leve: true, oculta: false, casa: CASA, ..Default::default() }, Central::nova(app)) {
            ABERTA.store(j.0, SeqCst);
            // So a sombra do Windows em volta, sem a linha da borda.
            let _ = DwmSetWindowAttribute(j.h(), DWMWA_BORDER_COLOR, &DWMWA_COLOR_NONE as *const _ as *const _, 4);
            j.avisar(CABER);
            if let Some(s) = secao { *PEDIDO.lock().unwrap() = Some((app, Some(s))); }
            j.avisar(IR);
            drenar();
            j.mostrar(true);
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); drenar(); }
        }
        ABERTA.store(0, SeqCst);
        VIVA.store(false, SeqCst);
        // Pediram de novo enquanto ela fechava.
        if let Some((a, s)) = PEDIDO.lock().unwrap().take() { abrir(a, s); }
    }
}
/// O lugar, no meio do monitor, com as bordas que o Windows poe em volta; numa tela pequena, tudo encolhe junto.
fn medida(t: RECT, k: f32) -> (RECT, f32) {
    let k = k.min(larg(t) as f32 / (LARGO + 8.0)).min(alt(t) as f32 / (ALTO + 8.0));
    let b = unsafe { let d = (k * 96.0) as u32; GetSystemMetricsForDpi(SM_CXFRAME, d) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, d) };
    let (l, a) = ((LARGO * k).round() as i32 + b * 2, (ALTO * k).round() as i32 + b);
    let (x, y) = (t.left + (larg(t) - l) / 2, t.top + (alt(t) - a) / 2);
    (RECT { left: x, top: y, right: x + l, bottom: y + a }, k)
}
fn pagina(app: App) -> Box<dyn Pagina> {
    match app {
        Windows => Box::new(crate::ajustar::Janelas::nova()),
        Desk => Box::new(crate::bar::opcoes::nova(true)),
        Bar => Box::new(crate::bar::opcoes::nova(false)),
        Files => Box::new(crate::files::opcoes::nova()),
        Snap => Box::new(crate::snap::opcoes::nova()),
        Tv => Box::new(crate::tv::editor::nova()),
        Task => Box::new(crate::task::opcoes::nova()),
        View => Box::new(crate::view::opcoes::nova()),
    }
}

// ---- A janela ----

#[derive(Clone, Copy, PartialEq, Debug)]
enum Ac { App(usize), Secao(usize), Fechar }
struct Central { app: App, pag: Box<dyn Pagina>, bot: Botoes<Ac>, /** O clique comecou na pagina: tudo vai para ela ate soltar. */ pega: bool, /** A mao na barra de rolagem: de onde, dentro do pedaco, ela pegou. */ puxa: Option<f32>, desce: f32, sobra: f32, figs: HashMap<(usize, i32), Option<ID2D1Bitmap>> }
impl Central {
    fn nova(app: App) -> Central { ULTIMO.store(app as u32, SeqCst); Central { app, pag: pagina(app), bot: Botoes::default(), pega: false, puxa: None, desce: 0.0, sobra: 0.0, figs: HashMap::new() } }
    fn trocar(&mut self, j: Jan, app: App) {
        if app == self.app { return; }
        // O que sai guarda o que faltava, e os relogios dele param.
        self.pag.evento(j, E::Cru(WM_DESTROY, 0, 0));
        for t in 1..10 { j.parar(t); }
        *self = Central { figs: std::mem::take(&mut self.figs), ..Central::nova(app) };
        self.pag.evento(j, E::Placa);
        self.comecar(j, None);
    }
    /// A pagina acabou de chegar: ja na secao certa.
    fn comecar(&mut self, j: Jan, secao: Option<u32>) { let n = match secao { Some(q) => self.pag.de_fora(q), // Lembrar nao pode cair em quem cria algo.
            None => { let n = LEMBRA[self.app as usize].load(SeqCst) as usize; if self.pag.secoes().get(n).is_some_and(|s| matches!(s.icone, Icone::Simbolo(_))) { 0 } else { n } } }; let n = n.min(self.pag.secoes().len().saturating_sub(1)); self.pag.ir(j, n); self.pag.evento(j, E::Foco(true)); }
    fn fazer(&mut self, j: Jan, a: Ac) { match a { Ac::App(n) => self.trocar(j, TODOS[n].0), Ac::Secao(n) => self.pag.ir(j, n), Ac::Fechar => j.fechar() } }
    fn logo(&mut self, d: &Tela, n: usize, a: Area) {
        let icone = TODOS[n].2;
        if icone == 0 {
            d.ladrilho(area(a.x + 0.9, a.y + 0.9, a.w - 1.8, a.h - 1.8), 6.1, (0xFF0A8DF5, 0xFF0078E0));
            for (x, y) in [(5.1, 5.1), (14.5, 5.1), (5.1, 14.5), (14.5, 14.5)] { d.cheio(area(a.x + x, a.y + y, 8.5, 8.5), 0.0, tinta(0xFFFFFFFF)); }
            return;
        }
        let px = (a.w * d.escala()).round() as i32;
        if let Some(b) = self.figs.entry((icone, px)).or_insert_with(|| figura(icone, px).and_then(|p| d.imagem(px as u32, px as u32, &p))) { d.por(b, a, 1.0); }
    }
}
/// Um icone do proprio programa, no tamanho exato.
fn figura(icone: usize, px: i32) -> Option<Vec<u8>> {
    unsafe {
        let i = LoadImageW(Some(GetModuleHandleW(None).ok()?.into()), PCWSTR(icone as *const u16), IMAGE_ICON, px, px, LR_DEFAULTCOLOR).ok()?;
        let i = HICON(i.0);
        let dc = CreateCompatibleDC(None);
        let r = quadro(dc, px, px).map(|(b, p)| {
            let antes = SelectObject(dc, b.into());
            let _ = DrawIconEx(dc, 0, 0, i, px, px, 0, None, DI_NORMAL);
            let _ = GdiFlush();
            let v = std::slice::from_raw_parts(p as *const u8, (px * px * 4) as usize).to_vec();
            SelectObject(dc, antes);
            let _ = DeleteObject(b.into());
            v
        });
        let _ = DeleteDC(dc);
        let _ = DestroyIcon(i);
        r
    }
}
impl Peca for Central {
    fn pintar(&mut self, d: &Tela, w: f32, h: f32) {
        let t = tema();
        let mut v = vec![];
        d.cheio(area(0.0, 0.0, w, h), 0.0, t.fundo);
        TRILHA.set(None);
        self.pag.pintar(d, w, h);
        LEMBRA[self.app as usize].store(self.pag.aba() as u32, SeqCst);
        d.cheio(area(0.0, 0.0, APPS, h), 0.0, t.lado);
        d.cheio(area(APPS, 0.0, LADO - APPS, h), 0.0, t.fundo);
        for x in [APPS, LADO - 1.0] { d.cheio(area(x, 0.0, 1.0, h), 0.0, t.borda); }
        for (n, (app, nome, _)) in TODOS.into_iter().enumerate() {
            let q = area(11.0, COMECO + n as f32 * PASSO, 141.0, 36.0);
            if app == self.app { d.cheio(q, 8.0, t.trilho); } else if self.bot.sobre == Some(Ac::App(n)) { d.cheio(q, 8.0, t.sobre); }
            self.logo(d, n, area(q.x + 4.0, q.y + 4.0, 28.0, 28.0));
            d.texto(nome, area(q.x + 42.0, q.y, q.w - 46.0, q.h), 13.0, false, Lado::Esq, t.texto);
            v.push((q, Ac::App(n), ""));
        }
        let (s, aba) = (self.pag.secoes(), self.pag.aba());
        self.sobra = (COMECO * 2.0 + s.len() as f32 * PASSO - 4.0 - h).max(0.0);
        self.desce = self.desce.min(self.sobra);
        d.cortar(area(APPS + 1.0, 0.0, LADO - APPS - 2.0, h), || for (n, s) in s.iter().enumerate() {
            let q = area(APPS + 11.0, COMECO + n as f32 * PASSO - self.desce, 175.0, 36.0);
            let aqui = n == aba;
            if aqui { d.cheio(q, 9.0, t.destaque); } else if self.bot.sobre == Some(Ac::Secao(n)) { d.cheio(q, 9.0, t.sobre); }
            let i = area(q.x + 9.0, q.y + 7.0, 22.0, 22.0);
            let cor = if aqui { tinta(0xFFFFFFFF) } else { t.texto };
            match s.icone {
                // No azul da escolhida, os desenhos azuis sumiriam.
                Icone::Cor(c) => { if aqui { d.cheio(i.folga(1.0), 6.0, tinta(0xFFFFFFFF)); } d.colorido(c, i.folga(if aqui { -2.5 } else { -1.0 })); }
                Icone::Azulejo(c, cores) => d.azulejo(i, cores, c), Icone::Simbolo(c) => d.simbolo(c, i, 13.0, cor) }
            d.texto(&s.nome, area(q.x + 40.0, q.y, q.w - 46.0, q.h), 13.0, false, Lado::Esq, cor);
            v.push((q, Ac::Secao(n), ""));
        });
        let q = area(w - 42.0, 14.0, 28.0, 28.0);
        let em = self.bot.sobre == Some(Ac::Fechar);
        if em { d.cheio(q, 14.0, tinta(0xFFC42B1C)); }
        d.simbolo("\u{E8BB}", q, 10.0, if em { tinta(0xFFFFFFFF) } else { t.fraco });
        v.push((q, Ac::Fechar, ""));
        self.bot.v = v;
    }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Placa => { self.figs.clear(); self.pag.evento(j, e); }
            E::Tempo(IR) => { let p = PEDIDO.lock().unwrap().take(); match p { Some((a, s)) => { let outro = a != self.app; self.trocar(j, a); if s.is_some() || !outro { if s.is_some() { self.comecar(j, s); } } } None => self.comecar(j, None) } j.redesenhar(); }
            E::Tempo(CABER) => caber(j, true),
            E::Medida => { adiar(move || caber(j, false)); self.pag.evento(j, e); }
            E::Move(x, y) => {
                if let (Some(de), Some(r)) = (self.puxa, TRILHA.get()) { self.pag.rolar_para(r.para(y - de)); j.redesenhar(); return true; }
                if self.pega { return self.pag.evento(j, e); }
                if self.bot.mover(x, y) { j.redesenhar(); }
                let na_barra = self.bot.sobre.is_none() && TRILHA.get().is_some_and(|r| r.pista.tem(x, y));
                if ACESA.replace(na_barra) != na_barra { j.redesenhar(); }
                self.pag.evento(j, if x < LADO || na_barra || self.bot.sobre.is_some() { E::Saiu } else { e });
            }
            E::Saiu => { if self.bot.sair() | (self.puxa.is_none() && ACESA.replace(false)) { j.redesenhar(); } self.pag.evento(j, e); }
            E::Desce(x, y, _) if TRILHA.get().is_some_and(|r| r.pista.tem(x, y)) => if let Some(r) = TRILHA.get() {
                // Fora do pedaco, ele vem para baixo do mouse.
                let de = y - r.pega_y();
                let de = if (0.0..r.pega).contains(&de) { de } else { r.pega / 2.0 };
                self.pag.evento(j, E::Foco(false));
                (self.puxa, self.bot.preso) = (Some(de), None);
                self.pag.rolar_para(r.para(y - de));
                j.redesenhar();
            },
            E::Desce(x, y, _) => if self.bot.descer(x, y).is_some() || x < LADO { self.pag.evento(j, E::Foco(false)); } else { self.pega = true; self.pag.evento(j, e); },
            E::Sobe(x, y) if self.puxa.take().is_some() => { self.evento(j, E::Move(x, y)); }
            E::Sobe(x, y) => if std::mem::take(&mut self.pega) { self.pag.evento(j, e); if self.bot.mover(x, y) { j.redesenhar(); } } else if let Some(a) = self.bot.subir(x, y) { self.fazer(j, a); j.redesenhar(); },
            E::Roda(n, x, _) if x < LADO => { self.desce = (self.desce - n * 60.0).clamp(0.0, self.sobra); j.redesenhar(); }
            E::Tecla(VK_F4) if teclas().2 => return false,
            E::Tecla(VK_W) if teclas().0 => j.fechar(),
            E::Cru(WM_DESTROY, ..) => { self.pag.evento(j, e); ABERTA.store(0, SeqCst); unsafe { PostQuitMessage(0); } }
            e => return self.pag.evento(j, e),
        }
        true
    }
    fn zona(&self, x: f32, y: f32) -> Zona { if self.bot.em(x, y).is_some() { Zona::Dentro } else if x < LADO { no_topo(y, true) } else if TRILHA.get().is_some_and(|r| r.pista.tem(x, y)) { Zona::Dentro } else { self.pag.zona(x, y) } }
    fn cursor(&self) -> PCWSTR { if self.bot.sobre.is_some() { IDC_HAND } else if ACESA.get() { IDC_ARROW } else { self.pag.cursor() } }
    fn dica(&self) -> Option<(String, Area)> { self.pag.dica() }
}
/// Na tela em que ela esta, com a pagina sempre inteira.
fn caber(j: Jan, meio: bool) {
    unsafe {
        if !j.viva() || IsIconic(j.h()).as_bool() { return; }
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromWindow(j.h(), MONITOR_DEFAULTTONEAREST), &mut i);
        let (r, k) = medida(i.rcWork, GetDpiForWindow(j.h()) as f32 / 96.0);
        let a = j.lugar();
        j.escala(k);
        if (larg(a), alt(a)) == (larg(r), alt(r)) { return; }
        let (x, y) = if meio { (r.left, r.top) } else { (a.left, a.top) };
        let _ = SetWindowPos(j.h(), None, x, y, larg(r), alt(r), SWP_NOZORDER | SWP_NOACTIVATE);
        j.redesenhar();
    }
}

/// Cada secao de cada um, sem abrir janela.
pub fn fotos(destino: &str, quais: &[&str], k: f32) -> windows::core::Result<()> {
    for (claro, tom) in [(1, "claro"), (2, "escuro")] { crate::ajustes::TOM.store(claro, SeqCst); for (app, nome, _) in TODOS {
        if !quais.is_empty() && !quais.iter().any(|q| q.eq_ignore_ascii_case(nome)) { continue; }
        let n = Central::nova(app).pag.secoes().len();
        for s in 0..n {
            let mut c = Central::nova(app);
            // Abrir a secao do "Novo cenario" criaria um.
            if matches!(c.pag.secoes()[s].icone, Icone::Simbolo(_)) { continue; }
            c.pag.ir(Jan(0), s);
            if app == Windows { crate::ajustar::aprontar(); }
            foto(&format!("{destino}\\{}-{s}-{tom}.bmp", nome.to_lowercase()), &mut c, LARGO, ALTO, k, 0xFF000000)?;
            c.pag.evento(Jan(0), E::Cru(WM_DESTROY, 0, 0));
        }
    } }
    Ok(())
}
