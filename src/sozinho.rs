//! O MacDesk sem o Explorer: quem fecha, quem reabre e o que o Explorer fazia por nos.
//! Um arquivo diz que fomos nos que o fechamos. O vigia, um processo a parte, o reabre se o MacDesk fechar, cair ou travar.
use crate::ajustes::{Ajustes, TESTE};
use crate::bar::original;
use crate::snap::tomada;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Security::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

static SO: AtomicBool = AtomicBool::new(false);
/// O Explorer esta fechado porque nos o fechamos.
pub fn so() -> bool { SO.load(SeqCst) }
fn marca() -> std::path::PathBuf { Ajustes::pasta().join("sem-explorer.txt") }
fn marcado() -> bool { marca().exists() }
fn marcar(sim: bool) -> bool { if sim { std::fs::create_dir_all(Ajustes::pasta()).and_then(|_| std::fs::write(marca(), "1")).is_ok() } else { std::fs::remove_file(marca()).is_ok() } }
/// A barra dele e a ultima coisa que ele cria e a primeira que some.
pub fn ha_explorer() -> bool { !original::barras().is_empty() }
fn esperar(ate: Duration, f: impl Fn() -> bool) -> bool { let q = Instant::now(); while q.elapsed() < ate { if f() { return true; } std::thread::sleep(Duration::from_millis(50)); } f() }

