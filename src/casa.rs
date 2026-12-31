//! A casa dos modulos: um processo so, com uma linha de execucao para cada um. Um pedido de fora chega aqui e vai para quem e dele.
//! Se algo quebra, o programa se abre de novo; quem quebra tres vezes seguidas fica de fora, para os outros seguirem.
use crate::ajustes::{self, Ajustes, TESTE};
use crate::{janela, tv};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::SeqCst};
use std::time::{SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::*;
use windows::Win32::System::Diagnostics::Debug::{EXCEPTION_POINTERS, SetUnhandledExceptionFilter};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

/// O que um pedido leva: de quem e, o que e, e um numero.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pedido { Area(janela::Pedido), Tv(tv::janela::Pedido), Tudo }
const PEDIR: u32 = WM_APP + 1; const SAIU: u32 = WM_APP + 2;
static CASA: AtomicIsize = AtomicIsize::new(0);
static VIVOS: AtomicU32 = AtomicU32::new(0);
type Ensaio = Option<(String, Vec<RECT>)>;
static ENSAIO: OnceLock<Ensaio> = OnceLock::new();

fn classe() -> PCWSTR { if TESTE.load(SeqCst) { w!("MacDesk.Casa.Teste") } else { w!("MacDesk.Casa") } }
impl Pedido {
    fn numeros(self) -> (WPARAM, LPARAM) { match self { Pedido::Area(p) => (WPARAM(p as usize), LPARAM(0)), Pedido::Tv(p) => { let (a, b) = p.numero(); (WPARAM(1 << 8 | a), LPARAM(b)) } Pedido::Tudo => (WPARAM(2 << 8), LPARAM(0)) } }
    fn de(w: WPARAM, l: LPARAM) -> Option<Pedido> {
        use janela::Pedido::*;
        match (w.0 >> 8, w.0 & 255) { (0, n) => [Ligar, Iniciar, Desligar, Executar].get(n).map(|p| Pedido::Area(*p)), (1, n) => Some(Pedido::Tv(tv::janela::Pedido::de(n, l.0))), (2, _) => Some(Pedido::Tudo), _ => None }
    }
}

// ---- O que fica ligado ----

fn arquivo() -> std::path::PathBuf { Ajustes::pasta().join("modulos.txt") }
pub fn tv_ligada() -> bool { std::fs::read_to_string(arquivo()).is_ok_and(|t| t.lines().any(|l| l == "tv=1")) }
pub fn ligar_tv(sim: bool) {
    let _ = std::fs::create_dir_all(Ajustes::pasta());
    let _ = std::fs::write(arquivo(), format!("tv={}\n", sim as u8));
    ajustes::abrir_junto(sim || Ajustes::abrir().ligada);
}

// ---- A casa ----

/// Se o programa ja esta aberto, so entrega o pedido a ele.
pub fn abrir(p: Pedido, ensaio: Ensaio) {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let (a, b) = p.numeros();
        if let Ok(h) = FindWindowW(classe(), None) { let _ = AllowSetForegroundWindow(ASFW_ANY); let _ = PostMessageW(Some(h), PEDIR, a, b); return; }
        // Desligar e executar nao abrem nada.
        if let Pedido::Area(q @ (janela::Pedido::Desligar | janela::Pedido::Executar)) = p { let _ = janela::abrir(q, None); return; }
        let Ok(eu) = GetModuleHandleW(None) else { return };
        let _ = ENSAIO.set(ensaio);
        RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(mensagens), hInstance: eu.into(), lpszClassName: classe(), ..Default::default() });
        let Ok(h) = CreateWindowExW(WS_EX_TOOLWINDOW, classe(), w!("MacDesk"), WS_POPUP, 0, 0, 0, 0, None, None, Some(eu.into()), None) else { return };
        CASA.store(h.0 as isize, SeqCst);
        amparar();
        atender(p);
        if VIVOS.load(SeqCst) == 0 { return; }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { DispatchMessageW(&m); }
    }
}
/// De dentro: abre o MacTV se estiver fechado, e passa a abri-lo sempre.
pub fn pedir_tv(p: tv::janela::Pedido) { let (a, b) = Pedido::Tv(p).numeros(); unsafe { let _ = PostMessageW(Some(HWND(CASA.load(SeqCst) as *mut _)), PEDIR, a, b); } }

