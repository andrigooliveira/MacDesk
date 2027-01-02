//! A janela do widget: as trocas, o menu e a pergunta que desfaz sozinha uma troca que deu errado.
use crate::idioma::{tr, trf};
use crate::tv::ajustes::{self, Ajustes, Cenario, MAXIMO, tema_claro};
use crate::tv::editor::{self, Editor};
use crate::tv::menu::{self, Icone, item, risco};
use crate::tv::som;
use crate::tela::*;
pub use crate::menu::entregar_desenho;
use crate::tv::telas::{self, Caixa, Registro, TESTE};
use crate::tv::widget;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::SeqCst};
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

pub const BRANCO: Tinta = tinta(0xFFFFFFFF);
/// Os azulejos da familia: monitor, jogo, tudo, filme, musica, trabalho, casa e estrela.
pub const ICONES: [&str; 8] = ["\u{E7F4}", "\u{E7FC}", "\u{E8A9}", "\u{E8B2}", "\u{E8D6}", "\u{E821}", "\u{E80F}", "\u{E734}"];
pub const CORES: [(u32, u32); 7] = [(0xFF3FB2FF, 0xFF0A5CFF), (0xFFA78BFF, 0xFF5A35F0), (0xFF4FE07F, 0xFF06A35A), (0xFFFFD04A, 0xFFFF9500), (0xFFFF7AB8, 0xFFF0246E), (0xFF4FD8EB, 0xFF0079B8), (0xFFA6A6AD, 0xFF6C6C73)];
pub const LOGO: (u32, u32) = (0xFFB58CFF, 0xFF5B2BD6);

pub const PRAZO: u32 = 15;
const FEITO: u32 = WM_APP + 1;
const BANDEJA: u32 = WM_APP + 2;
const PEDIDO: u32 = WM_APP + 3;
const MUDEI: u32 = WM_APP + 4;
const RELOGIO: usize = 1; const RECADO: usize = 2; const ASSENTAR: usize = 3; const BAIXAR: usize = 4;
/// Cada troca tem um numero: o som de uma troca desfeita nao pode chegar depois.
static VEZ: AtomicU32 = AtomicU32::new(0);
static ESTADO: AtomicIsize = AtomicIsize::new(0);
static EM_TROCA: AtomicBool = AtomicBool::new(false);
pub fn em_troca() -> bool { aberto() && EM_TROCA.load(SeqCst) }
type Mudanca = (Vec<Cenario>, widget::Visual, u32);
/// Dos Ajustes, de outra linha: os cenarios e o widget como ficaram. `olhar`: o cenario que acabou de ganhar um atalho.
pub fn receber(c: Vec<Cenario>, v: widget::Visual, olhar: u32) { let p = Box::into_raw(Box::new((c, v, olhar))); unsafe { if PostMessageW(Some(HWND(WIDGET.load(SeqCst) as *mut _)), MUDEI, WPARAM(0), LPARAM(p as isize)).is_err() { drop(Box::from_raw(p)); } } }
/// O Ctrl+Alt+T precisa de dois cenarios que existam.
pub fn acertar_ids(aj: &mut Ajustes, agora: Option<u32>) {
    let existe = |aj: &Ajustes, i| aj.cenarios.iter().any(|c| c.id == i);
    if !existe(aj, aj.atual) { aj.atual = agora.or(aj.cenarios.first().map(|c| c.id)).unwrap_or(0); }
    if !existe(aj, aj.anterior) || aj.anterior == aj.atual { aj.anterior = aj.cenarios.iter().map(|c| c.id).find(|c| *c != aj.atual).unwrap_or(0); }
}