/// Ao abrir: depois de uma queda, o Explorer pode estar fechado por nos. `no_lugar`: o Windows nos abriu em vez dele.
pub fn reconhecer(no_lugar: bool) {
    if TESTE.load(SeqCst) { return; }
    if ha_explorer() { marcar(false); return; }
    if no_lugar { marcar(true); }
    // Uma marca de antes de desligar o computador nao vale mais: quem abre primeiro e o Explorer.
    else if !desta_sessao() { marcar(false); }
    SO.store(marcado(), SeqCst);
    if so() { sem_tocos(); }
}
/// Pede para ele sair, como o "Sair do Explorer" escondido na barra dele: assim o Windows nao o abre de novo.
pub fn fechar_explorer() -> bool {
    if TESTE.load(SeqCst) { return false; }
    if !ha_explorer() { return so(); }
    // Um pedido para sair enquanto ele ainda abre a barra o faz quebrar.
    if let Some(t) = CALMA.checked_sub(idade().unwrap_or(CALMA)) { std::thread::sleep(t); }
    let v = original::barras();
    let Some(b) = v.iter().copied().find(|n| crate::files::alheias::classe(*n) == "Shell_TrayWnd") else { return false };
    if !marcar(true) { return false; }
    // Quem abre com o Windows ja foi aberto por ele.
    anotar_sessao();
    RESERVAS.lock().unwrap().clear();
    SO.store(true, SeqCst);
    // So ele revela o que a animacao escondeu.
    crate::bar::genio::revelar_todas();
    unsafe { let _ = PostMessageW(Some(HWND(b as *mut _)), WM_USER + 436, WPARAM(0), LPARAM(0)); }
    let foi = esperar(Duration::from_secs(12), || !ha_explorer() && unsafe { FindWindowW(w!("Progman"), None) }.is_err());
    if foi { sem_tocos(); }
    if !foi { SO.store(false, SeqCst); marcar(false); }
    foi
}
#[link(name = "user32", kind = "raw-dylib")]
unsafe extern "system" { fn SetTaskmanWindow(h: HWND) -> windows::core::BOOL; fn GetTaskmanWindow() -> HWND; }
/// O Explorer e quem pede ao Windows que uma janela minimizada suma, em vez de virar uma tirinha no canto da tela.
/// O pedido so vale enquanto alguma janela e a gerente de tarefas: sem ele, e a nossa.
fn sem_tocos() {
    unsafe { if GetTaskmanWindow().is_invalid() { let _ = SetTaskmanWindow(crate::casa::alca()); } }
    pedir_sem_tocos();
    // As que ja viraram tirinha.
    for n in crate::files::alheias::de_cima() { unsafe {
        let (j, mut r) = (HWND(n as *mut _), RECT::default());
        if IsWindowVisible(j).as_bool() && IsIconic(j).as_bool() && GetWindowRect(j, &mut r).is_ok() && r.left > -30000 { let _ = SetWindowPos(j, None, -32000, -32000, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS); }
    } }
}
/// O lugar de gerente volta a ficar livre para o Explorer.
fn largar_gerencia() { unsafe { let g = GetTaskmanWindow(); if !g.is_invalid() && g == crate::casa::alca() { let _ = SetTaskmanWindow(HWND::default()); } } }
fn pedir_sem_tocos() {
    let mut m = MINIMIZEDMETRICS { cbSize: size_of::<MINIMIZEDMETRICS>() as u32, ..Default::default() };
    unsafe {
        if SystemParametersInfoW(SPI_GETMINIMIZEDMETRICS, m.cbSize, Some(&mut m as *mut _ as *mut _), Default::default()).is_err() || m.iArrange.0 & ARW_HIDE != 0 { return; }
        m.iArrange.0 |= ARW_HIDE;
        let _ = SystemParametersInfoW(SPI_SETMINIMIZEDMETRICS, m.cbSize, Some(&mut m as *mut _ as *mut _), Default::default());
    }
}
pub fn abrir_explorer() -> bool {
    if ha_explorer() { return true; }
    largar_gerencia();
    devolver_a_frente();
    let e = crate::bar::programas::explorer();
    std::process::Command::new(e).spawn().is_ok() && esperar(Duration::from_secs(15), ha_explorer)
}
/// Ao nascer, ele poe a area de trabalho dele na frente de tudo, e a nossa sobe junto. A frente volta a quem estava nela.
fn devolver_a_frente() {
    use crate::bar::programas::{e_programa, minimizada};
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    let frente = || unsafe { GetForegroundWindow().0 as isize };
    let f = frente();
    let mut antes = e_programa(f).then_some(f);
    std::thread::spawn(move || {
        let q = Instant::now();
        while q.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(15));
            let f = frente();
            if e_programa(f) { antes = Some(f); continue; }
            if !matches!(crate::files::alheias::classe(f).as_str(), "Progman" | "WorkerW" | "MacDesk.Area") { continue; }
            // Foi a pessoa quem pediu a area de trabalho.
            if unsafe { [VK_LBUTTON, VK_RBUTTON, VK_LWIN, VK_RWIN].iter().any(|k| GetAsyncKeyState(k.0 as i32) < 0) } { return; }
            let Some(n) = antes.take_if(|n| crate::files::alheias::viva(*n) && !minimizada(*n)) else { return };
            // Depois de a nossa area subir, ou ela desfaria isto.
            std::thread::sleep(Duration::from_millis(60));
            if !e_programa(frente()) { crate::files::alheias::na_frente(n); }
        }
    });
}
const CALMA: Duration = Duration::from_secs(12);
/// Ha quanto tempo o Explorer da barra esta aberto.
fn idade() -> Option<Duration> {
    unsafe {
        let mut p = 0;
        GetWindowThreadProcessId(HWND(*original::barras().first()? as *mut _), Some(&mut p));
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, p).ok()?;
        let mut t = [FILETIME::default(); 4];
        let [a, b, c, d] = &mut t;
        let r = GetProcessTimes(h, a, b, c, d);
        let _ = CloseHandle(h);
        r.ok()?;
        let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
        Some(Duration::from_nanos(n(windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime()).saturating_sub(n(t[0])) * 100))
    }
}

// ---- Fechar sozinho ----

