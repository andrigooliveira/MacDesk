//! Janelas dos outros programas que nascem fora do lugar. A pergunta "abrir com" do Windows, por exemplo, se centra em uma
//! janela de apoio que fica em 0,0 e aparece cortada no canto. Elas vao para o meio do monitor principal, uma vez so, ao aparecer.
use crate::ajustes::TESTE;
use crate::bar::programas::{coberta, minimizada, quadro};
use crate::casco;
use crate::files::alheias::*;
use crate::files::dialogos;
use crate::snap::tomada::{alt, cruzar, larg, monitores, no_meio, principal, tem};
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tipo { /** "Abrir com": sempre no meio. */ Pergunta, /** Caixa de dialogo sem dono: idem. */ Dialogo, /** So se nascer fora de alcance. */ Outra }
/// O que decide o destino de uma janela. `parada`: minimizada ou maximizada.
#[derive(Clone, Copy, Default, Debug)]
struct Fatos { pergunta: bool, dialogo: bool, dono: bool, estilo: u32, extra: u32, parada: bool, cheia: bool }

/// Nada: fica como esta.
fn tipo(f: Fatos) -> Option<Tipo> {
    if f.parada || f.estilo & WS_CHILD.0 != 0 { return None; }
    // A do "abrir com" e, para o Windows, uma janela de ferramenta; o resto do estilo dela pode mudar.
    if f.pergunta { return Some(Tipo::Pergunta); }
    if f.dono || f.cheia || f.estilo & WS_CAPTION.0 != WS_CAPTION.0 || f.extra & WS_EX_NOACTIVATE.0 != 0 { return None; }
    if f.dialogo { return Some(Tipo::Dialogo); }
    (f.extra & WS_EX_TOOLWINDOW.0 == 0).then_some(Tipo::Outra)
}
/// A pergunta em si, e nao a janela de apoio, os menus e as dicas do mesmo programa.
fn e_pergunta(programa: &str, classe: &str) -> bool { ["openwith", "pickerhost"].contains(&programa) && !["Dummy", "Popup", "tooltips", "IME", "#32768"].iter().any(|c| classe.contains(c)) }
/// Da para ver e pegar pela barra de titulo em algum dos monitores. Uma beirada dela nao basta.
fn alcancavel(q: RECT, barra: i32, livres: &[RECT]) -> bool {
    let b = RECT { bottom: q.top + barra, ..q };
    livres.iter().any(|t| { let c = cruzar(b, *t); larg(c) >= larg(q).min(barra * 2).max(1) && alt(c) >= (barra / 3).max(1) })
}
/// Onde por a janela `r` para o que se ve dela, `q`, ficar no meio de `t`.
fn lugar(r: RECT, q: RECT, t: RECT) -> (i32, i32) { let (x, y) = no_meio(t, larg(q), alt(q), 0); (x - (q.left - r.left), y - (q.top - r.top)) }

// ---- O gancho ----

static LINHA: AtomicU32 = AtomicU32::new(0);
/// As que ja apareceram, com a linha de quem as fez: o Windows pode dar o mesmo numero a outra janela.
static VISTAS: Mutex<Option<HashMap<isize, u32>>> = Mutex::new(None);
fn vistas<T>(f: impl FnOnce(&mut HashMap<isize, u32>) -> T) -> T { f(VISTAS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default()) }
fn linha_de(n: isize) -> u32 { unsafe { GetWindowThreadProcessId(h(n), None) } }