fn atender(p: Pedido) {
    match p {
        Pedido::Tudo => {
            if !descansa("area") { morar("area", || { let _ = janela::abrir(janela::Pedido::Iniciar, ENSAIO.get().cloned().flatten()); }); }
            // Quem tinha o MacTV separado continua com ele, agora aqui.
            if ajustes::tirar_do_inicio("MacTV") { ligar_tv(true); }
            if tv_ligada() && !descansa("tv") { morar("tv", || { let _ = tv::janela::abrir(tv::janela::Pedido::Mostrar); }); }
        }
        Pedido::Area(q) => {
            morar("area", move || { let _ = janela::abrir(q, ENSAIO.get().cloned().flatten()); });
            if q == janela::Pedido::Ligar { if ajustes::tirar_do_inicio("MacTV") { ligar_tv(true); } if tv_ligada() && !tv::janela::aberto() { morar("tv", || { let _ = tv::janela::abrir(tv::janela::Pedido::Mostrar); }); } }
        }
        Pedido::Tv(q) => { if !tv_ligada() { ligar_tv(true); } morar("tv", move || { let _ = tv::janela::abrir(q); }); }
    }
}
/// Cada modulo na linha dele, com o proprio laco de mensagens. Se ja estiver aberto, esta linha so entrega o recado e termina.
fn morar(nome: &str, f: impl FnOnce() + Send + 'static) {
    VIVOS.fetch_add(1, SeqCst);
    let r = std::thread::Builder::new().name(nome.into()).spawn(move || unsafe {
        let _ = OleInitialize(None);
        f();
        let _ = PostMessageW(Some(HWND(CASA.load(SeqCst) as *mut _)), SAIU, WPARAM(0), LPARAM(0));
    });
    if r.is_err() { VIVOS.fetch_sub(1, SeqCst); }
}
unsafe extern "system" fn mensagens(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            PEDIR => { if TESTE.load(SeqCst) && w.0 == QUEBRAR { morar("tv", || panic!("ensaio de queda")); } else if let Some(p) = Pedido::de(w, l) { atender(p); } }
            // O ultimo a sair fecha a casa.
            SAIU => if VIVOS.fetch_sub(1, SeqCst) == 1 { PostQuitMessage(0); },
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }
}

// ---- Quedas ----

/// So no ensaio: faz um modulo quebrar.
const QUEBRAR: usize = 9 << 8;
const SEGUIDAS: usize = 3;
const JANELA: u64 = 300;
fn quedas() -> std::path::PathBuf { Ajustes::pasta().join("quedas.txt") }
fn agora() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
/// As quedas dos ultimos minutos: quando e de quem.
fn recentes(t: &str, agora: u64) -> Vec<(u64, String)> { t.lines().filter_map(|l| { let mut p = l.splitn(3, '|'); Some((p.next()?.parse().ok()?, p.next()?.to_string())) }).filter(|q: &(u64, String)| agora.saturating_sub(q.0) < JANELA).collect() }
fn descansa(quem: &str) -> bool { recentes(&std::fs::read_to_string(quedas()).unwrap_or_default(), agora()).iter().filter(|q| q.1 == quem).count() >= SEGUIDAS }
fn caiu(porque: &str) {
    // Uma vez so, mesmo que duas linhas quebrem juntas.
    static JA: AtomicBool = AtomicBool::new(false);
    if JA.swap(true, SeqCst) { return; }
    let quem = std::thread::current().name().filter(|n| ["area", "tv"].contains(n)).unwrap_or("outra").to_string();
    let _ = std::fs::create_dir_all(Ajustes::pasta());
    let antes = std::fs::read_to_string(quedas()).unwrap_or_default();
    let mut v: Vec<&str> = antes.lines().rev().take(20).collect();
    v.reverse();
    let _ = std::fs::write(quedas(), format!("{}\n{}|{quem}|{}\n", v.join("\n"), agora(), porque.replace(['\n', '\r'], " ")).trim_start());
    let todas = recentes(&std::fs::read_to_string(quedas()).unwrap_or_default(), agora());
    // Sem saber de quem e, ou caindo sempre: melhor ficar fechado, com a area do Windows no lugar.
    if todas.len() > SEGUIDAS * 2 || todas.iter().filter(|q| q.1 == "outra").count() >= SEGUIDAS { return; }
    let Ok(app) = std::env::current_exe() else { return };
    let mut c = std::process::Command::new(app);
    c.arg("--voltar").arg(std::process::id().to_string());
    if TESTE.load(SeqCst) { c.args(std::env::args().skip(1).skip_while(|a| a != "--teste")); } else { c.arg("--iniciar"); }
    let _ = c.spawn();
}
fn amparar() {
    std::panic::set_hook(Box::new(|i| caiu(&i.to_string())));
    unsafe extern "system" fn falha(p: *const EXCEPTION_POINTERS) -> i32 {
        let c = unsafe { p.as_ref().and_then(|p| p.ExceptionRecord.as_ref()).map_or(0, |r| r.ExceptionCode.0) };
        caiu(&format!("excecao {c:#x}"));
        0
    }
    unsafe { SetUnhandledExceptionFilter(Some(falha)); }
}
/// Depois de uma queda: espera o antigo sair de vez.
pub fn esperar_sair(pid: &str) {
    let Ok(n) = pid.parse() else { return };
    unsafe { if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, n) { WaitForSingleObject(h, 15000); let _ = CloseHandle(h); } }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn pedidos_vao_e_voltam() {
        use tv::janela::Pedido as T;
        for p in [Pedido::Area(janela::Pedido::Ligar), Pedido::Area(janela::Pedido::Iniciar), Pedido::Area(janela::Pedido::Desligar), Pedido::Area(janela::Pedido::Executar), Pedido::Tv(T::Mostrar), Pedido::Tv(T::Ir(7)), Pedido::Tv(T::Cenarios), Pedido::Tv(T::Widget), Pedido::Tudo] { let (w, l) = p.numeros(); assert_eq!(Pedido::de(w, l), Some(p)); }
        assert_eq!(Pedido::de(WPARAM(9 << 8), LPARAM(0)), None);
    }
    #[test] fn so_as_quedas_de_agora() {
        let v = recentes("100|tv|a | b\nlixo\n900|tv|x\n950|area|y", 1000);
        assert_eq!(v, [(900, "tv".to_string()), (950, "area".to_string())]);
    }
}