/// Ao entrar no Windows, e ele quem abre os programas da pessoa, um de cada vez.
const ENTRADA: Duration = Duration::from_secs(120);
/// Sem ninguem precisar dele.
const SOSSEGO: Duration = Duration::from_secs(20);
/// Se ele teima em voltar, ha um motivo: fica aberto um tempo.
const TEIMOSIA: (usize, Duration) = (4, Duration::from_secs(600));
struct Rotina { pausa: bool, /** Fomos nos que fechamos, sem ninguem pedir. */ nosso: bool, livre: Option<Instant>, fechou: Vec<Instant> }
static ROTINA: Mutex<Rotina> = Mutex::new(Rotina { pausa: false, nosso: false, livre: None, fechou: vec![] });
/// A pessoa pediu o Explorer aberto: fica assim ate ela pedir o contrario ou o programa abrir de novo.
pub fn pausar(sim: bool) { let mut r = ROTINA.lock().unwrap(); (r.pausa, r.nosso, r.livre) = (sim, false, None); }
/// Alguma janela que some ou quebra sem ele: apps da loja e pastas, painel e copias do proprio Explorer. Minimizada tambem conta.
fn em_uso() -> bool {
    use crate::files::alheias::classe;
    crate::files::alheias::de_cima().into_iter().any(|n| {
        let j = HWND(n as *mut _);
        if !unsafe { IsWindowVisible(j) }.as_bool() || crate::bar::programas::coberta(n) && !unsafe { IsIconic(j) }.as_bool() { return false; }
        match classe(n).as_str() { "ApplicationFrameWindow" | "CabinetWClass" | "ExploreWClass" | "OperationStatusWindow" => true, "#32770" => crate::bar::bandeja::dono(n) == "explorer.exe", _ => false }
    })
}
/// Uma copia do proprio Explorer em andamento: encerra-lo a interrompe.
pub fn copiando() -> bool { crate::files::alheias::de_cima().into_iter().any(|n| crate::files::alheias::classe(n) == "OperationStatusWindow" && unsafe { IsWindowVisible(HWND(n as *mut _)) }.as_bool() && crate::bar::bandeja::dono(n) == "explorer.exe") }
fn deve(idade: Duration, ja_abriu_tudo: bool, livre: Duration, fechadas: usize) -> bool { idade >= if ja_abriu_tudo { CALMA } else { ENTRADA } && livre >= SOSSEGO && fechadas < TEIMOSIA.0 }
/// A cada segundo. Some(false): hora de fechar. Some(true): o ajuste foi desligado, e ele volta.
pub fn conferir() -> Option<bool> {
    if TESTE.load(SeqCst) { return None; }
    crate::bar::areas::conferir();
    let quer = crate::bar::ajustes::sim("CloseExplorer");
    let mut r = ROTINA.lock().unwrap();
    if so() { r.livre = None; if !quer && r.nosso { r.nosso = false; return Some(true); } return None; }
    // Sem a nossa area, a tela ficaria vazia.
    if !quer || r.pausa || !crate::janela::aberta() { if !quer { r.pausa = false; } r.livre = None; return None; }
    if em_uso() { r.livre = None; return None; }
    let livre = r.livre.get_or_insert_with(Instant::now).elapsed();
    if livre < SOSSEGO { return None; }
    r.fechou.retain(|q| q.elapsed() < TEIMOSIA.1);
    if !deve(idade()?, desta_sessao(), livre, r.fechou.len()) { return None; }
    r.fechou.push(Instant::now());
    (r.livre, r.nosso) = (None, true);
    Some(false)
}
/// Ele voltou, por nossa conta ou nao.
pub fn voltou() { if SO.swap(false, SeqCst) { largar_gerencia(); marcar(false); RESERVAS.lock().unwrap().clear(); } }

// ---- O vigia ----

/// Quantas vezes seguidas o programa pode nao responder antes de o Explorer voltar.
const PACIENCIA: u32 = 5;
fn responde() -> bool {
    let ok = |j: windows::core::Result<HWND>| j.is_ok_and(|j| unsafe { SendMessageTimeoutW(j, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 2000, None).0 != 0 });
    unsafe { ok(FindWindowW(w!("MacDesk.Casa"), None)) && ok(FindWindowW(w!("MacDesk.Snap"), w!("MacBar"))) }
}
/// Espera o programa terminar. Sem o Explorer, confere tambem se ele nao travou.
pub fn vigiar(p: HANDLE) {
    let mut falhas = 0;
    while unsafe { WaitForSingleObject(p, if marcado() { 3000 } else { 10_000 }) } == WAIT_TIMEOUT {
        falhas = if !marcado() || ha_explorer() || responde() { 0 } else { falhas + 1 };
        if falhas >= PACIENCIA { abrir_explorer(); falhas = 0; }
    }
    if !marcado() || ha_explorer() { return; }
    // Depois de uma queda ele se abre de novo, e segue sem o Explorer.
    if esperar(Duration::from_secs(4), || unsafe { FindWindowW(w!("MacDesk.Casa"), None) }.is_ok()) && esperar(Duration::from_secs(8), responde) { return; }
    abrir_explorer();
    marcar(false);
}

// ---- O lugar da barra e da dock ----

