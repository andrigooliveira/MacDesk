//! Os monitores, as janelas e a copia da imagem deles, tudo em pontos reais.
use super::grafica::{Grafica, Olho};
use super::imagem::{Imagem, sombra};
use crate::ajustes::de_largo;
use crate::tela::{area, quadro, tinta};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Monitor { pub h: isize, pub area: RECT, pub livre: RECT, pub k: f32 }
#[derive(Clone, PartialEq, Debug)]
pub struct Aberta { pub h: isize, pub area: RECT, pub titulo: String, pub cheia: bool }
pub fn larg(r: RECT) -> i32 { r.right - r.left }
pub fn alt(r: RECT) -> i32 { r.bottom - r.top }
pub fn tem(r: RECT, x: i32, y: i32) -> bool { x >= r.left && x < r.right && y >= r.top && y < r.bottom }
pub fn cruzar(a: RECT, b: RECT) -> RECT { RECT { left: a.left.max(b.left), top: a.top.max(b.top), right: a.right.min(b.right), bottom: a.bottom.min(b.bottom) } }

pub fn monitores() -> Vec<Monitor> {
    unsafe extern "system" fn um(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        unsafe {
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let (mut x, mut y) = (96, 96);
            let _ = GetMonitorInfoW(m, &mut i);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            (*(l.0 as *mut Vec<Monitor>)).push(Monitor { h: m.0 as isize, area: i.rcMonitor, livre: i.rcWork, k: x as f32 / 96.0 });
        }
        true.into()
    }
    let mut v: Vec<Monitor> = vec![];
    unsafe { let _ = EnumDisplayMonitors(None, None, Some(um), LPARAM(&mut v as *mut _ as isize)); }
    v
}
pub fn mouse() -> POINT { let mut p = POINT::default(); unsafe { let _ = GetCursorPos(&mut p); } p }
pub fn sob_o_mouse() -> Monitor { let p = mouse(); let v = monitores(); v.iter().find(|m| tem(m.area, p.x, p.y)).or(v.first()).copied().unwrap_or(Monitor { h: 0, area: RECT { left: 0, top: 0, right: 1280, bottom: 720 }, livre: RECT { left: 0, top: 0, right: 1280, bottom: 680 }, k: 1.0 }) }

/// O monitor principal, sempre em 0,0: e no meio dele que as nossas janelas aparecem.
pub fn principal() -> Monitor { monitores().into_iter().find(|m| m.area.left == 0 && m.area.top == 0).unwrap_or_else(sob_o_mouse) }
/// Canto de uma janela deste tamanho no meio da area util. `passo`: quanto desce de outra que ja esta la, sem sair da tela.
pub fn no_meio(t: RECT, l: i32, a: i32, passo: i32) -> (i32, i32) { ((t.left + (larg(t) - l) / 2 + passo).min(t.right - l).max(t.left), (t.top + (alt(t) - a) / 2 + passo).min(t.bottom - a).max(t.top)) }
/// O novo topo de uma janela que muda de altura sem tirar o meio do lugar, inteira em `t`. O que a pessoa ja deixou para fora continua la.
pub fn crescer(r: RECT, a: i32, t: RECT) -> i32 { (r.top + (alt(r) - a) / 2).min(t.bottom.max(r.bottom) - a).max(t.top.min(r.top)) }

/// As janelas que da para fotografar, da frente para o fundo.
pub fn janelas() -> Vec<Aberta> {
    unsafe extern "system" fn uma(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT.0 != 0 { return true.into(); }
            let mut b = [0u16; 256];
            GetClassNameW(h, &mut b);
            if ["Progman", "WorkerW"].contains(&de_largo(&b).as_str()) { return true.into(); }
            // As nossas janelas comuns podem; a area de trabalho, a selecao e os cartoes, nao.
            let mut p = 0;
            GetWindowThreadProcessId(h, Some(&mut p));
            if p == std::process::id() && GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_CAPTION.0 != WS_CAPTION.0 { return true.into(); }
            let mut some = 0u32;
            if DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut some as *mut _ as *mut _, 4).is_ok() && some != 0 { return true.into(); }
            let mut r = RECT::default();
            if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as *mut _, 16).is_err() { let _ = GetWindowRect(h, &mut r); }
            if larg(r) < 24 || alt(r) < 24 { return true.into(); }
            let n = GetWindowTextW(h, &mut b).max(0) as usize;
            (*(l.0 as *mut Vec<Aberta>)).push(Aberta { h: h.0 as isize, area: r, titulo: String::from_utf16_lossy(&b[..n]), cheia: IsZoomed(h).as_bool() });
        }
        true.into()
    }
    let mut v: Vec<Aberta> = vec![];
    unsafe { let _ = EnumWindows(Some(uma), LPARAM(&mut v as *mut _ as isize)); }
    v
}

