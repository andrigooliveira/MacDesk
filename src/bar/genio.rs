//! As janelas saem do icone da dock ao abrir e escorrem de volta para ele ao minimizar e fechar.
//! Enquanto a imagem voa, a janela de verdade fica invisivel, o que tambem encobre a animacao do Windows.
//! Roda numa linha propria, para a dock ocupada nao engasgar o movimento.
use super::{ajustes, dock, genio_placa as placa, previas, programas};
use crate::files::alheias::{classe, h, viva};
use crate::snap::grafica::{Grafica, Olho};
use crate::snap::peca::Jan;
use crate::snap::tomada::{Monitor, alt, cruzar, larg, monitores, mouse, tem};
use crate::tela;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::time::{Duration, Instant};
use windows::Graphics::Capture::Direct3D11CaptureFrame;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{GUID, IUnknown, Interface, Result, w};

// ---- O desenho ----

/// A imagem de uma janela, em BGRA.
pub struct Foto { pub w: usize, pub h: usize, pub p: Vec<u8> }
/// Desenha a lampada do Mac linha a linha: cada linha da tela e uma linha da janela apertada para os lados.
pub struct Pintor { foto: Foto, /** Com metade da largura, um quarto... para o gargalo nao serrilhar. */ metades: Vec<(usize, Vec<u8>)> }
fn suave(t: f64) -> f64 { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// Reparte as linhas entre algumas linhas de execucao.
fn repartir(p: &mut [u8], passo: usize, f: impl Fn(usize, &mut [u8]) + Sync) {
    let n = std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, 4);
    let faixa = (p.len() / passo.max(1)).div_ceil(n).max(48);
    let f = &f;
    std::thread::scope(|e| for (i, v) in p.chunks_mut(faixa * passo).enumerate() { e.spawn(move || for (y, l) in v.chunks_mut(passo).enumerate() { f(i * faixa + y, l); }); });
}
fn misturar(a: u32, b: u32, f: u32) -> u32 { let g = 256 - f; ((a & 0xFF00FF) * g + (b & 0xFF00FF) * f >> 8 & 0xFF00FF) | ((a >> 8 & 0xFF00FF) * g + (b >> 8 & 0xFF00FF) * f & 0xFF00FF00) }
const CURVA: f64 = 0.45; const PUXA: f64 = 0.22;
fn conta(t: f64, onde: RECT, de: RECT, para: POINT, gola: f64, largura: usize) -> placa::Conta {
    let (curva, desliza) = (suave(t / CURVA), suave((t - PUXA) / (1.0 - PUXA)));
    let (dt, db, y) = (de.top as f64, de.bottom as f64, para.y as f64);
    placa::Conta { topo: (dt + (y - dt) * desliza) as f32, base: (db + (y - db) * curva) as f32, dt: dt as f32, vao: (y - dt).max(1.0) as f32, dl: de.left as f32, dr: de.right as f32, x: para.x as f32, gola: gola as f32, curva: curva as f32, ox: onde.left as f32, oy: onde.top as f32, largura: largura as f32 }
}
impl Pintor {
    pub fn novo(foto: Foto) -> Pintor { Pintor { foto, metades: vec![] } }
    fn preparar(&mut self, estreito: f64) {
        if !self.metades.is_empty() { return; }
        let mut w = self.foto.w;
        while (w / 2) as f64 >= estreito.max(8.0) {
            let m = w / 2;
            let mut p = vec![0u8; m * 4 * self.foto.h];
            let de = self.metades.last().map_or(&self.foto.p, |x| &x.1);
            repartir(&mut p, m * 4, |y, l| { let s = &de[y * w * 4..][..m * 8]; for (d, s) in l.chunks_exact_mut(4).zip(s.chunks_exact(8)) { for c in 0..4 { d[c] = ((s[c] as u16 + s[c + 4] as u16 + 1) >> 1) as u8; } } });
            self.metades.push((m, p));
            w = m;
        }
    }
    /// `t` vai de 0, a janela inteira, a 1, dentro do icone. Primeiro as laterais se curvam e a base estica ate o icone; depois a janela
    /// escorre pelo funil, que fica parado no lugar. `onde`: o pedaco da tela que `p` cobre.
    pub fn pintar(&mut self, t: f64, p: &mut [u8], onde: RECT, de: RECT, para: POINT, gola: f64) {
        if t > 0.0 { self.preparar(gola); }
        let (curva, desliza) = (suave(t / CURVA), suave((t - PUXA) / (1.0 - PUXA)));
        let (dt, db, dl, dr, x, y) = (de.top as f64, de.bottom as f64, de.left as f64, de.right as f64, para.x as f64, para.y as f64);
        let (topo, base) = (dt + (y - dt) * desliza, db + (y - db) * curva);
        let vao = (y - dt).max(1.0);
        let eu = &*self;
        repartir(p, larg(onde) as usize * 4, |i, l| {
            let em = onde.top as f64 + i as f64 + 0.5;
            if em < topo || em >= base { return l.fill(0); }
            let aperto = suave((em - dt) / vao) * curva;
            let e = dl + (x - gola / 2.0 - dl) * aperto - onde.left as f64;
            let d = dr + (x + gola / 2.0 - dr) * aperto - onde.left as f64;
            eu.linha(l, e, d, (em - topo) / (base - topo) * eu.foto.h as f64 - 0.5);
        });
    }
    fn linha(&self, l: &mut [u8], e: f64, d: f64, y: f64) {
        let (a, b) = (e.floor().max(0.0) as usize, (d.ceil().max(0.0) as usize).min(l.len() / 4));
        if d - e < 0.5 || b <= a { return l.fill(0); }
        l[..a * 4].fill(0); l[b * 4..].fill(0);
        let (w, p) = self.metades.iter().take_while(|m| m.0 as f64 >= d - e).last().map_or((self.foto.w, &self.foto.p), |m| (m.0, &m.1));
        let y = y.clamp(0.0, self.foto.h as f64 - 1.0);
        let c = (y as usize).min(self.foto.h.saturating_sub(2));
        let desce = ((y - c as f64) * 256.0).round() as u32;
        let cima = &p[c * w * 4..][..w * 4];
        let baixo = if self.foto.h > 1 { &p[(c + 1) * w * 4..][..w * 4] } else { cima };
        let passo = w as f64 / (d - e);
        if passo == 1.0 && desce == 0 && e == a as f64 && b - a <= w { l[a * 4..b * 4].copy_from_slice(&cima[..(b - a) * 4]); return; }
        let em = |v: &[u8], i: usize| u32::from_le_bytes(v[i * 4..i * 4 + 4].try_into().unwrap());
        let (mut q, anda, fim) = ((((a as f64 + 0.5 - e) * passo - 0.5) * 65536.0) as i64, (passo * 65536.0) as i64, ((w - 1) as i64) << 16);
        for s in l[a * 4..b * 4].chunks_exact_mut(4) {
            let x = q.clamp(0, fim);
            let i = ((x >> 16) as usize).min(w.saturating_sub(2));
            let lado = ((x - ((i as i64) << 16)) >> 8) as u32;
            let j = (i + 1).min(w - 1);
            s.copy_from_slice(&misturar(misturar(em(cima, i), em(baixo, i), desce), misturar(em(cima, j), em(baixo, j), desce), lado).to_le_bytes());
            q += anda;
        }
        // O ponto da ponta entra so em parte, para a curva nao ficar em degraus.
        for (i, f) in [(a, 1.0 - (e - e.floor())), (b - 1, 1.0 - (d.ceil() - d))] { if f < 1.0 { for c in &mut l[i * 4..i * 4 + 4] { *c = (*c as f64 * f) as u8; } } }
    }
}

