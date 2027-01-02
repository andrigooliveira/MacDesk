//! As nossas areas de trabalho virtuais, enquanto o Explorer esta fechado: as do Windows sao dele.
//! Cada area e um conjunto de janelas; as das outras ficam escondidas. Um arquivo diz quais, para nenhuma se perder numa queda.
use crate::idioma::{tr, trf};
use super::{letreiro, programas};
use crate::files::alheias::{de_cima, h, viva};
use std::collections::HashSet;
use std::sync::Mutex;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const FIGURA: &str = "\u{E7C4}"; const MAXIMO: usize = 9;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Passo { Lado(i32), Nova, Fecha }
/// Uma janela escondida: a area dela, e de qual programa, porque o Windows reaproveita os numeros.
#[derive(Clone, PartialEq, Debug)]
struct Fora { n: isize, pid: u32, area: usize }
struct Areas { qual: usize, quantas: usize, fora: Vec<Fora> }
static AREAS: Mutex<Areas> = Mutex::new(Areas { qual: 0, quantas: 1, fora: vec![] });
fn arquivo() -> std::path::PathBuf { super::ajustes::pasta().join("areas.state") }
fn pid(n: isize) -> u32 { let mut p = 0; unsafe { GetWindowThreadProcessId(h(n), Some(&mut p)); } p }
fn mesma(f: &Fora) -> bool { viva(f.n) && pid(f.n) == f.pid }
fn visivel(n: isize) -> bool { unsafe { IsWindowVisible(h(n)).as_bool() } }
fn escrever(v: &[Fora]) -> String { v.iter().map(|f| format!("{} {}\n", f.n, f.pid)).collect() }
fn ler(t: &str) -> Vec<Fora> { t.lines().filter_map(|l| { let (n, p) = l.split_once(' ')?; Some(Fora { n: n.parse().ok()?, pid: p.parse().ok()?, area: 0 }) }).collect() }
fn anotar(v: &[Fora]) -> bool { if v.is_empty() { let _ = std::fs::remove_file(arquivo()); return true; } std::fs::create_dir_all(super::ajustes::pasta()).and_then(|_| std::fs::write(arquivo(), escrever(v))).is_ok() }
/// Sem mudar o tamanho nem tomar o foco: a minimizada continua minimizada.
fn mostrar(f: &Fora) { if mesma(f) && !visivel(f.n) { unsafe { let _ = ShowWindowAsync(h(f.n), SW_SHOWNA); } } }

/// Para onde se vai e quantas ficam. None: nada muda.
fn destino(p: Passo, qual: usize, quantas: usize) -> Option<(usize, usize)> {
    match p {
        Passo::Lado(l) => { let n = qual as i32 + l; (n >= 0 && n < quantas as i32).then_some((n as usize, quantas)) }
        Passo::Nova => (quantas < MAXIMO).then_some((quantas, quantas + 1)),
        Passo::Fecha => (quantas > 1).then_some((qual.saturating_sub(1), quantas - 1)),
    }
}
/// As areas depois da que fechou andam uma casa.
fn depois_de_fechar(v: &mut [Fora], fechou: usize, vai: usize) { for f in v { if f.area == fechou { f.area = vai; } else if f.area > fechou { f.area -= 1; } } }

