//! No lugar das janelas de Abrir e Salvar dos outros programas. Nada entra no programa: a janela do Windows continua la,
//! transparente, e recebe de volta o caminho escolhido, como se a pessoa o tivesse digitado.
use crate::idioma::tr;
use super::alheias::*;
use super::escolher::{Escolha, Que};
use super::janela::{self, com};
use super::{ajustes, lugares};
use crate::casco;
use crate::snap::peca::Jan;
use crate::snap::tomada::{alt, larg, monitores, tem};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const ABRIR: i32 = 1148; const SALVAR: i32 = 1001; const DE_PASTA: i32 = 1152; const TIPOS: i32 = 1136;
thread_local! { /** As janelas do Windows que trocamos, e a nossa de cada uma. */ static TOMADAS: RefCell<HashMap<isize, Option<Jan>>> = RefCell::default(); static GANCHOS: RefCell<Vec<HWINEVENTHOOK>> = const { RefCell::new(vec![]) }; }
/// As que devem continuar transparentes.
static ESCONDIDAS: Mutex<Option<HashSet<isize>>> = Mutex::new(None);
fn escondidas<T>(f: impl FnOnce(&mut HashSet<isize>) -> T) -> T { f(ESCONDIDAS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default()) }

/// Trocada pela nossa: ninguem mais mexe nela.
pub fn cuida(n: isize) -> bool { escondidas(|v| v.contains(&n)) }

/// Na linha das janelas.
pub fn ligar() {
    if !super::pode_trocar() || GANCHOS.with_borrow(|g| !g.is_empty()) { return; }
    for n in de_cima() { if classe(n) == "#32770" && apagada(n) { apagar(n, false); } }
    GANCHOS.set([(EVENT_OBJECT_CREATE, EVENT_OBJECT_DESTROY), (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND)].map(|(a, b)| unsafe { SetWinEventHook(a, b, None, Some(visto), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) }).to_vec());
}
pub fn desligar() { for g in GANCHOS.take() { unsafe { let _ = UnhookWinEvent(g); } } for n in escondidas(std::mem::take) { if viva(n) { apagar(n, false); } } }
pub fn socorro() { if let Ok(mut v) = ESCONDIDAS.try_lock() { for n in v.take().unwrap_or_default() { if viva(n) { apagar(n, false); } } } }

unsafe extern "system" fn visto(_: HWINEVENTHOOK, e: u32, j: HWND, o: i32, f: i32, _: u32, _: u32) {
    if o != 0 || f != 0 { return; }
    let n = j.0 as isize;
    let nossa = TOMADAS.with_borrow(|t| t.get(&n).copied());
    if e == EVENT_OBJECT_DESTROY { if let Some(Some(j)) = nossa { largar(n); fechar(j); } return; }
    // Clicar no programa de baixo ativa a janela transparente dele: quem deve aparecer e a nossa.
    if e == EVENT_SYSTEM_FOREGROUND { if let Some(Some(j)) = nossa { if unsafe { IsWindowVisible(j.h()).as_bool() } { na_frente(j.0); } } return; }
    if e != EVENT_OBJECT_CREATE || !ajustes::sim("Dialogs") || classe(n) != "DUIViewWndClassName" { return; }
    let d = unsafe { GetAncestor(j, GA_ROOT).0 as isize };
    if TOMADAS.with_borrow(|t| t.contains_key(&d)) || classe(d) != "#32770" { return; }
    let Some(p) = programa(d) else { return };
    if !super::no_ensaio(&p) || ajustes::lista("KeepDialogs").iter().any(|k| k.trim().trim_end_matches(".exe").eq_ignore_ascii_case(&p)) { return; }
    // Programa de administrador: fica a do Windows.
    if !apagar(d, true) { return; }
    TOMADAS.with_borrow_mut(|t| t.insert(d, None));
    guardar(d);
    casco::em_outra_linha(move || { let f = ler(d); super::entregar(Box::new(move || tomar(d, f))); });
}
fn largar(d: isize) { TOMADAS.with_borrow_mut(|t| t.remove(&d)); escondidas(|v| v.remove(&d)); }
fn mostrar(d: isize) { largar(d); if viva(d) { apagar(d, false); } }
/// Fecha a nossa sem avisar que a pessoa desistiu.
fn fechar(j: Jan) { com(j, |n| if let Some(e) = &mut n.escolha { e.desistiu = None; }); j.fechar(); }
/// O programa ou o Windows pode refazer a janela depois de escondida, e ela apareceria junto da nossa.
fn guardar(d: isize) {
    escondidas(|v| v.insert(d));
    crate::casa::linha("files", move || {
        // Quase sempre e no comeco.
        for i in 0.. { if !viva(d) { escondidas(|v| v.remove(&d)); return; } if !escondidas(|v| { let sim = v.contains(&d); if sim && !apagada(d) { apagar(d, true); } sim }) { return; } std::thread::sleep(Duration::from_millis(if i < 100 { 15 } else { 60 })); }
    });
}

