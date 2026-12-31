//! O Win+R, enquanto o MacDesk esta ligado. So olha essa combinacao: nada do que se digita e guardado.
use crate::casco;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::SeqCst};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Codigo que nenhuma tecla usa, e diferente do que o MacBar usa para o iniciar.
const NENHUMA: VIRTUAL_KEY = VIRTUAL_KEY(0x97);
static ENGOLIDA: AtomicBool = AtomicBool::new(false);
static QUEM: AtomicIsize = AtomicIsize::new(0);

/// `aviso` chega a janela `h` quando apertarem Win+R. Linha so para isto: o Windows espera por ela a cada tecla.
pub fn escutar(h: HWND, aviso: u32, qual: usize) {
    QUEM.store(h.0 as isize, SeqCst);
    casco::em_outra_linha(move || unsafe {
        // So quem recebe um atalho registrado pode trazer a janela para a frente.
        if RegisterHotKey(None, 1, MOD_WIN | MOD_NOREPEAT, NENHUMA.0 as u32).is_err() { return; }
        let Ok(g) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(tecla), GetModuleHandleW(None).ok().map(Into::into), 0) else { return };
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { if m.message == WM_HOTKEY { let _ = PostMessageW(Some(HWND(QUEM.load(SeqCst) as *mut _)), aviso, WPARAM(qual), LPARAM(0)); } }
        let _ = UnhookWindowsHookEx(g);
    });
}
/// O que fazer com a tecla: some com ela? e chama o Executar?
fn decidir(r: bool, solta: bool, so_win: bool, engolida: bool) -> (bool, bool) {
    if !r { return (false, false); }
    if engolida { return (true, false); }
    if !solta && so_win { (true, true) } else { (false, false) }
}
unsafe extern "system" fn tecla(c: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if c >= 0 {
            let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
            if k.vkCode == VK_R.0 as u32 {
                let solta = matches!(w.0 as u32, WM_KEYUP | WM_SYSKEYUP);
                let baixo = |v: VIRTUAL_KEY| GetAsyncKeyState(v.0 as i32) < 0;
                let so_win = (baixo(VK_LWIN) || baixo(VK_RWIN)) && !baixo(VK_CONTROL) && !baixo(VK_SHIFT) && !baixo(VK_MENU);
                let (some, chama) = decidir(true, solta, so_win, ENGOLIDA.load(SeqCst));
                // Sem o nosso aviso, a tecla segue para o Windows.
                if chama && !chamar() { return CallNextHookEx(None, c, w, l); }
                if some { ENGOLIDA.store(!solta, SeqCst); return LRESULT(1); }
            }
        }
        CallNextHookEx(None, c, w, l)
    }
}
/// A tecla de mentira aciona o atalho registrado, e faz a Windows solta depois nao abrir o iniciar.
unsafe fn chamar() -> bool {
    let t = |f| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: NENHUMA, dwFlags: f, ..Default::default() } } };
    unsafe { SendInput(&[t(KEYBD_EVENT_FLAGS(0)), t(KEYEVENTF_KEYUP)], size_of::<INPUT>() as i32) == 2 }
}
#[cfg(test)]
mod testes {
    #[test] fn so_o_win_r() {
        use super::decidir;
        assert_eq!(decidir(true, false, true, false), (true, true));   // Win+R
        assert_eq!(decidir(true, false, true, true), (true, false));   // segurando: uma vez so
        assert_eq!(decidir(true, true, false, true), (true, false));   // soltou
        assert_eq!(decidir(true, false, false, false), (false, false)); // R comum
        assert_eq!(decidir(true, true, true, false), (false, false));
        assert_eq!(decidir(false, false, true, false), (false, false));
    }
}
