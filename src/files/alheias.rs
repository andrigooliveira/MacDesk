//! Janelas de outros programas: deixar transparente, trazer para a frente e perguntar o que ha nelas.
use crate::ajustes::{de_largo, largo};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

pub fn h(n: isize) -> HWND { HWND(n as *mut _) }
pub fn viva(n: isize) -> bool { unsafe { IsWindow(Some(h(n))).as_bool() } }
/// A mostra de verdade, e nao so pronta e coberta pelo Windows.
pub fn a_vista(n: isize) -> bool { unsafe { let mut c = 0u32; IsWindowVisible(h(n)).as_bool() && !(DwmGetWindowAttribute(h(n), DWMWA_CLOAKED, &mut c as *mut _ as *mut _, 4).is_ok() && c != 0) } }
pub fn classe(n: isize) -> String { let mut b = [0u16; 96]; unsafe { GetClassNameW(h(n), &mut b); } de_largo(&b) }
unsafe extern "system" fn anotar(j: HWND, l: LPARAM) -> BOOL { unsafe { (*(l.0 as *mut Vec<isize>)).push(j.0 as isize); } true.into() }
pub fn de_cima() -> Vec<isize> { let mut v: Vec<isize> = vec![]; unsafe { let _ = EnumWindows(Some(anotar), LPARAM(&mut v as *mut _ as isize)); } v }
pub fn filhas(n: isize) -> Vec<isize> { let mut v: Vec<isize> = vec![]; unsafe { let _ = EnumChildWindows(Some(h(n)), Some(anotar), LPARAM(&mut v as *mut _ as isize)); } v }
/// Com limite de tempo: o outro programa pode estar travado.
pub fn mandar(n: isize, m: u32, w: usize, l: isize) -> isize { let mut r = 0usize; unsafe { SendMessageTimeoutW(h(n), m, WPARAM(w), LPARAM(l), SMTO_ABORTIFHUNG, 400, Some(&mut r)); } r as isize }
pub fn texto(n: isize) -> String { let mut b = vec![0u16; 4096]; mandar(n, WM_GETTEXT, 4096, b.as_mut_ptr() as isize); de_largo(&b) }
pub fn escrever(n: isize, t: &str) -> bool { let t = largo(t); unsafe { SendMessageTimeoutW(h(n), WM_SETTEXT, WPARAM(0), LPARAM(t.as_ptr() as isize), SMTO_ABORTIFHUNG, 1500, None).0 != 0 } }
pub fn da_lista(n: isize, i: usize) -> String { let q = mandar(n, CB_GETLBTEXTLEN, i, 0); if q <= 0 || q > 8000 { return String::new(); } let mut b = vec![0u16; q as usize + 2]; mandar(n, CB_GETLBTEXT, i, b.as_mut_ptr() as isize); de_largo(&b) }
/// Deixa transparente ou traz de volta. Falso: o Windows nao deixou, como em um programa de administrador.
pub fn apagar(n: isize, sim: bool) -> bool {
    unsafe {
        let e = GetWindowLongPtrW(h(n), GWL_EXSTYLE);
        if sim { SetWindowLongPtrW(h(n), GWL_EXSTYLE, e | WS_EX_LAYERED.0 as isize); return SetLayeredWindowAttributes(h(n), COLORREF(0), 0, LWA_ALPHA).is_ok(); }
        let _ = SetLayeredWindowAttributes(h(n), COLORREF(0), 255, LWA_ALPHA);
        SetWindowLongPtrW(h(n), GWL_EXSTYLE, e & !(WS_EX_LAYERED.0 as isize));
        true
    }
}
pub fn apagada(n: isize) -> bool { unsafe { let (mut a, mut f) = (255u8, LAYERED_WINDOW_ATTRIBUTES_FLAGS(0)); GetWindowLongPtrW(h(n), GWL_EXSTYLE) & WS_EX_LAYERED.0 as isize != 0 && GetLayeredWindowAttributes(h(n), None, Some(&mut a), Some(&mut f)).is_ok() && f.contains(LWA_ALPHA) && a == 0 } }
/// Traz para a frente mesmo com outro programa ativo.
pub fn na_frente(n: isize) {
    unsafe {
        let ativa = GetForegroundWindow();
        if ativa == h(n) { return; }
        let (outra, eu) = (GetWindowThreadProcessId(ativa, None), GetCurrentThreadId());
        let junta = outra != 0 && outra != eu && AttachThreadInput(eu, outra, true).as_bool();
        let _ = BringWindowToTop(h(n));
        let _ = SetForegroundWindow(h(n));
        if junta { let _ = AttachThreadInput(eu, outra, false); }
        if GetForegroundWindow() == h(n) { return; }
        // So passa a frente quem recebeu a ultima entrada: um movimento de zero pixel resolve.
        mouse_event(MOUSEEVENTF_MOVE, 0, 0, 0, 0);
        let _ = SetForegroundWindow(h(n));
    }
}
pub fn programa(n: isize) -> Option<String> { std::path::Path::new(&programa_inteiro(n)?).file_stem().map(|n| n.to_string_lossy().to_lowercase()) }
pub fn programa_inteiro(n: isize) -> Option<String> {
    unsafe {
        let mut p = 0;
        GetWindowThreadProcessId(h(n), Some(&mut p));
        let q = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, p).ok()?;
        let (mut b, mut t) = ([0u16; 1024], 1024);
        let r = QueryFullProcessImageNameW(q, PROCESS_NAME_WIN32, windows::core::PWSTR(b.as_mut_ptr()), &mut t);
        let _ = CloseHandle(q);
        r.ok()?;
        Some(de_largo(&b))
    }
}
