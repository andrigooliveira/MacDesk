//! Os avisos que aparecem no canto da tela quando chegam, enquanto o Explorer esta fechado: os do Windows e os baloes antigos da bandeja.
//! Ele e quem os mostraria; sem ele, chegam a central em silencio. Com ele aberto, nada disto trabalha.
use crate::idioma::{tr, trf};
use super::avisos::{self, Aviso};
use super::bandeja::{self, Sinal};
use super::icones::{self, Icone};
use super::{CASA, ajustes, dock, programas};
use crate::snap::peca::{self, Botoes, E, HALO, Jan, Molde, Peca};
use crate::snap::tomada::Monitor;
use crate::tela::*;
use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;

const LARGO: f32 = 344.0; const VAO: f32 = 10.0; const LINHA: f32 = 16.5; const MAXIMO: usize = 4;
const QUADRO: usize = 1; const FIM: usize = 2;
/// Quanto cada um fica, e quanto ainda fica depois que o mouse sai.
const FICA: u32 = 6000; const RESTO: u32 = 2000;
#[derive(Clone)]
enum De { Central(u32, String), Balao(Sinal), /** Ha uma versao nova do MacDesk. */ Versao, Nada }
#[derive(Clone)]
struct Faixa { nome: String, titulo: String, corpo: String, icone: Option<Arc<Icone>>, simbolo: &'static str, de: De }
thread_local! { static VISTAS: RefCell<Vec<(Jan, f32)>> = const { RefCell::new(vec![]) }; }

// ---- Quem chegou ----

static LIGADO: AtomicBool = AtomicBool::new(false);
pub fn ligar() {
    if LIGADO.swap(true, SeqCst) { return; }
    crate::casa::linha("bar", || {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        // Os que ja estavam na central; None enquanto o Explorer cuida deles.
        let mut sabidos: Option<Vec<Aviso>> = None;
        let mut marca = None;
        while LIGADO.load(SeqCst) {
            std::thread::sleep(Duration::from_millis(if sabidos.is_some() { 400 } else { 1000 }));
            if !crate::sozinho::so() { sabidos = None; continue; }
            let m = avisos::marca();
            if sabidos.is_some() && m.is_some() && m == marca { continue; }
            marca = m;
            let Some(v) = avisos::ler(sabidos.as_deref().unwrap_or(&[])) else { std::thread::sleep(Duration::from_secs(10)); continue };
            if let Some(s) = &sabidos { for a in novos(s, &v) { if quer(&a.app) { soar(&a.app); avisar(a); } } }
            sabidos = Some(v);
        }
    });
}
pub fn desligar() { LIGADO.store(false, SeqCst); }
/// Do mais velho para o mais novo, para o ultimo ficar em cima.
fn novos(antes: &[Aviso], agora: &[Aviso]) -> Vec<Aviso> { let mut v: Vec<Aviso> = agora.iter().filter(|a| antes.iter().all(|b| b.id != a.id)).take(MAXIMO).cloned().collect(); v.reverse(); v }
/// A escolha da pessoa nas Configuracoes, para este programa e para todos.
fn quer(app: &str) -> bool {
    const C: &str = r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings";
    let n = crate::ajustes::numero;
    ajustes::sim("ToastBanners") && !nao_perturbe() && n(r"Software\Microsoft\Windows\CurrentVersion\PushNotifications", "ToastEnabled") != Some(0) && (app.is_empty() || n(&format!("{C}\\{app}"), "ShowBanner") != Some(0) && n(&format!("{C}\\{app}"), "Enabled") != Some(0))
}
/// O som dos avisos da pessoa. Quem o tocaria e o Explorer. O Windows nao conta se um aviso pediu outro som.
fn soar(app: &str) {
    use windows::Win32::Media::Audio::*;
    const C: &str = r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings";
    if crate::ajustes::numero(C, "NOC_GLOBAL_SETTING_ALLOW_NOTIFICATION_SOUND") == Some(0) || !app.is_empty() && mudo(&format!("{C}\\{app}")) { return; }
    unsafe { let _ = PlaySoundW(windows::core::w!("Notification.Default"), None, SND_ALIAS | SND_ASYNC | SND_NODEFAULT | SND_SYSTEM); }
}
/// Com o som desligado nas Configuracoes, o programa fica com um nome de som vazio.
fn mudo(chave: &str) -> bool {
    use windows::Win32::System::Registry::*;
    let (mut b, mut n) = ([1u16; 260], 520u32);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, &windows::core::HSTRING::from(chave), windows::core::w!("SoundFile"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n)).is_ok() && b[0] == 0 }
}
/// O "Nao perturbe" do Windows: 1 so prioridades, 2 so alarmes. Ele nao tem uma pergunta publica.
fn estado_do_silencio() -> Option<u32> {
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows::core::{s, w};
    type Pergunta = unsafe extern "system" fn(*const u64, *const std::ffi::c_void, *const std::ffi::c_void, *mut u32, *mut u32, *mut u32) -> i32;
    unsafe {
        let f: Pergunta = std::mem::transmute(GetProcAddress(GetModuleHandleW(w!("ntdll.dll")).ok()?, s!("NtQueryWnfStateData"))?);
        let (nome, mut vez, mut v, mut n) = (0x0D83_063E_A3BF_1C75u64, 0u32, 0u32, 4u32);
        (f(&nome, std::ptr::null(), std::ptr::null(), &mut vez, &mut v, &mut n) == 0 && n == 4).then_some(v)
    }
}
fn nao_perturbe() -> bool { estado_do_silencio().is_some_and(|v| v == 1 || v == 2) }
fn avisar(a: Aviso) { super::entregar(Box::new(move || mostrar(Faixa { nome: a.nome, titulo: a.titulo, corpo: a.corpo, icone: a.icone, simbolo: "\u{EA8F}", de: De::Central(a.id, a.app) }))); }
/// Um programa pediu um balao no icone dele. `tipo`: 1 informacao, 2 atencao, 3 erro.
pub fn balao(s: Option<Sinal>, nome: String, titulo: String, texto: String, tipo: u32) {
    if !ajustes::sim("ToastBanners") || nao_perturbe() { return; }
    if tipo & 16 == 0 { soar(""); }
    let simbolo = match tipo & 3 { 2 => "\u{E7BA}", 3 => "\u{E783}", _ => "\u{E946}" };
    let (titulo, corpo) = if titulo.trim().is_empty() { (texto, String::new()) } else { (titulo, texto) };
    mostrar(Faixa { nome, titulo, corpo, icone: s.as_ref().and_then(|s| s.figura.clone()), simbolo, de: s.map_or(De::Nada, De::Balao) });
}