// ---- As janelas da animacao ----

/// Uma janela que ninguem clica. Vive na linha da animacao.
fn janela(estilo: WINDOW_EX_STYLE) -> Result<isize> {
    unsafe extern "system" fn padrao(j: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe { DefWindowProcW(j, m, w, l) } }
    unsafe {
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(padrao), lpszClassName: w!("MacBar.Genio"), ..Default::default() });
        let j = CreateWindowExW(WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | estilo, w!("MacBar.Genio"), w!("MacBar Genio"), WS_POPUP, 0, 0, 1, 1, None, None, None, None)?;
        let _ = DwmExtendFrameIntoClientArea(j, &windows::Win32::UI::Controls::MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 });
        sem_efeito(j.0 as isize, true);
        Ok(j.0 as isize)
    }
}
/// Tira ou devolve as animacoes que o proprio Windows faz com a janela.
fn sem_efeito(n: isize, sim: bool) { let v = windows::core::BOOL::from(sim); unsafe { let _ = DwmSetWindowAttribute(h(n), DWMWA_TRANSITIONS_FORCEDISABLED, &v as *const _ as *const _, 4); } }
/// `atras`: a janela atras da qual ficar; zero para ficar na frente de tudo.
fn colocar(j: isize, r: RECT, atras: isize) {
    unsafe {
        let _ = SetWindowPos(h(j), Some(HWND_TOPMOST), r.left, r.top, larg(r), alt(r), SWP_NOACTIVATE | SWP_SHOWWINDOW);
        if atras != 0 { let _ = SetWindowPos(h(j), Some(h(atras)), r.left, r.top, larg(r), alt(r), SWP_NOACTIVATE); }
    }
}
/// Mostra na hora a ultima imagem que o Windows tem de uma janela, mesmo minimizada.
struct Espelho { j: isize, e: isize }
impl Drop for Espelho { fn drop(&mut self) { if self.e != 0 { previas::soltar(self.e); } unsafe { let _ = DestroyWindow(h(self.j)); } } }
impl Espelho {
    fn novo(n: isize, r: RECT, atras: isize) -> Option<Espelho> {
        let mut e = Espelho { j: janela(WINDOW_EX_STYLE(0)).ok()?, e: 0 };
        e.e = previas::espelhar(Jan(e.j), n)?.0;
        previas::situar(e.e, RECT { left: 0, top: 0, right: larg(r), bottom: alt(r) }, None, 255);
        colocar(e.j, r, atras);
        Some(e)
    }
}
/// Para onde ir: o ponto, a largura do icone, e a janela atras da qual passar.
#[derive(Clone, Copy)]
pub struct Alvo { pub em: POINT, pub w: f64, pub atras: isize }
/// A janela transparente onde a imagem de outra aparece parada ou escorre para a dock.
/// Sem a placa, quem pinta e o processador.
enum Meio { Placa(placa::Quadro), Mao { dc: HDC, bmp: HBITMAP, antes: HGDIOBJ, p: *mut u8 } }
struct Folha { j: isize, meio: Meio, onde: RECT, de: RECT, alvo: Alvo, pintor: Pintor }
impl Drop for Folha { fn drop(&mut self) { unsafe { let _ = DestroyWindow(h(self.j)); if let Meio::Mao { dc, bmp, antes, .. } = self.meio { SelectObject(dc, antes); let _ = DeleteObject(bmp.into()); let _ = DeleteDC(dc); } } } }
impl Folha {
    fn nova(foto: Foto, de: RECT, alvo: Alvo) -> Result<Folha> { Folha::por(foto, de, alvo, true) }
    fn por(foto: Foto, de: RECT, alvo: Alvo, na_placa: bool) -> Result<Folha> {
        let g = alvo.w as i32;
        let onde = RECT { left: de.left.min(alvo.em.x - g), top: de.top, right: de.right.max(alvo.em.x + g), bottom: de.bottom.max(alvo.em.y) };
        unsafe {
            if na_placa && let Ok(j) = janela(WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP) {
                let _ = SetLayeredWindowAttributes(h(j), COLORREF(0), 255, LWA_ALPHA);
                match placa::Quadro::novo(j, larg(onde) as u32, alt(onde) as u32, foto.w as u32, foto.h as u32, &foto.p) { Ok(q) => return Ok(Folha { j, meio: Meio::Placa(q), onde, de, alvo, pintor: Pintor::novo(foto) }), Err(_) => { placa::esfriar(true); let _ = DestroyWindow(h(j)); } }
            }
            let j = janela(WS_EX_LAYERED)?;
            let dc = CreateCompatibleDC(None);
            let Some((bmp, p)) = tela::quadro(dc, larg(onde), alt(onde)) else { let _ = DeleteDC(dc); let _ = DestroyWindow(h(j)); return Err(E_OUTOFMEMORY.into()) };
            let antes = SelectObject(dc, bmp.into());
            Ok(Folha { j, meio: Meio::Mao { dc, bmp, antes, p }, onde, de, alvo, pintor: Pintor::novo(foto) })
        }
    }
    fn pintar(&mut self, t: f64) {
        let (w, a) = (larg(self.onde), alt(self.onde));
        let (dc, p) = match &self.meio { Meio::Placa(q) => { if q.pintar(&conta(t, self.onde, self.de, self.alvo.em, self.alvo.w, self.pintor.foto.w)).is_err() { placa::esfriar(true); } return; } Meio::Mao { dc, p, .. } => (*dc, *p) };
        // A tela de pintura e deste tamanho e so esta linha a usa.
        let p = unsafe { std::slice::from_raw_parts_mut(p, w as usize * a as usize * 4) };
        self.pintor.pintar(t, p, self.onde, self.de, self.alvo.em, self.alvo.w);
        unsafe { let _ = UpdateLayeredWindow(h(self.j), None, Some(&POINT { x: self.onde.left, y: self.onde.top }), Some(&SIZE { cx: w, cy: a }), Some(dc), Some(&POINT::default()), COLORREF(0), Some(&BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() }), ULW_ALPHA); }
    }
    /// Parada logo abaixo da janela de verdade: quando ela sumir, nada muda na tela.
    fn sob(&mut self, n: isize) { self.pintar(0.0); let r = self.onde; unsafe { let _ = SetWindowPos(h(self.j), Some(h(n)), r.left, r.top, larg(r), alt(r), SWP_NOACTIVATE | SWP_SHOWWINDOW); } }
    fn largar(&mut self) -> Foto { unsafe { let _ = ShowWindow(h(self.j), SW_HIDE); } std::mem::replace(&mut self.pintor.foto, Foto { w: 0, h: 0, p: vec![] }) }
}