/// Quem reservou, em que borda e onde.
static RESERVAS: Mutex<Vec<(isize, u32, RECT)>> = Mutex::new(vec![]);
fn livre(area: RECT, v: &[(isize, u32, RECT)]) -> RECT {
    let mut r = area;
    for (_, borda, q) in v {
        let c = tomada::cruzar(area, *q);
        if tomada::larg(c) <= 0 || tomada::alt(c) <= 0 { continue; }
        match *borda { ABE_TOP => r.top = r.top.max(c.bottom), ABE_BOTTOM => r.bottom = r.bottom.min(c.top), ABE_LEFT => r.left = r.left.max(c.right), _ => r.right = r.right.min(c.left) }
    }
    r
}
/// O mesmo pedido que iria ao Explorer.
pub fn lugar(o_que: u32, d: &mut APPBARDATA) {
    let mut v = RESERVAS.lock().unwrap();
    let j = d.hWnd.0 as isize;
    match o_que { ABM_SETPOS => { v.retain(|x| x.0 != j); v.push((j, d.uEdge, d.rc)); } ABM_REMOVE => v.retain(|x| x.0 != j), _ => return }
    v.retain(|x| unsafe { IsWindow(Some(HWND(x.0 as *mut _))).as_bool() });
    drop(v);
    // O aviso vai a todas as janelas, e uma travada nao pode nos prender.
    crate::casco::em_outra_linha(|| for m in tomada::monitores() {
        // Um de cada vez, com o que vale agora: dois pedidos juntos nao se desfazem.
        static VEZ: Mutex<()> = Mutex::new(());
        let _vez = VEZ.lock().unwrap();
        let v = RESERVAS.lock().unwrap().clone();
        if !so() || ha_explorer() { return; }
        let mut r = livre(m.area, &v);
        if r != m.livre { unsafe { let _ = SystemParametersInfoW(SPI_SETWORKAREA, 0, Some(&mut r as *mut _ as *mut _), SPIF_SENDCHANGE); } }
    });
}

/// Outro programa pede um lugar na borda. Vem no formato que o Windows usa entre processos: o pedido e, depois dele, o que se quer.
pub fn pedido_de_fora(b: &[u8]) -> isize {
    if b.len() < 44 { return 0; }
    let n = |i: usize| i32::from_le_bytes(b[i..i + 4].try_into().unwrap());
    let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: HWND(n(4) as isize as *mut _), uEdge: n(12) as u32, rc: RECT { left: n(16), top: n(20), right: n(24), bottom: n(28) }, ..Default::default() };
    let o_que = n(40) as u32;
    lugar(o_que, &mut d);
    // Onde fica a barra do Windows: nao ha.
    matches!(o_que, ABM_NEW | ABM_QUERYPOS | ABM_SETPOS | ABM_REMOVE | ABM_ACTIVATE | ABM_WINDOWPOSCHANGED) as isize
}

/// Sem o Explorer, uma pasta aberta pelo Windows o traria de volta: ela vai para o MacFiles. Vale tambem para o atalho de uma pasta.
pub fn e_pasta(c: &str) -> Option<String> {
    if !so() { return None; }
    if let Some(p) = crate::sistema::biblioteca(c) { return Some(p); }
    let alvo = if c.to_ascii_lowercase().ends_with(".lnk") { crate::task::inicio::atalho(c)? } else { c.to_string() };
    std::path::Path::new(&alvo).is_dir().then_some(alvo)
}