struct Fatos { que: Que, nome: isize, tipos: isize, titulo: String, ok: String, texto: String, onde: String, filtros: Vec<(String, Vec<String>)>, indice: usize }
/// O que o programa pediu. Nada: ha campos que a nossa janela nao mostraria.
fn ler(d: isize) -> Option<Fatos> {
    let q = Instant::now();
    let partes = |so_visiveis: bool| -> Vec<(isize, String, i32)> { filhas(d).into_iter().filter(|c| !so_visiveis || unsafe { IsWindowVisible(h(*c)).as_bool() }).map(|c| (c, classe(c), unsafe { GetDlgCtrlID(h(c)) })).collect() };
    let (todas, nome) = loop {
        if q.elapsed().as_millis() > 3000 || !viva(d) { return None; }
        let v = partes(true);
        if let Some(n) = v.iter().find(|c| c.1 == "Edit" && [ABRIR, SALVAR, DE_PASTA].contains(&c.2)).map(|c| (c.0, c.2)) { if unsafe { IsWindowVisible(h(d)).as_bool() } { break (v, n); } }
        std::thread::sleep(Duration::from_millis(4));
    };
    let que = match nome.1 { DE_PASTA => Que::Pasta, SALVAR => Que::Salvar, _ => Que::Abrir };
    let caixa = unsafe { GetParent(h(nome.0)).map_or(0, |p| p.0 as isize) };
    let listas: Vec<_> = todas.iter().filter(|c| c.1 == "ComboBox" && c.0 != caixa && c.2 != ABRIR).collect();
    let tipos = if que == Que::Pasta { 0 } else { listas.iter().find(|c| c.2 == TIPOS).or(listas.first()).map_or(0, |c| c.0) };
    // Caixas e botoes que o programa acrescentou, como a codificacao do Bloco de Notas.
    if todas.iter().any(|c| c.1 == "Button" && !(0..=2).contains(&c.2) || c.1 == "Edit" && c.0 != nome.0) || listas.iter().any(|c| c.0 != tipos) { return None; }
    let (mut filtros, mut indice) = (vec![], 0);
    if tipos != 0 {
        for i in 0..mandar(tipos, CB_GETCOUNT, 0, 0).clamp(0, 200) as usize { let t = da_lista(tipos, i); let p = padroes(&t); filtros.push((t, p)); }
        indice = (mandar(tipos, CB_GETCURSEL, 0, 0).max(0) as usize).min(filtros.len().saturating_sub(1));
    }
    let mut onde = String::new();
    for _ in 0..40 {
        if let Some(t) = partes(false).iter().filter(|c| c.1 == "ToolbarWindow32" && c.2 == 1001).map(|c| texto(c.0)).find(|t| t.contains(": ")) { onde = t.split_once(": ").unwrap().1.into(); break; }
        std::thread::sleep(Duration::from_millis(5));
    }
    let ok = unsafe { GetDlgItem(Some(h(d)), 1).map_or(String::new(), |b| texto(b.0 as isize)) }.replace('&', "");
    Some(Fatos { que, nome: nome.0, tipos, titulo: texto(d), ok, texto: texto(nome.0), onde: comeco(&onde), filtros, indice })
}
/// "Imagens (*.png;*.jpg)" pede "*.png" e "*.jpg".
fn padroes(t: &str) -> Vec<String> {
    let c: Vec<char> = t.chars().collect();
    let (mut v, mut i) = (vec![], 0);
    while i < c.len() {
        if c[i] != '*' { i += 1; continue; }
        let mut f = i + 1;
        if c.get(f) == Some(&'.') { f += 1; while f < c.len() && (c[f].is_alphanumeric() || "_*?-+~.".contains(c[f])) { f += 1; } if f == i + 2 { i = f; continue; } } else if c.get(f).is_some_and(|c| !";,) ".contains(*c)) { i = f; continue; }
        let p: String = c[i..f].iter().collect::<String>().trim_end_matches('.').into();
        if !v.contains(&p) { v.push(p); }
        i = f;
    }
    v
}
/// O Windows escreve "Documentos" no lugar do caminho das pastas conhecidas.
fn comeco(t: &str) -> String {
    let p = Path::new(t);
    if p.is_absolute() && p.is_dir() { return t.into(); }
    let casa: Vec<_> = lugares::topo().into_iter().chain(lugares::galeria()).collect();
    let ultimo = t.rsplit('\\').next().unwrap_or("").to_lowercase();
    if let Some(l) = casa.iter().find(|l| l.nome.to_lowercase() == ultimo || crate::casco::nome_de(&l.caminho).is_some_and(|n| n.to_lowercase() == ultimo)) { return l.caminho.clone(); }
    let eu = std::env::var("USERPROFILE").unwrap_or_default();
    let dentro = Path::new(&eu).join(t);
    if !t.is_empty() && dentro.is_dir() { return dentro.display().to_string(); }
    casa.iter().find(|l| l.icone == super::icones::DOCUMENTO).map_or(eu, |l| l.caminho.clone())
}
fn aceita_varios(d: isize) -> bool {
    unsafe {
        let ver = || -> windows::core::Result<bool> {
            let u: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            let c = u.CreatePropertyCondition(UIA_ClassNamePropertyId, &windows::Win32::System::Variant::VARIANT::from("UIItemsView"))?;
            Ok(u.ElementFromHandle(h(d))?.FindFirst(TreeScope_Descendants, &c)?.GetCurrentPatternAs::<IUIAutomationSelectionPattern>(UIA_SelectionPatternId)?.CurrentCanSelectMultiple()?.as_bool())
        };
        ver().unwrap_or(false)
    }
}
/// Onde a nossa fica: no meio do programa que pediu, inteira no monitor dele.
fn lugar(d: isize) -> RECT {
    unsafe {
        let dono = GetWindow(h(d), GW_OWNER).unwrap_or_default();
        let mut r = RECT::default();
        let _ = GetWindowRect(if !dono.is_invalid() && IsWindowVisible(dono).as_bool() { dono } else { h(d) }, &mut r);
        let (cx, cy) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        let v = monitores();
        let Some(m) = v.iter().find(|m| tem(m.area, cx, cy)).or(v.first()) else { return r };
        let (l, a) = (((900.0 * m.k) as i32).min(larg(m.livre)), ((580.0 * m.k) as i32).min(alt(m.livre)));
        let (x, y) = ((cx - l / 2).clamp(m.livre.left, m.livre.right - l), (cy - a / 2).clamp(m.livre.top, m.livre.bottom - a));
        RECT { left: x, top: y, right: x + l, bottom: y + a }
    }
}
fn tomar(d: isize, f: Option<Fatos>) {
    if !viva(d) { return largar(d); }
    let Some(f) = f else { return mostrar(d) };
    let (tipos, nome) = (f.tipos, f.nome);
    let e = Escolha {
        titulo: if f.titulo.is_empty() { tr("Escolher").into() } else { f.titulo }, que: f.que, ok: f.ok, filtros: f.filtros, indice: f.indice, inicial: f.texto,
        filtrou: Some(Box::new(move |i| if tipos != 0 { crate::casa::linha("files", move || { mandar(tipos, CB_SETCURSEL, i, 0); unsafe { if let Ok(p) = GetParent(h(tipos)) { for c in [CBN_SELCHANGE, CBN_SELENDOK] { let _ = PostMessageW(Some(p), WM_COMMAND, WPARAM((c as usize) << 16 | (GetDlgCtrlID(h(tipos)) & 0xFFFF) as usize), LPARAM(tipos)); } } } }); })),
        do_windows: Some(Box::new(move || { mostrar(d); na_frente(d); })),
        desistiu: Some(Box::new(move || if viva(d) {
            TOMADAS.with_borrow_mut(|t| t.remove(&d));
            unsafe { let _ = PostMessageW(Some(h(d)), WM_COMMAND, WPARAM(2), LPARAM(0)); }
            // Se o programa nao aceitou cancelar, a janela dele nao pode ficar escondida.
            crate::casa::linha("files", move || { std::thread::sleep(Duration::from_millis(1200)); super::entregar(Box::new(move || if !TOMADAS.with_borrow(|t| t.contains_key(&d)) { mostrar(d); })); });
        })),
        fica: Some(Rc::new(move |j, v| responder(d, nome, j, v))), ..Default::default()
    };
    let Some(j) = janela::criar(&f.onde, None, Some(e), Some(lugar(d))) else { return mostrar(d) };
    // Fora da barra de tarefas: e parte do outro programa.
    unsafe { let s = GetWindowLongPtrW(j.h(), GWL_EXSTYLE); SetWindowLongPtrW(j.h(), GWL_EXSTYLE, s | WS_EX_TOOLWINDOW.0 as isize); }
    TOMADAS.with_borrow_mut(|t| t.insert(d, Some(j)));
    j.mostrar(true);
    liderar(j);
    if f.que == Que::Abrir { casco::em_outra_linha(move || if aceita_varios(d) { super::entregar(Box::new(move || { com(j, |n| { if let Some(e) = &mut n.escolha { e.muitos = true; } for g in &mut n.guias { g.lista.varios = true; } }); })); }); }
}
/// Insiste por um instante: a janela que trocamos ainda pode se ativar logo depois da nossa.
fn liderar(j: Jan) { crate::casa::linha("files", move || for _ in 0..8 { super::entregar(Box::new(move || if j.viva() && unsafe { IsWindowVisible(j.h()).as_bool() } { na_frente(j.0); })); std::thread::sleep(Duration::from_millis(40)); }); }
fn responder(d: isize, nome: isize, j: Jan, v: Vec<String>) {
    static RESPONDENDO: AtomicBool = AtomicBool::new(false);
    if RESPONDENDO.swap(true, SeqCst) { return; }
    let t = if let [c] = &v[..] { c.clone() } else { v.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(" ") };
    unsafe { let _ = ShowWindow(j.h(), SW_HIDE); }
    // Para uma pergunta como "substituir?" aparecer na frente.
    na_frente(d);
    crate::casa::linha("files", move || {
        escrever(nome, &t);
        // Um clique: o comando direto nao serve na escolha de pasta.
        unsafe { if let Ok(b) = GetDlgItem(Some(h(d)), 1) { let _ = PostMessageW(Some(b), BM_CLICK, WPARAM(0), LPARAM(0)); } }
        // O programa pode perguntar algo ou recusar o arquivo. Se recusar, a nossa janela volta.
        let mut quieto = 0;
        while viva(d) && quieto < 16 { std::thread::sleep(Duration::from_millis(50)); quieto = if perguntando(d) { 0 } else { quieto + 1 }; }
        RESPONDENDO.store(false, SeqCst);
        super::entregar(Box::new(move || if viva(d) { j.mostrar(true); liderar(j); } else { largar(d); fechar(j); }));
    });
}
fn perguntando(d: isize) -> bool { unsafe { let p = GetWindow(h(d), GW_ENABLEDPOPUP).unwrap_or_default(); !p.is_invalid() && p != h(d) && IsWindowVisible(p).as_bool() } }

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn os_padroes_do_rotulo() {
        assert_eq!(padroes("Imagens (*.png;*.jpg)"), ["*.png", "*.jpg"]);
        assert_eq!(padroes("Todos os arquivos (*.*)"), ["*.*"]);
        assert_eq!(padroes("Todos (*)"), ["*"]);
        assert_eq!(padroes("Pacotes *.tar.gz"), ["*.tar.gz"]);
        assert!(padroes("Texto").is_empty());
    }
    #[test] fn o_comeco_e_sempre_uma_pasta() { for t in ["C:\\Windows", "Downloads", "nada disso", ""] { assert!(Path::new(&comeco(t)).is_dir(), "{t}"); } assert_eq!(comeco("C:\\Windows"), "C:\\Windows"); }
}