/// Num jogo ou filme em tela cheia, o aviso nao apareceria.
pub fn ocupada() -> bool { crate::snap::tomada::monitores().iter().any(|m| programas::tela_cheia(m.area, &programas::abertas())) || nao_perturbe() }
pub fn atualizacao(versao: &str) {
    soar("");
    let icone = std::env::current_exe().ok().and_then(|e| icones::ler(&e.display().to_string(), "MacDesk", 64));
    mostrar(Faixa { nome: "MacDesk".into(), titulo: tr("Atualização disponível").into(), corpo: trf("A versão {0} está pronta para instalar.", &[versao]), icone, simbolo: "\u{E896}", de: De::Versao });
}

// ---- Na tela ----

fn altura(linhas: usize) -> f32 { 24.0 + 16.0 + 19.0 + linhas as f32 * LINHA }
fn mostrar(f: Faixa) {
    let Some(mon) = dock::principal() else { return };
    // Um jogo ou um filme em tela cheia: o aviso espera na central.
    if programas::tela_cheia(mon.area, &programas::abertas()) { return; }
    let Ok(d) = Tela::nova(true) else { return };
    let linhas: Vec<String> = d.quebrar_em(&f.corpo.split_whitespace().collect::<Vec<_>>().join(" "), LARGO - 78.0, 12.5, 4).into_iter().filter(|l| !l.is_empty()).collect();
    let alto = altura(linhas.len());
    while VISTAS.with_borrow(|v| v.len()) >= MAXIMO { let j = VISTAS.with_borrow_mut(|v| v.pop()); if let Some((j, _)) = j { j.fechar(); } }
    let Ok(j) = peca::abrir(Molde { titulo: "MacBar Aviso".into(), onde: onde(&mon, 0.0, alto), k: mon.k, oculta: false, casa: CASA, ..Default::default() }, Cartao { f, linhas, b: Botoes::default(), nasceu: Instant::now(), alto, dentro: false, sai: None }) else { return };
    // O mais novo em cima; os outros descem.
    VISTAS.with_borrow_mut(|v| v.insert(0, (j, alto)));
    arrumar(&mon);
    j.forca(0.0);
    j.mostrar(false);
    j.tempo(QUADRO, 10); j.tempo(FIM, FICA);
}
fn onde(m: &Monitor, desce: f32, alto: f32) -> RECT {
    let p = |v: f32| (v * m.k).round() as i32;
    let (l, a) = (p(LARGO + HALO * 2.0), p(alto + HALO * 2.0));
    let (x, y) = (m.livre.right - p(12.0 - HALO) - l, m.livre.top + p(10.0 - HALO + desce));
    RECT { left: x, top: y, right: x + l, bottom: y + a }
}
fn arrumar(m: &Monitor) {
    let mut y = 0.0;
    VISTAS.with_borrow_mut(|v| { v.retain(|x| x.0.viva()); for (j, a) in v.iter() { let r = onde(m, y, *a); j.mover(r.left, r.top); y += a + VAO; } });
}
fn sumiu(j: Jan) { VISTAS.with_borrow_mut(|v| v.retain(|x| x.0 != j)); j.fechar(); if let Some(m) = dock::principal() { arrumar(&m); } }

