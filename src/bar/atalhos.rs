//! Os atalhos que eram do Explorer: valem so enquanto ele esta fechado por nos. Com ele aberto, so o Win+I continua nosso; o resto segue com o Windows.
//! O gancho das teclas so compara combinacoes: nada do que se digita e guardado.
use super::estado::{self, Toque};
use super::encaixe::{self, Pedido, Seta};
use super::areas::{self, Passo};
use super::{ajustes, alternar, colar, iniciar, missao, programas, som, tecla, topo};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, OnceLock};
use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ato { Pasta, Area, Descer, Subir, Colar, Emojis, /** O menu do Win+X. */ Rapido, Central, Avisos, Ajustes, Busca, Captura, Gravar, Ditado, /** O Alt+F4 sem nenhum programa na frente. */ Energia, /** As areas de trabalho virtuais. */ Area2(Passo), Missao, /** O programa desta posicao na dock, a partir de 1. */ Fixo(u8), /** Win+setas. */ Encaixa(Seta), /** A janela vai para a tela deste lado. */ Tela(i32), Som(i32), Mudo, Toca(Toque), /** O Alt+Tab. */ Andar(i32), Escolher, /** A janela marcada no Alt+Tab. */ Encerrar, Desistir }
#[derive(Clone, Copy, Default)]
pub struct Junto { pub win: bool, pub ctrl: bool, pub shift: bool, pub alt: bool }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Vez { Segue, Some, Faz(Ato), /** O Alt foi solto: a tecla de verdade sempre passa. */ Solta(Ato) }
#[derive(Default)]
pub struct Olho { alterna: bool, engolidas: Vec<u16> }

fn qual(k: VIRTUAL_KEY, m: Junto) -> Option<Ato> {
    match k {
        VK_VOLUME_UP => return Some(Ato::Som(1)), VK_VOLUME_DOWN => return Some(Ato::Som(-1)), VK_VOLUME_MUTE => return Some(Ato::Mudo),
        VK_MEDIA_PLAY_PAUSE => return Some(Ato::Toca(Toque::Pausa)), VK_MEDIA_NEXT_TRACK => return Some(Ato::Toca(Toque::Avanca)), VK_MEDIA_PREV_TRACK => return Some(Ato::Toca(Toque::Volta)),
        VK_TAB if m.alt && !m.win && !m.ctrl => return Some(Ato::Andar(if m.shift { -1 } else { 1 })),
        VK_F4 if m.alt && !m.win && !m.ctrl => return Some(Ato::Energia),
        _ => {}
    }
    if m.win && m.ctrl && !m.alt && !m.shift { return match k { VK_LEFT => Some(Ato::Area2(Passo::Lado(-1))), VK_RIGHT => Some(Ato::Area2(Passo::Lado(1))), VK_D => Some(Ato::Area2(Passo::Nova)), VK_F4 => Some(Ato::Area2(Passo::Fecha)), _ => None }; }
    if !m.win || m.ctrl || m.alt { return None; }
    if m.shift { return match k { VK_S => Some(Ato::Captura), VK_M => Some(Ato::Subir), VK_LEFT => Some(Ato::Tela(-1)), VK_RIGHT => Some(Ato::Tela(1)), _ => None }; }
    match k {
        VK_E => Some(Ato::Pasta), VK_D => Some(Ato::Area), VK_M => Some(Ato::Descer), VK_V => Some(Ato::Colar), VK_OEM_PERIOD | VK_OEM_1 => Some(Ato::Emojis), VK_X => Some(Ato::Rapido), VK_A => Some(Ato::Central), VK_N => Some(Ato::Avisos), VK_I => Some(Ato::Ajustes), VK_G => Some(Ato::Gravar), VK_H => Some(Ato::Ditado),
        VK_S | VK_Q => Some(Ato::Busca), VK_TAB => Some(Ato::Missao), VK_LEFT => Some(Ato::Encaixa(Seta::Esq)), VK_RIGHT => Some(Ato::Encaixa(Seta::Dir)), VK_UP => Some(Ato::Encaixa(Seta::Cima)), VK_DOWN => Some(Ato::Encaixa(Seta::Baixo)), VIRTUAL_KEY(n @ 0x31..=0x39) => Some(Ato::Fixo((n - 0x30) as u8)), _ => None,
    }
}
impl Olho {
    /// `vale`: o Explorer esta fechado por nos.
    pub fn ver(&mut self, k: VIRTUAL_KEY, solta: bool, m: Junto, vale: bool) -> Vez {
        if solta {
            if self.alterna && matches!(k, VK_LMENU | VK_RMENU | VK_MENU) { self.alterna = false; return Vez::Solta(Ato::Escolher); }
            // Quem nao recebeu a tecla apertada tambem nao recebe a solta.
            return match self.engolidas.iter().position(|e| *e == k.0) { Some(i) => { self.engolidas.swap_remove(i); Vez::Some } None => Vez::Segue };
        }
        let repete = self.engolidas.contains(&k.0);
        let ato = if self.alterna && m.alt {
            match k { VK_ESCAPE => { self.alterna = false; Some(Ato::Desistir) } VK_LEFT | VK_UP => Some(Ato::Andar(-1)), VK_RIGHT | VK_DOWN => Some(Ato::Andar(1)), VK_TAB => Some(Ato::Andar(if m.shift { -1 } else { 1 })), VK_Q | VK_W | VK_DELETE if !m.ctrl && !m.win => Some(Ato::Encerrar), _ => None }
        } else { self.alterna = false; if vale || k == VK_I || matches!(k.0, 0x31..=0x39) { qual(k, m) } else { None } };
        let Some(a) = ato else { self.engolidas.retain(|e| *e != k.0); return Vez::Segue };
        if !repete { self.engolidas.push(k.0); }
        match a { Ato::Andar(_) => self.alterna = true, Ato::Som(_) => {} _ if repete => return Vez::Some, _ => {} }
        Vez::Faz(a)
    }
}

