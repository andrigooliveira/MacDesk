//! No lugar das janelas do Explorer: Win+E, pastas abertas por outros programas e "mostrar na pasta". A janela dele nasce
//! transparente, diz qual pasta e qual arquivo ia mostrar, e se fecha. O que so ele sabe mostrar volta a aparecer.
use super::alheias::*;
use super::pasta::COMPUTADOR;
use super::{ajustes, janela};
use crate::casco;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::SeqCst};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::Interface;

const CLASSE: &str = "CabinetWClass";
/// Este Computador, Inicio e Acesso rapido: as telas de entrada do Explorer.
const PORTAS: [&str; 3] = ["::{20D04FE0-3AEA-1069-A2D8-08002B30309D}", "::{F874310E-B6B7-47DC-BC84-B9E6B38F5903}", "::{679F85CB-0220-4080-B29B-5540CC05AAB6}"];
const ACERTAR: u32 = WM_APP + 1;
static PASSA: AtomicU64 = AtomicU64::new(0);
static LINHA: AtomicU32 = AtomicU32::new(0);
/// Transparentes por nossa causa. Verdadeiro: ja estamos cuidando dela.
static APAGADAS: Mutex<Option<HashMap<isize, bool>>> = Mutex::new(None);
fn com<T>(f: impl FnOnce(&mut HashMap<isize, bool>) -> T) -> T { f(APAGADAS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default()) }
fn vale() -> bool { super::pode_trocar() && ajustes::sim("Explorer") }

/// Em uma linha so dela: a janela do Explorer some a tempo mesmo com a nossa tela ocupada.
pub fn ligar() {
    if !super::pode_trocar() || LINHA.load(SeqCst) != 0 { return; }
    crate::casa::linha("files", || unsafe {
        LINHA.store(GetCurrentThreadId(), SeqCst);
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
        let g = [EVENT_OBJECT_CREATE, EVENT_OBJECT_SHOW, EVENT_OBJECT_UNCLOAKED].map(|e| SetWinEventHook(e, e, None, Some(visto), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS));
        // Se o programa caiu com uma janela escondida, ela volta agora.
        for n in de_cima() { if classe(n) == CLASSE && apagada(n) { apagar(n, false); } }
        aprontar();
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { if m.message == ACERTAR { aprontar(); } DispatchMessageW(&m); }
        for g in g { let _ = UnhookWinEvent(g); }
        soltar();
        LINHA.store(0, SeqCst);
    });
}
pub fn desligar() { avisar(WM_QUIT); }
/// A pessoa mudou a escolha.
pub fn acertar() { avisar(ACERTAR); }
fn avisar(m: u32) { let l = LINHA.load(SeqCst); if l != 0 { unsafe { let _ = PostThreadMessageW(l, m, WPARAM(0), LPARAM(0)); } } }
/// O Windows 11 deixa uma janela do Explorer pronta e escondida, para o Win+E. Ela ja fica transparente.
fn aprontar() { if !vale() { return soltar(); } for n in de_cima() { if classe(n) == CLASSE && !a_vista(n) { esconder(n); } } }
fn esconder(n: isize) { if !com(|v| v.contains_key(&n)) && apagar(n, true) { com(|v| v.insert(n, false)); } }
fn mostrar(n: isize) { if com(|v| v.remove(&n)).is_some() && viva(n) { apagar(n, false); } }
pub fn soltar() { for n in com(std::mem::take).into_keys() { if viva(n) { apagar(n, false); } } }
/// No meio de uma queda: sem esperar por ninguem.
pub fn socorro() { if let Ok(mut v) = APAGADAS.try_lock() { for n in v.take().unwrap_or_default().into_keys() { if viva(n) { apagar(n, false); } } } }
/// A proxima janela do Explorer aparece: foi pedida pelo nome.
pub fn deixar_passar() { PASSA.store(unsafe { GetTickCount64() } + 4000, SeqCst); }

