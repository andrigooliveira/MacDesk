//! Os icones perto do relogio. Os programas os anunciam a janela "Shell_TrayWnd": aqui ha uma, na frente da do Windows, que le o
//! anuncio e o repassa. A bandeja original segue completa e volta a trabalhar sozinha assim que esta janela some.
//! Em uma linha so dela, para a barra ocupada nunca segurar os outros programas.
use super::icones::Icone;
use crate::files::alheias::{de_cima, h, programa_inteiro};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

const COM_AVISO: u32 = 1; const COM_FIGURA: u32 = 2; const COM_DICA: u32 = 4; const COM_ESTADO: u32 = 8; const COM_BALAO: u32 = 0x10; const COM_MARCA: u32 = 0x20;
/// O que a bandeja do Windows diz ao programa quando o balao dele some ou e clicado.
pub const BALAO_SUMIU: u32 = WM_USER + 4; pub const BALAO_CLICADO: u32 = WM_USER + 5;
pub const POR: u32 = 0; const MUDAR: u32 = 1; pub const TIRAR: u32 = 2; pub const VERSAO: u32 = 4;
/// O que vai junto do nosso "TaskbarCreated": as nossas janelas o ignoram.
pub const NOSSO: usize = 0x4D42;
/// Som, rede e bateria ja tem lugar na barra.
const DO_WINDOWS: [u128; 3] = [0x7820ae73_23e3_4229_82c1_e41cb67d5b9c, 0x7820ae74_23e3_4229_82c1_e41cb67d5b9c, 0x7820ae75_23e3_4229_82c1_e41cb67d5b9c];
static JANELA: AtomicIsize = AtomicIsize::new(0);
static REAL: AtomicIsize = AtomicIsize::new(0);
static REFEITA: AtomicU32 = AtomicU32::new(0);
static PERDEU: AtomicBool = AtomicBool::new(false);
/// Quem mexe na ordem das duas bandejas.
static VEZ: Mutex<()> = Mutex::new(());
struct Clicado { janela: isize, id: u32, marca: u128, onde: RECT }
static CLICADO: Mutex<Option<Clicado>> = Mutex::new(None);

#[derive(Clone)]
pub struct Aviso { pub o_que: u32, pub com: u32, pub janela: isize, pub id: u32, pub marca: u128, pub chama: u32, pub versao: u32, pub some: bool, pub figura: Option<Arc<Icone>>, pub dica: String }
#[derive(Clone)]
pub struct Sinal { pub janela: isize, pub id: u32, pub marca: u128, /** Reconhece o icone depois de o programa reiniciar. */ pub chave: String, pub chama: u32, pub versao: u32, pub some: bool, pub figura: Option<Arc<Icone>>, pub dica: String }
impl Sinal { pub fn aparece(&self) -> bool { self.figura.is_some() && !self.some } }

