//! A casa dos modulos: um processo so, com uma linha de execucao para cada um. Um pedido de fora chega aqui e vai para quem e dele.
//! Se algo quebra, o programa se abre de novo; quem quebra tres vezes seguidas fica de fora, para os outros seguirem.
use crate::ajustes::{self, Ajustes, TESTE, largo};
use crate::{bar, central, files, janela, snap, task, tv, view};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicUsize, Ordering::SeqCst};
use std::time::{SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::Diagnostics::Debug::{EXCEPTION_POINTERS, SetUnhandledExceptionFilter};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

/// O que um pedido leva: de quem e, o que e, e um numero.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pedido { Area(janela::Pedido), Tv(tv::janela::Pedido), Task(Task), Snap(snap::app::Pedido), /** O caminho espera na fila. */ Files, Bar, Ver, Tudo, Sair, /** Reabre ou fecha o Explorer. */ Explorer(bool), /** De quem, na ordem de `central::TODOS`, e a secao. */ Ajustes(u8, Option<u32>) }
/// O MacTask abre na frente, so perto do relogio ou, no ensaio, longe da tela.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Task { Mostrar, Fundo, Fora }
const PEDIR: u32 = WM_APP + 1; const SAIU: u32 = WM_APP + 2;
static CASA: AtomicIsize = AtomicIsize::new(0);
/// O Windows abriu este programa em vez do Explorer.
pub static NO_LUGAR: AtomicBool = AtomicBool::new(false);
/// No ensaio, as janelas do MacView abrem longe da tela.
pub static FORA: AtomicBool = AtomicBool::new(false);
static VIVOS: AtomicU32 = AtomicU32::new(0);
type Ensaio = Option<(String, Vec<RECT>)>;
static ENSAIO: OnceLock<Ensaio> = OnceLock::new();

fn classe() -> PCWSTR { if TESTE.load(SeqCst) { w!("MacDesk.Casa.Teste") } else { w!("MacDesk.Casa") } }
impl Pedido {
    fn numeros(self) -> (WPARAM, LPARAM) { match self { Pedido::Area(p) => (WPARAM(p as usize), LPARAM(0)), Pedido::Tv(p) => { let (a, b) = p.numero(); (WPARAM(1 << 8 | a), LPARAM(b)) } Pedido::Tudo => (WPARAM(2 << 8), LPARAM(0)), Pedido::Task(q) => (WPARAM(3 << 8 | q as usize), LPARAM(0)), Pedido::Sair => (WPARAM(4 << 8), LPARAM(0)), Pedido::Ver => (WPARAM(5 << 8), LPARAM(0)), Pedido::Files => (WPARAM(7 << 8), LPARAM(0)), Pedido::Bar => (WPARAM(8 << 8), LPARAM(0)), Pedido::Explorer(sim) => (WPARAM(10 << 8 | sim as usize), LPARAM(0)), Pedido::Snap(q) => (WPARAM(6 << 8 | q as usize), LPARAM(0)), Pedido::Ajustes(a, s) => (WPARAM(11 << 8 | a as usize), LPARAM(s.map_or(-1, |s| s as isize))) } }
    fn de(w: WPARAM, l: LPARAM) -> Option<Pedido> {
        use janela::Pedido::*;
        match (w.0 >> 8, w.0 & 255) { (0, n) => [Ligar, Iniciar, Desligar, Executar, Configurar].get(n).map(|p| Pedido::Area(*p)), (1, n) => Some(Pedido::Tv(tv::janela::Pedido::de(n, l.0))), (2, _) => Some(Pedido::Tudo), (4, _) => Some(Pedido::Sair), (5, _) => Some(Pedido::Ver), (7, _) => Some(Pedido::Files), (8, _) => Some(Pedido::Bar), (10, n) => Some(Pedido::Explorer(n == 1)), (11, n) => Some(Pedido::Ajustes(n as u8, u32::try_from(l.0).ok())), (6, n) => { use snap::app::Pedido::*; [Mostrar, Fundo, Recorte, Ajustes, Gravar].get(n).map(|q| Pedido::Snap(*q)) } (3, n) => [Task::Mostrar, Task::Fundo, Task::Fora].get(n).map(|q| Pedido::Task(*q)), _ => None }
    }
}

// ---- O que fica ligado ----

fn arquivo() -> std::path::PathBuf { Ajustes::pasta().join("modulos.txt") }
fn ligados() -> Vec<String> { std::fs::read_to_string(arquivo()).unwrap_or_default().lines().filter_map(|l| l.strip_suffix("=1")).map(str::to_string).collect() }
/// Se este modulo abre com o programa.
pub fn ligado(qual: &str) -> bool { ligados().iter().any(|m| m == qual) }
pub fn algum() -> bool { !ligados().is_empty() }
pub fn ligar(qual: &str, sim: bool) {
    // Duas linhas podem mudar ao mesmo tempo.
    static VEZ: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _v = VEZ.lock();
    let l = ligados();
    let _ = std::fs::create_dir_all(Ajustes::pasta());
    let t: String = MODULOS.iter().map(|m| format!("{m}={}\n", if *m == qual { sim } else { l.iter().any(|x| x == m) } as u8)).collect();
    if std::fs::write(arquivo().with_extension("novo"), t).is_ok() { let _ = std::fs::rename(arquivo().with_extension("novo"), arquivo()); }
    ajustes::abrir_junto(algum() || Ajustes::abrir().ligada);
}
/// A pessoa ligou "Iniciar com o Windows" de um dos apps: vale tambem como o sim dela para o MacDesk.
pub fn ligar_com_windows(qual: &str, sim: bool) { ligar(qual, sim); if sim { ajustes::escolher_inicio(true); } }
pub fn com_windows(qual: &str) -> bool { ligado(qual) && ajustes::abre_com_windows() }
const MODULOS: [&str; 5] = ["tv", "task", "snap", "files", "bar"];
/// Quem tinha o app separado abrindo com o Windows continua com ele, agora aqui.
fn trazer() {
    if TESTE.load(SeqCst) { return; }
    for (modulo, app) in [("tv", "MacTV"), ("task", "MacTask"), ("snap", "MacSnap"), ("files", "MacFiles")] { let abria = task::inicio::abre_junto(app); if ajustes::tirar_do_inicio(app) && abria { ligar(modulo, true); } }
}

// ---- A casa ----

/// Se o programa ja esta aberto, so entrega o pedido a ele.
pub fn abrir(p: Pedido, ensaio: Ensaio) {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let p = if p == Pedido::Area(janela::Pedido::Configurar) { Pedido::Ajustes(0, None) } else { p };
        let (a, b) = p.numeros();
        if let Ok(h) = FindWindowW(classe(), None) {
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            // Um caminho nao cabe em dois numeros: vai junto.
            let junto = match p { Pedido::Ver => VER.lock().unwrap().pop_front().map(|c| (c, CAMINHO)), Pedido::Files => PASTA.lock().unwrap().pop_front().map(|c| (c, DE_PASTA)), _ => None };
            if let Some((c, qual)) = junto {
                let t = largo(&c);
                let d = COPYDATASTRUCT { dwData: qual, cbData: t.len() as u32 * 2, lpData: t.as_ptr() as *mut _ };
                SendMessageW(h, WM_COPYDATA, None, Some(LPARAM(&d as *const _ as isize)));
                return;
            }
            let _ = PostMessageW(Some(h), PEDIR, a, b);
            return;
        }
        if matches!(p, Pedido::Sair | Pedido::Explorer(_)) { return; }
        // Desligar e executar nao abrem nada.
        if let Pedido::Area(q @ (janela::Pedido::Desligar | janela::Pedido::Executar)) = p { let _ = janela::abrir(q, None); return; }
        let Ok(eu) = GetModuleHandleW(None) else { return };
        let _ = ENSAIO.set(ensaio);
        RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(mensagens), hInstance: eu.into(), lpszClassName: classe(), ..Default::default() });
        let Ok(h) = CreateWindowExW(WS_EX_TOOLWINDOW, classe(), w!("MacDesk"), WS_POPUP, 0, 0, 0, 0, None, None, Some(eu.into()), None) else { return };
        CASA.store(h.0 as isize, SeqCst);
        amparar();
        crate::sozinho::reconhecer(NO_LUGAR.load(SeqCst));
        if NO_LUGAR.load(SeqCst) { crate::sozinho::abrir_os_do_inicio(); }
        if !ligado("bar") && p != Pedido::Bar { bar::original::sobrou(); }
        atender(p);
        if !TESTE.load(SeqCst) { crate::casco::em_outra_linha(view::padrao::renovar); }
        crate::atualizar::ligar();
        if VIVOS.load(SeqCst) == 0 { return; }
        crate::centro::ligar();
        // Aberto pela pessoa. Espera a area de trabalho aparecer.
        if p == Pedido::Area(janela::Pedido::Ligar) { crate::casco::em_outra_linha(|| { std::thread::sleep(std::time::Duration::from_secs(3)); ajustes::perguntar_inicio(); }); }
        SetTimer(Some(h), ALIVIAR, 10_000, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { DispatchMessageW(&m); }
        crate::centro::desligar();
    }
}
/// Abre no MacView esta foto, este video ou esta pasta. Vazio: uma janela sem nada.
pub fn ver(caminho: &str) {
    let c = if caminho.is_empty() { String::new() } else { std::path::absolute(caminho.trim_matches('"')).map_or_else(|_| caminho.into(), |c| c.display().to_string()) };
    VER.lock().unwrap().push_back(c);
    abrir(Pedido::Ver, None);
}
static VER: std::sync::Mutex<std::collections::VecDeque<String>> = std::sync::Mutex::new(std::collections::VecDeque::new());
static PASTA: std::sync::Mutex<std::collections::VecDeque<String>> = std::sync::Mutex::new(std::collections::VecDeque::new());
const CAMINHO: usize = 0x4D56; const DE_PASTA: usize = 0x4D46;
/// Abre no MacFiles esta pasta, ou a pasta deste arquivo com ele escolhido. Vazio: Este computador.
pub fn pasta(caminho: &str) { PASTA.lock().unwrap().push_back(caminho.into()); abrir(Pedido::Files, None); }
/// De dentro, de qualquer linha.
pub fn pasta_de_dentro(c: &str) { PASTA.lock().unwrap().push_back(c.into()); let (a, b) = Pedido::Files.numeros(); unsafe { let _ = PostMessageW(Some(HWND(CASA.load(SeqCst) as *mut _)), PEDIR, a, b); } }
/// A janela que nunca fecha enquanto o programa vive.
pub fn alca() -> HWND { HWND(CASA.load(SeqCst) as *mut _) }
/// De dentro: abre um arquivo no MacView.
pub fn abrir_no_view(c: &str) { VER.lock().unwrap().push_back(c.into()); let (a, b) = Pedido::Ver.numeros(); unsafe { let _ = PostMessageW(Some(HWND(CASA.load(SeqCst) as *mut _)), PEDIR, a, b); } }
/// O Executar, se a area de trabalho estiver ligada para mostra-lo.
pub fn pedir_executar() -> bool { let c = CASA.load(SeqCst); if c == 0 || !janela::aberta() { return false; } let (a, b) = Pedido::Area(janela::Pedido::Executar).numeros(); unsafe { PostMessageW(Some(HWND(c as *mut _)), PEDIR, a, b).is_ok() } }
/// As paginas do Windows, na janela dos Ajustes. Nada: a de antes.
pub fn pedir_config(p: Option<crate::config::Pagina>) -> bool {
    if CASA.load(SeqCst) == 0 { return false; }
    match p { Some(p) => crate::ajustar::abrir(p), None => central::abrir(central::App::Windows, None) }
    true
}
/// De dentro: a janela de um modulo, pelo nome que ela tem na dock.
pub fn mostrar_modulo(m: &str) { match m { "MacTask" => pedir_task(), "MacTV" => pedir_tv(tv::janela::Pedido::Mostrar), "MacView" => abrir_no_view(""), "MacSnap" => { let (a, b) = Pedido::Snap(crate::Snap::Mostrar).numeros(); unsafe { let _ = PostMessageW(Some(HWND(CASA.load(SeqCst) as *mut _)), PEDIR, a, b); } } _ => {} } }
/// De dentro: qualquer pedido, sem esperar por ele.
pub fn pedir(p: Pedido) { let (a, b) = p.numeros(); unsafe { let _ = PostMessageW(Some(HWND(CASA.load(SeqCst) as *mut _)), PEDIR, a, b); } }
/// De dentro: abre no MacFiles esta pasta. Vazio: Este computador.
pub fn pedir_pasta(c: &str) { PASTA.lock().unwrap().push_back(c.into()); pedir(Pedido::Files); }
/// Por enquanto so no ensaio: o MacBar separado segue sendo o da pessoa.
pub fn bar() { abrir(Pedido::Bar, None); }
pub fn pedir_task() { let (a, b) = Pedido::Task(Task::Mostrar).numeros(); unsafe { let _ = PostMessageW(Some(HWND(CASA.load(SeqCst) as *mut _)), PEDIR, a, b); } }
/// De dentro: abre o MacTV se estiver fechado, e passa a abri-lo sempre.
pub fn pedir_tv(p: tv::janela::Pedido) { let (a, b) = Pedido::Tv(p).numeros(); unsafe { let _ = PostMessageW(Some(HWND(CASA.load(SeqCst) as *mut _)), PEDIR, a, b); } }

