//! O que todas as janelas do MacSnap tem em comum. Cada uma so diz o que desenha e o que faz com o mouse e o teclado;
//! o que abre, fecha ou roda outra janela vai para uma fila, e acontece quando ninguem esta usando o estado.
use super::tomada::{Monitor, alt, larg};
use super::vidro::{Vidro, receita};
use super::{ajustes, icones};
use crate::ajustes::largo;
use crate::tela::*;
use crate::view::placa::Placa;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::atomic::{AtomicIsize, Ordering::SeqCst};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, PCWSTR, Result, w};

/// Os lugares vem na medida do desenho, sem a escala do monitor.
#[derive(Clone, Debug)]
pub enum E { Move(f32, f32), Desce(f32, f32, bool), Sobe(f32, f32), Direito(f32, f32), Meio(f32, f32), /** Os botoes de lado do mouse; verdadeiro avanca. */ Lateral(bool), Saiu, Roda(f32, f32, f32), Tecla(VIRTUAL_KEY), Solta(VIRTUAL_KEY), Letra(char), Tempo(usize), Foco(bool), Fechar, Medida, Placa, Tema, Cru(u32, usize, isize) }
#[derive(Clone, Copy, PartialEq)]
pub enum Zona { Dentro, Titulo, Maximizar }
pub trait Peca {
    fn pintar(&mut self, d: &Tela, w: f32, h: f32);
    /// So o pedaco pedido em `redesenhar_so`.
    fn pintar_so(&mut self, d: &Tela, w: f32, h: f32) { self.pintar(d, w, h); }
    /// Verdadeiro quando a peca cuidou do que veio.
    fn evento(&mut self, _j: Jan, _e: E) -> bool { false }
    fn cursor(&self) -> PCWSTR { IDC_ARROW }
    fn dica(&self) -> Option<(String, Area)> { None }
    fn zona(&self, _x: f32, _y: f32) -> Zona { Zona::Dentro }
}
/// De que modulo e a janela: o nome da classe, o icone e as cores.
#[derive(Clone, Copy)]
pub struct Casa { pub classe: &'static str, pub icone: usize, pub claro: fn() -> bool, pub tema: fn() -> Tema }
pub const DO_SNAP: Casa = Casa { classe: "MacSnap.Janela", icone: 5, claro: ajustes::claro, tema: ajustes::tema };
#[derive(Clone, Copy, PartialEq)]
pub enum Modo { Nada, Camada, Placa }
pub struct Molde { pub titulo: String, pub onde: RECT, pub k: f32, pub modo: Modo, /** Com `Modo::Placa`: desenha sem o driver de video. Para janelas so de texto e icones. */ pub leve: bool,
    /// Janela de verdade, com lugar na barra de tarefas; senao, um painel por cima de tudo.
    pub comum: bool, pub foco: bool, pub passa: bool,
    /// Some das capturas e gravacoes, mas continua a vista.
    pub oculta: bool, pub minimo: (f32, f32), pub fixa: bool, pub casa: Casa }
impl Default for Molde { fn default() -> Self { Molde { titulo: "MacSnap".into(), onde: RECT::default(), k: 1.0, modo: Modo::Camada, leve: false, comum: false, foco: false, passa: false, oculta: true, minimo: (0.0, 0.0), fixa: false, casa: DO_SNAP } } }

struct Caixa { peca: RefCell<Box<dyn Peca>>, modo: Modo, leve: bool, tela: Option<Tela>, placa: RefCell<Option<Placa>>, k: Cell<f32>, forca: Cell<u8>, molde: (bool, (f32, f32), bool), pedido: Cell<bool>, so: Cell<Option<RECT>>, dentro: Cell<bool>, dica: RefCell<Option<(String, Area)>>, casa: Casa }
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Jan(pub isize);
const PINTAR: u32 = WM_APP + 40; const LINHA: u32 = WM_APP + 41; pub const BANDEJA: u32 = WM_APP + 42;
const DICA: usize = 9001;
static APOIO: AtomicIsize = AtomicIsize::new(0);
thread_local! {
    static FILA: RefCell<VecDeque<Box<dyn FnOnce()>>> = const { RefCell::new(VecDeque::new()) };
    static PINTANDO: Cell<isize> = const { Cell::new(0) };
    static USOS: Cell<u32> = const { Cell::new(0) };
    static DRENANDO: Cell<bool> = const { Cell::new(false) };
    static COM_DICA: Cell<isize> = const { Cell::new(0) };
}
/// Faz logo depois, com o estado livre.
pub fn adiar(f: impl FnOnce() + 'static) { FILA.with_borrow_mut(|v| v.push_back(Box::new(f))); }
/// A janela que esta sendo desenhada agora. Nas fotos nao ha nenhuma.
pub fn pintando() -> Option<Jan> { Some(Jan(PINTANDO.get())).filter(|j| j.0 != 0) }
pub fn drenar() {
    if USOS.get() > 0 || DRENANDO.replace(true) { return; }
    while USOS.get() == 0 { let Some(f) = FILA.with_borrow_mut(|v| v.pop_front()) else { break }; f(); }
    DRENANDO.set(false);
}
/// Para menus e dialogos, que rodam as mensagens por dentro: a fila segue andando.
pub fn modal<T>(f: impl FnOnce() -> T) -> T { let d = DRENANDO.replace(false); let r = f(); DRENANDO.set(d); r }
/// De outra linha para a das janelas. Falso se o MacSnap ja fechou.
pub fn na_linha(f: impl FnOnce() + Send + 'static) -> bool { entregar_a(APOIO.load(SeqCst), Box::new(f)) }
/// O mesmo, para a linha dona desta janela. Falso se ela ja fechou.
pub fn entregar_a(apoio: isize, f: Box<dyn FnOnce() + Send>) -> bool {
    if apoio == 0 { return false; }
    let p = Box::into_raw(Box::new(f));
    unsafe { PostMessageW(Some(HWND(apoio as *mut _)), LINHA, WPARAM(0), LPARAM(p as isize)).is_ok() || { drop(Box::from_raw(p)); false } }
}
pub fn apoio() -> isize { APOIO.load(SeqCst) }
pub fn por_apoio(j: isize) { APOIO.store(j, SeqCst); }

impl Jan {
    pub fn h(self) -> HWND { HWND(self.0 as *mut _) }
    fn caixa(self) -> Option<Rc<Caixa>> { unsafe { let p = GetWindowLongPtrW(self.h(), GWLP_USERDATA) as *const Caixa; if p.is_null() { return None; } Rc::increment_strong_count(p); Some(Rc::from_raw(p)) } }
    pub fn viva(self) -> bool { self.0 != 0 && unsafe { IsWindow(Some(self.h())).as_bool() } }
    pub fn k(self) -> f32 { self.caixa().map_or(1.0, |c| c.k.get()) }
    pub fn redesenhar(self) { if let Some(c) = self.caixa() { c.so.set(None); if !c.pedido.replace(true) { unsafe { if c.modo == Modo::Placa { let _ = InvalidateRect(Some(self.h()), None, false); } else { let _ = PostMessageW(Some(self.h()), PINTAR, WPARAM(0), LPARAM(0)); } } } } }
    /// So este pedaco, em pontos de tela da janela. Se ja ha um desenho inteiro pedido, ele basta. Vale nas janelas em camada.
    pub fn redesenhar_so(self, r: RECT) { if let Some(c) = self.caixa() { if c.modo == Modo::Camada && !c.pedido.get() { self.redesenhar(); c.so.set(Some(r)); } } }
    pub fn fechar(self) { adiar(move || unsafe { if self.viva() { let _ = DestroyWindow(self.h()); } }); }
    pub fn tempo(self, id: usize, ms: u32) { unsafe { SetTimer(Some(self.h()), id, ms, None); } }
    pub fn parar(self, id: usize) { unsafe { let _ = KillTimer(Some(self.h()), id); } }
    pub fn lugar(self) -> RECT { let mut r = RECT::default(); unsafe { let _ = GetWindowRect(self.h(), &mut r); } r }
    pub fn mover(self, x: i32, y: i32) { adiar(move || unsafe { let _ = SetWindowPos(self.h(), None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); }); }
    pub fn por(self, r: RECT) { adiar(move || { unsafe { let _ = SetWindowPos(self.h(), None, r.left, r.top, larg(r), alt(r), SWP_NOZORDER | SWP_NOACTIVATE); } self.redesenhar(); }); }
    /// De 0 a 1; so nos paineis.
    pub fn forca(self, f: f32) { if let Some(c) = self.caixa() { c.forca.set((f.clamp(0.0, 1.0) * 255.0) as u8); self.redesenhar(); } }
    pub fn mostrar(self, foco: bool) { unsafe { let _ = ShowWindow(self.h(), if foco { SW_SHOW } else { SW_SHOWNOACTIVATE }); if foco { if !SetForegroundWindow(self.h()).as_bool() || GetForegroundWindow() != self.h() { crate::files::alheias::na_frente(self.0); } let _ = SetFocus(Some(self.h())); } } }
    pub fn cloaca(self, sim: bool) { let v = windows::core::BOOL::from(sim); unsafe { let _ = DwmSetWindowAttribute(self.h(), DWMWA_CLOAK, &v as *const _ as *const _, 4); } }
    /// Muda a escala do que e desenhado; quem chama acerta o tamanho.
    pub fn escala(self, k: f32) { if let Some(c) = self.caixa() { c.k.set(k); } }
    /// De fora para a propria janela: chega como um `Tempo`, com o estado livre.
    pub fn avisar(self, id: usize) { adiar(move || if let Some(c) = self.caixa() { dar(self, &c, E::Tempo(id)); }); }
    /// O miolo, sem a folga da sombra.
    pub fn miolo(self) -> RECT { let (r, f) = (self.lugar(), (HALO * self.k()).round() as i32); RECT { left: r.left + f, top: r.top + f, right: r.right - f, bottom: r.bottom - f } }
    /// Um quadro de video na mesma placa que desenha a janela.
    pub fn filme(self, w: u32, h: u32) -> Option<crate::view::placa::Filme> { let c = self.caixa()?; let g = c.placa.try_borrow().ok()?; g.as_ref()?.filme(w, h).ok() }
    pub fn pintar_ja(self) { if let Some(c) = self.caixa() { pintar(self, &c); } }
}
pub fn apertada(t: VIRTUAL_KEY) -> bool { unsafe { GetKeyState(t.0 as i32) < 0 } }
/// Ctrl, Shift e Alt.
pub fn teclas() -> (bool, bool, bool) { (apertada(VK_CONTROL), apertada(VK_SHIFT), apertada(VK_MENU)) }

pub fn abrir(m: Molde, p: impl Peca + 'static) -> Result<Jan> {
    unsafe {
        let eu = GetModuleHandleW(None)?;
        let icone = LoadIconW(Some(eu.into()), PCWSTR(m.casa.icone as *const u16)).unwrap_or_default();
        let classe = largo(m.casa.classe);
        for c in [w!("MacDesk.Snap"), PCWSTR(classe.as_ptr())] { RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, style: CS_DBLCLKS, lpfnWndProc: Some(mensagens), hInstance: eu.into(), hIcon: icone, hIconSm: icone, lpszClassName: c, ..Default::default() }); }
        let mut ex = WINDOW_EX_STYLE(0);
        if !m.comum && m.modo != Modo::Nada { ex |= WS_EX_TOPMOST | WS_EX_TOOLWINDOW; }
        if m.modo == Modo::Camada { ex |= WS_EX_LAYERED; }
        if !m.comum && !m.foco { ex |= WS_EX_NOACTIVATE; }
        if m.passa { ex |= WS_EX_TRANSPARENT; }
        let estilo = if !m.comum { WS_POPUP } else if m.fixa { WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX } else { WS_OVERLAPPEDWINDOW };
        let t = largo(&m.titulo);
        let h = CreateWindowExW(ex, if m.comum { PCWSTR(classe.as_ptr()) } else { w!("MacDesk.Snap") }, PCWSTR(t.as_ptr()), estilo, m.onde.left, m.onde.top, larg(m.onde), alt(m.onde), None, None, Some(eu.into()), None)?;
        let k = if m.comum { GetDpiForWindow(h) as f32 / 96.0 } else { m.k };
        let c = Caixa { peca: RefCell::new(Box::new(p)), modo: m.modo, leve: m.leve, tela: if m.modo == Modo::Camada { Some(Tela::nova(true)?) } else { None }, placa: RefCell::new(None), k: Cell::new(k), forca: Cell::new(255), molde: (m.comum, m.minimo, m.fixa), pedido: Cell::new(false), so: Cell::new(None), dentro: Cell::new(false), dica: RefCell::new(None), casa: m.casa };
        SetWindowLongPtrW(h, GWLP_USERDATA, Rc::into_raw(Rc::new(c)) as isize);
        // No ensaio, da para ver como ficou.
        if m.oculta && !(crate::ajustes::TESTE.load(SeqCst) && std::env::var_os("MACDESK_VER").is_some()) { let _ = SetWindowDisplayAffinity(h, WDA_EXCLUDEFROMCAPTURE); }
        if m.comum {
            sem_borda(h);
            let c = windows::core::BOOL::from(!(m.casa.claro)());
            let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &c as *const _ as *const _, 4);
            let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        } else { let s = windows::core::BOOL::from(true); let _ = DwmSetWindowAttribute(h, DWMWA_TRANSITIONS_FORCEDISABLED, &s as *const _ as *const _, 4); }
        Ok(Jan(h.0 as isize))
    }
}
/// Um painel do tamanho pedido, no lugar que `f` disser: recebe o monitor e a medida, em pontos.
pub fn painel_em(m: &Monitor, w: f32, h: f32, f: impl FnOnce(RECT, i32, i32) -> (i32, i32)) -> RECT { let (l, a) = ((w * m.k).ceil() as i32, (h * m.k).ceil() as i32); let (x, y) = f(m.livre, l, a); RECT { left: x, top: y, right: x + l, bottom: y + a } }