// ---- Do gancho ate a janela ----

/// Codigo que nenhuma tecla usa. Com ele registrado como atalho, o Windows deixa a janela que se abre receber o foco.
const NENHUMA: VIRTUAL_KEY = VIRTUAL_KEY(0x99);
/// Com o Alt ainda apertado: sem outra tecla no meio, o programa abriria o menu dele ao soltar.
const MASCARA: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);
pub const PRIMEIRO: usize = 20; const COM: [HOT_KEY_MODIFIERS; 7] = [HOT_KEY_MODIFIERS(0), MOD_SHIFT, MOD_WIN, HOT_KEY_MODIFIERS(MOD_WIN.0 | MOD_SHIFT.0), MOD_ALT, HOT_KEY_MODIFIERS(MOD_ALT.0 | MOD_SHIFT.0), HOT_KEY_MODIFIERS(MOD_WIN.0 | MOD_CONTROL.0)];
static FILA: Mutex<VecDeque<Ato>> = Mutex::new(VecDeque::new());
thread_local! { static OLHO: RefCell<Olho> = RefCell::default(); }
/// Na linha do gancho.
pub fn registrar(sim: bool) { for (i, m) in COM.iter().enumerate() { let n = (PRIMEIRO + i) as i32; unsafe { let _ = if sim { RegisterHotKey(None, n, *m, NENHUMA.0 as u32) } else { UnregisterHotKey(None, n) }; } } }
pub fn nosso(id: usize) -> bool { (PRIMEIRO..PRIMEIRO + COM.len()).contains(&id) }
/// Leva os pedidos para a linha das janelas, na ordem.
pub fn escoar() { while let Some(a) = { let a = FILA.lock().unwrap().pop_front(); a } { super::entregar(Box::new(move || fazer(a))); } }
/// Verdadeiro para sumir com a tecla.
pub fn ver(k: VIRTUAL_KEY, solta: bool) -> bool {
    let baixo = |t: VIRTUAL_KEY| unsafe { GetAsyncKeyState(t.0 as i32) < 0 };
    let m = Junto { win: baixo(VK_LWIN) || baixo(VK_RWIN), ctrl: baixo(VK_CONTROL), shift: baixo(VK_SHIFT), alt: baixo(VK_MENU) };
    // Com um programa na frente, o Alt+F4 e dele.
    let vale = crate::sozinho::so() && (k != VK_F4 || solta || m.win || !m.alt || super::sair::no_vazio());
    match OLHO.with_borrow_mut(|o| o.ver(k, solta, m, vale)) {
        Vez::Segue => false,
        Vez::Some => true,
        Vez::Faz(Ato::Som(n)) => { mexer_no_som(Volume::Passo(n)); true }
        Vez::Faz(Ato::Mudo) => { mexer_no_som(Volume::Mudo); true }
        Vez::Faz(Ato::Toca(t)) => { estado::tocar(t); true }
        Vez::Faz(a @ (Ato::Andar(_) | Ato::Energia)) => { por(a); tecla::mandar(&[(MASCARA, false), (MASCARA, true), (NENHUMA, false), (NENHUMA, true)]); true }
        Vez::Faz(a) => { por(a); tecla::mandar(&[(NENHUMA, false), (NENHUMA, true)]); true }
        // Nunca sumir com esta e mandar outra no lugar: com um programa de administrador na frente, a simulada se perde sem aviso e o Alt fica preso.
        Vez::Solta(a) => { por(a); tecla::mandar(&[(NENHUMA, false), (NENHUMA, true)]); false }
    }
}
/// Se o atalho de mentira nao chegar, o pedido anda assim mesmo.
fn por(a: Ato) { FILA.lock().unwrap().push_back(a); unsafe { SetTimer(None, 0, 80, None); } }