fn u(b: &[u8], n: usize) -> u32 { u32::from_le_bytes(b[n..n + 4].try_into().unwrap()) }
fn marca(b: &[u8], n: usize) -> u128 { let q = u16::from_le_bytes([b[n + 4], b[n + 5]]); let r = u16::from_le_bytes([b[n + 6], b[n + 7]]); (u(b, n) as u128) << 96 | (q as u128) << 80 | (r as u128) << 64 | u64::from_be_bytes(b[n + 8..n + 16].try_into().unwrap()) as u128 }
/// O anuncio no formato de 32 bits que o Windows envia, depois de 8 bytes de cabecalho. `figura` le o icone.
fn ler(b: &[u8], aceito: bool, figura: impl Fn(isize) -> Option<Arc<Icone>>) -> Option<Aviso> {
    if b.len() < 960 { return None; }
    let (o_que, com) = (u(b, 4), u(b, 20));
    if o_que == 3 || o_que > VERSAO || o_que == MUDAR && !aceito { return None; }
    let marca = if com & COM_MARCA != 0 { marca(b, 944) } else { 0 };
    if DO_WINDOWS.contains(&marca) { return None; }
    let i = u(b, 28) as i32 as isize;
    let t: Vec<u16> = b[32..288].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    Some(Aviso { o_que, com, janela: u(b, 12) as i32 as isize, id: u(b, 16), marca, chama: u(b, 24), versao: u(b, 808), some: u(b, 288) & u(b, 292) & 1 != 0,
        figura: if o_que != TIRAR && com & COM_FIGURA != 0 && i != 0 { figura(i) } else { None }, dica: if com & COM_DICA != 0 { String::from_utf16_lossy(&t) } else { String::new() } })
}
/// Um balao pedido junto com o anuncio.
#[derive(Clone, PartialEq, Debug)]
pub struct Balao { pub janela: isize, id: u32, marca: u128, pub titulo: String, pub texto: String, pub tipo: u32 }
impl Balao {
    fn ler(b: &[u8]) -> Option<Balao> {
        if b.len() < 960 || u(b, 20) & COM_BALAO == 0 || u(b, 4) > MUDAR { return None; }
        let t = |de: usize, ate: usize| { let v: Vec<u16> = b[de..ate].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect(); String::from_utf16_lossy(&v) };
        let texto = t(296, 808);
        // Vazio: o programa quer tirar o que estava la.
        (!texto.trim().is_empty()).then(|| Balao { janela: u(b, 12) as i32 as isize, id: u(b, 16), marca: if u(b, 20) & COM_MARCA != 0 { marca(b, 944) } else { 0 }, titulo: t(812, 940), texto, tipo: u(b, 940) })
    }
    pub fn dono<'a>(&self, v: &'a [Sinal]) -> Option<&'a Sinal> { v.iter().find(|s| if self.marca != 0 { s.marca == self.marca } else { s.marca == 0 && s.janela == self.janela && s.id == self.id }) }
}
/// Poe o anuncio na lista. Verdadeiro se algo mudou na barra. `dono`: o programa de uma janela.
pub fn aplicar(v: &mut Vec<Sinal>, a: Aviso, dono: impl Fn(isize) -> String) -> bool {
    let i = v.iter().position(|s| if a.marca != 0 { s.marca == a.marca } else { s.marca == 0 && s.janela == a.janela && s.id == a.id });
    if a.o_que == TIRAR { return i.map(|i| v.remove(i)).is_some(); }
    let i = match i { Some(i) => i, None if a.o_que == VERSAO => return false, None => {
        // Sem a pasta, que em muitos muda a cada versao. O segundo do mesmo programa se distingue pela vez em que chegou.
        let nome = if a.marca != 0 { guid(a.marca) } else { dono(a.janela) };
        let chave = (1..).map(|n| if n == 1 { nome.clone() } else { format!("{nome}|{n}") }).find(|c| !v.iter().any(|s| s.chave == *c)).unwrap();
        v.push(Sinal { janela: a.janela, id: a.id, marca: a.marca, chave, chama: 0, versao: 0, some: false, figura: None, dica: String::new() });
        v.len() - 1
    } };
    let s = &mut v[i];
    if a.o_que == VERSAO { s.versao = a.versao; return false; }
    (s.janela, s.id) = (a.janela, a.id);
    if a.com & COM_AVISO != 0 { s.chama = a.chama; }
    if a.com & COM_FIGURA != 0 && a.figura.is_some() { s.figura = a.figura; }
    if a.com & COM_DICA != 0 { s.dica = a.dica; }
    if a.com & COM_ESTADO != 0 { s.some = a.some; }
    true
}
fn guid(m: u128) -> String { let t = format!("{m:032x}"); format!("{}-{}-{}-{}-{}", &t[..8], &t[8..12], &t[12..16], &t[16..20], &t[20..]) }
pub fn dono(j: isize) -> String { programa_inteiro(j).map_or(String::new(), |e| crate::obra::nome(&e).to_lowercase()) }
/// Tira os de programas que fecharam sem avisar.
pub fn podar(v: &mut Vec<Sinal>) -> bool { let n = v.len(); v.retain(|s| unsafe { IsWindow(Some(h(s.janela))).as_bool() }); v.len() != n }

// ---- Onde cada um fica ----