fn pintar(j: Jan, c: &Caixa) {
    c.pedido.set(false);
    let so = c.so.take();
    let mut r = RECT::default();
    unsafe { let _ = GetClientRect(j.h(), &mut r); }
    let (w, h, k) = (r.right.max(1), r.bottom.max(1), c.k.get());
    let Ok(mut p) = c.peca.try_borrow_mut() else { return };
    USOS.set(USOS.get() + 1);
    PINTANDO.set(j.0);
    match c.modo {
        Modo::Nada => {}
        Modo::Camada => if let Some(t) = &c.tela { let q = j.lugar(); entregar(j, t, larg(q).max(1), alt(q).max(1), k, c.forca.get(), so, || { let (w, h) = (larg(q) as f32 / k, alt(q) as f32 / k); if so.is_some() { p.pintar_so(t, w, h) } else { p.pintar(t, w, h) } }); },
        Modo::Placa => {
            let mut g = c.placa.borrow_mut();
            // Na segunda vez a placa e outra: o que foi guardado nela nao serve mais.
            for _ in 0..2 {
                if g.is_none() { *g = Placa::nova(j.h(), w as u32, h as u32, c.leve).ok(); p.evento(j, E::Placa); }
                let Some(q) = g.as_ref() else { break };
                if q.pintar(k, (c.casa.tema)().fundo, |d| p.pintar(d, w as f32 / k, h as f32 / k)).is_ok() { break; }
                *g = None;
            }
        }
    }
    PINTANDO.set(0);
    USOS.set(USOS.get() - 1);
}
fn entregar(j: Jan, tela: &Tela, w: i32, a: i32, k: f32, forca: u8, so: Option<RECT>, f: impl FnOnce()) {
    unsafe {
        let dc = CreateCompatibleDC(None);
        if let Some((bmp, _)) = quadro(dc, w, a) {
            let antes = SelectObject(dc, bmp.into());
            let _ = match &so { Some(r) => tela.pintar_em(dc, r, k, tinta(0), f), None => tela.pintar(dc, w, a, k, tinta(0), f) };
            let _ = GdiFlush();
            let (t, p, b) = (SIZE { cx: w, cy: a }, POINT::default(), BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: forca, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() });
            let _ = UpdateLayeredWindowIndirect(j.h(), &UPDATELAYEREDWINDOWINFO { cbSize: size_of::<UPDATELAYEREDWINDOWINFO>() as u32, psize: &t, hdcSrc: dc, pptSrc: &p, pblend: &b, dwFlags: ULW_ALPHA, prcDirty: so.as_ref().map_or(std::ptr::null(), |r| r), ..Default::default() });
            SelectObject(dc, antes);
            let _ = DeleteObject(bmp.into());
        }
        let _ = DeleteDC(dc);
    }
}