fn atender(p: Pedido) {
    match p {
        Pedido::Tudo => {
            if !descansa("area") { morar("area", || { let _ = janela::abrir(janela::Pedido::Iniciar, ENSAIO.get().cloned().flatten()); }); }
            os_ligados();
        }
        // Cada um se fecha do seu jeito, e as escolhas ficam: serve para trocar o programa por um novo.
        Pedido::Sair => { central::fechar(); view::janela::fechar(); janela::fechar(); tv::janela::fechar(); task::janela::fechar(); snap::app::fechar(); files::fechar(); bar::fechar(); }
        Pedido::Area(q) => {
            morar("area", move || { let _ = janela::abrir(q, ENSAIO.get().cloned().flatten()); });
            if q == janela::Pedido::Ligar { os_ligados(); }
        }
        Pedido::Tv(q) => { if !ligado("tv") { ligar("tv", true); } morar("tv", move || { let _ = tv::janela::abrir(q); }); }
        Pedido::Ver => { let c = VER.lock().unwrap().pop_front().filter(|c| !c.is_empty()); morar("view", move || { let _ = view::janela::abrir(c, FORA.load(SeqCst)); }); }
        Pedido::Files => { let c = PASTA.lock().unwrap().pop_front().unwrap_or_default(); morar("files", move || files::abrir(files::entender(&c))); }
        Pedido::Ajustes(a, s) => if central::atender(a, s) { morar("ajustes", central::rodar); },
        Pedido::Bar => morar("bar", bar::abrir),
        Pedido::Explorer(sim) => bar::original::mudar_explorer(sim),
        Pedido::Snap(q) => morar("snap", move || snap::app::abrir(q)),
        Pedido::Task(q) => morar("task", move || { let _ = task::janela::abrir(TESTE.load(SeqCst), q == Task::Fora, None, false, q == Task::Fundo); }),
    }
}
/// Os que abrem com o programa e ainda nao estao abertos.
fn os_ligados() {
    trazer();
    if ligado("tv") && !tv::janela::aberto() && !descansa("tv") { morar("tv", || { let _ = tv::janela::abrir(tv::janela::Pedido::Mostrar); }); }
    if ligado("task") && !task::janela::aberto() && !descansa("task") { morar("task", || { let _ = task::janela::abrir(TESTE.load(SeqCst), false, None, false, true); }); }
    if ligado("snap") && !snap::app::aberto() && !descansa("snap") { morar("snap", || snap::app::abrir(snap::app::Pedido::Fundo)); }
    if ligado("files") && !files::aberto() && !descansa("files") { morar("files", || files::abrir(files::Pedido::Fundo)); }
    if ligado("bar") && !bar::aberto() && !descansa("bar") { morar("bar", bar::abrir); }
}
/// Uma linha de execucao com o nome do modulo, para uma queda saber de quem foi.
pub fn linha(nome: &str, f: impl FnOnce() + Send + 'static) { let _ = std::thread::Builder::new().name(nome.into()).spawn(f); }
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
            WM_COPYDATA => {
                let d = &*(l.0 as *const COPYDATASTRUCT);
                if ![CAMINHO, DE_PASTA].contains(&d.dwData) || d.lpData.is_null() || d.cbData % 2 != 0 || d.cbData > 65536 { return LRESULT(0); }
                let ver = d.dwData == CAMINHO;
                if ver { &VER } else { &PASTA }.lock().unwrap().push_back(crate::ajustes::de_largo(std::slice::from_raw_parts(d.lpData as *const u16, d.cbData as usize / 2)));
                atender(if ver { Pedido::Ver } else { Pedido::Files });
                return LRESULT(1);
            }
            // O computador vai desligar ou a pessoa vai sair.
            WM_ENDSESSION if w.0 != 0 => bar::original::socorro(),
            WM_TIMER if w.0 == ALIVIAR => aliviar(),
            // Um Alt+F4 perdido: esta janela nao se ve, e sem ela o programa fica sem dono.
            WM_SYSCOMMAND if w.0 as u32 & 0xFFF0 == SC_CLOSE => {}
            WM_CLOSE => {}
            // O ultimo a sair fecha a casa.
            SAIU => if VIVOS.fetch_sub(1, SeqCst) == 1 { PostQuitMessage(0); },
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }
}