/// O que outra abertura do app, como a do MacBar, pede a que ja esta aberta.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pedido { Mostrar, Ir(u32), Cenarios, Widget }
impl Pedido {
    pub fn de(n: usize, l: isize) -> Pedido { match n { 1 => Pedido::Ir(l as u32), 2 => Pedido::Cenarios, 3 => Pedido::Widget, _ => Pedido::Mostrar } }
    pub fn numero(self) -> (usize, isize) { match self { Pedido::Mostrar => (0, 0), Pedido::Ir(i) => (1, i as isize), Pedido::Cenarios => (2, 0), Pedido::Widget => (3, 0) } }
}
static WIDGET: AtomicIsize = AtomicIsize::new(0);
pub fn aberto() -> bool { WIDGET.load(SeqCst) != 0 }
pub fn fechar() { if aberto() { unsafe { let _ = PostMessageW(Some(HWND(WIDGET.load(SeqCst) as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0)); } } }
/// Onde o widget esta, para a area de trabalho desviar os icones.
pub fn no_lugar() -> Option<RECT> { unsafe { let h = HWND(WIDGET.load(SeqCst) as *mut _); let mut r = RECT::default(); (aberto() && IsWindowVisible(h).as_bool() && GetWindowRect(h, &mut r).is_ok()).then_some(r) } }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Acao { Ir(u32), Alternar, Novo, Editar, Ficar, Voltar }
pub struct Estado {
    h: isize, pub tela: std::rc::Rc<Tela>, vidro: Tela,
    /// Pontos de tela por ponto do desenho.
    k: f32, pub tema: Tema, pub claro: bool, pub aj: Ajustes, pub telas: Vec<telas::Tela>, pub agora: Option<u32>, pub ocupado: Option<u32>,
    /// Troca ainda nao confirmada: os segundos que faltam, e de onde se veio (0: arranjo sem cenario).
    pub pergunta: Option<u32>, antes: Vec<Registro>, veio: u32, som_era: String, pub recado: Option<String>,
    pub sobre: Option<Acao>, segue: bool, erguido: bool, na_mesa: bool, cheia: bool, pego: Option<(i32, i32)>, pub atalho: bool, pub ed: Editor,
}
/// O que a troca devolve para a janela.
struct Fim { id: u32, r: Result<(), String>, volta: bool }

/// Os monitores em miniatura. `acesa` diz a cor de cada um.
pub fn miniatura(caixas: &[Caixa], a: Area) -> Vec<Area> {
    let (x, y) = (caixas.iter().map(|c| c.0).min().unwrap_or(0) as f32, caixas.iter().map(|c| c.1).min().unwrap_or(0) as f32);
    let (w, h) = (caixas.iter().map(|c| c.0 + c.2).max().unwrap_or(1) as f32 - x, caixas.iter().map(|c| c.1 + c.3).max().unwrap_or(1) as f32 - y);
    let k = (a.w / w).min(a.h / h);
    let (ox, oy) = (a.x + (a.w - w * k) / 2.0, a.y + (a.h - h * k) / 2.0);
    caixas.iter().map(|c| area(ox + (c.0 as f32 - x) * k + 1.5, oy + (c.1 as f32 - y) * k + 1.5, c.2 as f32 * k - 3.0, c.3 as f32 * k - 3.0)).collect()
}

impl Estado {
    pub fn novo(aj: Ajustes) -> windows::core::Result<Estado> { Ok(Estado { h: 0, tela: std::rc::Rc::new(Tela::nova(false)?), vidro: Tela::nova(true)?, k: 1.0, claro: tema_claro(), tema: tema(tema_claro()), aj, telas: vec![], agora: None, ocupado: None, pergunta: None, antes: vec![], veio: 0, som_era: String::new(), recado: None, sobre: None, segue: false, erguido: false, na_mesa: false, cheia: false, pego: None, atalho: false, ed: Editor::default() }) }
    pub fn hwnd(&self) -> HWND { HWND(self.h as *mut _) }
    pub fn redesenhar(&self) { unsafe { if self.h != 0 { pintar(self, None); } } self.contar(); }
    /// Os Ajustes abertos seguem o cenario em uso e a troca em andamento.
    fn contar(&self) {
        static ANTES: AtomicU32 = AtomicU32::new(0);
        if self.h == 0 { return; }
        let troca = self.ocupado.is_some() || self.pergunta.is_some();
        EM_TROCA.store(troca, SeqCst);
        let agora = self.agora.unwrap_or(0) << 1 | troca as u32;
        if ANTES.swap(agora, SeqCst) != agora { crate::central::mudou(crate::central::App::Tv); }
    }
    pub fn reler(&mut self) {
        let Ok(t) = telas::telas() else { return };
        self.aj.anotar(&t);
        // No faz de conta, vale o ultimo escolhido.
        self.agora = if TESTE.load(SeqCst) && self.aj.cenario(self.aj.atual).is_some() { Some(self.aj.atual) } else { self.aj.achar_atual(&t).map(|c| c.id) };
        self.telas = t;
        // Mudou por fora, nas Configuracoes: o MacBar precisa saber.
        let agora = self.agora.unwrap_or(0);
        if self.aj.agora != agora { self.aj.agora = agora; if self.h != 0 { self.aj.guardar(); } }
    }
    pub fn avisar(&mut self, t: String) { self.recado = Some(t); unsafe { SetTimer(Some(self.hwnd()), RECADO, 7000, None); colocar(self); } self.redesenhar(); }
    /// Atualiza o arranjo do cenario em uso, se todas as telas dele responderam.
    fn aprender(&mut self, id: Option<u32>, foto: &[Registro]) {
        let Some(c) = id.and_then(|i| self.aj.cenario_mut(i)) else { return };
        if foto.len() != c.telas.len() || !foto.iter().all(|r| c.telas.contains(&r.caminho)) { return; }
        // Se a principal foi mudada nas Configuracoes, o cenario acompanha.
        if !c.principal.is_empty() { if let Some(r) = foto.iter().find(|r| { let a = r.area(); a.0 == 0 && a.1 == 0 }) { c.principal = r.caminho.clone(); } }
        c.arranjo = foto.to_vec();
    }

    pub fn ir(&mut self, id: u32) {
        if self.ocupado.is_some() || self.pergunta.is_some() { return; }
        self.reler();
        let Some(c) = self.aj.cenario(id).cloned() else { return };
        // Principal trocada no editor: mesmo com as mesmas telas, ha o que aplicar.
        if self.agora == Some(id) && c.aprovado { return self.redesenhar(); }
        self.recado = None;
        self.veio = self.agora.unwrap_or(0);
        self.antes = match telas::fotografar() { Ok(f) if !f.is_empty() => f, Ok(_) => return, Err(e) => return self.avisar(e) };
        if self.agora != Some(id) { let f = self.antes.clone(); self.aprender(self.agora, &f); }
        self.som_era = som::atual().unwrap_or_default();
        // O som que o cenario de agora pos nao e o da pessoa: nele nao se guarda nada, e na saida ele e devolvido.
        let posto = self.agora.and_then(|i| self.aj.cenario(i)).is_some_and(|c| !c.som.is_empty() && achar_som(&c.som).as_ref() == Some(&self.som_era));
        if !posto && !self.som_era.is_empty() { self.aj.som_antes = self.som_era.clone(); }
        self.aj.guardar();
        self.ocupado = Some(id);
        self.redesenhar();
        let (aj, antes, alvo, vez) = (self.aj.clone(), self.antes.clone(), self.h, VEZ.fetch_add(1, SeqCst) + 1);
        crate::casa::linha("tv", move || {
            com();
            let r = telas::trocar(&c, &aj, true, c.aprovado).map(|_| ());
            // Pela metade nao fica: volta ao que era.
            if r.is_err() { let _ = telas::restaurar(&antes); }
            let deu = r.is_ok();
            entregar(alvo, Fim { id, r, volta: false });
            if deu { if !c.som.is_empty() { por_som(&c.som, vez); } else if posto { por_som(&aj.som_antes, vez); } }
        });
    }
    fn alternar(&mut self) { self.reler(); let i = if self.agora == Some(self.aj.atual) { self.aj.anterior } else { self.aj.atual }; self.ir(i); }
    fn voltar(&mut self) {
        self.pergunta = None;
        let id = self.veio;
        self.ocupado = Some(id);
        unsafe { let _ = KillTimer(Some(self.hwnd()), RELOGIO); }
        self.redesenhar();
        let (antes, era, alvo, vez) = (self.antes.clone(), self.som_era.clone(), self.h, VEZ.fetch_add(1, SeqCst) + 1);
        crate::casa::linha("tv", move || {
            com();
            let r = telas::restaurar(&antes);
            entregar(alvo, Fim { id, r, volta: true });
            por_som(&era, vez);
        });
    }
    fn ficar(&mut self) {
        self.pergunta = None;
        unsafe { let _ = KillTimer(Some(self.hwnd()), RELOGIO); }
        let id = self.aj.atual;
        if let Some(c) = self.aj.cenario_mut(id) { c.aprovado = true; }
        if let Ok(f) = telas::fotografar() { self.aprender(Some(id), &f); }
        self.aj.guardar();
        // So agora o Windows grava: antes, reiniciar o PC tambem desfazia.
        if let Some(c) = self.aj.cenario(id).cloned() { let aj = self.aj.clone(); crate::casa::linha("tv", move || { let _ = telas::trocar(&c, &aj, true, true); }); }
        unsafe { colocar(self); }
        self.redesenhar();
    }
    fn chegou(&mut self, f: Fim) {
        self.ocupado = None;
        let deu = f.r.is_ok();
        if deu {
            // Vindo de um arranjo sem cenario, o Ctrl+Alt+T continua levando ao ultimo que existia.
            if f.id != 0 && f.id != self.aj.atual { self.aj.anterior = std::mem::replace(&mut self.aj.atual, f.id); }
            self.aj.guardar();
        }
        self.reler();
        match f.r {
            Err(e) => self.avisar(e),
            Ok(()) if !f.volta && self.aj.cenario(f.id).is_some_and(|c| !c.aprovado) => { self.pergunta = Some(PRAZO); unsafe { SetTimer(Some(self.hwnd()), RELOGIO, 1000, None); } }
            Ok(()) => {}
        }
        unsafe { colocar(self); }
        self.redesenhar();
    }
    /// Um cenario novo com as telas ligadas agora.
    pub fn novo_cenario(&mut self) -> Option<u32> {
        if self.aj.cenarios.len() >= MAXIMO { return None; }
        self.reler();
        let id = self.aj.id_novo();
        let telas: Vec<String> = self.telas.iter().filter(|t| t.ativa).map(|t| t.caminho.clone()).collect();
        let n = (1..).map(|n| if n == 1 { "Novo cenário".to_string() } else { format!("Novo cenário {n}") }).find(|n| !self.aj.cenarios.iter().any(|c| c.nome == *n))?;
        let arranjo = telas::fotografar().unwrap_or_default();
        self.aj.cenarios.push(Cenario { id, nome: n, icone: 7, cor: id as usize % CORES.len(), aprovado: arranjo.len() == telas.len() && !telas.is_empty(), telas, arranjo, ..Default::default() });
        self.aj.guardar();
        unsafe { colocar(self); }
        Some(id)
    }
    fn achar(&self, l: LPARAM) -> Option<Acao> {
        let (x, y) = (l.0 as i16 as f32 / self.k, (l.0 >> 16) as i16 as f32 / self.k);
        widget::planta(&self.vidro, self, &self.aj.visual, false).alvos.into_iter().find(|a| a.0.tem(x, y)).map(|a| a.1)
    }
    /// Fica embaixo de todas as janelas, menos quando a pessoa esta na area de trabalho ou precisa responder.
    fn alto(&self) -> bool { self.pergunta.is_some() || self.erguido || self.na_mesa || (self.aj.visual.sempre && !self.cheia) }
    /// Liga os atalhos de cada cenario. Devolve se o do cenario pedido ficou com outro programa.
    pub fn atalhos(&self, olhar: u32) -> bool {
        let mut livre = true;
        for n in 1..=8 {
            unsafe { let _ = UnregisterHotKey(Some(self.hwnd()), 10 + n); }
            let Some(c) = self.aj.cenarios.iter().find(|c| c.tecla == n as u32) else { continue };
            let ok = TESTE.load(SeqCst) || unsafe { RegisterHotKey(Some(self.hwnd()), 10 + n, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_F1.0 as u32 + n as u32 - 1).is_ok() };
            if c.id == olhar { livre = ok; }
        }
        livre
    }
}

fn com() { unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); } }
fn entregar(alvo: isize, f: Fim) {
    let p = Box::into_raw(Box::new(f));
    unsafe { if PostMessageW(Some(HWND(alvo as *mut _)), FEITO, WPARAM(0), LPARAM(p as isize)).is_err() { drop(Box::from_raw(p)); } }
}
fn achar_som(s: &str) -> Option<String> { match s.strip_prefix("tela:") { Some(t) => som::da_tela(t), None => som::saidas().into_iter().find(|x| x.0 == s).map(|x| x.0) } }
/// A saida de uma tela so aparece alguns segundos depois da imagem.
fn por_som(s: &str, vez: u32) {
    for _ in 0..40 {
        if s.is_empty() || VEZ.load(SeqCst) != vez { return; }
        if let Some(id) = achar_som(s) { if som::atual().as_ref() != Some(&id) { som::usar(&id); } return; }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// O estado e um so para as duas janelas, sempre na mesma linha de execucao.
pub unsafe fn da<'a>() -> Option<&'a mut Estado> { unsafe { (ESTADO.load(SeqCst) as *mut Estado).as_mut() } }

pub fn abrir(pedido: Pedido) -> windows::core::Result<()> {
    unsafe {
        let teste = TESTE.load(SeqCst);
        let classe = if teste { w!("MacTV.Teste") } else { w!("MacTV") };
        if let Ok(h) = FindWindowW(classe, None) {
            // Ja aberto: um recado basta.
            let mut dono = 0; GetWindowThreadProcessId(h, Some(&mut dono));
            if dono == std::process::id() { let (w, l) = pedido.numero(); let _ = PostMessageW(Some(h), PEDIDO, WPARAM(w), LPARAM(l)); return Ok(()); }
            // O MacTV antigo, de quando era um app separado: sai, e este entra no lugar.
            let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
            for _ in 0..50 { if !IsWindow(Some(h)).as_bool() { break; } std::thread::sleep(Duration::from_millis(100)); }
            if IsWindow(Some(h)).as_bool() { return Ok(()); }
        }
        let eu = GetModuleHandleW(None)?;
        RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(mensagens), hInstance: eu.into(), hCursor: LoadCursorW(None, IDC_ARROW)?, lpszClassName: classe, ..Default::default() });
        let mut e = Box::new(Estado::novo(Ajustes::abrir())?);
        e.reler();
        if let Some(i) = e.agora { if i != e.aj.atual { e.aj.anterior = std::mem::replace(&mut e.aj.atual, i); } }
        let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED, classe, w!("MacTV"), WS_POPUP, 0, 0, 100, 100, None, None, Some(eu.into()), None)?;
        e.h = h.0 as isize;
        WIDGET.store(e.h, SeqCst);
        // Ctrl+Alt+T vai e volta entre os dois ultimos, mesmo sem ver o widget.
        e.atalho = teste || RegisterHotKey(Some(h), 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 'T' as u32).is_ok();
        e.atalhos(0);
        e.aj.guardar();
        ESTADO.store(Box::into_raw(e) as isize, SeqCst);
        vestir(h);
        bandeja(h, NIM_ADD);
        if let Some(e) = da() { e.na_mesa = na_mesa(GetForegroundWindow()); colocar(e); }
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        if !matches!(pedido, Pedido::Mostrar) { let (w, l) = pedido.numero(); let _ = PostMessageW(Some(h), PEDIDO, WPARAM(w), LPARAM(l)); }
        let gancho = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(frente), 0, 0, WINEVENT_OUTOFCONTEXT);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
        let _ = UnhookWinEvent(gancho);
        Ok(())
    }
}