fn dar(j: Jan, c: &Caixa, e: E) -> bool {
    // Uma mensagem que chega no meio de outra, da mesma janela: nao ha como atender.
    let Ok(mut p) = c.peca.try_borrow_mut() else { return false };
    USOS.set(USOS.get() + 1);
    let r = p.evento(j, e);
    USOS.set(USOS.get() - 1);
    r
}
fn sem_dica() { let d = Jan(COM_DICA.replace(0)); if d.0 != 0 { d.fechar(); } }
fn ver_dica(j: Jan, c: &Caixa) {
    let d = c.peca.try_borrow().ok().and_then(|p| p.dica());
    if *c.dica.borrow() == d { return; }
    sem_dica();
    if d.is_some() { j.tempo(DICA, 500); } else { j.parar(DICA); }
    *c.dica.borrow_mut() = d;
}
fn tirar_dica(j: Jan, c: &Caixa) { sem_dica(); j.parar(DICA); c.dica.borrow_mut().take(); }
struct Rotulo(String, Tema);
impl Peca for Rotulo { fn pintar(&mut self, d: &Tela, w: f32, h: f32) { let t = self.1; let a = area(HALO, HALO, w - HALO * 2.0, h - HALO * 2.0); d.sombra(a, 7.0); d.cheio(a, 7.0, t.menu); d.texto(&self.0, a, 12.0, false, Lado::Meio, t.texto); } }
fn mostrar_dica(j: Jan, c: &Caixa) {
    let Some((t, a)) = c.dica.borrow().clone() else { return };
    let (k, r) = (c.k.get(), j.lugar());
    let Ok(d) = Tela::nova(true) else { return };
    let (w, h) = ((d.medida(&t, 12.0, false) + 20.0).min(420.0), 26.0);
    let (l, b, f) = ((w * k) as i32, (h * k) as i32, (HALO * k) as i32);
    unsafe {
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromWindow(j.h(), MONITOR_DEFAULTTONEAREST), &mut i);
        let m = i.rcMonitor;
        let x = (r.left + ((a.x + a.w / 2.0) * k) as i32 - l / 2).clamp(m.left + 4, (m.right - l - 4).max(m.left + 4));
        let y = r.top + ((a.y + a.h + 7.0) * k) as i32;
        let y = if y + b > m.bottom { r.top + ((a.y - 7.0) * k) as i32 - b } else { y };
        if let Ok(n) = abrir(Molde { onde: RECT { left: x - f, top: y - f, right: x + l + f, bottom: y + b + f }, k, passa: true, ..Default::default() }, Rotulo(t, (c.casa.tema)())) { n.pintar_ja(); n.mostrar(false); COM_DICA.set(n.0); }
    }
}