enum Volume { Passo(i32), Mudo }
/// Uma linha so para o som: com a tecla segurada, cada passo parte do anterior.
fn mexer_no_som(v: Volume) {
    static LINHA: OnceLock<Sender<Volume>> = OnceLock::new();
    let _ = LINHA.get_or_init(|| {
        let (manda, r) = mpsc::channel();
        crate::casa::linha("bar", move || {
            unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
            for v in r { match v { Volume::Mudo => som::mudo_geral(), Volume::Passo(n) => if let Some((v, _)) = som::geral() { som::por_geral(degrau(v, n)); } } }
        });
        manda
    }).send(v);
}
/// De dois em dois, como no Windows.
fn degrau(v: f32, n: i32) -> f32 { ((v * 100.0).round() / 100.0 + n as f32 * 0.02).clamp(0.0, 1.0) }

// ---- O que cada um faz ----

thread_local! { /** As que o Win+D baixou, da frente para tras. */ static BAIXADAS: RefCell<Vec<isize>> = const { RefCell::new(vec![]) }; }
fn fazer(a: Ato) {
    match a {
        Ato::Pasta => crate::casa::pedir_pasta(""), Ato::Ajustes => crate::casco::abrir("ms-settings:"), Ato::Captura => crate::casa::pedir(crate::casa::Pedido::Snap(crate::Snap::Recorte)),
        Ato::Gravar => crate::casa::pedir(crate::casa::Pedido::Snap(crate::Snap::Gravar)), Ato::Ditado => super::ditado::alternar(), Ato::Energia => super::sair::alternar(), Ato::Area2(p) => areas::andar(p),
        Ato::Busca => iniciar::alternar(false), Ato::Missao => missao::alternar(), Ato::Colar => colar::alternar(), Ato::Emojis => super::emojis::alternar(), Ato::Rapido => super::rapido::abrir(), Ato::Central => topo::cair(false), Ato::Avisos => topo::cair(true),
        Ato::Area => area(), Ato::Descer => { descer(); } Ato::Subir => subir(),
        Ato::Fixo(n) => fixo(n as usize), Ato::Encaixa(s) => encaixe::pedir(Pedido::Seta(s)), Ato::Tela(l) => encaixe::pedir(Pedido::Tela(l)),
        Ato::Andar(n) => alternar::andar(n), Ato::Escolher => alternar::escolher(), Ato::Encerrar => alternar::encerrar(), Ato::Desistir => alternar::fechar(),
        Ato::Som(_) | Ato::Mudo | Ato::Toca(_) => {}
    }
}
pub fn area() { if !descer() { subir(); } }
/// Falso se nao havia nenhuma a vista.
fn descer() -> bool {
    let v: Vec<isize> = programas::abertas().into_iter().filter(|n| !programas::minimizada(*n)).collect();
    if v.is_empty() { return false; }
    // O teclado passa para a area de trabalho, e nao fica com uma janela minimizada.
    unsafe { if let Ok(a) = FindWindowW(windows::core::w!("MacDesk.Area"), None) { let _ = SetForegroundWindow(a); } }
    // Todas de uma vez, sem o efeito de cada uma.
    for n in &v { unsafe { let _ = ShowWindowAsync(HWND(*n as *mut _), SW_SHOWMINNOACTIVE); } }
    BAIXADAS.with_borrow_mut(|b| { b.retain(|n| !v.contains(n)); b.splice(0..0, v); });
    true
}
fn subir() {
    let v: Vec<isize> = BAIXADAS.take().into_iter().filter(|n| crate::files::alheias::viva(*n) && programas::minimizada(*n)).collect();
    for n in v.iter().rev() { unsafe { let _ = ShowWindowAsync(HWND(*n as *mut _), SW_RESTORE); } }
    // Cada programa volta no tempo dele: a da frente por ultimo.
    if let Some(n) = v.first().copied() { std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_millis(150)); super::entregar(Box::new(move || crate::files::alheias::na_frente(n))); }); }
}
fn fixo(n: usize) {
    let Some(f) = ajustes::fixos().into_iter().nth(n - 1) else { return };
    let v: Vec<isize> = programas::abertas().into_iter().filter(|j| programas::chave_guardada(*j).eq_ignore_ascii_case(&f.chave)).collect();
    let frente = unsafe { GetForegroundWindow().0 as isize };
    match v[..] {
        [] => programas::abrir(&f.chave),
        // Ja na frente: a mais antiga das outras, ou minimiza a unica.
        [j] if j == frente => programas::minimizar(j),
        [j, .., u] if j == frente => programas::trazer(u),
        [j, ..] => programas::trazer(j),
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    const NADA: Junto = Junto { win: false, ctrl: false, shift: false, alt: false }; const WIN: Junto = Junto { win: true, ..NADA }; const ALT: Junto = Junto { alt: true, ..NADA };
    #[test] fn o_win_i_e_sempre_nosso() {
        let (mut o, win) = (Olho::default(), Junto { win: true, ..Default::default() });
        assert_eq!(o.ver(VK_I, false, win, false), Vez::Faz(Ato::Ajustes));
        assert_eq!(o.ver(VK_I, true, win, false), Vez::Some);
        assert_eq!(o.ver(VK_E, false, win, false), Vez::Segue);
        // Os numeros seguem a nossa dock, e nao a barra dele.
        assert_eq!(o.ver(VK_3, false, win, false), Vez::Faz(Ato::Fixo(3)));
        assert_eq!(o.ver(VK_3, true, win, false), Vez::Some);
        for m in [Junto::default(), Junto { win: true, ctrl: true, ..Default::default() }, Junto { win: true, shift: true, ..Default::default() }] { assert_eq!(o.ver(VK_I, false, m, false), Vez::Segue); }
    }
    #[test] fn so_vale_sem_o_explorer() {
        let mut o = Olho::default();
        assert!(o.ver(VK_E, false, WIN, false) == Vez::Segue && o.ver(VK_E, true, WIN, false) == Vez::Segue && o.ver(VK_TAB, false, ALT, false) == Vez::Segue && o.ver(VK_VOLUME_UP, false, NADA, false) == Vez::Segue);
    }
    #[test] fn uma_vez_por_aperto() {
        let mut o = Olho::default();
        assert_eq!([o.ver(VK_E, false, WIN, true), o.ver(VK_E, false, WIN, true), o.ver(VK_E, true, NADA, true), o.ver(VK_E, false, NADA, true), o.ver(VK_E, true, NADA, true)], [Vez::Faz(Ato::Pasta), Vez::Some, Vez::Some, Vez::Segue, Vez::Segue]);
        // O volume repete enquanto a tecla esta apertada.
        assert_eq!([0; 3].map(|_| o.ver(VK_VOLUME_DOWN, false, NADA, true)), [Vez::Faz(Ato::Som(-1)); 3]);
        // Se a solta se perdeu, a letra comum nao fica presa.
        o.ver(VK_D, false, WIN, true);
        assert!(o.ver(VK_D, false, NADA, true) == Vez::Segue && o.ver(VK_D, true, NADA, true) == Vez::Segue);
    }
    #[test] fn cada_combinacao() {
        let f = |k, m| qual(k, m);
        assert_eq!([f(VK_LEFT, WIN), f(VK_UP, WIN), f(VK_RIGHT, Junto { shift: true, ..WIN }), f(VK_LEFT, NADA), f(VK_LEFT, Junto { ctrl: true, ..WIN }), f(VK_F4, Junto { ctrl: true, ..ALT }), f(VK_F4, ALT)], [Some(Ato::Encaixa(Seta::Esq)), Some(Ato::Encaixa(Seta::Cima)), Some(Ato::Tela(1)), None, Some(Ato::Area2(Passo::Lado(-1))), None, Some(Ato::Energia)]);
        assert_eq!([f(VK_S, WIN), f(VK_S, Junto { shift: true, ..WIN }), f(VK_1, WIN), f(VK_9, WIN), f(VK_TAB, WIN)], [Some(Ato::Busca), Some(Ato::Captura), Some(Ato::Fixo(1)), Some(Ato::Fixo(9)), Some(Ato::Missao)]);
        assert_eq!([f(VK_OEM_PERIOD, WIN), f(VK_X, WIN), f(VK_X, Junto { ctrl: true, ..WIN }), f(VK_OEM_PERIOD, NADA)], [Some(Ato::Emojis), Some(Ato::Rapido), None, None]);
        // Os que nao sao nossos: Win+L, Win+R, Win+Ctrl+L, Ctrl+Alt+Tab e o Alt sozinho.
        assert_eq!([f(VK_L, WIN), f(VK_R, WIN), f(VK_L, Junto { ctrl: true, ..WIN }), f(VK_TAB, Junto { ctrl: true, ..ALT }), f(VK_TAB, NADA), f(VK_0, WIN)], [None; 6]);
    }
    #[test] fn o_alt_tab_do_comeco_ao_fim() {
        let mut o = Olho::default();
        assert_eq!([o.ver(VK_TAB, false, ALT, true), o.ver(VK_TAB, true, ALT, true), o.ver(VK_TAB, false, Junto { shift: true, ..ALT }, true), o.ver(VK_LMENU, true, ALT, true), o.ver(VK_LMENU, true, NADA, true)], [Vez::Faz(Ato::Andar(1)), Vez::Some, Vez::Faz(Ato::Andar(-1)), Vez::Solta(Ato::Escolher), Vez::Segue]);
        let mut o = Olho::default();
        o.ver(VK_TAB, false, ALT, true);
        // O Explorer voltou no meio: termina do mesmo jeito. Depois do Esc, soltar o Alt nao escolhe nada.
        assert_eq!([o.ver(VK_RIGHT, false, ALT, false), o.ver(VK_ESCAPE, false, ALT, false), o.ver(VK_ESCAPE, true, ALT, false), o.ver(VK_LMENU, true, ALT, false)], [Vez::Faz(Ato::Andar(1)), Vez::Faz(Ato::Desistir), Vez::Some, Vez::Segue]);
    }
    #[test] fn fecha_sem_sair_do_alt_tab() {
        let mut o = Olho::default();
        // Fora da lista, Alt+Q e Alt+W sao do programa.
        assert_eq!(o.ver(VK_Q, false, ALT, true), Vez::Segue);
        o.ver(VK_TAB, false, ALT, true);
        // Segurar fecha uma so; Ctrl+Alt+Del segue para o Windows.
        assert_eq!([o.ver(VK_Q, false, ALT, true), o.ver(VK_Q, false, ALT, true), o.ver(VK_Q, true, ALT, true), o.ver(VK_DELETE, false, ALT, true), o.ver(VK_DELETE, true, ALT, true), o.ver(VK_DELETE, false, Junto { ctrl: true, ..ALT }, true), o.ver(VK_LMENU, true, ALT, true)], [Vez::Faz(Ato::Encerrar), Vez::Some, Vez::Some, Vez::Faz(Ato::Encerrar), Vez::Some, Vez::Segue, Vez::Solta(Ato::Escolher)]);
    }
    #[test] fn o_volume_anda_de_dois_em_dois() { assert!((degrau(0.4999, 1) - 0.52).abs() < 1e-6 && degrau(0.01, -1) == 0.0 && degrau(0.99, 1) == 1.0); }
}
