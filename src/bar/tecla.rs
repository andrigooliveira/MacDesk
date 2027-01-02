//! A tecla Windows sozinha e o Ctrl+Esc abrem o nosso iniciar; e o atalho da busca. Win+E, Win+D e os outros ficam em `atalhos`.
//! So olha se outra tecla veio junto: nada do que se digita e guardado.
use super::{ajustes, atalhos, iniciar};
use crate::idioma::tr;
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Marca as teclas que nos mesmos simulamos e que devem chegar ao Windows.
pub const NOSSA: usize = 0x4D42_5253;
/// Codigo que nenhuma tecla usa, diferente do MacBar separado e do Win+R.
const NENHUMA: VIRTUAL_KEY = VIRTUAL_KEY(0x98);
static LINHA: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Faz { Segue, Some, /** Chama o iniciar e some com a tecla. */ Chama }
#[derive(Default)]
struct Olho { so: bool, esc: bool }
impl Olho {
    /// `baixo`: se a tecla esta apertada; `clicou`: se houve clique desde a ultima pergunta.
    fn ver(&mut self, k: VIRTUAL_KEY, solta: bool, baixo: &dyn Fn(VIRTUAL_KEY) -> bool, clicou: &dyn Fn() -> bool) -> Faz {
        let junto = || baixo(VK_SHIFT) || baixo(VK_MENU);
        if k == VK_LWIN || k == VK_RWIN {
            if !solta {
                // Repeticao de quem segura a tecla.
                if baixo(k) { return Faz::Segue; }
                clicou();
                self.so = !junto() && !baixo(VK_CONTROL) && !baixo(if k == VK_LWIN { VK_RWIN } else { VK_LWIN });
                return Faz::Segue;
            }
            let so = std::mem::take(&mut self.so) && !clicou();
            return if so { Faz::Chama } else { Faz::Segue };
        }
        if !solta { self.so = false; }
        if k != VK_ESCAPE { return Faz::Segue; }
        if solta { return if std::mem::take(&mut self.esc) { Faz::Some } else { Faz::Segue }; }
        if self.esc { return Faz::Some; }
        if !baixo(VK_CONTROL) || junto() || baixo(VK_LWIN) || baixo(VK_RWIN) { return Faz::Segue; }
        self.esc = true;
        Faz::Chama
    }
}
thread_local! { static OLHO: RefCell<Olho> = RefCell::default(); /** Se a tecla Windows abre o nosso iniciar. */ static DONO: Cell<bool> = const { Cell::new(false) }; }
unsafe extern "system" fn tecla(c: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if c >= 0 {
            let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
            if k.dwExtraInfo != NOSSA {
                let (v, solta) = (VIRTUAL_KEY(k.vkCode as u16), matches!(w.0 as u32, WM_KEYUP | WM_SYSKEYUP));
                let clicou = || [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].iter().fold(false, |s, b| GetAsyncKeyState(b.0 as i32) != 0 || s);
                match if DONO.get() { OLHO.with_borrow_mut(|o| o.ver(v, solta, &|t| GetAsyncKeyState(t.0 as i32) < 0, &clicou)) } else { Faz::Segue } {
                    Faz::Segue => if atalhos::ver(v, solta) { return LRESULT(1); },
                    Faz::Some => return LRESULT(1),
                    // A tecla que ninguem usa entra antes de a Windows ser solta: o menu do Windows entende como um atalho e nao abre.
                    Faz::Chama => { let mut t = vec![(NENHUMA, false), (NENHUMA, true)]; if v != VK_ESCAPE { t.push((v, true)); } if mandar(&t) { return LRESULT(1); } }
                }
            }
        }
        CallNextHookEx(None, c, w, l)
    }
}
/// Cada tecla, e se e para soltar.
pub fn mandar(v: &[(VIRTUAL_KEY, bool)]) -> bool {
    let t: Vec<INPUT> = v.iter().map(|(k, solta)| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: *k, dwFlags: if *solta { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) } | if [VK_LWIN, VK_RWIN, VK_RMENU, VK_INSERT].contains(k) { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) }, dwExtraInfo: NOSSA, ..Default::default() } } }).collect();
    unsafe { SendInput(&t, size_of::<INPUT>() as i32) as usize == t.len() }
}
/// O texto como se fosse digitado, letra por letra.
pub fn escrever(t: &str) -> bool {
    let v: Vec<INPUT> = t.encode_utf16().flat_map(|c| [false, true].map(|solta| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wScan: c, dwFlags: if solta { KEYEVENTF_UNICODE | KEYEVENTF_KEYUP } else { KEYEVENTF_UNICODE }, dwExtraInfo: NOSSA, ..Default::default() } } })).collect();
    unsafe { SendInput(&v, size_of::<INPUT>() as i32) as usize == v.len() }
}
/// Como se le: "Ctrl+Alt+Espaço". Vazio quando nao ha.
pub fn nome(t: &str) -> String {
    let v: Vec<u32> = t.split(',').filter_map(|p| p.trim().parse().ok()).collect();
    let [m, k] = v[..] else { return String::new() };
    if k == 0 { return String::new(); }
    let antes: String = [(8, "Win+"), (2, "Ctrl+"), (1, "Alt+"), (4, "Shift+")].iter().filter(|x| m & x.0 != 0).map(|x| x.1).collect();
    let tecla = match k {
        0x20 => tr("Espaço").into(), 0x13 => "Pause".into(), 0x70..=0x87 => format!("F{}", k - 0x6F),
        k => unsafe {
            // Pontuacao e acentos: o simbolo da tecla. O bit alto so avisa que e um acento.
            let s = char::from_u32(MapVirtualKeyW(k, MAPVK_VK_TO_CHAR) & 0xFFFF).filter(|c| *c > ' ' && (0xBA..=0xE2).contains(&k));
            let mut b = [0u16; 64];
            let longe = matches!(k, 0x21..=0x2E | 0x5D | 0x6F);
            match s { Some(c) => c.to_string(), None => { GetKeyNameTextW((MapVirtualKeyW(k, MAPVK_VK_TO_VSC) << 16) as i32 | if longe { 1 << 24 } else { 0 }, &mut b); crate::ajustes::de_largo(&b) } }
        },
    };
    antes + &tecla
}
/// "modificadores,tecla". Uma tecla de escrever sozinha pararia de funcionar em todos os programas.
fn atalho(t: &str) -> Option<(HOT_KEY_MODIFIERS, u32)> {
    let (m, k) = t.split_once(',')?;
    let (m, k) = (m.trim().parse::<u32>().ok()? & 15, k.trim().parse::<u32>().ok()?);
    (k != 0 && (m & 11 != 0 || matches!(k, 0x70..=0x87 | 0x13 | 0x91 | 0x5D | 0xA6..=0xB7))).then_some((HOT_KEY_MODIFIERS(m), k))
}
/// Linha so para isto: o Windows espera por ela a cada tecla. O aviso volta como um atalho registrado porque so assim a janela que se abre pode receber o foco.
pub fn ligar() {
    if crate::ajustes::TESTE.load(SeqCst) && std::env::var_os("MACDESK_TECLAS").is_none() { return; }
    if LINHA.load(SeqCst) != 0 { return; }
    let dono = ajustes::sim("OwnStart");
    let atalhos = ["SearchHotkey", "MissionHotkey"].map(|n| atalho(&ajustes::txt(n)));
    crate::casa::linha("bar", move || unsafe {
        let mut m = MSG::default();
        // Cria a fila de mensagens antes de alguem mandar parar.
        let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
        let _ = RegisterHotKey(None, 5, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_B.0 as u32);
        LINHA.store(GetCurrentThreadId(), SeqCst);
        let n = NENHUMA.0 as u32;
        DONO.set(dono && RegisterHotKey(None, 1, MOD_WIN | MOD_NOREPEAT, n).is_ok() && RegisterHotKey(None, 2, MOD_CONTROL | MOD_NOREPEAT, n).is_ok());
        atalhos::registrar(true);
        let g = SetWindowsHookExW(WH_KEYBOARD_LL, Some(tecla), GetModuleHandleW(None).ok().map(Into::into), 0).ok();
        for (i, a) in atalhos.into_iter().enumerate() { if let Some((m, k)) = a { let _ = RegisterHotKey(None, 3 + i as i32, m | MOD_NOREPEAT, k); } }
        while GetMessageW(&mut m, None, 0, 0).as_bool() { if m.message == WM_TIMER { let _ = KillTimer(None, m.wParam.0); atalhos::escoar(); } if m.message == WM_HOTKEY && atalhos::nosso(m.wParam.0) { atalhos::escoar(); } else if m.message == WM_HOTKEY { let i = m.wParam.0; super::entregar(Box::new(move || match i { 4 => super::missao::alternar(), 5 => super::original::alternar(), i => iniciar::alternar(i != 3) })); } }
        if let Some(g) = g { let _ = UnhookWindowsHookEx(g); }
        atalhos::registrar(false);
        for i in 1..6 { let _ = UnregisterHotKey(None, i); }
        LINHA.store(0, SeqCst);
    });
}
/// Os atalhos ou o dono da tecla Windows mudaram. No ensaio ela segue com quem ja a tem, a nao ser que se peca.
pub fn religar() {
    desligar();
    for _ in 0..100 { if LINHA.load(SeqCst) == 0 { break; } std::thread::sleep(std::time::Duration::from_millis(5)); }
    ligar();
}
pub fn segura(t: &str) -> bool { atalho(t).is_some() }
/// Nenhum outro programa usa este atalho?
pub fn livre(t: &str) -> bool { let Some((m, k)) = atalho(t) else { return false }; unsafe { let sim = RegisterHotKey(None, 100, m | MOD_NOREPEAT, k).is_ok(); if sim { let _ = UnregisterHotKey(None, 100); } sim } }
pub fn desligar() { let l = LINHA.load(SeqCst); if l != 0 { unsafe { let _ = PostThreadMessageW(l, WM_QUIT, WPARAM(0), LPARAM(0)); } } }