unsafe extern "system" fn mensagens(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let r = unsafe { tratar(Jan(h.0 as isize), m, w, l) };
    drenar();
    r
}
unsafe fn tratar(j: Jan, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let h = j.h();
        if m == LINHA { let f = Box::from_raw(l.0 as *mut Box<dyn FnOnce() + Send>); adiar(f); return LRESULT(0); }
        let Some(c) = j.caixa() else { return DefWindowProcW(h, m, w, l) };
        let k = c.k.get();
        let ponto = || (((l.0 as i16) as f32 + 0.0) / k, ((l.0 >> 16) as i16) as f32 / k);
        let (comum, minimo, fixa) = c.molde;
        match m {
            WM_NCCALCSIZE if comum && w.0 != 0 => {
                // A janela toda e nossa: some a barra de titulo, ficam a sombra, os cantos e as bordas.
                let p = &mut *(l.0 as *mut NCCALCSIZE_PARAMS);
                let topo = p.rgrc[0].top;
                let r = DefWindowProcW(h, m, w, l);
                let dpi = GetDpiForWindow(h);
                p.rgrc[0].top = topo + if IsZoomed(h).as_bool() { GetSystemMetricsForDpi(SM_CYFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi) } else { 0 };
                return r;
            }
            WM_NCHITTEST if comum => {
                let r = DefWindowProcW(h, m, w, l);
                if r.0 != HTCLIENT as isize { return r; }
                let mut p = POINT { x: (l.0 as i16) as i32, y: ((l.0 >> 16) as i16) as i32 };
                let _ = ScreenToClient(h, &mut p);
                let (x, y) = (p.x as f32 / k, p.y as f32 / k);
                if !fixa && !IsZoomed(h).as_bool() && y < 5.0 { return LRESULT(HTTOP as isize); }
                return LRESULT(match c.peca.try_borrow().map_or(Zona::Dentro, |p| p.zona(x, y)) { Zona::Titulo => HTCAPTION, Zona::Maximizar => HTMAXBUTTON, Zona::Dentro => HTCLIENT } as isize);
            }
            // O botao de aumentar e do Windows, para ele oferecer as divisoes da tela; o clique e nosso.
            WM_NCLBUTTONDOWN if w.0 == HTMAXBUTTON as usize => return LRESULT(0),
            WM_NCLBUTTONUP if w.0 == HTMAXBUTTON as usize => { adiar(move || { let _ = ShowWindow(j.h(), if IsZoomed(j.h()).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); }); return LRESULT(0); }
            WM_NCMOUSEMOVE => { if w.0 == HTMAXBUTTON as usize { let mut p = POINT { x: (l.0 as i16) as i32, y: ((l.0 >> 16) as i16) as i32 }; let _ = ScreenToClient(h, &mut p); dar(j, &c, E::Move(p.x as f32 / k, p.y as f32 / k)); let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 }); } else { dar(j, &c, E::Saiu); } ver_dica(j, &c); return DefWindowProcW(h, m, w, l); }
            WM_NCMOUSELEAVE => { dar(j, &c, E::Saiu); if !c.dentro.get() { tirar_dica(j, &c); } }
            WM_GETMINMAXINFO if comum => { let i = &mut *(l.0 as *mut MINMAXINFO); i.ptMinTrackSize = POINT { x: (minimo.0 * k) as i32, y: (minimo.1 * k) as i32 }; return LRESULT(0); }
            WM_DPICHANGED if comum => { c.k.set((w.0 & 0xFFFF) as f32 / 96.0); let r = *(l.0 as *const RECT); let _ = SetWindowPos(h, None, r.left, r.top, larg(r), alt(r), SWP_NOZORDER | SWP_NOACTIVATE); return LRESULT(0); }
            WM_SIZE => { if c.modo == Modo::Placa && w.0 != SIZE_MINIMIZED as usize { let (a, b) = ((l.0 & 0xFFFF) as u32, (l.0 >> 16 & 0xFFFF) as u32); let ruim = c.placa.try_borrow().is_ok_and(|g| g.as_ref().is_some_and(|g| g.medir(a, b).is_err())); if ruim { *c.placa.borrow_mut() = None; } dar(j, &c, E::Medida); c.pedido.set(false); j.redesenhar(); } }
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT if c.modo == Modo::Placa => { let mut p = PAINTSTRUCT::default(); BeginPaint(h, &mut p); let _ = EndPaint(h, &p); pintar(j, &c); }
            PINTAR => pintar(j, &c),
            WM_MOUSEMOVE => {
                if !c.dentro.replace(true) { let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); }
                let (x, y) = ponto();
                dar(j, &c, E::Move(x, y));
                if w.0 & 1 == 0 { ver_dica(j, &c); }
            }
            // Sem o mouse nao ha dica, mesmo que a peca ainda lembre onde ele estava.
            WM_MOUSELEAVE => { c.dentro.set(false); dar(j, &c, E::Saiu); tirar_dica(j, &c); }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => { sem_dica(); j.parar(DICA); SetCapture(h); let (x, y) = ponto(); dar(j, &c, E::Desce(x, y, m == WM_LBUTTONDBLCLK)); }
            WM_LBUTTONUP => { let _ = ReleaseCapture(); let (x, y) = ponto(); dar(j, &c, E::Sobe(x, y)); }
            WM_RBUTTONUP => { sem_dica(); let (x, y) = ponto(); dar(j, &c, E::Direito(x, y)); }
            WM_MBUTTONDOWN => { sem_dica(); let (x, y) = ponto(); dar(j, &c, E::Meio(x, y)); }
            WM_XBUTTONDOWN => { dar(j, &c, E::Lateral(w.0 >> 16 & 2 != 0)); return LRESULT(1); }
            WM_MOUSEWHEEL => { let mut p = POINT { x: (l.0 as i16) as i32, y: ((l.0 >> 16) as i16) as i32 }; let _ = ScreenToClient(h, &mut p); dar(j, &c, E::Roda(((w.0 >> 16) as i16) as f32 / 120.0, p.x as f32 / k, p.y as f32 / k)); }
            WM_KEYDOWN | WM_SYSKEYDOWN => if !dar(j, &c, E::Tecla(VIRTUAL_KEY(w.0 as u16))) && m == WM_SYSKEYDOWN { return DefWindowProcW(h, m, w, l); },
            // O Print Screen so avisa ao soltar.
            WM_KEYUP | WM_SYSKEYUP => { dar(j, &c, E::Solta(VIRTUAL_KEY(w.0 as u16))); }
            WM_CHAR => { if let Some(x) = char::from_u32(w.0 as u32) { dar(j, &c, E::Letra(x)); } }
            WM_SETCURSOR if (l.0 & 0xFFFF) as u32 == HTCLIENT => { if let Ok(p) = c.peca.try_borrow() { SetCursor(LoadCursorW(None, p.cursor()).ok()); } return LRESULT(1); }
            WM_ACTIVATE => { dar(j, &c, E::Foco(w.0 & 0xFFFF != 0)); return DefWindowProcW(h, m, w, l); }
            WM_MOUSEACTIVATE if !comum && GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE.0 != 0 => return LRESULT(MA_NOACTIVATE as isize),
            // Barra, dock e as que nao se veem: o Alt+F4 nao e para elas.
            WM_SYSCOMMAND if w.0 as u32 & 0xFFF0 == SC_CLOSE && GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE.0 != 0 => {}
            WM_TIMER if w.0 == DICA => { j.parar(DICA); mostrar_dica(j, &c); }
            WM_TIMER => { dar(j, &c, E::Tempo(w.0)); }
            WM_CLOSE => if !dar(j, &c, E::Fechar) { let _ = DestroyWindow(h); },
            WM_SETTINGCHANGE => { if comum { let v = windows::core::BOOL::from(!(c.casa.claro)()); let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &v as *const _ as *const _, 4); } dar(j, &c, E::Tema); j.redesenhar(); }
            WM_DESTROY => { sem_dica(); dar(j, &c, E::Cru(m, 0, 0)); }
            WM_NCDESTROY => { let p = SetWindowLongPtrW(h, GWLP_USERDATA, 0) as *const Caixa; if !p.is_null() { drop(Rc::from_raw(p)); } }
            WM_HOTKEY | BANDEJA | WM_DISPLAYCHANGE => { dar(j, &c, E::Cru(m, w.0, l.0)); }
            m if (WM_APP..PINTAR).contains(&m) => { dar(j, &c, E::Cru(m, w.0, l.0)); }
            m if m >= 0xC000 => { dar(j, &c, E::Cru(m, w.0, l.0)); return DefWindowProcW(h, m, w, l); }
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }
}