/// A linha das janelas.
pub fn andar(p: Passo) {
    if !crate::sozinho::so() { return; }
    let (qual, quantas) = { let a = AREAS.lock().unwrap(); (a.qual, a.quantas) };
    match destino(p, qual, quantas) {
        Some((vai, ficam)) => { trocar(vai, ficam, p == Passo::Fecha); dizer(); }
        None => anunciar(&match p { Passo::Nova => tr("Já há 9 áreas").into(), _ if quantas == 1 => tr("Só há uma área. Win+Ctrl+D cria outra").to_string(), _ => trf("Área {0} de {1}", &[&(qual + 1).to_string(), &quantas.to_string()]) }, if quantas == 1 { 330.0 } else { 200.0 }),
    }
}
fn dizer() { let t = { let a = AREAS.lock().unwrap(); trf("Área {0} de {1}", &[&(a.qual + 1).to_string(), &a.quantas.to_string()]) }; anunciar(&t, 200.0); }
/// Em outras linguas o texto pode ser mais comprido: a plaqueta cresce, pela conta das letras.
fn anunciar(t: &str, minimo: f32) { let l: f32 = t.chars().map(|c| match c { '\0'..'\u{400}' => 7.0, '\u{400}'..'\u{2E80}' => 8.0, _ => 14.0 }).sum(); letreiro::dizer(FIGURA, t, minimo.max(l + 68.0), 1400, None); }
fn trocar(vai: usize, ficam: usize, fecha: bool) {
    let volta;
    {
        let mut a = AREAS.lock().unwrap();
        // A que o proprio programa trouxe de volta ja esta nesta.
        a.fora.retain(|f| mesma(f) && !visivel(f.n));
        let daqui = a.qual;
        if fecha { depois_de_fechar(&mut a.fora, daqui, vai); }
        else {
            // As dos programas e as caixas que pertencem a elas.
            let v: HashSet<isize> = programas::abertas().into_iter().collect();
            let saem: Vec<Fora> = de_cima().into_iter().filter(|n| v.contains(n) || visivel(*n) && v.contains(&unsafe { GetAncestor(h(*n), GA_ROOTOWNER).0 as isize })).map(|n| Fora { n, pid: pid(n), area: daqui }).collect();
            let mut todas = a.fora.clone();
            todas.extend(saem.iter().cloned());
            // Antes, para nenhuma queda deixar uma janela perdida. Sem o arquivo, nada some.
            if !anotar(&todas) { return; }
            a.fora = todas;
            for f in &saem { unsafe { let _ = ShowWindowAsync(h(f.n), SW_HIDE); } }
        }
        (a.qual, a.quantas) = (vai, ficam);
        let (chegam, ficam): (Vec<Fora>, Vec<Fora>) = std::mem::take(&mut a.fora).into_iter().partition(|f| f.area == vai);
        for f in chegam.iter().rev() { mostrar(f); }
        a.fora = ficam;
        // As que voltam so saem do arquivo depois de aparecer.
        volta = chegam;
    }
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(200));
        for f in &volta { mostrar(f); }
        anotar(&AREAS.lock().unwrap().fora);
        // A de cima das que voltaram fica com o teclado.
        if let Some(n) = volta.iter().map(|f| f.n).find(|n| visivel(*n) && !programas::minimizada(*n)) { super::entregar(Box::new(move || crate::files::alheias::na_frente(n))); }
    });
}
/// Em qual estamos, quantas ha e se cabe mais uma. None: com o Explorer, as areas sao as dele.
pub fn situacao() -> Option<(usize, usize, bool)> { crate::sozinho::so().then(|| { let a = AREAS.lock().unwrap(); (a.qual, a.quantas, a.quantas < MAXIMO) }) }
/// Uma janela, e as caixas dela, para outra area; a seguinte a ultima e uma nova. A pessoa fica onde esta.
pub fn mandar(n: isize, para: usize) {
    if !crate::sozinho::so() { return; }
    {
        let mut a = AREAS.lock().unwrap();
        if para == a.qual || para > a.quantas || para >= MAXIMO || !viva(n) { return; }
        let saem: Vec<Fora> = de_cima().into_iter().filter(|x| *x == n || visivel(*x) && unsafe { GetAncestor(h(*x), GA_ROOTOWNER).0 as isize } == n).map(|n| Fora { n, pid: pid(n), area: para }).collect();
        a.fora.retain(|f| mesma(f) && !visivel(f.n));
        let mut todas = a.fora.clone();
        todas.extend(saem.iter().cloned());
        if !anotar(&todas) { return; }
        a.fora = todas;
        a.quantas = a.quantas.max(para + 1);
        for f in &saem { unsafe { let _ = ShowWindowAsync(h(f.n), SW_HIDE); } }
    }
    anunciar(&trf("Movida para a Área {0}", &[&(para + 1).to_string()]), 260.0);
}
/// Escondida por nos: para a dock e as animacoes, ela nao fechou.
pub fn esconde(n: isize) -> bool { AREAS.lock().unwrap().fora.iter().any(|f| f.n == n) }
/// Um programa pedido na dock que so tem janela em outra area: vai ate ela. Falso: nao ha.
pub fn ir_ate(chave: &str) -> bool {
    let (v, quantas) = { let a = AREAS.lock().unwrap(); (a.fora.clone(), a.quantas) };
    let Some(f) = v.into_iter().find(|f| mesma(f) && !visivel(f.n) && programas::chave_guardada(f.n).eq_ignore_ascii_case(chave)) else { return false };
    trocar(f.area, quantas, false);
    dizer();
    true
}
/// Todas de volta numa area so: o Explorer voltou, ou o programa vai fechar.
pub fn devolver() {
    let v = { let mut a = AREAS.lock().unwrap(); (a.qual, a.quantas) = (0, 1); std::mem::take(&mut a.fora) };
    for f in &v { mostrar(f); }
    sobraram();
}
/// As de uma queda, pelo arquivo. Serve tambem ao vigia.
pub fn sobraram() { let Ok(t) = std::fs::read_to_string(arquivo()) else { return }; for f in ler(&t) { mostrar(&f); } let _ = std::fs::remove_file(arquivo()); }
/// O programa esta caindo: nada aqui espera por ninguem.
pub fn socorro() { if let Ok(t) = std::fs::read_to_string(arquivo()) { for f in ler(&t) { mostrar(&f); } } }
/// A cada segundo.
pub fn conferir() { if !crate::sozinho::so() && AREAS.lock().unwrap().quantas > 1 { devolver(); } }