// ---- Memoria ----

const ALIVIAR: usize = 1;
fn reservada() -> usize { use windows::Win32::System::ProcessStatus::*; let mut p = PROCESS_MEMORY_COUNTERS_EX::default(); let t = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32; unsafe { let _ = GetProcessMemoryInfo(windows::Win32::System::Threading::GetCurrentProcess(), &mut p as *mut _ as *mut _, t); } p.PrivateUsage }
/// Depois que uma janela fecha, o que ela usava fica guardado para a proxima. Quando o programa sossega, volta ao Windows.
fn aliviar() {
    use windows::Win32::System::Memory::*;
    static ANTES: AtomicUsize = AtomicUsize::new(0); static LIMPA: AtomicUsize = AtomicUsize::new(0);
    let agora = reservada();
    let quieto = ANTES.swap(agora, SeqCst).abs_diff(agora) < 1 << 20;
    if !quieto || LIMPA.load(SeqCst).abs_diff(agora) < 2 << 20 { return; }
    let i = [1u32, 0]; // Versao e marcas de HEAP_OPTIMIZE_RESOURCES_INFORMATION.
    unsafe { let _ = HeapSetInformation(None, HeapOptimizeResources, Some(&i as *const _ as *const _), size_of_val(&i)); }
    let depois = reservada();
    ANTES.store(depois, SeqCst); LIMPA.store(depois, SeqCst);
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
    files::socorro();
    crate::bar::original::socorro();
    crate::bar::genio::socorro();
    crate::bar::areas::socorro();
    let quem = std::thread::current().name().filter(|n| ["area", "view", "ajustes"].contains(n) || MODULOS.contains(n)).unwrap_or("outra").to_string();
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
        for p in [Pedido::Area(janela::Pedido::Ligar), Pedido::Area(janela::Pedido::Iniciar), Pedido::Area(janela::Pedido::Desligar), Pedido::Area(janela::Pedido::Executar), Pedido::Area(janela::Pedido::Configurar), Pedido::Tv(T::Mostrar), Pedido::Tv(T::Ir(7)), Pedido::Tv(T::Cenarios), Pedido::Tv(T::Widget), Pedido::Task(Task::Mostrar), Pedido::Task(Task::Fundo), Pedido::Task(Task::Fora), Pedido::Ajustes(5, None), Pedido::Ajustes(5, Some(u32::MAX)), Pedido::Ajustes(0, Some(4)), Pedido::Snap(snap::app::Pedido::Recorte), Pedido::Snap(snap::app::Pedido::Ajustes), Pedido::Snap(snap::app::Pedido::Gravar), Pedido::Tudo, Pedido::Sair, Pedido::Ver, Pedido::Files, Pedido::Explorer(true), Pedido::Explorer(false)] { let (w, l) = p.numeros(); assert_eq!(Pedido::de(w, l), Some(p)); }
        assert_eq!(Pedido::de(WPARAM(9 << 8), LPARAM(0)), None);
    }
    #[test] fn so_as_quedas_de_agora() {
        let v = recentes("100|tv|a | b\nlixo\n900|tv|x\n950|area|y", 1000);
        assert_eq!(v, [(900, "tv".to_string()), (950, "area".to_string())]);
    }
}