pub unsafe fn vestir(h: HWND) {
    unsafe {
        let c = tema_claro();
        if let Some(e) = da() { e.tema = tema(c); e.claro = c; }
        let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &windows::core::BOOL::from(!c) as *const _ as *const _, 4);
    }
}
unsafe fn na_mesa(h: HWND) -> bool { unsafe { let mut b = [0u16; 32]; let n = GetClassNameW(h, &mut b) as usize; ["Progman", "WorkerW", "MacDesk.Area"].contains(&String::from_utf16_lossy(&b[..n]).as_str()) } }
/// Um jogo ou video ocupando o monitor todo: nem "sempre a frente" fica por cima.
unsafe fn cheia(h: HWND) -> bool {
    unsafe {
        let (mut r, mut i) = (RECT::default(), MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() });
        let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut i);
        GetWindowRect(h, &mut r).is_ok() && r == i.rcMonitor && !na_mesa(h)
    }
}
/// As janelas do proprio MacTV nao contam como sair da area de trabalho.
unsafe fn do_mactv(h: HWND) -> bool { unsafe { let mut b = [0u16; 32]; let n = GetClassNameW(h, &mut b) as usize; String::from_utf16_lossy(&b[..n]).starts_with("MacTV") } }
/// Win+D cobre as janelas do fundo: na area de trabalho o widget precisa subir.
unsafe extern "system" fn frente(_: HWINEVENTHOOK, _: u32, h: HWND, _: i32, _: i32, _: u32, _: u32) {
    unsafe { let Some(e) = da() else { return }; if do_mactv(h) { return; } e.na_mesa = na_mesa(h); e.cheia = cheia(h); empilhar(e.hwnd()); }
}
pub unsafe fn empilhar(h: HWND) {
    unsafe {
        let alto = da().is_some_and(|e| e.alto());
        let _ = SetWindowPos(h, Some(if alto { HWND_TOPMOST } else { HWND_BOTTOM }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}
unsafe fn trabalho(m: HMONITOR) -> RECT { unsafe { let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }; let _ = GetMonitorInfoW(m, &mut i); i.rcWork } }
/// Uma das nove posicoes prontas, contadas por fileira: 1 e o canto de cima a esquerda e 9 o de baixo a direita.
fn ancorado(n: u32, t: RECT, w: i32, a: i32, folga: i32) -> (i32, i32) {
    let ponto = |qual: u32, de: i32, ate: i32, tam: i32| match qual { 0 => de + folga, 1 => (de + ate - tam) / 2, _ => ate - tam - folga };
    (ponto((n - 1) % 3, t.left, t.right, w), ponto((n - 1) / 3, t.top, t.bottom, a))
}
/// No lugar escolhido para este cenario; na pergunta, no meio da tela principal.
pub unsafe fn colocar(e: &mut Estado) {
    unsafe {
        let h = e.hwnd();
        if h.is_invalid() { return; }
        let principal = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
        let base = trabalho(principal);
        let (pergunta, lugar) = (e.pergunta.is_some(), e.agora.and_then(|i| e.aj.cenario(i)).and_then(|c| c.lugar));
        let ancora = e.aj.visual.ancora;
        let monitor = match lugar { Some((x, y)) if !pergunta && ancora == 0 => MonitorFromPoint(POINT { x: base.left + x + 40, y: base.top + y + 20 }, MONITOR_DEFAULTTONEAREST), _ => principal };
        let (mut dx, mut dy) = (96, 96);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let k = dx as f32 / 96.0;
        let (p, t) = (widget::planta(&e.vidro, e, &e.aj.visual, false), trabalho(monitor));
        // Maior que a tela nao: encolhe ate caber.
        e.k = (k * if pergunta { 1.0 } else { e.aj.visual.tamanho as f32 / 100.0 }).min((t.right - t.left) as f32 / p.w).min((t.bottom - t.top) as f32 / p.h);
        let (w, a) = ((p.w * e.k).ceil() as i32, (p.h * e.k).ceil() as i32);
        let (x, y) = match lugar {
            _ if pergunta => ((t.left + t.right - w) / 2, (t.top + t.bottom - a) / 2),
            _ if ancora > 0 => ancorado(ancora, t, w, a, (24.0 * k) as i32),
            Some((x, y)) => (base.left + x, base.top + y),
            None => (t.right - w - (24.0 * k) as i32, t.top + (24.0 * k) as i32),
        };
        let (x, y) = (x.min(t.right - w).max(t.left), y.min(t.bottom - a).max(t.top));
        let _ = SetWindowPos(h, Some(if e.alto() { HWND_TOPMOST } else { HWND_BOTTOM }), x, y, w, a, SWP_NOACTIVATE);
        pintar(e, Some(POINT { x, y }));
    }
}
unsafe fn pintar(e: &Estado, onde: Option<POINT>) {
    let p = widget::planta(&e.vidro, e, &e.aj.visual, false);
    unsafe { entregar_desenho(e.hwnd(), &e.vidro, (p.w * e.k).ceil() as i32, (p.h * e.k).ceil() as i32, e.k, onde, || widget::desenhar(&e.vidro, e, &e.aj.visual, &p, false)); }
}
unsafe fn bandeja(h: HWND, o_que: NOTIFY_ICON_MESSAGE) {
    unsafe {
        let mut n = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: h, uID: 1, uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP, uCallbackMessage: BANDEJA, ..Default::default() };
        if let Ok(eu) = GetModuleHandleW(None) { n.hIcon = LoadIconW(Some(eu.into()), PCWSTR(3 as *const u16)).unwrap_or_default(); }
        for (d, c) in n.szTip.iter_mut().zip("MacTV".encode_utf16()) { *d = c; }
        let _ = Shell_NotifyIconW(o_que, &n);
    }
}
/// O Explorer avisa quando a barra de tarefas renasce: o icone precisa ser posto de novo.
fn barra_nova() -> u32 { static M: std::sync::OnceLock<u32> = std::sync::OnceLock::new(); *M.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) }) }