/// Os da loja precisam do Explorer: as Configuracoes ficam paradas ate ele existir, a Calculadora falha na hora ("Classe nao registrada").
pub fn precisa(c: &str) -> bool { let c = c.to_ascii_lowercase(); c.starts_with("ms-") || c.starts_with("shell:appsfolder") && c.contains('!') }
/// Faz o pedido, que diz se deu certo. Se ele parar ou falhar por falta do Explorer, traz o Explorer de volta e insiste.
/// Nem todos precisam dele, e por isso ele so volta depois de uma primeira tentativa.
/// O pedido feito enquanto ele abre pode dar certo e se perder: sem janela nova, pede outra vez.
pub fn com_socorro<T>(c: &str, f: impl FnMut() -> windows::core::Result<T>) -> windows::core::Result<T> {
    let mut f = f;
    if !so() || !precisa(c) { return f(); }
    let antes = janelas();
    insistir(f, abrir_explorer, || esperar(Duration::from_millis(2500), || janelas().iter().any(|n| !antes.contains(n))))
}
/// As dos programas da pessoa: nem as nossas, nem as do Explorer.
fn janelas() -> Vec<isize> { crate::bar::programas::abertas().into_iter().filter(|n| !crate::bar::programas::minimizada(*n) && !crate::files::alheias::programa(*n).is_some_and(|p| p == "explorer" || p == "macdesk")).collect() }
fn insistir<T>(mut f: impl FnMut() -> windows::core::Result<T>, abrir: fn() -> bool, apareceu: impl Fn() -> bool) -> windows::core::Result<T> {
    let (pronto, espera) = std::sync::mpsc::channel::<()>();
    let chamou = std::sync::Arc::new(AtomicBool::new(false));
    let c = chamou.clone();
    let ajuda = std::thread::spawn(move || if parou(&espera, Duration::from_millis(1500)) { c.store(true, SeqCst); abrir(); });
    let mut r = f();
    let _ = pronto.send(());
    let _ = ajuda.join();
    if r.is_err() && abrir() {
        chamou.store(true, SeqCst);
        // A barra aparece antes de o resto dele estar pronto.
        for _ in 0..10 { std::thread::sleep(Duration::from_millis(400)); r = f(); if r.is_ok() { break; } }
    }
    if chamou.load(SeqCst) { for _ in 0..3 { if r.is_err() || apareceu() { break; } r = f(); } }
    r
}
fn parou(e: &std::sync::mpsc::Receiver<()>, ate: Duration) -> bool { matches!(e.recv_timeout(ate), Err(std::sync::mpsc::RecvTimeoutError::Timeout)) }

// ---- O que abre com o Windows ----

/// Um numero que muda a cada vez que a pessoa entra no Windows.
fn sessao() -> Option<String> {
    unsafe {
        let mut t = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t).ok()?;
        let (mut e, mut n) = (TOKEN_STATISTICS::default(), 0);
        let r = GetTokenInformation(t, TokenStatistics, Some(&mut e as *mut _ as *mut _), size_of::<TOKEN_STATISTICS>() as u32, &mut n);
        let _ = CloseHandle(t);
        r.ok()?;
        // O numero recomeca quando o computador liga: a hora em que ligou distingue.
        let ligou = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64 - windows::Win32::System::SystemInformation::GetTickCount64();
        Some(format!("{:x}-{:x} {}", e.AuthenticationId.HighPart, e.AuthenticationId.LowPart, ligou / 1000))
    }
}
/// A hora em que ligou varia um pouco quando o relogio e acertado.
fn mesma(a: &str, b: &str) -> bool { let p = |t: &str| t.split_once(' ').and_then(|(x, y)| Some((x.to_string(), y.trim().parse::<i64>().ok()?))); p(a).zip(p(b)).is_some_and(|(a, b)| a.0 == b.0 && (a.1 - b.1).abs() < 120) }
fn arquivo_sessao() -> std::path::PathBuf { Ajustes::pasta().join("sessao.txt") }
fn anotar_sessao() { if let Some(s) = sessao() { let _ = std::fs::create_dir_all(Ajustes::pasta()); let _ = std::fs::write(arquivo_sessao(), s); } }
fn desta_sessao() -> bool { std::fs::read_to_string(arquivo_sessao()).ok().zip(sessao()).is_some_and(|(a, s)| mesma(&a, &s)) }
/// Uma vez por entrada no Windows, e so quando estamos no lugar do Explorer.
pub fn abrir_os_do_inicio() {
    if !so() { return; }
    if desta_sessao() { return; }
    anotar_sessao();
    crate::casco::em_outra_linha(|| { for a in crate::task::inicio::para_abrir() { a.abrir(); std::thread::sleep(Duration::from_millis(250)); } crate::task::inicio::abrir_de_uma_vez(); for a in crate::task::inicio::da_loja_para_abrir() { crate::task::inicio::ativar(&a); std::thread::sleep(Duration::from_millis(250)); } });
}