#[cfg(test)]
mod testes {
    use super::*;
    fn f(n: isize, area: usize) -> Fora { Fora { n, pid: 1, area } }
    #[test] fn anda_cria_e_fecha() {
        assert_eq!([destino(Passo::Lado(1), 0, 1), destino(Passo::Lado(-1), 0, 3), destino(Passo::Lado(1), 1, 3), destino(Passo::Nova, 0, 2), destino(Passo::Nova, 0, 9), destino(Passo::Fecha, 0, 1), destino(Passo::Fecha, 2, 3), destino(Passo::Fecha, 0, 3)], [None, None, Some((2, 3)), Some((2, 3)), None, None, Some((1, 2)), Some((0, 2))]);
    }
    #[test] fn fechar_junta_com_a_vizinha() {
        // Fechando a primeira, as janelas da segunda aparecem; fechando a do meio, as da anterior.
        let mut v = [f(1, 1), f(2, 2)]; depois_de_fechar(&mut v, 0, 0); assert_eq!(v, [f(1, 0), f(2, 1)]);
        let mut v = [f(1, 0), f(2, 2)]; depois_de_fechar(&mut v, 1, 0); assert_eq!(v, [f(1, 0), f(2, 1)]);
    }
    #[test] fn o_arquivo_vai_e_volta() { assert_eq!(ler(&escrever(&[f(10, 0), f(20, 0)])), [f(10, 0), f(20, 0)]); assert!(ler("lixo\n1 x\n").is_empty()); }
    /// Uma janela de tamanho zero, que nada mostra.
    #[test] fn so_mostra_a_do_mesmo_programa() {
        let n = unsafe { CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, windows::core::w!("Static"), None, WS_POPUP, 0, 0, 0, 0, None, None, None, None).unwrap().0 as isize };
        mostrar(&Fora { n, pid: 4, area: 0 }); assert!(!visivel(n));
        mostrar(&Fora { n, pid: std::process::id(), area: 0 });
        unsafe { let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); } }
        assert!(visivel(n));
    }
}