/// Comprimida, para esperar guardada: uma janela cheia cai de uns 8 MB para perto de 1.
struct Pacote { w: usize, h: usize, p: Vec<u8> }
const XPRESS: u32 = 3;
windows_core::link!("cabinet.dll" "system" fn CreateCompressor(a: u32, r: *const core::ffi::c_void, h: *mut isize) -> i32);
windows_core::link!("cabinet.dll" "system" fn Compress(h: isize, d: *const u8, n: usize, p: *mut u8, max: usize, fim: *mut usize) -> i32);
windows_core::link!("cabinet.dll" "system" fn CloseCompressor(h: isize) -> i32);
windows_core::link!("cabinet.dll" "system" fn CreateDecompressor(a: u32, r: *const core::ffi::c_void, h: *mut isize) -> i32);
windows_core::link!("cabinet.dll" "system" fn Decompress(h: isize, d: *const u8, n: usize, p: *mut u8, max: usize, fim: *mut usize) -> i32);
windows_core::link!("cabinet.dll" "system" fn CloseDecompressor(h: isize) -> i32);
impl Pacote {
    fn novo(f: &Foto) -> Option<Pacote> {
        unsafe {
            let (mut c, mut n) = (0, 0);
            if CreateCompressor(XPRESS, std::ptr::null(), &mut c) == 0 { return None; }
            let mut p = vec![0u8; f.p.len() + f.p.len() / 8 + 4096];
            let ok = Compress(c, f.p.as_ptr(), f.p.len(), p.as_mut_ptr(), p.len(), &mut n) != 0;
            CloseCompressor(c);
            p.truncate(n); p.shrink_to_fit();
            ok.then_some(Pacote { w: f.w, h: f.h, p })
        }
    }
    fn abrir(&self) -> Option<Foto> {
        unsafe {
            let (mut c, mut n) = (0, 0);
            if CreateDecompressor(XPRESS, std::ptr::null(), &mut c) == 0 { return None; }
            let mut p = vec![0u8; self.w * self.h * 4];
            let ok = Decompress(c, self.p.as_ptr(), self.p.len(), p.as_mut_ptr(), p.len(), &mut n) != 0 && n == p.len();
            CloseDecompressor(c);
            ok.then_some(Foto { w: self.w, h: self.h, p })
        }
    }
}

// ---- Deixar invisivel ----

/// As janelas invisiveis por nossa conta, e quantas vezes o Windows desfez. Se o programa cair no meio, o arquivo diz quais devolver.
static ESCONDIDAS: Mutex<Option<HashMap<isize, u32>>> = Mutex::new(None);
fn escondidas<T>(f: impl FnOnce(&mut HashMap<isize, u32>) -> T) -> T { f(ESCONDIDAS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default()) }
fn arquivo() -> std::path::PathBuf { ajustes::pasta().join("escondidas.state") }
fn anotar() { escondidas(|e| if e.is_empty() { let _ = std::fs::remove_file(arquivo()); } else { let _ = std::fs::write(arquivo(), e.keys().map(|n| n.to_string()).collect::<Vec<_>>().join("\n")); }) }
/// Invisivel so por causa da animacao: para o resto, e uma janela aberta.
pub fn esconde(n: isize) -> bool { escondidas(|e| e.contains_key(&n)) }
thread_local! { static CASCO: RefCell<Option<IServiceProvider>> = const { RefCell::new(None) }; }
/// Deixa a janela de outro programa invisivel sem tirar o foco nem mudar o estado dela; a imagem continua disponivel.
/// Quem faz e o Explorer. Sem ele, voltar usa `Tipo::Subir`, e abrir fica com a animacao do Windows.
fn encapotar(n: isize, sim: bool) -> bool {
    const COLECAO: GUID = GUID::from_u128(0x1841C6D7_4F9D_42C0_AF41_8747538F10E5);
    const VISTA: GUID = GUID::from_u128(0x372E1D3B_38D3_42E4_A15B_8AB2B178F513);
    type Achar = unsafe extern "system" fn(*mut core::ffi::c_void, isize, *mut *mut core::ffi::c_void) -> i32;
    type Por = unsafe extern "system" fn(*mut core::ffi::c_void, u32, i32) -> i32;
    let r = CASCO.with_borrow_mut(|c| -> Result<()> { unsafe {
        if c.is_none() { *c = Some(CoCreateInstance(&GUID::from_u128(0xC2F03A33_21F5_47FA_B4BB_156362A2F239), None, CLSCTX_LOCAL_SERVER)?); }
        let s = c.as_ref().unwrap();
        let mut p = std::ptr::null_mut();
        (s.vtable().QueryService)(s.as_raw(), &COLECAO, &COLECAO, &mut p).ok()?;
        if p.is_null() { return Err(E_FAIL.into()); }
        let v = IUnknown::from_raw(p);
        let mut p = std::ptr::null_mut();
        let achar: Achar = std::mem::transmute(*(*(v.as_raw() as *const *const usize)).add(6));
        windows::core::HRESULT(achar(v.as_raw(), n, &mut p)).ok()?;
        if p.is_null() { return Err(E_FAIL.into()); }
        let v = IUnknown::from_raw(p);
        // Numa versao do Windows com outra interface, esta consulta falha e nada e chamado as cegas.
        let mut p = std::ptr::null_mut();
        v.query(&VISTA, &mut p).ok()?;
        let v = IUnknown::from_raw(p);
        let por: Por = std::mem::transmute(*(*(v.as_raw() as *const *const usize)).add(12));
        windows::core::HRESULT(por(v.as_raw(), 1, if sim { 2 } else { 0 })).ok()
    } });
    // O Explorer pode ter reiniciado.
    if r.is_err() { CASCO.set(None); }
    r.is_ok()
}
fn esconder(n: isize) -> bool {
    if crate::sozinho::so() { return false; }
    if esconde(n) { return true; }
    escondidas(|e| e.insert(n, 0));
    // Antes, para nenhuma queda deixar a janela perdida.
    anotar();
    if encapotar(n, true) {
        // O Explorer comecou a fechar no meio: depois ninguem a revelaria.
        if crate::sozinho::so() { revelar(n); return false; }
        return true;
    }
    escondidas(|e| e.remove(&n));
    anotar();
    false
}
/// Ao registrar uma janela nova, o Windows desfaz o que acabamos de esconder. Se ele insiste, e ele quem manda.
fn esconder_de_novo(n: isize) { if !crate::sozinho::so() && escondidas(|e| e.get_mut(&n).filter(|v| **v < 3).map(|v| *v += 1)).is_some() { encapotar(n, true); } }
fn revelar(n: isize) {
    // Sai da lista antes: o aviso desta mesma troca a esconderia de novo.
    if escondidas(|e| e.remove(&n)).is_none() { return; }
    if viva(n) && !encapotar(n, false) && !encapotar(n, false) && encoberta(n) && crate::sozinho::so() { resgatar(n, false); }
    anotar();
}
/// O Explorer vai fechar, e so ele revela.
pub fn revelar_todas() { if escondidas(|e| !e.is_empty()) { socorro(); anotar(); } }
/// Ficou invisivel e quem a escondeu ja fechou: o Explorer volta so para revela-la, e depois se fecha sozinho.
pub fn resgatar(n: isize, frente: bool) {
    crate::casco::em_outra_linha(move || {
        if !crate::sozinho::abrir_explorer() { return; }
        // A barra dele aparece antes de o resto estar pronto.
        for _ in 0..20 { if !viva(n) || encapotar(n, false) && !encoberta(n) { break; } std::thread::sleep(Duration::from_millis(300)); }
        if frente && viva(n) { crate::files::alheias::na_frente(n); }
    });
}
/// Uma janela comum que o Windows mantem invisivel. As dos apps da loja ficam assim por conta propria.
pub fn presa(chave: &str) -> Option<isize> {
    crate::files::alheias::de_cima().into_iter().find(|n| programas::pode_ser(*n) && encoberta(*n) && !esconde(*n) && !["ApplicationFrameWindow", "Windows.UI.Core.CoreWindow"].contains(&classe(*n).as_str()) && !programas::titulo(*n).is_empty() && programas::chave_guardada(*n).eq_ignore_ascii_case(chave))
}
/// Devolve as que ficaram invisiveis numa queda.
pub fn devolver() { let Ok(t) = std::fs::read_to_string(arquivo()) else { return }; for n in t.lines().filter_map(|l| l.parse().ok()).filter(|n| viva(*n)) { encapotar(n, false); } let _ = std::fs::remove_file(arquivo()); }
/// O programa esta caindo: devolve ja, com um limite de tempo. O que faltar, o arquivo conta na volta.
pub fn socorro() {
    let Some(v) = ESCONDIDAS.try_lock().ok().and_then(|mut e| e.take()).filter(|v| !v.is_empty()) else { return };
    let (tx, rx) = std::sync::mpsc::channel();
    let _ = std::thread::Builder::new().spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } for n in v.into_keys() { encapotar(n, false); } let _ = tx.send(()); });
    let _ = rx.recv_timeout(Duration::from_millis(1500));
}