/// Em uma linha so dela, para valer mesmo com as nossas telas ocupadas.
pub fn ligar() {
    if TESTE.load(SeqCst) || LINHA.load(SeqCst) != 0 { return; }
    casco::em_outra_linha(escutar);
}
pub fn desligar() { let l = LINHA.load(SeqCst); if l != 0 { unsafe { let _ = PostThreadMessageW(l, WM_QUIT, WPARAM(0), LPARAM(0)); } } }
fn escutar() {
    unsafe {
        LINHA.store(GetCurrentThreadId(), SeqCst);
        // As que ja estavam abertas ficam onde a pessoa as deixou.
        vistas(|v| v.extend(de_cima().into_iter().filter(|n| IsWindowVisible(h(*n)).as_bool()).map(|n| (n, linha_de(n)))));
        let g = [(EVENT_OBJECT_SHOW, EVENT_OBJECT_HIDE), (EVENT_OBJECT_UNCLOAKED, EVENT_OBJECT_UNCLOAKED)].map(|(a, b)| SetWinEventHook(a, b, None, Some(visto), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS));
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { DispatchMessageW(&m); }
        for g in g { let _ = UnhookWinEvent(g); }
        vistas(HashMap::clear);
        LINHA.store(0, SeqCst);
    }
}
fn de_pergunta(n: isize) -> bool { programa(n).is_some_and(|p| e_pergunta(&p, &classe(n))) }
unsafe extern "system" fn visto(_: HWINEVENTHOOK, e: u32, j: HWND, o: i32, f: i32, _: u32, _: u32) {
    unsafe {
        let n = j.0 as isize;
        if o != 0 || f != 0 || GetWindowLongPtrW(j, GWL_STYLE) as u32 & WS_CHILD.0 != 0 { return; }
        // Uma pergunta guardada pelo Windows aparece de novo como se fosse outra.
        if e == EVENT_OBJECT_HIDE { if vistas(|v| v.contains_key(&n)) && de_pergunta(n) { vistas(|v| v.remove(&n)); } return; }
        let l = linha_de(n);
        if !IsWindowVisible(j).as_bool() || vistas(|v| v.get(&n) == Some(&l)) { return; }
        let p = de_pergunta(n);
        // Pronta e coberta: conta quando for descoberta. A pergunta ja vai para o lugar antes de alguem ver.
        if !p && coberta(n) { return; }
        vistas(|v| { if v.len() > 600 { v.retain(|n, l| linha_de(*n) == *l); } v.insert(n, l); });
        let Some(t) = tipo(fatos(n, p)) else { return };
        // O proprio MacDesk em ensaio abre janelas longe da tela de proposito.
        if t == Tipo::Outra && (ao_alcance(n) || programa(n).as_deref() == Some("macdesk")) { return; }
        casco::em_outra_linha(move || acompanhar(n, t, l));
    }
}
fn fatos(n: isize, pergunta: bool) -> Fatos {
    unsafe {
        let q = quadro(n);
        Fatos {
            pergunta, dialogo: classe(n) == "#32770", dono: com_dono(n),
            estilo: GetWindowLongPtrW(h(n), GWL_STYLE) as u32, extra: GetWindowLongPtrW(h(n), GWL_EXSTYLE) as u32, parada: minimizada(n) || IsZoomed(h(n)).as_bool(),
            cheia: monitores().iter().any(|m| cruzar(q, m.area) == m.area),
        }
    }
}
/// Um dono que nao se ve, como o de varios programas antigos, e so de apoio: nao conta.
fn com_dono(n: isize) -> bool { unsafe { let d = GetWindow(h(n), GW_OWNER).unwrap_or_default(); let mut r = RECT::default(); !d.is_invalid() && IsWindowVisible(d).as_bool() && GetWindowRect(d, &mut r).is_ok() && larg(r) > 0 && alt(r) > 0 } }
fn ao_alcance(n: isize) -> bool { let k = unsafe { GetDpiForWindow(h(n)) }.max(96) as i32; alcancavel(quadro(n), 31 * k / 96, &monitores().iter().map(|m| m.livre).collect::<Vec<_>>()) }
/// A pessoa esta com ela na mao.
fn na_mao(n: isize) -> bool {
    unsafe {
        let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        GetGUIThreadInfo(linha_de(n), &mut g).is_ok() && g.flags.contains(GUI_INMOVESIZE) || GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 && tem(quadro(n), p.x, p.y)
    }
}
/// Poe no lugar e confere por um instante: o Windows ou o programa pode mudar o tamanho ou o lugar logo depois de mostrar.
fn acompanhar(n: isize, t: Tipo, l: u32) {
    let (nasceu, mut desde) = (Instant::now(), None::<Instant>);
    // A chance de o programa se ajeitar sozinho.
    if t == Tipo::Outra { std::thread::sleep(Duration::from_millis(120)); }
    while nasceu.elapsed().as_millis() < 3000 && desde.is_none_or(|d| d.elapsed().as_millis() < 1000) {
        if !viva(n) || linha_de(n) != l || unsafe { !IsWindowVisible(h(n)).as_bool() } || na_mao(n) || dialogos::cuida(n) || apagada(n) { return; }
        if desde.is_none() && a_vista(n) { desde = Some(Instant::now()); }
        if tipo(fatos(n, t == Tipo::Pergunta)) != Some(t) { return; }
        if t != Tipo::Outra || !ao_alcance(n) { centrar(n); }
        std::thread::sleep(Duration::from_millis(30));
    }
}
fn centrar(n: isize) {
    unsafe {
        let mut r = RECT::default();
        if GetWindowRect(h(n), &mut r).is_err() || larg(r) < 1 || alt(r) < 1 { return; }
        let (x, y) = lugar(r, quadro(n), principal().livre);
        if (x - r.left).abs() > 1 || (y - r.top).abs() > 1 { let _ = SetWindowPos(h(n), None, x, y, 0, 0, SWP_ASYNCWINDOWPOS | SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER); }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    const fn r(x: i32, y: i32, l: i32, a: i32) -> RECT { RECT { left: x, top: y, right: x + l, bottom: y + a } }
    /// O principal com a barra do MacDesk, um em pe a direita e um por cima.
    const LIVRES: [RECT; 3] = [r(0, 28, 2560, 1412), r(2560, -545, 1080, 2560), r(604, -1080, 1920, 1080)];
    #[test] fn quem_vai_para_o_meio() {
        let normal = Fatos { estilo: WS_OVERLAPPEDWINDOW.0, ..Default::default() };
        assert_eq!(tipo(normal), Some(Tipo::Outra));
        // Estilos reais da pergunta "abrir com" e da janela de apoio dela, que nasce minimizada.
        assert_eq!(tipo(Fatos { pergunta: true, estilo: 0x14C00000, extra: 0x200188, ..Default::default() }), Some(Tipo::Pergunta));
        assert_eq!(tipo(Fatos { pergunta: true, estilo: WS_POPUP.0, dono: true, ..Default::default() }), Some(Tipo::Pergunta));
        assert_eq!(tipo(Fatos { estilo: 0xB4C80000, extra: 0x100, parada: true, ..Default::default() }), None);
        let d = Fatos { dialogo: true, ..normal };
        assert_eq!(tipo(d), Some(Tipo::Dialogo));
        for f in [Fatos { dono: true, ..d }, Fatos { dono: true, ..normal }, Fatos { parada: true, ..normal }, Fatos { cheia: true, ..normal }, Fatos { extra: WS_EX_TOOLWINDOW.0, ..normal }, Fatos { extra: WS_EX_NOACTIVATE.0, ..d }, Fatos { estilo: WS_POPUP.0, ..normal }, Fatos { estilo: WS_POPUP.0, ..d }] { assert_eq!(tipo(f), None, "{f:?}"); }
    }
    #[test] fn qual_e_a_pergunta() {
        assert!(e_pergunta("openwith", "Open With") && e_pergunta("pickerhost", "#32770"));
        for (p, c) in [("openwith", "Open With Dummy Window Class For Interim Dialog"), ("openwith", "Xaml_WindowedPopupClass"), ("openwith", "IME"), ("openwith", "MSCTFIME UI"), ("chrome", "Open With")] { assert!(!e_pergunta(p, c), "{c}"); }
    }
    #[test] fn quem_esta_ao_alcance() {
        let v = |q: RECT| alcancavel(q, 31, &LIVRES);
        for q in [r(100, 100, 800, 600), r(2700, -500, 800, 600), r(700, -1000, 800, 600), r(-700, 300, 800, 600), r(2200, 1300, 800, 600), r(100, 20, 800, 600), r(10, 300, 40, 40)] { assert!(v(q), "{q:?}"); }
        // Cortada no topo, debaixo da barra, fora dos lados, no vao ao lado do monitor de cima, abaixo de tudo.
        for q in [r(-224, -30, 448, 61), r(100, -200, 448, 500), r(100, 0, 800, 600), r(-790, 300, 800, 600), r(100, -900, 400, 600), r(100, 1435, 800, 600), r(3640, 0, 800, 600), r(-32000, -32000, 800, 600)] { assert!(!v(q), "{q:?}"); }
    }
    #[test] fn o_meio_do_que_se_ve() {
        assert_eq!(lugar(r(-224, -30, 448, 61), r(-224, -30, 448, 61), LIVRES[0]), (1056, 703));
        // As bordas invisiveis do Windows nao contam.
        assert_eq!(lugar(r(0, 0, 814, 607), r(7, 0, 800, 600), LIVRES[0]), (873, 434));
        // Maior que a tela: a barra de titulo fica a vista.
        assert_eq!(lugar(r(0, 0, 3000, 2000), r(0, 0, 3000, 2000), LIVRES[0]), (0, 28));
    }
    /// Com um arquivo de verdade (MACDESK_ARQUIVO), de extensao desconhecida: abre a pergunta do Windows, conta por onde ela passou e a fecha. Sem ele, so olha.
    #[test] #[ignore] fn ao_vivo() {
        unsafe { let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
        let arquivo = std::env::var("MACDESK_ARQUIVO").unwrap_or_default();
        casco::em_outra_linha(escutar);
        std::thread::sleep(Duration::from_millis(300));
        let antes = vistas(|v| v.clone());
        if !arquivo.is_empty() { ganhar_a_vez(); unsafe { let _ = AllowSetForegroundWindow(ASFW_ANY); let t = crate::ajustes::largo(&arquivo); windows::Win32::UI::Shell::ShellExecuteW(None, windows::core::w!("open"), windows::core::PCWSTR(t.as_ptr()), None, None, SW_SHOWNORMAL); } }
        let (q, mut ult, mut trouxe) = (Instant::now(), HashMap::new(), false);
        while q.elapsed().as_millis() < 5000 {
            for n in vistas(|v| v.keys().copied().collect::<Vec<_>>()) { if !antes.contains_key(&n) && viva(n) && programa(n).is_some_and(|p| ["openwith", "pickerhost", "powershell"].contains(&p.as_str())) {
                let (z, f) = (quadro(n), fatos(n, false));
                // Sem a vez, a pergunta espera minimizada.
                if !trouxe && minimizada(n) && q.elapsed().as_millis() > 400 { trouxe = true; println!("trago"); na_frente(n); }
                if ult.insert(n, z) != Some(z) { println!("{} ms {n} {:?} [{}] estilo {:x} extra {:x} a vista {} em {},{} {}x{}", q.elapsed().as_millis(), programa(n), classe(n), f.estilo, f.extra, a_vista(n), z.left, z.top, larg(z), alt(z)); }
            } }
            std::thread::sleep(Duration::from_millis(4));
        }
        for n in ult.into_keys() { if viva(n) && de_pergunta(n) { println!("fecho {n}"); unsafe { let _ = PostMessageW(Some(h(n)), WM_CLOSE, WPARAM(0), LPARAM(0)); } } }
        std::thread::sleep(Duration::from_millis(800));
        desligar();
    }
    /// As nossas que mudam de altura, de verdade e por um instante: nascem no meio e continuam nele.
    #[test] #[ignore] fn as_nossas() {
        use windows::Win32::UI::HiDpi::*;
        TESTE.store(true, SeqCst);
        let arquivo = std::env::temp_dir().join("MacDesk-centro.txt");
        std::fs::write(&arquivo, "x").unwrap();
        let c = vec![arquivo.display().to_string()];
        let girar = |ms: u128| unsafe { let (q, mut m) = (Instant::now(), MSG::default()); while q.elapsed().as_millis() < ms { while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); } std::thread::sleep(Duration::from_millis(5)); } };
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let _ = windows::Win32::System::Ole::OleInitialize(None);
            let t = principal().livre;
            let meio = |nome: &str, classe: windows::core::PCWSTR| { let j = FindWindowW(classe, None).unwrap(); let mut r = RECT::default(); GetWindowRect(j, &mut r).unwrap(); println!("{nome}: {},{} {}x{}", r.left, r.top, larg(r), alt(r)); assert!((r.left + r.right - t.left - t.right).abs() <= 3 && (r.top + r.bottom - t.top - t.bottom).abs() <= 3, "{nome} {r:?}"); j };
            crate::info::abrir(c.clone()); girar(900);
            let j = meio("info", windows::core::w!("MacDesk.Info.Teste")); let _ = PostMessageW(Some(j), WM_CLOSE, WPARAM(0), LPARAM(0)); girar(100);
            crate::andamento::comecar(crate::obra::Obra::Apagar, c, false); girar(900);
            let j = meio("andamento", windows::core::w!("MacDesk.Andamento.Teste")); let _ = PostMessageW(Some(j), WM_KEYDOWN, WPARAM(VK_ESCAPE.0 as usize), LPARAM(0)); girar(300);
            crate::executar::abrir(); girar(400);
            let j = meio("executar", windows::core::w!("MacDesk.Executar.Teste")); let _ = PostMessageW(Some(j), WM_CLOSE, WPARAM(0), LPARAM(0)); girar(200);
        }
        assert!(arquivo.exists());
        let _ = std::fs::remove_file(arquivo);
    }
}