#[derive(Clone, Copy, PartialEq, Debug)]
enum A { Abrir, Tirar }
struct Cartao { f: Faixa, linhas: Vec<String>, b: Botoes<A>, nasceu: Instant, alto: f32, dentro: bool, sai: Option<Instant> }
impl Cartao {
    fn sair(&mut self, j: Jan) { if self.sai.is_none() { self.sai = Some(Instant::now()); j.parar(FIM); j.tempo(QUADRO, 10); } }
    fn fazer(&mut self, a: A, j: Jan) {
        match (&self.f.de, a) {
            (De::Central(id, app), a) => { let (id, app) = (*id, app.clone()); crate::casco::em_outra_linha(move || { avisos::tirar(&[id]); if a == A::Abrir { abrir_programa(app); } }); }
            (De::Balao(s), A::Abrir) => bandeja::clicar(s, RECT::default(), &[bandeja::BALAO_CLICADO]),
            (De::Balao(s), A::Tirar) => bandeja::dizer(s, &[bandeja::BALAO_SUMIU]),
            (De::Versao, A::Abrir) => crate::atualizar::perguntar(),
            (De::Versao | De::Nada, _) => {}
        }
        self.sair(j);
    }
}
/// A janela que ele ja tem, ou o programa.
fn abrir_programa(app: String) {
    if app.is_empty() { return; }
    let n = programas::abertas().into_iter().find(|n| programas::identidade(*n).eq_ignore_ascii_case(&app) || programas::chave(*n).eq_ignore_ascii_case(&app));
    super::entregar(Box::new(move || match n { Some(n) => programas::trazer(n), None => programas::abrir(&app) }));
}
impl Peca for Cartao {
    fn pintar(&mut self, d: &Tela, _: f32, _: f32) {
        let t = ajustes::tema();
        let c = area(HALO, HALO, LARGO, self.alto);
        super::fundo(d, c, 16.0);
        match &self.f.icone { Some(i) => icones::por(d, i, area(c.x + 12.0, c.y + 13.0, 38.0, 38.0), 1.0), None => d.simbolo(self.f.simbolo, area(c.x + 12.0, c.y + 13.0, 38.0, 38.0), 26.0, t.texto) }
        let (x, w) = (c.x + 62.0, c.w - 78.0);
        d.texto(&self.f.nome, area(x, c.y + 11.0, w - 24.0, 16.0), 11.0, false, Lado::Esq, t.fraco);
        d.texto(&self.f.titulo, area(x, c.y + 27.0, w, 19.0), 13.0, true, Lado::Esq, t.texto);
        for (i, l) in self.linhas.iter().enumerate() { d.texto(l, area(x, c.y + 46.0 + i as f32 * LINHA, w, LINHA), 12.5, false, Lado::Esq, t.texto); }
        self.b.v = vec![(c, A::Abrir, "")];
        if self.dentro { let q = area(c.x + c.w - 30.0, c.y + 8.0, 22.0, 22.0); d.cheio(q, 11.0, if self.b.sobre == Some(A::Tirar) { t.aberto } else { t.sobre }); d.simbolo("\u{E8BB}", q, 8.5, t.texto); self.b.v.push((q, A::Tirar, "")); }
    }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Tempo(QUADRO) => match self.sai {
                None => { let p = (self.nasceu.elapsed().as_secs_f32() / 0.18).min(1.0); j.forca(p); if p >= 1.0 { j.parar(QUADRO); } }
                Some(q) => { let p = q.elapsed().as_secs_f32() / 0.16; if p >= 1.0 { j.parar(QUADRO); peca::adiar(move || sumiu(j)); } else { j.forca(1.0 - p); } }
            },
            // Com o mouse em cima, a pessoa esta lendo.
            E::Tempo(FIM) => { j.parar(FIM); if !self.dentro { if let De::Balao(s) = &self.f.de { bandeja::dizer(s, &[bandeja::BALAO_SUMIU]); } self.sair(j); } }
            E::Move(x, y) => { let d = area(HALO, HALO, LARGO, self.alto).tem(x, y); let muda = d != self.dentro; self.dentro = d; if self.b.mover(x, y) || muda { j.redesenhar(); } if muda { j.tempo(FIM, RESTO); } }
            E::Saiu => { self.dentro = false; self.b.sair(); j.tempo(FIM, RESTO); j.redesenhar(); }
            E::Desce(x, y, _) => { self.b.descer(x, y); }
            E::Sobe(x, y) => if let Some(a) = self.b.subir(x, y) { self.fazer(a, j); },
            E::Tema => j.redesenhar(),
            _ => return false,
        }
        true
    }
}
/// Com dados inventados.
pub fn fotos(destino: &str, k: f32, tom: &str) -> windows::core::Result<()> {
    let d = Tela::nova(true)?;
    let i = icones::ler(&programas::explorer(), "MacFiles", 96);
    for (n, titulo, corpo, icone, dentro) in [("aviso", "Maria", "Chegou! A reunião mudou para as 15h, na sala do segundo andar. Me avisa se der para vir mais cedo, porque quero te mostrar uma coisa antes de todo mundo chegar.", i, true), ("aviso-curto", "Cópia terminada", "", None, false)] {
        let linhas: Vec<String> = d.quebrar_em(corpo, LARGO - 78.0, 12.5, 4).into_iter().filter(|l| !l.is_empty()).collect();
        let alto = altura(linhas.len());
        let f = Faixa { nome: "Mensagens".into(), titulo: titulo.into(), corpo: corpo.into(), icone, simbolo: "\u{E946}", de: De::Nada };
        peca::foto(&format!("{destino}\\{n}-{tom}.bmp"), &mut Cartao { f, linhas, b: Botoes::default(), nasceu: Instant::now(), alto, dentro, sai: None }, LARGO + HALO * 2.0, alto + HALO * 2.0, k, if tom == "claro" { 0xFF9AA5B1 } else { 0xFF10202E })?;
    }
    Ok(())
}
#[cfg(test)]
mod testes {
    use super::*;
    fn a(id: u32) -> Aviso { Aviso { id, app: String::new(), nome: String::new(), titulo: String::new(), corpo: String::new(), quando: id as i64, icone: None } }
    #[test] fn so_os_que_chegaram() {
        let v = |x: &[u32]| x.iter().map(|i| a(*i)).collect::<Vec<_>>();
        let n = |antes: &[u32], agora: &[u32]| novos(&v(antes), &v(agora)).iter().map(|a| a.id).collect::<Vec<_>>();
        // A central vem do mais novo para o mais velho.
        assert_eq!((n(&[2, 1], &[4, 3, 2, 1]), n(&[2, 1], &[1]), n(&[], &[9, 8, 7, 6, 5, 4])), (vec![3, 4], vec![], vec![6, 7, 8, 9]));
    }
    /// So pergunta.
    #[test] fn o_silencio_do_windows() { let e = estado_do_silencio(); println!("nao perturbe: {e:?}"); assert!(e.is_none_or(|v| v <= 2)); }
    #[test] fn fica_no_canto_e_abaixo_da_barra() {
        let m = Monitor { h: 0, area: RECT { left: 0, top: 0, right: 2560, bottom: 1440 }, livre: RECT { left: 0, top: 28, right: 2560, bottom: 1440 }, k: 1.0 };
        let r = onde(&m, 0.0, 100.0);
        // Sem a folga da sombra.
        assert_eq!((r.right - HALO as i32, r.top + HALO as i32), (2548, 38));
        assert_eq!(onde(&m, 110.0, 100.0).top - r.top, 110);
    }
}