unsafe extern "system" fn visto(_: HWINEVENTHOOK, e: u32, j: HWND, o: i32, f: i32, _: u32, _: u32) {
    let n = j.0 as isize;
    if o != 0 || f != 0 || !vale() || classe(n) != CLASSE { return; }
    let passa = unsafe { GetTickCount64() } < PASSA.load(SeqCst);
    if e == EVENT_OBJECT_CREATE { if !passa { esconder(n); } return; }
    // Uma janela que a pessoa ja usava so voltou de minimizada.
    if !a_vista(n) || com(|v| v.get(&n).copied()) != Some(false) { return; }
    if passa { PASSA.store(0, SeqCst); mostrar(n); return; }
    com(|v| v.insert(n, true));
    casco::em_outra_linha(move || tomar(n));
}
fn tomar(n: isize) {
    let c = pasta_de(n);
    let c = c.and_then(|c| if PORTAS.iter().any(|p| p.eq_ignore_ascii_case(&c)) { Some(COMPUTADOR.to_string()) } else { (Path::new(&c).is_absolute() && Path::new(&c).is_dir()).then_some(c) }).filter(|c| super::no_ensaio(c));
    // Painel de Controle, Lixeira, um zip, uma biblioteca: fica o Explorer.
    let Some(c) = c else { mostrar(n); if a_vista(n) { na_frente(n); } return };
    let p = c.clone();
    if !super::entregar(Box::new(move || janela::mostrar(&p, None))) { mostrar(n); return; }
    // Quem pede "mostrar na pasta" so escolhe o arquivo depois que a janela abre.
    if c != COMPUTADOR { if let Some(e) = escolhido(n) { super::entregar(Box::new(move || janela::mostrar(&c, Some(e)))); } }
    if viva(n) { unsafe { let _ = PostMessageW(Some(h(n)), WM_CLOSE, WPARAM(0), LPARAM(0)); } }
    std::thread::sleep(Duration::from_millis(1500));
    // Nao quis fechar: nao pode ficar invisivel.
    if viva(n) && a_vista(n) && classe(n) == CLASSE { return mostrar(n); }
    com(|v| if viva(n) { v.insert(n, false); } else { v.remove(&n); });
}
fn vista(n: isize) -> Option<IFolderView> {
    unsafe {
        let w: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL).ok()?;
        for i in 0..w.Count().ok()? {
            let Ok(d) = w.Item(&VARIANT::from(i)) else { continue };
            if d.cast::<IWebBrowserApp>().and_then(|b| b.HWND()).is_ok_and(|x| x.0 == n) { return d.cast::<IServiceProvider>().ok()?.QueryService::<IShellBrowser>(&SID_STopLevelBrowser).ok()?.QueryActiveShellView().ok()?.cast().ok(); }
        }
        None
    }
}
fn nome(i: &IShellItem) -> Option<String> { unsafe { let p = i.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING).ok()?; let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as *const _)); s } }
/// Que pasta esta janela mostra. Ela pode ainda estar abrindo.
fn pasta_de(n: isize) -> Option<String> {
    let q = Instant::now();
    while q.elapsed().as_millis() < 4000 && viva(n) {
        let c = vista(n).and_then(|v| unsafe { let p = v.GetFolder::<IPersistFolder2>().ok()?.GetCurFolder().ok()?; let i = SHCreateItemFromIDList::<IShellItem>(p); CoTaskMemFree(Some(p as *const _)); nome(&i.ok()?) });
        if c.as_ref().is_some_and(|c| !c.is_empty()) { return c; }
        std::thread::sleep(Duration::from_millis(6));
    }
    None
}
fn escolhido(n: isize) -> Option<String> {
    let q = Instant::now();
    while q.elapsed().as_millis() < 900 && viva(n) {
        let c = vista(n).and_then(|v| unsafe { let a: IShellItemArray = v.Items(SVGIO_SELECTION).ok()?; if a.GetCount().ok()? == 0 { return None; } nome(&a.GetItemAt(0).ok()?) });
        if c.is_some() { return c; }
        std::thread::sleep(Duration::from_millis(30));
    }
    None
}