/// Os cenarios primeiro, com o atalho de cada um.
fn itens_do_menu(e: &Estado) -> Vec<menu::Item> {
    let mut v: Vec<menu::Item> = e.aj.cenarios.iter().map(|c| menu::Item { ponta: if c.tecla > 0 { format!("Ctrl+Alt+F{}", c.tecla) } else { String::new() }, ..item(Icone::Cenario(c.icone, c.cor), c.nome.clone(), e.agora == Some(c.id)) }).collect();
    v.extend([risco(), item(Icone::Desenho(editor::LAPIS), tr("Editar cenários…"), false), item(Icone::Desenho(editor::COR), tr("Personalizar widget…"), false), item(Icone::Desenho(editor::ENERGIA), tr("Iniciar com o Windows"), ajustes::abre_junto()), risco(), item(Icone::Desenho(editor::SAIR), tr("Sair"), false)]);
    v
}
unsafe fn menu(h: HWND) {
    unsafe {
        let Some((itens, ids)) = da().map(|e| { e.reler(); (itens_do_menu(e), e.aj.cenarios.iter().map(|c| c.id).collect::<Vec<_>>()) }) else { return };
        let junto = ajustes::abre_junto();
        let n = ids.len();
        let r = menu::escolher(itens);
        let Some(e) = da() else { return };
        match r {
            Some(i) if i < n => e.ir(ids[i]),
            Some(i) if i == n + 1 => editor::abrir(None),
            Some(i) if i == n + 2 => editor::abrir(Some(editor::WIDGET)),
            Some(i) if i == n + 3 => { if !ajustes::abrir_junto(!junto) { e.avisar(tr("O Windows não deixou mudar isso.").into()); } e.redesenhar(); }
            // No meio de uma troca nao sai: ninguem ficaria para desfazer.
            Some(i) if i == n + 5 && e.ocupado.is_none() && e.pergunta.is_none() => { let _ = DestroyWindow(h); }
            _ => {}
        }
    }
}