// ---- A imagem de uma janela ----

/// Guarda sempre o ultimo quadro: com a fila cheia o Windows para de copiar, entao manter uma captura aberta quase nao custa.
struct Guarda { n: isize, quadro: Option<Direct3D11CaptureFrame>, olho: Olho, /** Pode faltar uma mudanca. */ tarde: bool, renovou: bool }
impl Drop for Guarda { fn drop(&mut self) { if let Some(q) = self.quadro.take() { let _ = q.Close(); } } }
impl Guarda {
    fn nova(g: &Grafica, n: isize) -> Result<Guarda> { Ok(Guarda { n, quadro: None, olho: Olho::janela(g, n)?, tarde: false, renovou: false }) }
    /// Fica com o quadro mais novo; verdadeiro se havia um.
    fn olhar(&mut self, g: &Grafica) -> bool {
        let (mut novo, mut mudou) = (false, false);
        while let Some(q) = self.olho.proximo() {
            novo = true;
            // Minimizada, a janela vira so a barrinha de titulo.
            let Some(t) = q.ContentSize().ok().filter(|t| t.Width > 0 && t.Height > 48) else { let _ = q.Close(); continue };
            if let Some(v) = self.quadro.replace(q) { let _ = v.Close(); }
            mudou = true;
            if t != self.olho.tamanho { self.olho.tamanho = t; self.olho.renovar(g); self.renovou = false; }
        }
        // Mudancas feitas com a fila cheia se perdem. Quando a janela sossega, pede um quadro novo, uma vez so.
        if novo { if self.renovou { (self.renovou, self.tarde) = (false, false); } else { self.tarde = true; } } else if self.tarde && !self.renovou { self.olho.renovar(g); self.renovou = true; }
        mudou
    }
    fn ler(&self, g: &Grafica) -> Result<Option<Foto>> {
        let Some(q) = &self.quadro else { return Ok(None) };
        // O conteudo pode ser maior que o quadro, quando ela acabou de crescer.
        let (t, s) = (q.ContentSize()?, q.Surface()?);
        let d = s.Description()?;
        let (w, a) = (t.Width.min(d.Width), t.Height.min(d.Height));
        if w < 1 || a < 1 { return Ok(None); }
        Ok(Some(Foto { w: w as usize, h: a as usize, p: g.ler(&s, w as u32, a as u32)? }))
    }
}

// ---- Os voos ----