// ---- As partes ----

/// O que se clica, com o lugar de cada um.
pub struct Botoes<A> { pub v: Vec<(Area, A, &'static str)>, pub sobre: Option<A>, pub preso: Option<A> }
impl<A> Default for Botoes<A> { fn default() -> Self { Botoes { v: vec![], sobre: None, preso: None } } }
impl<A: Copy + PartialEq> Botoes<A> {
    pub fn em(&self, x: f32, y: f32) -> Option<A> { self.v.iter().rev().find(|b| b.0.tem(x, y)).map(|b| b.1) }
    /// Verdadeiro se mudou.
    pub fn mover(&mut self, x: f32, y: f32) -> bool { let s = self.em(x, y); let m = s != self.sobre; self.sobre = s; m }
    pub fn sair(&mut self) -> bool { self.sobre.take().is_some() }
    pub fn descer(&mut self, x: f32, y: f32) -> Option<A> { self.preso = self.em(x, y); self.preso }
    /// So vale se soltar no mesmo em que apertou.
    pub fn subir(&mut self, x: f32, y: f32) -> Option<A> { let p = self.preso.take(); p.filter(|p| self.em(x, y) == Some(*p)) }
    pub fn dica(&self) -> Option<(String, Area)> { let s = self.sobre.filter(|_| self.preso.is_none())?; self.v.iter().find(|b| b.1 == s && !b.2.is_empty()).map(|b| (b.2.into(), b.0)) }
    pub fn onde(&self, a: A) -> Option<Area> { self.v.iter().find(|b| b.1 == a).map(|b| b.0) }
}
/// Um simbolo colorido em um quadrado que acende.
pub fn ferramenta(d: &Tela, t: &Tema, a: Area, desenho: &str, tam: f32, ligada: bool, sobre: bool) {
    if ligada { d.cheio(a, 9.0, t.aberto); } else if sobre { d.cheio(a, 9.0, t.sobre); }
    d.colorido(desenho, area(a.x + (a.w - tam) / 2.0, a.y + (a.h - tam) / 2.0, tam, tam));
}
pub fn pilula(d: &Tela, t: &Tema, a: Area, texto: &str, cheia: Option<Tinta>, sobre: bool, vale: bool) {
    let c = cheia.unwrap_or(if sobre && vale { t.aberto } else { t.sobre });
    d.cheio(a, a.h / 2.0, if vale { c } else { t.sobre });
    if cheia.is_some() && sobre && vale { d.cheio(a, a.h / 2.0, tinta(0x22FFFFFF)); }
    d.texto(texto, a, 13.0, false, Lado::Meio, if !vale { t.fraco } else if cheia.is_some() { tinta(0xFFFFFFFF) } else { t.texto });
}
/// Uma barra deslizante. `parte`: de 0 a 1.
pub fn trilho(d: &Tela, t: &Tema, a: Area, parte: f32) { let (y, l) = (a.y + a.h / 2.0, a.w - 16.0); d.cheio(area(a.x + 8.0, y - 2.0, l, 4.0), 2.0, t.trilho); d.cheio(area(a.x + 8.0, y - 2.0, l * parte, 4.0), 2.0, t.destaque); let x = a.x + 8.0 + l * parte; d.bola(x, y + 0.7, 8.6, tinta(0x30000000)); d.bola(x, y, 8.0, tinta(0xFFFFFFFF)); }
pub fn parte_em(a: Area, x: f32) -> f32 { ((x - a.x - 8.0) / (a.w - 16.0)).clamp(0.0, 1.0) }
/// Opcoes lado a lado, com uma escolhida. Devolve o lugar de cada uma; `dir`: onde a fileira termina.
pub fn segmentos(d: &Tela, t: &Tema, dir: f32, meio: f32, nomes: &[&str], qual: Option<usize>, sobre: Option<usize>) -> Vec<Area> {
    let l: Vec<f32> = nomes.iter().map(|n| d.medida(n, 12.5, false).ceil() + 24.0).collect();
    let w: f32 = l.iter().sum();
    let f = area(dir - w - 4.0, meio - 14.0, w + 4.0, 28.0);
    d.cheio(f, 8.0, t.sobre);
    let mut x = f.x + 2.0;
    l.iter().enumerate().map(|(i, l)| { let a = area(x, f.y + 2.0, *l, 24.0); x += l; if qual == Some(i) { d.cheio(a, 6.5, t.destaque); } else if sobre == Some(i) { d.cheio(a, 6.5, t.sobre); } d.texto(nomes[i], a, 12.5, false, Lado::Meio, if qual == Some(i) { tinta(0xFFFFFFFF) } else { t.texto }); a }).collect()
}
pub fn chave(d: &Tela, t: &Tema, a: Area, sim: bool) { d.cheio(a, a.h / 2.0, if sim { t.destaque } else { t.trilho }); let r = a.h / 2.0 - 2.0; d.bola(if sim { a.x + a.w - r - 2.0 } else { a.x + r + 2.0 }, a.y + a.h / 2.0, r, tinta(0xFFFFFFFF)); }
/// Folga em volta dos paineis, para a sombra.
pub const HALO: f32 = 24.0;
/// O cartao de um painel: sombra e fundo liso ou de vidro. A borda e um ajuste do MacSnap, desligado.
pub fn fundo(d: &Tela, a: Area, raio: f32, v: Option<&Vidro>) {
    let (claro, t) = (ajustes::claro(), ajustes::tema());
    d.sombra(a, raio);
    match v.and_then(|v| v.pronto.as_ref()).and_then(|i| d.imagem(i.w, i.h, &i.p)) { Some(b) => d.por(&b, a, 1.0), None => d.cheio(a, raio, if claro { tinta(0xFFF4F4F7) } else { tinta(0xFF242427) }) }
    let _ = t;
    if ajustes::sim("Outline") { d.contorno(a, raio, tinta(if claro { 0x24000000 } else { 0x38FFFFFF }), 1.0); }
}
pub fn tem_vidro() -> bool { receita().is_some() }
/// Um pedaco da imagem com os pontos a vista, para a lupa e o zoom.
pub fn ampliado(d: &Tela, b: &ID2D1Bitmap, de: Area, para: Area) { unsafe { d.rt.DrawBitmap(b, Some(&para.d2d()), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, Some(&de.d2d())); } }
/// Uma imagem que pode ser mais alta do que a placa aceita: vai em pedacos.
pub struct Mosaico { v: Vec<(f32, f32, ID2D1Bitmap)>, w: f32, h: f32 }
impl Mosaico {
    pub fn novo(d: &Tela, i: &super::imagem::Imagem) -> Mosaico {
        const PASSO: usize = 4096;
        let l = i.w as usize * 4;
        // Uma linha a mais em cada pedaco esconde a emenda.
        let v = (0..i.h as usize).step_by(PASSO).filter_map(|y| { let h = (i.h as usize - y).min(PASSO + 1); Some((y as f32, h as f32, d.imagem(i.w, h as u32, &i.p[y * l..(y + h) * l])?)) }).collect();
        Mosaico { v, w: i.w as f32, h: i.h as f32 }
    }
    pub fn por(&self, d: &Tela, a: Area) {
        let (kx, ky) = (a.w / self.w, a.h / self.h);
        let c = d.rt.cast::<ID2D1DeviceContext>().ok();
        for (y, h, b) in &self.v {
            let p = area(a.x, a.y + y * ky, self.w * kx, h * ky);
            unsafe { match &c { Some(c) => c.DrawBitmap(b, Some(&p.d2d()), 1.0, if kx * d.escala() >= 3.0 { D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR } else { D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC }, None, None), None => d.rt.DrawBitmap(b, Some(&p.d2d()), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None) } }
        }
    }
}
pub fn elipse(d: &Tela, a: Area, cheia: Option<Tinta>, traco: Option<(Tinta, f32)>) {
    let e = D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: a.x + a.w / 2.0, Y: a.y + a.h / 2.0 }, radiusX: a.w / 2.0, radiusY: a.h / 2.0 };
    unsafe { if let Some(c) = cheia { d.rt.FillEllipse(&e, d.cor(c)); } if let Some((c, g)) = traco { d.rt.DrawEllipse(&e, d.cor(c), g, None); } }
}
/// So o que cai dentro do circulo.
pub fn no_circulo(d: &Tela, a: Area, f: impl FnOnce()) {
    unsafe {
        let e = D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: a.x + a.w / 2.0, Y: a.y + a.h / 2.0 }, radiusX: a.w / 2.0, radiusY: a.h / 2.0 };
        let (Ok(g), Ok(c)) = (d.fabrica.CreateEllipseGeometry(&e), d.rt.CreateLayer(None)) else { return };
        d.rt.PushLayer(&D2D1_LAYER_PARAMETERS { contentBounds: a.d2d(), geometricMask: std::mem::ManuallyDrop::new(g.cast().ok()), maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, maskTransform: windows_numerics::Matrix3x2::identity(), opacity: 1.0, ..Default::default() }, &c);
        f();
        d.rt.PopLayer();
    }
}
/// O sinal de tocar por cima de um video.
pub fn tocar(d: &Tela, x: f32, y: f32, r: f32) { d.bola(x, y, r, tinta(0x99000000)); d.simbolo("\u{F5B0}", area(x - r + r * 0.08, y - r, r * 2.0, r * 2.0), r * 0.9, tinta(0xFFFFFFFF)); let _ = icones::TOCAR; }
/// Leva um arquivo com o mouse. Verdadeiro se alguem o recebeu.
pub fn arrastar(j: Jan, caminho: &str) -> bool {
    use windows::Win32::System::Ole::*;
    let Ok(d) = crate::casco::dados(&[caminho.to_string()]) else { return false };
    unsafe { let _ = ReleaseCapture(); modal(|| windows::Win32::UI::Shell::SHDoDragDrop(Some(j.h()), &d, None, DROPEFFECT_COPY).is_ok_and(|e| e != DROPEFFECT_NONE)) }
}
/// Um dos nossos menus. Devolve o numero do escolhido.
pub fn menu(v: Vec<crate::menu::Item>) -> Option<usize> { match modal(|| unsafe { crate::menu::escolher(v) }) { crate::janela::Fazer::Escolha(n) => Some(n), _ => None } }
/// Uma peca em um arquivo, sem janela.
pub fn foto(arquivo: &str, p: &mut dyn Peca, w: f32, h: f32, k: f32, atras: u32) -> Result<()> {
    let d = Tela::nova(true)?;
    foto_bmp(arquivo, (w * k) as i32, (h * k) as i32, |dc, a, b| { let _ = d.pintar(dc, a, b, k, tinta(atras), || p.pintar(&d, w, h)); })
}
pub fn cor_d2d(c: u32) -> D2D1_COLOR_F { tinta(c) }