unsafe extern "system" fn mensagens(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let padrao = || DefWindowProcW(h, m, w, l);
        let Some(e) = da() else { return padrao() };
        match m {
            WM_ERASEBKGND => return LRESULT(1),
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_SYSCOMMAND if w.0 as u32 & 0xFFF0 == SC_CLOSE => return LRESULT(0),
            // Fora dos botoes, segurar arrasta o widget.
            WM_NCHITTEST => {
                let mut p = POINT { x: l.0 as i16 as i32, y: (l.0 >> 16) as i16 as i32 };
                let _ = ScreenToClient(h, &mut p);
                return LRESULT(if e.pergunta.is_some() || e.aj.visual.travado || e.achar(LPARAM((p.y as u16 as isize) << 16 | p.x as u16 as isize)).is_some() { HTCLIENT } else { HTCAPTION } as isize);
            }
            WM_NCLBUTTONDBLCLK => {}
            WM_ENTERSIZEMOVE => { let mut r = RECT::default(); let _ = GetWindowRect(h, &mut r); e.pego = Some((r.left, r.top)); }
            WM_EXITSIZEMOVE => {
                let mut r = RECT::default();
                let _ = GetWindowRect(h, &mut r);
                let b = trabalho(MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY));
                // Arrastar solta da posicao pronta. Um clique parado tambem passa por aqui, e nao muda nada.
                if e.pego != Some((r.left, r.top)) { if let Some(c) = e.agora.and_then(|i| e.aj.cenario_mut(i)) { c.lugar = Some((r.left - b.left, r.top - b.top)); e.aj.visual.ancora = 0; e.aj.guardar(); } }
                colocar(e);
                e.redesenhar();
            }
            WM_MOUSEMOVE => {
                if !e.segue { e.segue = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }).is_ok(); }
                let s = e.achar(l);
                if s != e.sobre { e.sobre = s; e.redesenhar(); }
            }
            // WM_MOUSELEAVE
            0x02A3 => { e.segue = false; e.sobre = None; e.redesenhar(); }
            WM_LBUTTONUP => match e.achar(l) { Some(Acao::Ir(i)) => e.ir(i), Some(Acao::Alternar) => e.alternar(), Some(Acao::Ficar) => e.ficar(), Some(Acao::Voltar) => e.voltar(), Some(Acao::Novo) => { let i = e.novo_cenario(); editor::abrir(i); } Some(Acao::Editar) => editor::abrir(None), None => {} },
            WM_RBUTTONUP | WM_NCRBUTTONUP => menu(h),
            WM_HOTKEY if e.pergunta.is_some() => e.voltar(),
            WM_HOTKEY => {
                let n = w.0 as u32;
                if n == 1 { e.alternar(); }
                else if let Some(i) = e.aj.cenarios.iter().find(|c| c.tecla > 0 && c.tecla + 10 == n).map(|c| c.id) { e.ir(i); }
            }
            WM_TIMER => match w.0 {
                RELOGIO => { match e.pergunta { Some(s) if s > 1 => e.pergunta = Some(s - 1), Some(_) => e.voltar(), None => { let _ = KillTimer(Some(h), RELOGIO); } } e.redesenhar(); }
                RECADO => { let _ = KillTimer(Some(h), RECADO); e.recado = None; colocar(e); }
                ASSENTAR => { let _ = KillTimer(Some(h), ASSENTAR); if e.ocupado.is_none() { e.reler(); colocar(e); e.redesenhar(); } }
                BAIXAR => { let _ = KillTimer(Some(h), BAIXAR); e.erguido = false; empilhar(h); }
                _ => {}
            },
            WM_WINDOWPOSCHANGING => { let p = &mut *(l.0 as *mut WINDOWPOS); if !e.alto() && !p.flags.contains(SWP_NOZORDER) { p.hwndInsertAfter = HWND_BOTTOM; } }
            // Foi para o fundo: a area de trabalho desce para baixo dele.
            WM_WINDOWPOSCHANGED => { if !(*(l.0 as *const WINDOWPOS)).flags.contains(SWP_NOZORDER) { crate::janela::widget_desceu(); } return padrao(); }
            // As telas ainda se acomodam por um instante.
            WM_DISPLAYCHANGE | WM_DPICHANGED => { SetTimer(Some(h), ASSENTAR, 600, None); }
            WM_SETTINGCHANGE => { vestir(h); SetTimer(Some(h), ASSENTAR, 600, None); e.redesenhar(); }
            FEITO => { let f = Box::from_raw(l.0 as *mut Fim); e.chegou(*f); }
            MUDEI => {
                let (c, v, olhar) = *Box::from_raw(l.0 as *mut Mudanca);
                e.aj.visual = v;
                // Durante uma troca o cenario nao muda por baixo dela.
                if e.ocupado.is_none() && e.pergunta.is_none() && !(e.aj.cenarios.len() == c.len() && e.aj.cenarios.iter().zip(&c).all(|(a, b)| a.igual(b))) {
                    e.aj.cenarios = c;
                    e.reler();
                    let agora = e.agora;
                    acertar_ids(&mut e.aj, agora);
                    if !e.atalhos(olhar) { let n = e.aj.cenario_mut(olhar).map_or(0, |c| std::mem::take(&mut c.tecla)); e.aj.guardar(); editor::avisar(trf("Ctrl+Alt+F{0} já é de outro programa.", &[&n.to_string()])); }
                }
                e.aj.guardar();
                colocar(e);
                e.redesenhar();
            }
            PEDIDO => match w.0 { 1 => e.ir(l.0 as u32), 2 => editor::abrir(None), 3 => editor::abrir(Some(editor::WIDGET)), _ => { let _ = PostMessageW(Some(h), BANDEJA, WPARAM(0), LPARAM(WM_LBUTTONUP as isize)); } },
            BANDEJA => match l.0 as u32 { WM_LBUTTONUP => { e.erguido = true; empilhar(h); SetTimer(Some(h), BAIXAR, 8000, None); } WM_RBUTTONUP => menu(h), _ => {} },
            // No meio de uma troca nao sai: ninguem ficaria para desfazer.
            WM_CLOSE if e.ocupado.is_some() || e.pergunta.is_some() => {}
            WM_DESTROY => { WIDGET.store(0, SeqCst); bandeja(h, NIM_DELETE); let p = ESTADO.swap(0, SeqCst) as *mut Estado; drop(Box::from_raw(p)); PostQuitMessage(0); }
            _ if m == barra_nova() => bandeja(h, NIM_ADD),
            _ => return padrao(),
        }
        LRESULT(0)
    }
}

