//! A barra de tarefas do Windows, escondida enquanto o MacBar esta aberto e devolvida de qualquer jeito que ele termine:
//! fechando, caindo (`socorro`), encerrado a forca (o vigia, um processo que so espera por isso) ou com o computador desligado no meio (o arquivo).
use super::{bandeja, topo};
use crate::ajustes::{Ajustes, TESTE, largo};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Shell::{ABM_GETSTATE, ABM_SETSTATE, ABS_AUTOHIDE, APPBARDATA, SHAppBarMessage};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

const CLASSES: [&str; 2] = ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"];
const ALTERNAR: u32 = WM_APP + 1; const FECHA_EXPLORER: u32 = WM_APP + 2; const ABRE_EXPLORER: u32 = WM_APP + 3;
/// Quem esconde. O vigia e uma copia nova do programa esperam a vez por aqui.
const DONO: PCWSTR = w!("MacDesk.BarraDoWindows");
static LINHA: AtomicU32 = AtomicU32::new(0); static ESCONDIDA: AtomicBool = AtomicBool::new(false);
pub fn escondida() -> bool { ESCONDIDA.load(SeqCst) }

/// O que se esconde e como: nos testes sao janelas de mentira.
struct Alvo { /** So existe com a barra escondida, e guarda como ela era. */ arquivo: PathBuf, /** O do MacBar separado, se ele terminou sem devolver. */ antigo: PathBuf, achar: fn() -> Vec<isize>, ler: fn() -> u32, por: fn(u32) }
fn a_do_windows() -> Alvo { Alvo { arquivo: Ajustes::pasta().join("barra.txt"), antigo: super::ajustes::pasta().join("taskbar.state"), achar: barras, ler: || unsafe { SHAppBarMessage(ABM_GETSTATE, &mut dados(0)) as u32 }, por: |e| topo::pedir_lugar(ABM_SETSTATE, &mut dados(e)) } }
fn dados(e: u32) -> APPBARDATA { APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: h(barras().first().copied().unwrap_or(0)), lParam: LPARAM(e as isize), ..Default::default() } }
fn h(n: isize) -> HWND { HWND(n as *mut _) }
fn a_vista(n: isize) -> bool { unsafe { IsWindowVisible(h(n)).as_bool() } }
/// Pela classe, e nao com EnumWindows: com a busca ou o Iniciar abertos o Windows poe a barra em uma camada que ele nao lista, e ela ficaria escondida para sempre.
/// So as do Explorer: a nossa bandeja e a do MacBar separado tem a mesma classe.
pub fn barras() -> Vec<isize> {
    let mut v = vec![];
    for c in CLASSES { let c = largo(c); let mut n = HWND::default(); while let Ok(x) = unsafe { FindWindowExW(None, Some(n), PCWSTR(c.as_ptr()), None) } { if bandeja::dono(x.0 as isize) == "explorer.exe" { v.push(x.0 as isize); } n = x; } }
    v
}
impl Alvo {
    fn lido(a: &PathBuf) -> Option<u32> { std::fs::read_to_string(a).ok()?.trim().parse().ok() }
    fn esconder(&self) -> std::io::Result<()> {
        // Um arquivo que sobrou tem o estado verdadeiro; o de agora ja seria o nosso. Sem conseguir anotar, ela fica como esta.
        if !self.arquivo.exists() { if let Some(p) = self.arquivo.parent() { std::fs::create_dir_all(p)?; } std::fs::write(&self.arquivo, Self::lido(&self.antigo).unwrap_or_else(self.ler).to_string())?; }
        // Assim ela solta o lugar que reserva na tela.
        (self.por)(ABS_AUTOHIDE);
        self.sumir();
        Ok(())
    }
    fn sumir(&self) { for n in (self.achar)() { if a_vista(n) { unsafe { let _ = ShowWindowAsync(h(n), SW_HIDE); } } } }
    /// So esquece o estado depois de ver a barra na tela: senao, a proxima abertura ou o vigia tentam de novo.
    fn devolver(&self, vezes: u32) -> bool {
        if !self.arquivo.exists() { return true; }
        let e = Self::lido(&self.arquivo).unwrap_or(0);
        let mut posto = false;
        for i in 0..vezes {
            if i > 0 { std::thread::sleep(Duration::from_millis(25)); }
            let v = (self.achar)();
            // O Explorer pode estar voltando.
            if v.is_empty() { continue; }
            if !posto { (self.por)(e); posto = true; }
            let falta: Vec<isize> = v.into_iter().filter(|n| !a_vista(*n)).collect();
            if falta.is_empty() { return std::fs::remove_file(&self.arquivo).is_ok(); }
            for n in falta { unsafe { let _ = ShowWindowAsync(h(n), SW_SHOWNA); } }
        }
        false
    }
}
/// A vez de mexer na barra. Vale para a linha que a pegou.
struct Vez(HANDLE);
impl Vez {
    fn pegar(nome: PCWSTR, espera: u32) -> Option<Vez> { unsafe { let m = CreateMutexW(None, false, nome).ok()?; if [WAIT_OBJECT_0, WAIT_ABANDONED].contains(&WaitForSingleObject(m, espera)) { Some(Vez(m)) } else { let _ = CloseHandle(m); None } } }
}
impl Drop for Vez { fn drop(&mut self) { unsafe { let _ = ReleaseMutex(self.0); let _ = CloseHandle(self.0); } } }