/// Antes da seta, e some quando a bandeja recolhe, ou depois dela, sempre a vista. A ordem lembra tambem dos programas fechados.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Estante { pub ordem: Vec<String>, pub ficam: Vec<String> }
impl Estante {
    /// As posicoes em `v`: os que recolhem e os que ficam.
    pub fn arrumar(&self, v: &[Sinal]) -> (Vec<usize>, Vec<usize>) {
        let mut i: Vec<usize> = (0..v.len()).filter(|i| v[*i].aparece()).collect();
        // Quem ainda nao tem lugar fica no fim, na ordem em que chegou.
        i.sort_by_key(|i| self.ordem.iter().position(|c| *c == v[*i].chave).unwrap_or(usize::MAX));
        i.into_iter().partition(|i| !self.ficam.contains(&v[*i].chave))
    }
    /// Guarda a ordem de agora: sem isto, quem nunca foi arrastado nao teria lugar para comparar.
    pub fn lembrar(&mut self, v: &[Sinal]) { let (a, b) = self.arrumar(v); for i in a.into_iter().chain(b) { if !self.ordem.contains(&v[i].chave) { self.ordem.push(v[i].chave.clone()); } } }
    /// Passa para o outro lado da seta, encostado nela.
    pub fn atravessar(&mut self, chave: &str, fica: bool) {
        self.ordem.retain(|c| c != chave); self.ficam.retain(|c| c != chave);
        if fica { self.ficam.push(chave.into()); self.ordem.insert(0, chave.into()); } else { self.ordem.push(chave.into()); }
    }
    /// Logo antes ou logo depois de um vizinho do mesmo lado.
    pub fn por(&mut self, chave: &str, vizinho: &str, depois: bool) {
        self.ordem.retain(|c| c != chave);
        let i = self.ordem.iter().position(|c| c == vizinho).map_or(self.ordem.len(), |i| i + depois as usize);
        self.ordem.insert(i, chave.into());
    }
}

// ---- A janela que escuta ----