/// Os modelos e as paginas, direto para arquivos, com os cenarios guardados. Nada e gravado.
pub fn fotos(pasta: &str) -> windows::core::Result<()> {
    let mut e = Estado::novo(Ajustes::abrir())?;
    e.reler();
    e.atalho = true;
    let foto = |e: &Estado, nome: &str, v: widget::Visual| {
        let p = widget::planta(&e.vidro, e, &v, false);
        // Sobre um cinza azulado, no lugar do papel de parede.
        foto_bmp(&format!("{pasta}/{nome}.bmp"), (p.w * 1.5) as i32 + 24, (p.h * 1.5) as i32 + 24, |dc, w, h| { let _ = e.tela.pintar(dc, w, h, 1.5, tinta(0xFF5B7C99), || e.tela.em(8.0, 8.0, 1.0, || widget::desenhar(&e.tela, e, &v, &p, false))); })
    };
    let base = widget::Visual::default();
    for (m, nome) in widget::MODELOS.iter().enumerate() {
        let v = base.com_modelo(m as u32);
        foto(&e, &format!("w-{nome}"), v)?;
        foto(&e, &format!("x-{nome}"), widget::Visual { fundo: 0, tema: 1, destaque: 1, cantos: 100, borda: 4, borda_cor: 1, fundo_cor: 1, vertical: v.tem_direcao(), mostra: [true; 5], ..v })?;
    }
    for claro in [false, true] { menu::foto(&format!("{pasta}/menu-{}.bmp", if claro { "claro" } else { "escuro" }), &e.tela, &itens_do_menu(&e), claro)?; }
    e.recado = Some(trf("{0} não responde. Está ligada?", &["TV-PHILCO"]));
    foto(&e, "recado", base)?;
    e.pergunta = Some(11);
    foto(&e, "pergunta", base)
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn as_nove_posicoes() {
        let t = RECT { left: 100, top: 30, right: 1100, bottom: 830 };
        assert_eq!(ancorado(1, t, 200, 50, 24), (124, 54));
        assert_eq!(ancorado(5, t, 200, 50, 24), (500, 405));
        assert_eq!(ancorado(6, t, 200, 50, 24), (876, 405));
        assert_eq!(ancorado(8, t, 200, 50, 24), (500, 756));
    }
}
