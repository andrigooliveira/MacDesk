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
fn topo(n: isize) -> bool { unsafe { GetWindowLongPtrW(h(n), GWL_EXSTYLE) & WS_EX_TOPMOST.0 as isize != 0 } }
/// A de cima entre as comuns: a que tem o teclado pode estar encoberta por outra.
fn em_cima(n: isize) -> bool { topo(n) || de_cima().into_iter().find(|x| !topo(*x) && crate::bar::programas::e_programa(*x) && !crate::bar::programas::minimizada(*x)).is_none_or(|x| x == n || unsafe { GetAncestor(h(x), GA_ROOTOWNER).0 as isize } == n) }
/// So passa a frente quem recebeu a ultima entrada: um movimento de zero pixel resolve.
pub fn ganhar_a_vez() { unsafe { mouse_event(MOUSEEVENTF_MOVE, 0, 0, 0, 0); } }
fn erguer(n: isize) {
    unsafe {
        let ativa = GetForegroundWindow();
        if ativa != h(n) {
            ganhar_a_vez();
            let _ = SetForegroundWindow(h(n));
            if GetForegroundWindow() != h(n) {
                let (outra, eu) = (GetWindowThreadProcessId(ativa, None), GetCurrentThreadId());
                let junta = outra != 0 && outra != eu && !IsHungAppWindow(ativa).as_bool() && AttachThreadInput(eu, outra, true).as_bool();
                let _ = BringWindowToTop(h(n));
                let _ = SetForegroundWindow(h(n));
                if junta { let _ = AttachThreadInput(eu, outra, false); }
            }
        }
        if !em_cima(n) { let _ = SetWindowPos(h(n), Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS); }
    }
}
/// O ultimo pedido de passar a frente: um novo cancela as conferencias do anterior.
static VEZ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// Traz para a frente mesmo com outro programa ativo. O Windows pode negar, ou so cumprir depois: confere e insiste, a menos que a pessoa ja tenha ido para outra janela.
pub fn na_frente(n: isize) {
    use std::sync::atomic::Ordering::SeqCst;
    let antes = unsafe { GetForegroundWindow().0 as isize };
    // Um menu ou painel nosso, que se fecha agora: qualquer uma pode ter ficado no lugar dele.
    let passa = !crate::bar::programas::e_programa(antes);
    let vez = VEZ.fetch_add(1, SeqCst) + 1;
    erguer(n);
    std::thread::spawn(move || for (i, ms) in [60u64, 120, 250, 500].into_iter().enumerate() {
        std::thread::sleep(std::time::Duration::from_millis(ms));
        let agora = unsafe { GetForegroundWindow().0 as isize };
        if VEZ.load(SeqCst) != vez || !viva(n) || !passa && ![n, antes, 0].contains(&agora) { return; }
        // Ainda voltando de minimizada.
        if crate::bar::programas::minimizada(n) { continue; }
        if agora == n && em_cima(n) { if i > 0 { return; } continue; }
        if i < 2 { erguer(n); } else { unsafe { SwitchToThisWindow(h(n), true); } }
    });
}
/// Um programa vai abrir: quem ele abrir pode passar a frente. Se o Windows nao deixar, a janela nova vem por aqui.
/// Para se a pessoa clicar ou for para outra janela enquanto ele carrega.
pub fn esperar_nova() {
    use crate::bar::programas::{e_programa, minimizada};
    let (mut antes, sabidas) = (unsafe { GetForegroundWindow().0 as isize }, de_cima().into_iter().filter(|n| e_programa(*n)).collect::<Vec<_>>());
    ganhar_a_vez();
    unsafe { let _ = AllowSetForegroundWindow(ASFW_ANY); }
    std::thread::spawn(move || {
        let comeco = std::time::Instant::now();
        while comeco.elapsed().as_secs() < 15 {
            std::thread::sleep(std::time::Duration::from_millis(80));
            let agora = unsafe { GetForegroundWindow().0 as isize };
            // O iniciar, o menu ou o Executar se fechou: vale quem ficou no lugar.
            if agora != antes && agora != 0 && !e_programa(antes) { antes = agora; }
            let nova = de_cima().into_iter().find(|n| !sabidas.contains(n) && e_programa(*n) && !minimizada(*n));
            if let Some(n) = nova {
                // Um instante para ela vir sozinha.
                std::thread::sleep(std::time::Duration::from_millis(200));
                let f = unsafe { GetForegroundWindow().0 as isize };
                if viva(n) && (f == n && !em_cima(n) || f != n && (f == antes || f == 0 || !e_programa(f))) { na_frente(n); }
                return;
            }
            let clicou = comeco.elapsed().as_millis() > 500 && unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(1) } < 0;
            if clicou || agora != antes && agora != 0 && sabidas.contains(&agora) { return; }
        }
    });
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