const CLASSE: windows::core::PCWSTR = w!("Shell_TrayWnd"); const OLHAR: usize = 1; const SAIR: u32 = WM_APP + 9;
pub fn ligar() {
    if JANELA.load(SeqCst) != 0 { return; }
    crate::casa::linha("bar", || unsafe {
        REAL.store(achar_real(), SeqCst);
        REFEITA.store(RegisterWindowMessageW(w!("TaskbarCreated")), SeqCst);
        let Ok(eu) = GetModuleHandleW(None) else { return };
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(mensagens), hInstance: eu.into(), lpszClassName: CLASSE, ..Default::default() });
        let vez = VEZ.lock().unwrap();
        let Ok(j) = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, CLASSE, None, WS_POPUP, 0, 0, 0, 0, None, None, Some(eu.into()), None) else { return };
        JANELA.store(j.0 as isize, SeqCst);
        // Aceita anuncios de programas com menos direitos.
        let _ = ChangeWindowMessageFilterEx(j, WM_COPYDATA, MSGFLT_ALLOW, None);
        na_ponta();
        drop(vez);
        let comeco = Instant::now();
        let (mut pedido, mut pedidos, mut calmo) = (Instant::now(), 1, false);
        pedir();
        SetTimer(Some(j), OLHAR, 25, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            if m.message == WM_TIMER && m.wParam.0 == OLHAR {
                // Enquanto o lugar esteve perdido, um anuncio pode ter ido so para a outra: pouco depois, pergunta de novo.
                // Se a vez e de outro, ela saiu da frente de proposito.
                if let Ok(_v) = VEZ.try_lock() { if na_ponta() { PERDEU.store(true, SeqCst); } }
                let abrindo = comeco.elapsed() < Duration::from_secs(6);
                if !abrindo && !calmo { calmo = true; SetTimer(Some(j), OLHAR, 250, None); }
                if pedido.elapsed() >= Duration::from_millis(1500) && PERDEU.swap(false, SeqCst) { pedido = Instant::now(); if abrindo && pedidos < 3 { pedidos += 1; pedir(); } else { super::entregar(Box::new(super::topo::perguntar_aos_incertos)); } }
            }
            DispatchMessageW(&m);
        }
        JANELA.store(0, SeqCst);
    });
}
pub fn desligar() { let j = JANELA.load(SeqCst); if j != 0 { unsafe { let _ = PostMessageW(Some(h(j)), SAIR, WPARAM(0), LPARAM(0)); } } }
/// Pede a todos que anunciem de novo, como quando o Explorer reinicia.
fn pedir() { unsafe { let _ = SendNotifyMessageW(HWND_BROADCAST, REFEITA.load(SeqCst), WPARAM(NOSSO), LPARAM(0)); } }
pub fn pedir_a(j: isize) { unsafe { let _ = PostMessageW(Some(h(j)), REFEITA.load(SeqCst), WPARAM(NOSSO), LPARAM(0)); } }
/// Os programas falam com a primeira janela da classe, entao ela precisa ser a nossa. Diz se tinha perdido o lugar.
fn na_ponta() -> bool {
    let j = JANELA.load(SeqCst);
    unsafe { if j == 0 || FindWindowW(CLASSE, None).is_ok_and(|p| p.0 as isize == j) { return false; } let _ = SetWindowPos(h(j), Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE); }
    true
}
/// Roda com a bandeja do Windows na frente: os pedidos de lugar na tela deste processo se perderiam pela nossa.
pub fn de_lado<T>(f: impl FnOnce() -> T) -> T {
    let _v = VEZ.lock().unwrap();
    let (j, r) = (JANELA.load(SeqCst), REAL.load(SeqCst));
    let sai = j != 0 && r != 0 && unsafe { IsWindow(Some(h(r))).as_bool() };
    if sai { unsafe { let _ = SetWindowPos(h(j), Some(h(r)), 0, 0, 0, 0, SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE); } }
    let x = f();
    // Algum programa pode ter falado so com a outra.
    if sai && na_ponta() { PERDEU.store(true, SeqCst); }
    x
}
/// A do Windows, e nao a de outra barra: o MacBar separado tambem poe uma.
fn achar_real() -> isize { de_cima().into_iter().find(|n| crate::files::alheias::classe(*n) == "Shell_TrayWnd" && dono(*n) == "explorer.exe").unwrap_or(0) }
/// O Explorer fechou: ninguem mais responde aos anuncios alem de nos.
pub fn sem_real() { REAL.store(0, SeqCst); }
fn repassar(m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let mut r = REAL.load(SeqCst);
        if r == 0 || !IsWindow(Some(h(r))).as_bool() { r = achar_real(); REAL.store(r, SeqCst); }
        let mut o = 0;
        if r != 0 && SendMessageTimeoutW(h(r), m, w, l, SMTO_ABORTIFHUNG, 3000, Some(&mut o)).0 != 0 { LRESULT(o as isize) } else { LRESULT(0) }
    }
}
unsafe extern "system" fn mensagens(j: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if m == SAIR { let _ = DestroyWindow(j); return LRESULT(0); }
        if m == WM_DESTROY { PostQuitMessage(0); return LRESULT(0); }
        if m == WM_COPYDATA && l.0 != 0 {
            let c = &*(l.0 as *const COPYDATASTRUCT);
            let b = if c.lpData.is_null() { &[][..] } else { std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize) };
            if c.dwData == 3 { if let Some(r) = onde(b) { return LRESULT(r); } }
            let sem = crate::sozinho::so() && REAL.load(SeqCst) == 0;
            let r = if sem { LRESULT(match c.dwData { 0 => crate::sozinho::pedido_de_fora(b), 1 => 1, _ => 0 }) } else { repassar(m, w, l) };
            if sem && c.dwData == 1 { if let Some(b) = Balao::ler(b) { super::entregar(Box::new(move || super::topo::balao(b))); } }
            if c.dwData == 1 { if let Some(a) = ler(b, r.0 != 0, |i| crate::task::icones::de_hicon(HICON(i as *mut _)).map(|i| super::icones::pronto(crate::task::icones::LADO as u32, i.pontos.clone()))) {
                let novo = a.o_que == POR;
                super::entregar(Box::new(move || super::topo::chegou_sinal(a)));
                // O Windows recusa o anuncio repetido de um icone que ja tem, e o programa desistiria no meio do caminho.
                if novo { return LRESULT(1); }
            } }
            return r;
        }
        if m == WM_COMMAND || (WM_USER..0xC000).contains(&m) { return repassar(m, w, l); }
        DefWindowProcW(j, m, w, l)
    }
}
fn par(a: i32, b: i32) -> isize { ((a & 0xFFFF) | (b << 16)) as isize }
/// O programa pergunta onde esta o icone, para abrir o painel dele ali: vale o ultimo clicado.
fn onde(b: &[u8]) -> Option<isize> {
    if b.len() < 40 { return None; }
    let g = CLICADO.lock().unwrap();
    let c = g.as_ref()?;
    let m = marca(b, 24);
    if if m != 0 { m != c.marca } else { u(b, 16) as i32 as isize != c.janela || u(b, 20) != c.id } { return None; }
    match u(b, 4) { 1 => Some(par(c.onde.left, c.onde.top)), 2 => Some(par(c.onde.right, c.onde.bottom)), _ => None }
}
/// Entrega o clique ao programa, como a bandeja do Windows faria.
pub fn clicar(s: &Sinal, onde: RECT, recados: &[u32]) {
    *CLICADO.lock().unwrap() = Some(Clicado { janela: s.janela, id: s.id, marca: s.marca, onde });
    dizer(s, recados);
}
/// Um recado da bandeja, no formato que o programa pediu.
pub fn dizer(s: &Sinal, recados: &[u32]) {
    unsafe {
        let mut p = 0;
        GetWindowThreadProcessId(h(s.janela), Some(&mut p));
        // Sem isso o menu do programa nao fecha ao clicar fora.
        let _ = AllowSetForegroundWindow(p);
        let mut c = POINT::default();
        let _ = GetCursorPos(&mut c);
        for r in recados { let (w, l) = if s.versao >= 4 { (par(c.x, c.y) as usize, par(*r as i32, s.id as i32)) } else { (s.id as usize, *r as isize) }; let _ = PostMessageW(Some(h(s.janela)), s.chama, WPARAM(w), LPARAM(l)); }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    fn anuncio(o_que: u32, com: u32, janela: u32, id: u32, dica: &str) -> Vec<u8> {
        let mut b = vec![0u8; 968];
        let mut p = |n: usize, v: u32| b[n..n + 4].copy_from_slice(&v.to_le_bytes());
        p(4, o_que); p(12, janela); p(16, id); p(20, com); p(24, 0x8001); p(28, 77); p(808, 4);
        for (i, c) in dica.encode_utf16().enumerate() { b[32 + i * 2..34 + i * 2].copy_from_slice(&c.to_le_bytes()); }
        b
    }
    fn fig(_: isize) -> Option<Arc<Icone>> { Some(super::super::icones::pronto(1, vec![0; 4])) }
    fn exe(j: isize) -> String { format!("p{j}.exe") }
    #[test] fn le_e_aplica_os_anuncios() {
        let mut v = vec![];
        let a = ler(&anuncio(POR, 7, 5, 9, "Olá"), true, fig).unwrap();
        assert!((a.janela, a.id, a.chama, a.dica.as_str()) == (5, 9, 0x8001, "Olá"));
        assert!(aplicar(&mut v, a, exe) && v[0].aparece() && v[0].chave == "p5.exe");
        // O mesmo programa com um segundo icone, e a versao, que nao cria nada.
        assert!(aplicar(&mut v, ler(&anuncio(POR, 7, 5, 10, "b"), true, fig).unwrap(), exe) && v[1].chave == "p5.exe|2");
        assert!(!aplicar(&mut v, ler(&anuncio(VERSAO, 0, 5, 10, ""), true, fig).unwrap(), exe) && v[1].versao == 4);
        assert!(!aplicar(&mut v, ler(&anuncio(VERSAO, 0, 8, 1, ""), true, fig).unwrap(), exe) && v.len() == 2);
        assert!(aplicar(&mut v, ler(&anuncio(MUDAR, 4, 5, 9, "novo"), true, fig).unwrap(), exe) && v[0].dica == "novo" && v[0].aparece());
        assert!(ler(&anuncio(MUDAR, 4, 5, 9, "x"), false, fig).is_none() && ler(&[0; 40], true, fig).is_none() && ler(&anuncio(3, 0, 5, 9, ""), true, fig).is_none());
        assert!(aplicar(&mut v, ler(&anuncio(TIRAR, 0, 5, 9, ""), true, fig).unwrap(), exe) && v.len() == 1);
    }
    #[test] fn le_o_balao() {
        let mut b = anuncio(MUDAR, COM_BALAO, 5, 9, "");
        let mut p = |n: usize, t: &str| for (i, c) in t.encode_utf16().enumerate() { b[n + i * 2..n + 2 + i * 2].copy_from_slice(&c.to_le_bytes()); };
        p(296, "Atualização pronta"); p(812, "Programa");
        b[940] = 2;
        let q = Balao::ler(&b).unwrap();
        assert_eq!((q.titulo.as_str(), q.texto.as_str(), q.tipo, q.janela), ("Programa", "Atualização pronta", 2, 5));
        let mut v = vec![];
        aplicar(&mut v, ler(&anuncio(POR, 7, 5, 9, ""), true, fig).unwrap(), exe);
        assert!(q.dono(&v).is_some() && Balao { id: 8, ..q }.dono(&v).is_none());
        assert!(Balao::ler(&anuncio(MUDAR, COM_BALAO, 5, 9, "")).is_none() && Balao::ler(&anuncio(MUDAR, 7, 5, 9, "x")).is_none());
    }
    #[test] fn marcas_e_os_do_windows() {
        let mut b = anuncio(POR, 7 | COM_MARCA, 5, 1, "");
        b[944..960].copy_from_slice(&[0x73, 0xae, 0x20, 0x78, 0xe3, 0x23, 0x29, 0x42, 0x82, 0xc1, 0xe4, 0x1c, 0xb6, 0x7d, 0x5b, 0x9c]);
        assert_eq!(guid(marca(&b, 944)), "7820ae73-23e3-4229-82c1-e41cb67d5b9c");
        assert!(ler(&b, true, fig).is_none());
    }
    #[test] fn arruma_atravessa_e_troca() {
        let mut v = vec![];
        for j in 1..=4 { aplicar(&mut v, ler(&anuncio(POR, 7, j, 1, ""), true, fig).unwrap(), exe); }
        let mut e = Estante { ordem: vec!["p3.exe".into(), "fechado.exe".into(), "p1.exe".into()], ficam: vec!["p1.exe".into()] };
        assert_eq!(e.arrumar(&v), (vec![2, 1, 3], vec![0]));
        e.lembrar(&v);
        assert_eq!(e.ordem, ["p3.exe", "fechado.exe", "p1.exe", "p2.exe", "p4.exe"]);
        e.atravessar("p4.exe", true); assert_eq!(e.arrumar(&v), (vec![2, 1], vec![3, 0]));
        e.por("p3.exe", "p2.exe", true); assert_eq!(e.arrumar(&v).0, [1, 2]);
        e.atravessar("p4.exe", false); assert_eq!(e.arrumar(&v), (vec![1, 2, 3], vec![0]));
    }
    #[test] fn so_responde_pelo_clicado() {
        *CLICADO.lock().unwrap() = Some(Clicado { janela: 5, id: 9, marca: 0, onde: RECT { left: 10, top: 2, right: 30, bottom: 26 } });
        let q = |o: u32, j: u32| { let mut b = vec![0u8; 40]; b[4..8].copy_from_slice(&o.to_le_bytes()); b[16..20].copy_from_slice(&j.to_le_bytes()); b[20..24].copy_from_slice(&9u32.to_le_bytes()); onde(&b) };
        assert_eq!((q(1, 5), q(2, 5), q(1, 6), q(7, 5)), (Some(2 << 16 | 10), Some(26 << 16 | 30), None, None));
    }
}