#[cfg(test)]
mod testes {
    use super::*;
    const M: RECT = RECT { left: 0, top: 0, right: 2560, bottom: 1440 };
    #[test] fn o_que_sobra_da_tela() {
        let topo = (1, ABE_TOP, RECT { bottom: 28, ..M }); let dock = (2, ABE_BOTTOM, RECT { top: 1360, ..M });
        assert_eq!(livre(M, &[]), M);
        assert_eq!(livre(M, &[topo, dock]), RECT { top: 28, bottom: 1360, ..M });
        // A do outro monitor nao conta aqui, nem quando se encostam.
        assert_eq!(livre(RECT { left: 2560, top: -560, right: 3640, bottom: 2000 }, &[topo, dock]), RECT { left: 2560, top: -560, right: 3640, bottom: 2000 });
    }
    #[test] fn um_programa_pede_a_borda() {
        let mut b = vec![0u8; 56];
        let mut p = |i: usize, v: i32| b[i..i + 4].copy_from_slice(&v.to_le_bytes());
        p(4, 77); p(12, ABE_LEFT as i32); p(24, 80); p(28, 1440);
        for (q, r) in [(ABM_NEW, 1), (ABM_QUERYPOS, 1), (ABM_GETSTATE, 0), (ABM_GETTASKBARPOS, 0)] { b[40..44].copy_from_slice(&q.to_le_bytes()); assert_eq!(pedido_de_fora(&b), r); }
        assert_eq!(pedido_de_fora(&b[..20]), 0);
    }
    #[test] fn quem_precisa_do_explorer() {
        assert!(precisa("ms-settings:about") && precisa(r"shell:AppsFolder\Microsoft.X_8wek!App"));
        assert!(!precisa(r"C:\a!b.exe") && !precisa("https://ms-x.com") && !precisa(r"shell:AppsFolder\Chrome"));
        let (t, r) = std::sync::mpsc::channel(); assert!(parou(&r, Duration::from_millis(20)));
        t.send(()).unwrap(); assert!(!parou(&r, Duration::from_millis(20)));
    }
    #[test] fn insiste_ate_o_explorer_voltar() {
        use std::sync::atomic::AtomicU32;
        static ABRIU: AtomicU32 = AtomicU32::new(0);
        fn abre() -> bool { ABRIU.fetch_add(1, SeqCst); true }
        let falha = || windows::core::Error::from(E_FAIL);
        // De primeira: o Explorer fica fechado.
        assert!(insistir(|| Ok(()), abre, || true).is_ok() && ABRIU.load(SeqCst) == 0);
        let mut n = 0;
        assert!(insistir(|| { n += 1; if n < 3 { Err(falha()) } else { Ok(()) } }, abre, || true).is_ok() && ABRIU.load(SeqCst) == 1 && n == 3);
        // Parado, ate ele voltar.
        assert!(insistir(|| { while ABRIU.load(SeqCst) < 2 { std::thread::sleep(Duration::from_millis(20)); } Ok(()) }, abre, || true).is_ok());
        assert!(insistir(|| Err::<(), _>(falha()), || false, || true).is_err());
        // O primeiro pedido se perdeu com o Explorer ainda abrindo; o segundo mostrou a janela.
        let (mut n, vezes) = (0, std::cell::Cell::new(0));
        assert!(insistir(|| { n += 1; if n == 1 { Err(falha()) } else { Ok(()) } }, abre, || { vezes.set(vezes.get() + 1); vezes.get() == 2 }).is_ok() && n == 3);
        // Sem precisar do Explorer, nunca pede duas vezes.
        let mut n = 0;
        assert!(insistir(|| { n += 1; Ok(()) }, abre, || false).is_ok() && n == 1);
    }
    #[test] fn quando_fechar_sozinho() {
        let s = Duration::from_secs;
        // Acabou de entrar no Windows: os programas da pessoa ainda estao abrindo.
        assert!(!deve(s(60), false, s(30), 0) && deve(s(130), false, s(30), 0));
        // Voltou por causa de um app da loja.
        assert!(!deve(s(5), true, s(30), 1) && !deve(s(30), true, s(10), 1) && deve(s(30), true, s(21), 1));
        assert!(!deve(s(999), true, s(999), 4));
    }
    /// So olha.
    #[test] fn ha_quanto_tempo() { if ha_explorer() { assert!(idade().is_some_and(|i| i < Duration::from_secs(90 * 86400))); } println!("{:?} em uso {}", idade(), em_uso()); }
    #[test] fn uma_vez_por_entrada() {
        let s = sessao().unwrap();
        assert!(mesma(&s, &sessao().unwrap()));
        assert!(mesma("0-3e7 1000", "0-3e7 1050") && !mesma("0-3e7 1000", "0-3e7 9000") && !mesma("0-3e7 1000", "0-3e8 1000") && !mesma("", ""));
    }
}