const MENOR: i32 = 120; const MAX_VOOS: usize = 4; const MAX_GUARDADAS: usize = 4;
#[derive(Clone, Copy, PartialEq, Debug)]
enum Tipo { Minimizar, Voltar, /** Sem o Explorer: a imagem sobe primeiro, e so no fim a janela deixa de estar minimizada. */ Subir, Abrir, Fechar }
enum Fase { Esconder(Instant), Respirar(Instant), Olhar(Guarda, Option<Espelho>, Instant), Correr { f: Folha, quadros: u32, espelho: Option<Espelho>, desde: Instant }, Mostrar(Folha, Instant), Assentar(#[allow(dead_code)] Folha, Instant) }
struct Voo { n: isize, tipo: Tipo, de: RECT, fase: Fase }
/// Copia pronta, embaixo da janela em uso, esperando que ela minimize ou feche.
struct Pronta { f: Folha, n: isize, de: RECT }
enum Ordem { Aquecer, Minimizar(isize), Subir(isize), Conferir(isize, Instant), Guardada(isize, Pacote), Sair }
static ORDENS: Mutex<VecDeque<Ordem>> = Mutex::new(VecDeque::new());
static LINHA: AtomicU32 = AtomicU32::new(0);
thread_local! { static VISTOS: RefCell<VecDeque<(u32, isize)>> = const { RefCell::new(VecDeque::new()) }; }
#[derive(Default)]
struct Genio { g: Option<Grafica>, voos: Vec<Voo>, quadros: HashMap<isize, RECT>, /** A janela em uso e a anterior, que pode estar fechando. */ seguras: Vec<Guarda>, calmas: HashSet<isize>, pronta: Option<Pronta>, pronta_em: Option<Instant>, pedida: Option<Instant>, trocou: Option<Instant>, guardadas: Vec<(isize, Pacote)>, conferir: Vec<(isize, Instant)>, subir_logo: Vec<(isize, Instant)>, atras: isize, cursor: POINT, folga: bool, falhas: u32, descanso: Option<Instant>, vista: Option<Instant> }

fn ligado() -> bool { ajustes::sim("Genie") }
/// Janela com moldura de programa, e nao aviso, menu ou painel sem borda.
fn moldura(n: isize) -> bool { unsafe { GetWindowLongPtrW(h(n), GWL_STYLE) as u32 & (WS_THICKFRAME.0 | WS_MINIMIZEBOX.0) != 0 } }
fn cabe(r: RECT) -> bool { larg(r) >= MENOR && alt(r) >= MENOR }
/// O monitor em que esta a maior parte.
fn monitor(r: RECT) -> Option<Monitor> { monitores().into_iter().max_by_key(|m| { let c = cruzar(m.area, r); larg(c).max(0) as i64 * alt(c).max(0) as i64 }) }
fn cobre(n: isize) -> bool { let q = programas::quadro(n); monitor(q).is_some_and(|m| q.left <= m.area.left && q.top <= m.area.top && q.right >= m.area.right && q.bottom >= m.area.bottom) }
fn visivel(n: isize) -> bool { unsafe { IsWindowVisible(h(n)).as_bool() } }
fn encoberta(n: isize) -> bool { let mut c = 0u32; unsafe { DwmGetWindowAttribute(h(n), DWMWA_CLOAKED, &mut c as *mut _ as *mut _, 4).is_ok() && c != 0 } }
/// Onde uma minimizada estava, se nao chegamos a ve-la aberta.
fn de_volta(n: isize) -> RECT {
    let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    unsafe { let _ = GetWindowPlacement(h(n), &mut p); }
    let r = p.rcNormalPosition;
    if p.flags.0 & WPF_RESTORETOMAXIMIZED.0 != 0 { monitor(r).map_or(r, |m| m.livre) } else { r }
}
/// O icone na dock do monitor dela; sem dock, o meio da borda de baixo.
fn destino(n: isize, r: RECT) -> Option<Alvo> {
    let m = monitor(r)?;
    let (tx, rx) = std::sync::mpsc::channel();
    super::entregar(Box::new(move || dock::alvo(n, m.area, tx)));
    let a = rx.recv_timeout(Duration::from_millis(200)).ok().filter(|a| a.em.y > r.top);
    Some(a.unwrap_or(Alvo { em: POINT { x: (m.area.left + m.area.right) / 2, y: m.area.bottom }, w: 60.0 * m.k as f64, atras: 0 }))
}
fn dura(t: Tipo) -> f64 { ajustes::num(match t { Tipo::Minimizar => "GenieMinimizeTime", Tipo::Fechar => "GenieCloseTime", _ => "GenieOpenTime" }) as f64 / 1000.0 }
fn daqui(ms: u64) -> Instant { Instant::now() + Duration::from_millis(ms) }

impl Genio {
    fn liga(&self) -> bool { ligado() && self.descanso.is_none_or(|q| Instant::now() >= q) }
    fn placa(&mut self) -> Result<&Grafica> { if self.g.is_none() { self.g = Some(Grafica::leve()?); } Ok(self.g.as_ref().unwrap()) }
    /// Comeca do zero. Se falha sempre, espera antes de tentar de novo, e fica a animacao do Windows.
    fn recomecar(&mut self) { self.falhas += 1; self.seguras.clear(); self.g = None; if self.falhas >= 3 { self.falhas = 0; self.pronta = None; self.guardadas.clear(); self.descanso = Some(daqui(30_000)); } }
    fn voa(&self, n: isize) -> bool { self.voos.iter().any(|v| v.n == n) }

    // ---- Acompanhar as janelas ----

    /// Anota onde as janelas estao e guarda a imagem da que esta em uso: depois de fechada, nao ha mais de onde tirar.
    fn observar(&mut self) {
        self.vista = Some(Instant::now());
        let liga = self.liga();
        if !liga { self.soltar_calmas(); }
        let abertas = programas::abertas();
        for n in &abertas { if programas::minimizada(*n) || self.voa(*n) { continue; } if liga { self.acalmar(*n); } self.quadros.insert(*n, programas::quadro(*n)); }
        self.quadros.retain(|n, _| abertas.contains(n) || viva(*n));
        self.calmas.retain(|n| viva(*n));
        self.guardadas.retain(|g| viva(g.0));
        let f = unsafe { GetForegroundWindow().0 as isize };
        let serve = liga && abertas.contains(&f) && !programas::minimizada(f) && moldura(f);
        // Tela cheia: nada nosso pode custar quadros a um jogo.
        self.folga = !liga || cobre(f);
        if self.folga { self.seguras.clear(); if self.voos.is_empty() { self.g = None; self.pronta = None; } return; }
        if serve && !self.voa(f) && self.segurar(f).is_err() { self.recomecar(); }
        if self.seguras.len() > 1 && self.trocou.is_some_and(|q| q.elapsed().as_millis() > 1500) { self.seguras.truncate(1); }
    }
    fn acalmar(&mut self, n: isize) { if moldura(n) && self.calmas.insert(n) { sem_efeito(n, true); } }
    /// Minimizada, ela volta a ter a animacao do Windows: se outro programa a chamar, surge aos poucos e da tempo de esconde-la.
    fn agitar(&mut self, n: isize) { if self.calmas.remove(&n) { sem_efeito(n, false); } }
    fn soltar_calmas(&mut self) { for n in self.calmas.drain() { sem_efeito(n, false); } }
    fn segurar(&mut self, n: isize) -> Result<()> {
        self.placa()?;
        let g = self.g.as_ref().unwrap();
        if let Some(i) = self.seguras.iter().position(|s| s.n == n) { let mut s = self.seguras.remove(i); s.olhar(g); self.seguras.insert(0, s); return Ok(()); }
        let s = Guarda::nova(g, n)?;
        self.seguras.insert(0, s);
        self.seguras.truncate(2);
        self.trocou = Some(Instant::now());
        Ok(())
    }
    fn visto(&mut self, e: u32, n: isize) {
        if !self.liga() { return; }
        match e {
            EVENT_SYSTEM_FOREGROUND => self.observar(),
            EVENT_SYSTEM_MOVESIZEEND => if self.quadros.contains_key(&n) { self.quadros.insert(n, programas::quadro(n)); },
            EVENT_SYSTEM_MINIMIZESTART => self.comecar(n, Tipo::Minimizar, None),
            EVENT_SYSTEM_MINIMIZEEND => if !self.voos.iter().any(|v| v.n == n && v.tipo == Tipo::Subir) { self.comecar(n, Tipo::Voltar, None) },
            // Uma que so voltou de escondida tambem conta como aberta.
            EVENT_OBJECT_SHOW => if !self.quadros.contains_key(&n) && !self.voa(n) && programas::e_programa(n) && moldura(n) { self.comecar(n, Tipo::Abrir, None); },
            EVENT_OBJECT_UNCLOAKED => esconder_de_novo(n),
            // Foi para outra area, ou voltou de la.
            EVENT_OBJECT_HIDE if super::areas::esconde(n) => {}
            EVENT_OBJECT_DESTROY | EVENT_OBJECT_HIDE => if let Some(r) = self.quadros.remove(&n) { self.comecar(n, Tipo::Fechar, Some(r)); },
            _ => {}
        }
    }

    // ---- Os quatro movimentos ----

    fn comecar(&mut self, n: isize, tipo: Tipo, de: Option<RECT>) {
        // Chamada de volta enquanto escorre: a mesma imagem da meia-volta.
        if tipo == Tipo::Subir && let Some(v) = self.voos.iter_mut().find(|v| v.n == n && v.tipo == Tipo::Minimizar) && let Fase::Correr { desde, quadros, .. } = &mut v.fase && *quadros > 3 {
            let t = (desde.elapsed().as_secs_f64() / dura(Tipo::Minimizar)).min(1.0);
            *desde = Instant::now().checked_sub(Duration::from_secs_f64((1.0 - t) * dura(Tipo::Subir))).unwrap_or_else(Instant::now);
            v.tipo = Tipo::Subir;
            return;
        }
        // Outro movimento da mesma janela: quem a devolve e o novo.
        self.voos.retain(|v| v.n != n);
        if self.voos.len() >= MAX_VOOS { return revelar(n); }
        match self.preparar(n, tipo, de) { Ok(Some(v)) => self.voos.push(v), Ok(None) => revelar(n), Err(_) => { self.recomecar(); revelar(n); } }
    }
    fn preparar(&mut self, n: isize, tipo: Tipo, de: Option<RECT>) -> Result<Option<Voo>> {
        let correr = |f: Folha, espelho| Fase::Correr { f, quadros: 0, espelho, desde: Instant::now() };
        Ok(match tipo {
            Tipo::Minimizar => {
                let de = self.quadros.get(&n).copied().unwrap_or_else(|| de_volta(n));
                if !cabe(de) || !moldura(n) { return Ok(None); }
                if let Some(p) = self.pronta.take_if(|p| p.n == n) { return Ok(Some(Voo { n, tipo, de: p.de, fase: correr(p.f, None) })); }
                // A imagem parada entra antes de tudo: a janela ja sumiu.
                let Some(e) = Espelho::novo(n, de, self.atras) else { return Ok(None) };
                let g = Guarda::nova(self.placa()?, e.j)?;
                Some(Voo { n, tipo, de, fase: Fase::Olhar(g, Some(e), daqui(250)) })
            }
            Tipo::Subir => {
                let (Some(de), Some(i)) = (self.quadros.get(&n).copied().filter(|r| cabe(*r)), self.guardadas.iter().position(|g| g.0 == n)) else { return Ok(None) };
                let p = self.guardadas.remove(i).1;
                let serve = moldura(n) && programas::minimizada(n) && (p.w as i32 - larg(de)).abs() <= 2 && (p.h as i32 - alt(de)).abs() <= 2;
                let (true, Some(foto), Some(a)) = (serve, p.abrir(), destino(n, de)) else { return Ok(None) };
                self.placa()?;
                self.atras = a.atras;
                Some(Voo { n, tipo, de, fase: correr(Folha::nova(foto, de, a)?, None) })
            }
            Tipo::Voltar => {
                let kept = self.guardadas.iter().position(|g| g.0 == n).map(|i| self.guardadas.remove(i).1);
                if !moldura(n) || !esconder(n) { return Ok(None); }
                let de = programas::quadro(n);
                // Voltou de outro tamanho: a imagem guardada nao serve.
                let foto = kept.filter(|p| (p.w as i32 - larg(de)).abs() <= 2 && (p.h as i32 - alt(de)).abs() <= 2).and_then(|p| p.abrir());
                match foto { Some(f) => self.surgir(n, tipo, Some(f))?, None => Some(Voo { n, tipo, de, fase: Fase::Respirar(daqui(20)) }) }
            }
            // O Firefox abre outra janela se a primeira some.
            Tipo::Abrir => { let de = programas::quadro(n); if classe(n) == "MozillaWindowClass" || !cabe(de) || cobre(n) { return Ok(None); } Some(Voo { n, tipo, de, fase: Fase::Esconder(daqui(20)) }) }
            Tipo::Fechar => {
                if viva(n) && visivel(n) { return Ok(None); }
                let s = self.seguras.iter().position(|s| s.n == n).map(|i| self.seguras.remove(i));
                if let Some(p) = self.pronta.take_if(|p| p.n == n) { return Ok(Some(Voo { n, tipo, de: p.de, fase: correr(p.f, None) })); }
                let Some(de) = de.filter(|r| cabe(*r)) else { return Ok(None) };
                // Ja: a dock esta para tirar o icone.
                let (Some(s), Some(a)) = (s, destino(n, de)) else { return Ok(None) };
                let Some(foto) = s.ler(self.placa()?)? else { return Ok(None) };
                self.atras = a.atras;
                Some(Voo { n, tipo, de, fase: correr(Folha::nova(foto, de, a)?, None) })
            }
        })
    }
    /// Sai do icone, com a imagem dada ou a que ela tiver agora.
    fn surgir(&mut self, n: isize, tipo: Tipo, foto: Option<Foto>) -> Result<Option<Voo>> {
        let de = programas::quadro(n);
        if !viva(n) || !cabe(de) || programas::minimizada(n) || cobre(n) { return Ok(None); }
        let Some(f) = foto else { let g = Guarda::nova(self.placa()?, n)?; return Ok(Some(Voo { n, tipo, de, fase: Fase::Olhar(g, None, daqui(250)) })) };
        let Some(a) = destino(n, de) else { return Ok(None) };
        self.atras = a.atras;
        Ok(Some(Voo { n, tipo, de, fase: Fase::Correr { f: Folha::nova(f, de, a)?, quadros: 0, espelho: None, desde: Instant::now() } }))
    }
    /// Um passo de cada voo.
    fn andar(&mut self) {
        for v in std::mem::take(&mut self.voos) {
            let n = v.n;
            match self.passo(v) { Ok(Some(v)) => { self.voos.push(v); self.falhas = 0; } Ok(None) => revelar(n), Err(_) => { self.recomecar(); revelar(n); } }
        }
    }
    fn passo(&mut self, mut v: Voo) -> Result<Option<Voo>> {
        let agora = Instant::now();
        let n = v.n;
        v.fase = match v.fase {
            // O Windows leva um instante para conhecer a janela nova; enquanto isso ela ainda esta surgindo aos poucos.
            Fase::Esconder(ate) => if esconder(n) { Fase::Respirar(daqui(40)) } else if agora >= ate { return Ok(None) } else { Fase::Esconder(ate) },
            // Tempo de ela desenhar o conteudo e a dock criar o icone.
            Fase::Respirar(ate) => if agora < ate { Fase::Respirar(ate) } else { return self.surgir(n, v.tipo, None) },
            Fase::Olhar(mut g, e, ate) => {
                let p = self.placa()?;
                g.olhar(p);
                match g.ler(p)? {
                    Some(f) => { let Some(a) = destino(n, v.de) else { return Ok(None) }; self.atras = a.atras; Fase::Correr { f: Folha::nova(f, v.de, a)?, quadros: 0, espelho: e, desde: agora } }
                    None if agora >= ate => return Ok(None),
                    None => Fase::Olhar(g, e, ate),
                }
            }
            Fase::Correr { mut f, mut quadros, mut espelho, mut desde } => {
                let volta = matches!(v.tipo, Tipo::Voltar | Tipo::Subir | Tipo::Abrir);
                let dura = dura(v.tipo);
                if quadros == 0 { f.pintar(if volta { 1.0 } else { 0.0 }); colocar(f.j, f.onde, f.alvo.atras); desde = Instant::now(); }
                else { let t = (desde.elapsed().as_secs_f64() / dura).min(1.0); f.pintar(if volta { 1.0 - t } else { t }); }
                quadros += 1;
                // Ela ja encobre o que havia embaixo.
                if quadros == 3 { espelho = None; if v.tipo == Tipo::Minimizar { self.agitar(n); } }
                if desde.elapsed().as_secs_f64() < dura { Fase::Correr { f, quadros, espelho, desde } }
                else if volta { self.quadros.insert(n, v.de); self.acalmar(n); revelar(n); if v.tipo == Tipo::Subir { restaurar(n); } Fase::Mostrar(f, daqui(300)) }
                else { if v.tipo == Tipo::Minimizar { let foto = f.largar(); crate::casco::em_outra_linha(move || if let Some(p) = Pacote::novo(&foto) { mandar(Ordem::Guardada(n, p)); }); } return Ok(None) }
            }
            // A imagem so sai com a de verdade ja embaixo: as vezes o Explorer demora a mostra-la.
            Fase::Mostrar(f, ate) => if (encoberta(n) || v.tipo == Tipo::Subir && programas::minimizada(n)) && agora < ate { Fase::Mostrar(f, ate) } else { Fase::Assentar(f, daqui(40)) },
            Fase::Assentar(f, ate) => if agora < ate { Fase::Assentar(f, ate) } else { return Ok(None) },
        };
        Ok(Some(v))
    }

    // ---- Preparar antes ----

    /// O mouse chegou nos botoes da janela, ou vem um atalho: deixa a copia pronta embaixo dela.
    fn vigiar(&mut self) {
        let c = mouse();
        let teclas = unsafe { [VK_MENU, VK_LWIN, VK_RWIN].iter().any(|k| GetAsyncKeyState(k.0 as i32) < 0) };
        let andou = c != std::mem::replace(&mut self.cursor, c);
        let pedida = self.pedida.is_some_and(|q| Instant::now() < q);
        // Com o mouse parado e nada em andamento, nao ha o que conferir.
        if !andou && !teclas && self.pronta.is_none() || pedida { return; }
        let f = unsafe { GetForegroundWindow().0 as isize };
        if let Some(p) = &self.pronta { if !viva(p.n) || programas::minimizada(p.n) || !visivel(p.n) { if self.pronta_em.is_none_or(|q| q.elapsed().as_millis() > 1000) { self.pronta = None; } return; } }
        let nos_botoes = || { let q = programas::quadro(f); let k = monitor(q).map_or(1.0, |m| m.k); tem(RECT { left: q.right - (170.0 * k) as i32, bottom: q.top + (50.0 * k) as i32, ..q }, c.x, c.y) };
        if !(self.liga() && !self.folga && self.quadros.contains_key(&f) && (teclas || nos_botoes())) { self.pronta = None; return; }
        self.deixar_pronta(f);
    }
    fn deixar_pronta(&mut self, n: isize) { if self.por_embaixo(n).is_err() { self.pronta = None; self.recomecar(); } }
    fn por_embaixo(&mut self, n: isize) -> Result<()> {
        if self.voa(n) || programas::minimizada(n) { return Ok(()); }
        let Some(i) = self.seguras.iter().position(|s| s.n == n) else { return Ok(()) };
        let de = programas::quadro(n);
        if self.pronta.as_ref().is_some_and(|p| p.n != n || p.de != de) { self.pronta = None; }
        if self.pronta.is_some() && self.pronta_em.is_some_and(|q| q.elapsed().as_millis() < 250) { return Ok(()); }
        self.pronta_em = Some(Instant::now());
        self.placa()?;
        let g = self.g.as_ref().unwrap();
        if !self.seguras[i].olhar(g) && self.pronta.is_some() || !cabe(de) || cobre(n) { return Ok(()); }
        let Some(f) = self.seguras[i].ler(g)? else { return Ok(()) };
        // De outro tamanho e a de antes de redimensionar.
        if (f.w as i32 - larg(de)).abs() > 2 || (f.h as i32 - alt(de)).abs() > 2 { return Ok(()); }
        let Some(a) = destino(n, de) else { return Ok(()) };
        self.atras = a.atras;
        let mut f = Folha::nova(f, de, a)?;
        f.sob(n);
        self.pronta = Some(Pronta { f, n, de });
        Ok(())
    }
    fn erguer(&mut self, n: isize) {
        let sobe = |s: &Self| s.voos.iter().any(|v| v.n == n && v.tipo == Tipo::Subir);
        if self.liga() && programas::minimizada(n) && !sobe(self) { self.comecar(n, Tipo::Subir, None); }
        if !sobe(self) { restaurar(n); }
    }
    /// Falso para terminar.
    fn atender(&mut self) -> bool {
        while let Some(o) = { let o = ORDENS.lock().unwrap().pop_front(); o } {
            match o {
                Ordem::Sair => return false,
                Ordem::Aquecer => if self.liga() && !self.folga { placa::aquecer(); },
                Ordem::Minimizar(n) => { if self.liga() { self.pedida = Some(daqui(400)); self.deixar_pronta(n); } unsafe { let _ = ShowWindowAsync(h(n), SW_MINIMIZE); } }
                // Pedida no meio do caminho para baixo: espera ela minimizar, ou a ordem de minimizar chega por ultimo.
                Ordem::Subir(n) if !programas::minimizada(n) && self.subir_logo.iter().all(|s| s.0 != n) => self.subir_logo.push((n, daqui(500))),
                Ordem::Subir(n) => self.erguer(n),
                Ordem::Conferir(n, q) => self.conferir.push((n, q)),
                // Se ja voltou, nao serve mais.
                Ordem::Guardada(n, p) => if viva(n) && programas::minimizada(n) { self.guardadas.retain(|g| g.0 != n); if self.guardadas.len() >= MAX_GUARDADAS { self.guardadas.remove(0); } self.guardadas.push((n, p)); },
            }
        }
        true
    }
    fn viver(&mut self) {
        loop {
            // Num jogo em tela cheia, quase parado.
            // Correndo, quem marca o passo e o monitor: aqui, 2 ms viram ate 16 no relogio do Windows.
            let corre = self.voos.iter().any(|v| matches!(v.fase, Fase::Correr { .. }));
            let espera = if corre { 0 } else if !self.voos.is_empty() || !self.subir_logo.is_empty() { 2 } else if !self.liga() || self.folga { 300 } else { 25 };
            let mut m = MSG::default();
            unsafe {
                MsgWaitForMultipleObjects(None, false, espera, QS_ALLINPUT);
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { if m.message == WM_QUIT { return; } let _ = TranslateMessage(&m); DispatchMessageW(&m); }
            }
            if !self.atender() { return; }
            while let Some((e, n)) = VISTOS.with_borrow_mut(|v| v.pop_front()) { self.visto(e, n); }
            // O programa nao quis voltar.
            let agora = Instant::now();
            let vencidas: Vec<isize> = self.conferir.extract_if(.., |c| agora >= c.1).map(|c| c.0).collect();
            for n in vencidas { if !self.voa(n) { revelar(n); } }
            let prontas: Vec<isize> = self.subir_logo.extract_if(.., |s| programas::minimizada(s.0) || agora >= s.1).map(|s| s.0).collect();
            for n in prontas { self.erguer(n); }
            if !corre { if self.vista.is_none_or(|q| q.elapsed().as_millis() > 900) { self.observar(); } if !self.folga { self.vigiar(); } if self.voos.is_empty() && self.pronta.is_none() { placa::esfriar(false); } }
            self.andar();
            // O ritmo e o do monitor.
            if self.voos.iter().any(|v| matches!(v.fase, Fase::Correr { .. })) { placa::ritmo(); }
        }
    }
}

// ---- De fora ----

fn mandar(o: Ordem) { ORDENS.lock().unwrap().push_back(o); let l = LINHA.load(SeqCst); if l != 0 { unsafe { let _ = PostThreadMessageW(l, WM_APP, WPARAM(0), LPARAM(0)); } } }
fn vivo() -> bool { LINHA.load(SeqCst) != 0 }
/// O mouse chegou na dock: um clique pode vir logo.
pub fn aquecer() { if vivo() && ligado() { mandar(Ordem::Aquecer); } }
/// Esconde a janela antes de ela voltar, para nao aparecer inteira por um instante.
pub fn antes_de_voltar(n: isize) { if vivo() && ligado() && moldura(n) && esconder(n) { mandar(Ordem::Conferir(n, daqui(700))); } }
/// Sem o Explorer nao ha como esconder a janela: quem a traz de volta e a animacao, no fim dela. Falso: quem chamou a traz.
pub fn subir(n: isize) -> bool { if !crate::sozinho::so() || !vivo() || !ligado() || !moldura(n) { return false; } mandar(Ordem::Subir(n)); true }
/// De volta ao tamanho de antes e na frente.
fn restaurar(n: isize) { if programas::minimizada(n) { unsafe { let _ = ShowWindowAsync(h(n), SW_RESTORE); } } super::entregar(Box::new(move || crate::files::alheias::na_frente(n))); }
/// Minimiza com a copia ja pronta. Falso: quem chamou minimiza.
pub fn minimizar(n: isize) -> bool { if !vivo() || !ligado() { return false; } mandar(Ordem::Minimizar(n)); true }
/// So no Windows 11: antes dele, o Windows poe uma borda amarela no que e capturado.
fn serve() -> bool {
    windows_core::link!("ntdll.dll" "system" fn RtlGetVersion(v: *mut [u32; 69]) -> i32);
    let mut v = [0u32; 69];
    v[0] = 276;
    unsafe { RtlGetVersion(&mut v); }
    v[3] >= 22000 && windows::Graphics::Capture::GraphicsCaptureSession::IsSupported().unwrap_or(false)
}
unsafe extern "system" fn aviso(_: HWINEVENTHOOK, e: u32, j: HWND, o: i32, f: i32, _: u32, _: u32) { if o == 0 && f == 0 && !j.is_invalid() { VISTOS.with_borrow_mut(|v| v.push_back((e, j.0 as isize))); } }
static VIVE: Mutex<Option<std::thread::JoinHandle<()>>> = Mutex::new(None);
pub fn ligar() {
    let mut v = VIVE.lock().unwrap();
    if v.is_some() || !serve() { return; }
    *v = std::thread::Builder::new().name("bar".into()).spawn(|| unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        devolver();
        LINHA.store(GetCurrentThreadId(), SeqCst);
        // Os das nossas proprias janelas tambem: o MacFiles e o MacView moram aqui.
        let g = [(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND), (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND), (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND), (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE), (EVENT_OBJECT_UNCLOAKED, EVENT_OBJECT_UNCLOAKED)].map(|(a, b)| SetWinEventHook(a, b, None, Some(aviso), 0, 0, WINEVENT_OUTOFCONTEXT));
        let mut q = Genio::default();
        q.viver();
        LINHA.store(0, SeqCst);
        for g in g { let _ = UnhookWinEvent(g); }
        q.voos.clear();
        for n in escondidas(|e| e.keys().copied().collect::<Vec<_>>()) { revelar(n); }
        q.soltar_calmas();
        drop(q);
        placa::esfriar(true);
        CASCO.set(None);
    }).ok();
}
/// Espera ela devolver tudo.
pub fn desligar() { if let Some(l) = VIVE.lock().unwrap().take() { mandar(Ordem::Sair); let ate = daqui(1500); while !l.is_finished() && Instant::now() < ate { std::thread::sleep(Duration::from_millis(10)); } } ORDENS.lock().unwrap().clear(); }

/// Uma janela de mentira no meio do caminho.
pub fn fotos(destino: &str, tom: &str) -> Result<()> {
    let (w, a) = (520usize, 340usize);
    let ponto = |x: usize, y: usize| -> [u8; 4] { if y < 34 { [0x50, 0x46, 0x40, 255] } else if x / 40 % 2 == y / 40 % 2 { [0xF0, 0xE8, 0xE0, 255] } else { [0xD0, 0x90, 0x50, 255] } };
    let foto = || Foto { w, h: a, p: (0..w * a).flat_map(|i| ponto(i % w, i / w)).collect() };
    let (l, c) = (3 * 640, 620);
    crate::tela::foto_bmp(&format!("{destino}\\genio-{tom}.bmp"), l, c, |dc, _, _| unsafe {
        let m = CreateCompatibleDC(Some(dc));
        for (i, t) in [0.2, 0.45, 0.7].into_iter().enumerate() {
            let Some((b, p)) = tela::quadro(m, 640, c) else { continue };
            let antes = SelectObject(m, b.into());
            Pintor::novo(foto()).pintar(t, std::slice::from_raw_parts_mut(p, 640 * c as usize * 4), RECT { left: 0, top: 0, right: 640, bottom: c }, RECT { left: 40, top: 40, right: 560, bottom: 380 }, POINT { x: 430, y: 580 }, 44.0);
            let _ = BitBlt(dc, i as i32 * 640, 0, 640, c, Some(m), 0, 0, SRCCOPY);
            SelectObject(m, antes);
            let _ = DeleteObject(b.into());
        }
        let _ = DeleteDC(m);
    })
}

#[cfg(test)]
mod testes {
    use super::*;
    fn lisa(w: usize, a: usize) -> Foto { Foto { w, h: a, p: (0..w * a).flat_map(|i| [(i % 251) as u8, (i / w % 251) as u8, 90, 255]).collect() } }
    const ONDE: RECT = RECT { left: 0, top: 10, right: 400, bottom: 500 };
    const DE: RECT = RECT { left: 50, top: 10, right: 350, bottom: 210 };
    const PARA: POINT = POINT { x: 300, y: 500 };
    fn quadro(t: f64) -> Vec<u8> { let mut p = vec![7u8; 400 * 490 * 4]; Pintor::novo(lisa(300, 200)).pintar(t, &mut p, ONDE, DE, PARA, 40.0); p }
    fn largura(p: &[u8], y: usize) -> usize { p[y * 1600..][..1600].chunks_exact(4).filter(|c| c[3] > 0).count() }
    #[test] fn no_comeco_e_a_propria_janela() {
        let (p, f) = (quadro(0.0), lisa(300, 200));
        for y in [0, 99, 199] { assert_eq!(p[(y * 400 + 50) * 4..][..1200], f.p[y * 1200..][..1200], "{y}"); assert!(p[y * 1600..][..200].iter().all(|c| *c == 0)); }
        assert!(p[200 * 1600..].iter().all(|c| *c == 0));
    }
    #[test] fn no_fim_sumiu_e_no_meio_e_um_funil() {
        assert!(quadro(1.0).iter().all(|c| *c == 0));
        let p = quadro(0.5);
        let v: Vec<usize> = (0..490).map(|y| largura(&p, y)).filter(|l| *l > 0).collect();
        assert!(v.windows(2).all(|v| v[1] <= v[0] + 2), "so estreita");
        assert!((38..=43).contains(v.last().unwrap()), "{:?}", v.last());
        assert!(p.chunks_exact(4).all(|c| c[..3].iter().all(|x| *x <= c[3])));
    }
    #[test] fn a_guardada_volta_igual() { let f = lisa(640, 400); let p = Pacote::novo(&f).unwrap(); assert!(p.p.len() < f.p.len() / 2); assert!(p.abrir().unwrap().p == f.p); }
    /// A placa e o processador tem de desenhar a mesma coisa.
    #[test] #[ignore] fn a_placa_desenha_igual() {
        for t in [0.0, 0.3, 0.6] {
            let j = janela(WS_EX_NOREDIRECTIONBITMAP).unwrap();
            let f = lisa(300, 200);
            let q = placa::Quadro::novo(j, 400, 490, 300, 200, &f.p).unwrap();
            let (a, b) = (q.ler(&conta(t, ONDE, DE, PARA, 40.0, 300)).unwrap(), quadro(t));
            let longe = a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 24)).count();
            println!("{t}: {longe} pontos diferentes de {}", 400 * 490);
            assert!(longe < 400 * 490 / 50);
            drop(q); unsafe { let _ = DestroyWindow(h(j)); }
        }
    }
    /// Um voo na tela de verdade, com uma imagem de mentira: quantos quadros por segundo.
    #[test] #[ignore] fn ritmo_do_voo() {
        let m = monitores().into_iter().find(|m| m.area.left == 0 && m.area.top == 0).unwrap();
        let de = RECT { bottom: m.area.bottom - 60, top: 28, ..m.area };
        let alvo = Alvo { em: POINT { x: larg(m.area) / 2, y: m.area.bottom - 30 }, w: 44.0, atras: 0 };
        for (na_placa, antes) in [(true, false), (false, true), (false, false), (true, false)] {
            let i = Instant::now();
            let mut f = Folha::por(lisa(larg(de) as usize, alt(de) as usize), de, alvo, na_placa).unwrap();
            f.pintar(0.0); colocar(f.j, f.onde, 0);
            let pronta = i.elapsed();
            let (q, mut n, mut pior, mut u) = (Instant::now(), 0, 0f64, Instant::now());
            while q.elapsed().as_secs_f64() < 0.3 { if antes { unsafe { MsgWaitForMultipleObjects(None, false, 2, QS_ALLINPUT); let _ = DwmFlush(); } } else { placa::ritmo(); } f.pintar(q.elapsed().as_secs_f64() / 0.3); n += 1; pior = pior.max(u.elapsed().as_secs_f64() * 1000.0); u = Instant::now(); }
            println!("como era {antes}, placa {}: {:.0} quadros por segundo, pior intervalo {pior:.1} ms, pronta em {pronta:?}", matches!(f.meio, Meio::Placa(_)), n as f64 / q.elapsed().as_secs_f64());
        }
    }
    /// Uma janela cheia tem de caber folgada num quadro do monitor.
    #[test] #[ignore] fn quanto_custa() { let mut p = vec![0u8; 1920 * 1080 * 4]; let mut q = Pintor::novo(lisa(1920, 1040)); let r = RECT { left: 0, top: 0, right: 1920, bottom: 1080 }; for t in [0.01, 0.3, 0.6] { q.pintar(t, &mut p, r, RECT { bottom: 1040, ..r }, POINT { x: 900, y: 1070 }, 40.0); let i = Instant::now(); q.pintar(t, &mut p, r, RECT { bottom: 1040, ..r }, POINT { x: 900, y: 1070 }, 40.0); println!("{t}: {:?}", i.elapsed()); } }
}