#[cfg(test)]
mod testes {
    use super::*;
    /// Aperta e solta na ordem, contando o que esta embaixo.
    fn passar(v: &[(VIRTUAL_KEY, bool)], clique: bool) -> Vec<Faz> {
        let (mut o, mut baixas, mut r) = (Olho::default(), vec![], vec![]);
        for (k, solta) in v {
            r.push(o.ver(*k, *solta, &|t| baixas.contains(&t), &|| clique));
            if *solta { baixas.retain(|b| b != k); } else { baixas.push(*k); }
        }
        r
    }
    #[test] fn so_a_windows_sozinha() {
        use Faz::*;
        assert_eq!(passar(&[(VK_LWIN, false), (VK_LWIN, false), (VK_LWIN, true)], false), [Segue, Segue, Chama]);
        assert_eq!(passar(&[(VK_LWIN, false), (VK_E, false), (VK_E, true), (VK_LWIN, true)], false), [Segue; 4]);
        assert_eq!(passar(&[(VK_SHIFT, false), (VK_LWIN, false), (VK_LWIN, true)], false), [Segue; 3]);
        // Windows com clique e arrastar janela, e nao o iniciar.
        assert_eq!(passar(&[(VK_LWIN, false), (VK_LWIN, true)], true), [Segue; 2]);
        assert_eq!(passar(&[(VK_CONTROL, false), (VK_ESCAPE, false), (VK_ESCAPE, false), (VK_ESCAPE, true), (VK_ESCAPE, false)], false), [Segue, Chama, Some, Some, Chama]);
        assert_eq!(passar(&[(VK_ESCAPE, false), (VK_ESCAPE, true)], false), [Segue; 2]);
        // Ctrl+Shift+Esc e o gerenciador de tarefas.
        assert_eq!(passar(&[(VK_CONTROL, false), (VK_SHIFT, false), (VK_ESCAPE, false)], false), [Segue; 3]);
    }
    #[test] fn o_nome_do_atalho() { assert_eq!([nome("3,32"), nome("8,114"), nome("0,0"), nome("")], ["Ctrl+Alt+Espaço", "Win+F3", "", ""]); }
    #[test] fn le_o_atalho() { assert_eq!((atalho("3,32"), atalho("0,65"), atalho("0,112").is_some(), atalho("0,0"), atalho("x")), (Option::Some((HOT_KEY_MODIFIERS(3), 32)), None, true, None, None)); }
}