/// Copia um pedaco da tela. Nada quando a tela esta bloqueada ou falta memoria.
pub fn pegar(r: RECT, cursor: bool) -> Option<Imagem> {
    let (w, h) = (larg(r), alt(r));
    if w < 1 || h < 1 { return None; }
    unsafe {
        let tela = GetDC(None);
        let dc = CreateCompatibleDC(Some(tela));
        let i = quadro(dc, w, h).and_then(|(b, p)| {
            let antes = SelectObject(dc, b.into());
            let ok = BitBlt(dc, 0, 0, w, h, Some(tela), r.left, r.top, SRCCOPY | CAPTUREBLT).is_ok();
            if ok && cursor { por_cursor(dc, r); }
            let _ = GdiFlush();
            let mut i = Imagem { w: w as u32, h: h as u32, alfa: false, p: std::slice::from_raw_parts(p, w as usize * h as usize * 4).to_vec() };
            for p in i.p.chunks_exact_mut(4) { p[3] = 255; }
            SelectObject(dc, antes);
            let _ = DeleteObject(b.into());
            ok.then_some(i)
        });
        let _ = DeleteDC(dc);
        ReleaseDC(None, tela);
        i
    }
}
unsafe fn por_cursor(dc: HDC, r: RECT) {
    unsafe {
        let mut c = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
        let mut i = ICONINFO::default();
        if GetCursorInfo(&mut c).is_err() || c.flags != CURSOR_SHOWING || GetIconInfo(c.hCursor.into(), &mut i).is_err() { return; }
        let _ = DrawIconEx(dc, c.ptScreenPos.x - i.xHotspot as i32 - r.left, c.ptScreenPos.y - i.yHotspot as i32 - r.top, c.hCursor.into(), 0, 0, 0, None, DI_NORMAL);
        for b in [i.hbmMask, i.hbmColor] { if !b.is_invalid() { let _ = DeleteObject(b.into()); } }
    }
}
/// A janela inteira, mesmo com outra por cima, com os cantos transparentes. Demora: fora da linha das janelas.
pub fn pegar_janela(h: isize) -> Option<Imagem> {
    let g = Grafica::nova().ok()?;
    let o = Olho::janela(&g, h).ok()?;
    let fim = Instant::now() + Duration::from_millis(1200);
    while Instant::now() < fim {
        let Some(f) = o.quadro() else { std::thread::sleep(Duration::from_millis(4)); continue };
        let (c, s) = (f.ContentSize().ok()?, f.Surface().ok()?);
        let (w, h) = (c.Width.min(o.tamanho.Width).max(1) as u32, c.Height.min(o.tamanho.Height).max(1) as u32);
        let p = g.ler(&s, w, h).ok();
        let _ = f.Close();
        return p.map(|p| Imagem { w, h, alfa: p.chunks_exact(4).any(|p| p[3] != 255), p });
    }
    None
}
/// Cantos redondos e, como no Mac, a sombra em volta com o fundo transparente.
pub fn vestir(i: &Imagem, k: f32, cantos: bool, com_sombra: bool) -> Imagem {
    let raio = if cantos { 8.0 * k } else { 0.0 };
    if raio == 0.0 && !com_sombra { return i.clone(); }
    let v = |n: f32| if com_sombra { (n * k).round() } else { 0.0 };
    let (lado, topo, base) = (v(44.0), v(30.0), v(58.0));
    let (w, h) = (i.w as f32, i.h as f32);
    let (tw, th) = ((w + lado * 2.0) as u32, (h + topo + base) as u32);
    let s = com_sombra.then(|| sombra(tw, th, 44.0 * k as f64, 0.5, |d| d.cheio(area(lado + 1.0, topo + 1.0 + 14.0 * k, w - 2.0, h - 2.0), raio, tinta(0xFF000000)))).flatten();
    Imagem::desenhar(tw, th, true, |d| {
        if let Some(s) = s.as_ref().and_then(|s| d.imagem(s.w, s.h, &s.p)) { d.por(&s, area(0.0, 0.0, tw as f32, th as f32), 1.0); }
        if let Some(b) = d.imagem(i.w, i.h, &i.p) { d.retrato(&b, area(lado, topo, w, h), raio, 1.0); }
    }).unwrap_or_else(|| i.clone())
}

#[cfg(test)]
mod testes {
    use super::*;
    const P: RECT = RECT { left: 0, top: 28, right: 2560, bottom: 1440 };
    #[test] fn a_primeira_no_centro_e_as_outras_dentro() {
        assert_eq!(no_meio(P, 860, 600, 0), (850, 434));
        assert_eq!(no_meio(P, 860, 600, 28), (878, 462));
        assert_eq!(no_meio(P, 2560, 1400, 140), (0, 40));
        // Maior que a tela: o comeco dela a vista.
        assert_eq!(no_meio(P, 3000, 2000, 28), (0, 28));
    }
    #[test] fn cresce_em_volta_do_meio() {
        let r = |top: i32, a: i32| RECT { left: 100, top, right: 500, bottom: top + a };
        assert_eq!(crescer(r(729, 10), 400, P), 534);
        assert_eq!(crescer(r(534, 400), 401, P), 534);
        // Perto das bordas, para nelas.
        assert_eq!((crescer(r(40, 200), 600, P), crescer(r(1200, 200), 600, P)), (28, 840));
        // Arrastada para fora: nao volta sozinha.
        assert_eq!((crescer(r(1300, 200), 200, P), crescer(r(1300, 200), 260, P)), (1300, 1240));
        assert_eq!(crescer(r(-50, 200), 260, P), -50);
    }
}