unsafe extern "system" fn apareceu(_: HWINEVENTHOOK, _: u32, n: HWND, o: i32, _: i32, _: u32, _: u32) {
    if o == 0 && escondida() && CLASSES.contains(&crate::files::alheias::classe(n.0 as isize).as_str()) && bandeja::dono(n.0 as isize) == "explorer.exe" { unsafe { let _ = ShowWindowAsync(n, SW_HIDE); } }
}
/// No ensaio a barra fica como esta, a nao ser que se peca.
pub fn ligar() {
    let ensaio = TESTE.load(SeqCst);
    if LINHA.load(SeqCst) != 0 || ensaio && std::env::var_os("MACDESK_ESCONDER").is_none() { return; }
    let (pronta, espera) = std::sync::mpsc::channel();
    crate::casa::linha("bar", move || unsafe {
        let mut m = MSG::default();
        let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
        LINHA.store(GetCurrentThreadId(), SeqCst);
        let _ = pronta.send(());
        let a = a_do_windows();
        // Sem o vigia nada a devolveria se o programa fosse encerrado a forca.
        if let Some(_vez) = Vez::pegar(DONO, 45000).filter(|_| chamar_vigia(ensaio)) {
            let g = SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, None, Some(apareceu), 0, 0, WINEVENT_OUTOFCONTEXT);
            let por = |sim: bool| { if sim { let r = a.esconder(); ESCONDIDA.store(r.is_ok(), SeqCst); } else { ESCONDIDA.store(false, SeqCst); a.devolver(40); } };
            por(true);
            let t = SetTimer(None, 0, 1000, None);
            crate::sozinho::pausar(false);
            let mut era = barras().first().copied();
            while GetMessageW(&mut m, None, 0, 0).as_bool() {
                match m.message {
                    // Sem ele nao ha barra para mostrar: o atalho o traz de volta.
                    ALTERNAR if crate::sozinho::so() => { crate::sozinho::pausar(true); crate::sozinho::abrir_explorer(); }
                    ALTERNAR => por(!escondida()),
                    FECHA_EXPLORER => { crate::sozinho::pausar(false); fechar_explorer(); }
                    ABRE_EXPLORER => { crate::sozinho::pausar(true); if crate::sozinho::abrir_explorer() { crate::sozinho::voltou(); } }
                    WM_TIMER if escondida() => {
                        // Alguem o encerrou.
                        chamar_vigia(ensaio);
                        a.sumir();
                        // O Explorer reiniciou e esqueceu tudo.
                        let e = barras().first().copied();
                        if e.is_some() { crate::sozinho::voltou(); }
                        if e.is_some() && e != era { era = e; por(true); }
                        match crate::sozinho::conferir() { Some(true) => { crate::sozinho::abrir_explorer(); } Some(false) => fechar_explorer(), None => {} }
                    }
                    _ => { DispatchMessageW(&m); }
                }
            }
            let _ = KillTimer(None, t);
            // Sem o Explorer, quem o reabre e devolve a barra e o vigia.
            if crate::sozinho::so() { ESCONDIDA.store(false, SeqCst); } else { por(false); }
            let _ = UnhookWinEvent(g);
        }
        LINHA.store(0, SeqCst);
    });
    let _ = espera.recv_timeout(Duration::from_secs(2));
}
/// Espera a barra voltar, para o programa nao terminar antes.
pub fn desligar() {
    let l = LINHA.load(SeqCst);
    if l == 0 { return; }
    unsafe { let _ = PostThreadMessageW(l, WM_QUIT, WPARAM(0), LPARAM(0)); }
    for _ in 0..300 { if LINHA.load(SeqCst) == 0 { return; } std::thread::sleep(Duration::from_millis(10)); }
}
fn fechar_explorer() { if crate::sozinho::fechar_explorer() { bandeja::sem_real(); super::entregar(Box::new(|| { topo::refazer_lugar(); super::dock::refazer_lugares(); })); } }
/// De outro processo ou do menu.
pub fn mudar_explorer(aberto: bool) { let l = LINHA.load(SeqCst); if l != 0 { unsafe { let _ = PostThreadMessageW(l, if aberto { ABRE_EXPLORER } else { FECHA_EXPLORER }, WPARAM(0), LPARAM(0)); } } }
pub fn alternar() { let l = LINHA.load(SeqCst); if l != 0 { unsafe { let _ = PostThreadMessageW(l, ALTERNAR, WPARAM(0), LPARAM(0)); } } }
/// O programa esta caindo ou o Windows esta fechando: devolve ja, com um limite de tempo. O que faltar fica com o vigia.
pub fn socorro() {
    if !ESCONDIDA.swap(false, SeqCst) || crate::sozinho::so() { return; }
    let (tx, rx) = std::sync::mpsc::channel();
    let _ = std::thread::Builder::new().spawn(move || { a_do_windows().devolver(40); let _ = tx.send(()); });
    let _ = rx.recv_timeout(Duration::from_millis(1500));
}
/// Ao abrir o programa sem o MacBar: a barra que uma vez passada deixou escondida.
pub fn sobrou() { if !TESTE.load(SeqCst) && a_do_windows().arquivo.exists() { crate::casa::linha("bar", || { if let Some(_v) = Vez::pegar(DONO, 0) { a_do_windows().devolver(400); } }); } }
/// Um por programa, mesmo que o MacBar feche e abra varias vezes.
/// Quem o abre e uma copia que termina em seguida: sem pai, ele nao vai junto quando o Gerenciador de Tarefas encerra o programa.
fn chamar_vigia(ensaio: bool) -> bool {
    if ha_vigia(std::process::id()) { return true; }
    let Ok(app) = std::env::current_exe() else { return false };
    let mut c = std::process::Command::new(app);
    c.arg("--soltar-vigia").arg(std::process::id().to_string());
    if ensaio { c.arg("teste"); }
    c.status().is_ok_and(|s| s.success())
}
pub fn soltar_vigia(resto: &[&str]) { let ok = std::env::current_exe().and_then(|app| std::process::Command::new(app).arg("--vigia").args(resto).spawn()).is_ok(); std::process::exit(!ok as i32); }
fn nome_do_vigia(pid: u32) -> Vec<u16> { largo(&format!("MacDesk.Vigia.{pid}")) }
fn ha_vigia(pid: u32) -> bool { unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, PCWSTR(nome_do_vigia(pid).as_ptr())).is_ok_and(|m| { let _ = CloseHandle(m); true }) } }
/// Processo a parte: se o principal morrer de qualquer jeito, devolve a barra. Se outro ja assumiu, ela e com ele.
pub fn vigiar(pid: &str) {
    let Ok(n) = pid.parse::<u32>() else { return };
    if ha_vigia(n) { return; }
    // Existe enquanto este processo existir.
    let _eu = unsafe { CreateMutexW(None, false, PCWSTR(nome_do_vigia(n).as_ptr())) };
    unsafe { if let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, n) { crate::sozinho::vigiar(p); let _ = CloseHandle(p); } }
    // O programa ja se abriu de novo, numa atualizacao ou depois de uma queda: a vez e dele, que pode ainda nao te-la pedido.
    let outro = || unsafe { FindWindowW(w!("MacDesk.Casa"), None) }.is_ok();
    if outro() { std::thread::sleep(Duration::from_secs(5)); }
    let Some(_v) = Vez::pegar(DONO, 0) else { return };
    // Sem o Explorer nao ha barra para devolver, e esperar por ela prenderia a vez.
    if outro() && barras().is_empty() { return; }
    a_do_windows().devolver(1200);
    super::genio::devolver();
    super::areas::sobraram();
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::sync::Mutex;
    static FALSAS: Mutex<Vec<isize>> = Mutex::new(vec![]); static ESTADO: AtomicU32 = AtomicU32::new(2);
    /// O pedido so vale quando a linha dona da janela le as mensagens, como faz o Explorer.
    fn vista(n: isize) -> bool { unsafe { let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); } } a_vista(n) }
    /// Janelas de tamanho zero, que nada mostram.
    #[test] fn esconde_e_devolve() {
        let nova = || unsafe { CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("Static"), None, WS_POPUP, 0, 0, 0, 0, None, None, None, None).unwrap().0 as isize };
        let v = [nova(), nova()];
        for n in v { unsafe { let _ = ShowWindow(h(n), SW_SHOWNA); } }
        *FALSAS.lock().unwrap() = v.to_vec();
        let p = std::env::temp_dir().join(format!("macbar-barra-{}", std::process::id()));
        let a = Alvo { arquivo: p.join("barra.txt"), antigo: p.join("taskbar.state"), achar: || { let v = FALSAS.lock().unwrap().clone(); for n in &v { vista(*n); } v }, ler: || ESTADO.load(SeqCst), por: |e| ESTADO.store(e, SeqCst) };
        a.esconder().unwrap();
        assert!(!vista(v[0]) && !vista(v[1]) && ESTADO.load(SeqCst) == ABS_AUTOHIDE);
        // De novo, como depois de uma queda: o estado guardado continua sendo o verdadeiro.
        a.esconder().unwrap();
        assert_eq!(Alvo::lido(&a.arquivo), Some(2));
        // Sem barra para mostrar, o arquivo fica.
        FALSAS.lock().unwrap().clear();
        assert!(!a.devolver(2) && a.arquivo.exists());
        *FALSAS.lock().unwrap() = v.to_vec();
        assert!(a.devolver(3) && vista(v[0]) && vista(v[1]) && ESTADO.load(SeqCst) == 2 && !a.arquivo.exists());
        // O MacBar separado terminou sem devolver.
        std::fs::write(&a.antigo, "3").unwrap(); ESTADO.store(1, SeqCst);
        a.esconder().unwrap();
        assert_eq!(Alvo::lido(&a.arquivo), Some(3));
        for n in v { unsafe { let _ = DestroyWindow(h(n)); } }
        let _ = std::fs::remove_dir_all(p);
    }
    #[test] fn a_vez_e_de_um_so() {
        let n = w!("MacDesk.TesteDaVez");
        let v = Vez::pegar(n, 0).unwrap();
        assert!(std::thread::spawn(move || Vez::pegar(w!("MacDesk.TesteDaVez"), 0).is_none()).join().unwrap());
        drop(v);
        // Quem morreu sem soltar nao tranca os outros.
        std::thread::spawn(|| std::mem::forget(Vez::pegar(w!("MacDesk.TesteDaVez"), 0))).join().unwrap();
        assert!(Vez::pegar(n, 100).is_some());
    }
    /// So olha: a barra do Windows existe e o estado dela se le.
    #[test] fn acha_a_do_windows() { let v = barras(); println!("{v:?} {:?} estado {}", v.iter().map(|n| a_vista(*n)).collect::<Vec<_>>(), (a_do_windows().ler)()); }
}
