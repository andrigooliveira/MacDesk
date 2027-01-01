//! Win+setas com o Explorer fechado: metades, quartos, tela inteira e a troca de tela. As regras sao as do Windows.
use super::programas;
use crate::files::alheias::h;
use crate::snap::tomada::{Monitor, alt, cruzar, larg, monitores};
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Seta { Esq, Dir, Cima, Baixo }
/// Coluna e fila: -1 e 1 sao os lados, 0 e a altura toda.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Lugar { Solta, Cheia, Parte(i32, i32) }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Vai { Nada, Minimiza, Fica(Lugar), /** Na tela deste lado. */ Vizinha(i32, Lugar) }

fn decidir(l: Lugar, s: Seta) -> Vai {
    use {Lugar::*, Vai::*};
    let lado = if s == Seta::Esq { -1 } else { 1 };
    match (l, s) {
        (Solta | Cheia, Seta::Esq | Seta::Dir) => Fica(Parte(lado, 0)),
        (Solta, Seta::Cima) => Fica(Cheia),
        (Cheia, Seta::Cima) => Nada,
        (Cheia, Seta::Baixo) => Fica(Solta),
        (Solta, Seta::Baixo) => Minimiza,
        (Parte(c, f), Seta::Esq | Seta::Dir) if c == lado => Vizinha(lado, Parte(-c, f)),
        (Parte(_, 0), Seta::Esq | Seta::Dir) => Fica(Solta),
        (Parte(c, f), Seta::Esq | Seta::Dir) => Fica(Parte(-c, f)),
        (Parte(_, -1), Seta::Cima) => Fica(Cheia),
        (Parte(_, 1), Seta::Baixo) => Minimiza,
        (Parte(c, f), Seta::Cima) => Fica(Parte(c, f - 1)),
        (Parte(c, f), Seta::Baixo) => Fica(Parte(c, f + 1)),
    }
}
fn parte(t: RECT, c: i32, f: i32) -> RECT {
    let (x, y) = (t.left + larg(t) / 2, t.top + alt(t) / 2);
    RECT { left: if c > 0 { x } else { t.left }, right: if c < 0 { x } else { t.right }, top: if f > 0 { y } else { t.top }, bottom: if f < 0 { y } else { t.bottom } }
}
fn perto(a: RECT, b: RECT) -> bool { [a.left - b.left, a.top - b.top, a.right - b.right, a.bottom - b.bottom].iter().all(|d| d.abs() <= 2) }
/// A tela seguinte para este lado; `volta`: depois da ultima vem a primeira.
fn vizinha(v: &[RECT], de: usize, lado: i32, volta: bool) -> Option<usize> {
    let meio = |i: usize| (v[i].left + v[i].right, v[i].top + v[i].bottom, i);
    let mut o: Vec<usize> = (0..v.len()).collect();
    o.sort_by_key(|i| meio(*i));
    let p = o.iter().position(|i| *i == de)? as i32 + lado;
    let n = o.len() as i32;
    if n < 2 || !volta && !(0..n).contains(&p) { return None; }
    Some(o[p.rem_euclid(n) as usize])
}
/// A mesma posicao relativa em outra tela, sem sair dela.
fn levar(r: RECT, de: RECT, para: RECT) -> RECT {
    let (w, a) = (larg(r).min(larg(para)), alt(r).min(alt(para)));
    let onde = |p: i32, i: i32, t: i32, i2: i32, t2: i32, m: i32| (i2 + ((p - i) as i64 * t2 as i64 / t.max(1) as i64) as i32).clamp(i2, i2 + t2 - m);
    let (x, y) = (onde(r.left, de.left, larg(de), para.left, larg(para), w), onde(r.top, de.top, alt(de), para.top, alt(para), a));
    RECT { left: x, top: y, right: x + w, bottom: y + a }
}

/// Onde a janela estava solta, e onde ela ficou depois da ultima seta.
#[derive(Clone, Copy)]
struct Antes { solta: Option<RECT>, posta: Option<(Lugar, RECT)> }
pub enum Pedido { Seta(Seta), Tela(i32), /** Direto para esta parte da tela. */ Parte(i32, i32), Solta }
/// Numa linha so: um pedido depois do outro, e um programa travado nao para os nossos.
pub fn pedir(p: Pedido) { pedir_em(unsafe { GetForegroundWindow().0 as isize }, p); }
pub fn pedir_em(n: isize, p: Pedido) {
    static LINHA: OnceLock<Sender<(isize, Pedido)>> = OnceLock::new();
    let _ = LINHA.get_or_init(|| {
        let (manda, r) = mpsc::channel();
        crate::casa::linha("bar", move || {
            let mut v: HashMap<isize, Antes> = HashMap::new();
            for (n, p) in r { v.retain(|n, _| crate::files::alheias::viva(*n)); mexer(n, p, &mut v); }
        });
        manda
    }).send((n, p));
}
fn cheia(n: isize) -> bool { unsafe { IsZoomed(h(n)).as_bool() } }
fn esperar(f: impl Fn() -> bool) -> bool { let q = Instant::now(); while !f() { if q.elapsed() > Duration::from_millis(600) { return false; } std::thread::sleep(Duration::from_millis(8)); } true }
fn mexer(n: isize, p: Pedido, v: &mut HashMap<isize, Antes>) {
    if !programas::e_programa(n) || programas::minimizada(n) { return; }
    let q = programas::quadro(n);
    let telas: Vec<Monitor> = monitores();
    let Some(aqui) = (0..telas.len()).max_by_key(|i| { let c = cruzar(q, telas[*i].area); larg(c).max(0) as i64 * alt(c).max(0) as i64 }) else { return };
    let estilo = unsafe { GetWindowLongPtrW(h(n), GWL_STYLE) } as u32;
    let (estica, amplia, baixa) = (estilo & WS_THICKFRAME.0 != 0, estilo & WS_MAXIMIZEBOX.0 != 0, estilo & WS_MINIMIZEBOX.0 != 0);
    // Um jogo ou video na tela inteira fica como esta.
    if !cheia(n) && perto(q, telas[aqui].area) && estilo & WS_CAPTION.0 != WS_CAPTION.0 { return; }
    let livre = telas[aqui].livre;
    let a = v.get(&n).copied().unwrap_or(Antes { solta: None, posta: None });
    let agora = if cheia(n) { Lugar::Cheia } else {
        // Um programa com tamanho minimo nao cabe na metade: vale onde ele parou.
        a.posta.filter(|x| perto(x.1, q)).map(|x| x.0).or_else(|| [-1, 1].iter().flat_map(|c| [0, -1, 1].map(|f| (*c, f))).find(|(c, f)| perto(parte(livre, *c, *f), q)).map(|(c, f)| Lugar::Parte(c, f))).unwrap_or(Lugar::Solta)
    };
    let areas: Vec<RECT> = telas.iter().map(|m| m.area).collect();
    let (para, tela) = match p {
        Pedido::Tela(l) => match vizinha(&areas, aqui, l, true) { Some(t) => (agora, t), None => return },
        Pedido::Parte(c, f) => (Lugar::Parte(c, f), aqui),
        Pedido::Solta => { if agora == Lugar::Solta { return; } (Lugar::Solta, aqui) }
        Pedido::Seta(s) => match decidir(agora, s) {
            Vai::Nada => return,
            Vai::Minimiza => { if baixa { programas::minimizar(n); } return; }
            Vai::Fica(l) => (l, aqui),
            Vai::Vizinha(l, x) => match vizinha(&areas, aqui, l, false) { Some(t) => (x, t), None => return },
        },
    };
    if matches!(para, Lugar::Parte(..)) && !estica || para == Lugar::Cheia && !amplia { return; }
    unsafe {
        if para == Lugar::Cheia && tela == aqui {
            if agora == Lugar::Solta { v.insert(n, Antes { solta: Some(q), posta: None }); }
            let _ = ShowWindowAsync(h(n), SW_MAXIMIZE);
            return;
        }
        if cheia(n) {
            let _ = ShowWindowAsync(h(n), SW_RESTORE);
            if !esperar(|| !cheia(n)) { return; }
            // Da tela inteira ela volta para onde o Windows a guardou.
            if para == Lugar::Solta && tela == aqui && !perto(programas::quadro(n), livre) { let r = programas::quadro(n); if a.posta.is_none_or(|x| !perto(x.1, r)) { v.remove(&n); return; } }
        }
        let q = programas::quadro(n);
        let solta = if agora == Lugar::Solta { Some(q) } else if agora == Lugar::Cheia { a.solta.or(Some(q)) } else { a.solta };
        let l = telas[tela].livre;
        let alvo = match para {
            Lugar::Parte(c, f) => parte(l, c, f),
            Lugar::Solta | Lugar::Cheia => {
                let r = solta.unwrap_or(RECT { left: livre.left + larg(livre) / 5, top: livre.top + alt(livre) / 5, right: livre.right - larg(livre) / 5, bottom: livre.bottom - alt(livre) / 5 });
                // Onde ela estava solta pode ser outra tela.
                if tela != aqui { levar(r, livre, l) } else { r }
            }
        };
        por(n, alvo);
        if para == Lugar::Cheia { let _ = ShowWindowAsync(h(n), SW_MAXIMIZE); }
        v.insert(n, Antes { solta: if para == Lugar::Solta { None } else { solta }, posta: matches!(para, Lugar::Parte(..)).then(|| (para, programas::quadro(n))) });
    }
}
/// `r` e o que se ve: a borda invisivel do Windows fica por fora. Em telas de escalas diferentes a janela muda de medida ao chegar, dai a segunda vez.
fn por(n: isize, r: RECT) {
    for _ in 0..3 {
        let (q, mut w) = (programas::quadro(n), RECT::default());
        if perto(q, r) { return; }
        unsafe {
            if GetWindowRect(h(n), &mut w).is_err() { return; }
            let (x, y) = (r.left - (q.left - w.left), r.top - (q.top - w.top));
            let estilo = GetWindowLongPtrW(h(n), GWL_STYLE) as u32;
            let _ = SetWindowPos(h(n), None, x, y, larg(r) + larg(w) - larg(q), alt(r) + alt(w) - alt(q), SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS | if estilo & WS_THICKFRAME.0 == 0 { SWP_NOSIZE } else { SET_WINDOW_POS_FLAGS(0) });
        }
        let q = Instant::now();
        while q.elapsed() < Duration::from_millis(150) && !perto(programas::quadro(n), r) { std::thread::sleep(Duration::from_millis(8)); }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use Lugar::*;
    const T: RECT = RECT { left: 0, top: 28, right: 2560, bottom: 1440 };
    fn andar(l: Lugar, s: &[Seta]) -> Vai { let mut l = l; let mut u = Vai::Nada; for s in s { u = decidir(l, *s); if let Vai::Fica(n) = u { l = n; } } u }
    #[test] fn as_regras_do_windows() {
        use Seta::*;
        assert_eq!([andar(Solta, &[Esq]), andar(Solta, &[Esq, Dir]), andar(Solta, &[Esq, Cima]), andar(Solta, &[Esq, Cima, Cima]), andar(Solta, &[Esq, Cima, Baixo])], [Vai::Fica(Parte(-1, 0)), Vai::Fica(Solta), Vai::Fica(Parte(-1, -1)), Vai::Fica(Cheia), Vai::Fica(Parte(-1, 0))]);
        assert_eq!([andar(Solta, &[Cima]), andar(Solta, &[Cima, Baixo]), andar(Solta, &[Cima, Baixo, Baixo]), andar(Solta, &[Dir, Baixo, Baixo]), andar(Solta, &[Dir, Baixo, Esq]), andar(Cheia, &[Cima])], [Vai::Fica(Cheia), Vai::Fica(Solta), Vai::Minimiza, Vai::Minimiza, Vai::Fica(Parte(-1, 1)), Vai::Nada]);
        assert_eq!([andar(Solta, &[Dir, Dir]), andar(Solta, &[Esq, Cima, Esq])], [Vai::Vizinha(1, Parte(-1, 0)), Vai::Vizinha(-1, Parte(1, -1))]);
    }
    #[test] fn as_partes_cobrem_a_tela() {
        assert_eq!((parte(T, -1, 0), parte(T, 1, 0)), (RECT { right: 1280, ..T }, RECT { left: 1280, ..T }));
        assert_eq!((parte(T, -1, -1), parte(T, 1, 1)), (RECT { right: 1280, bottom: 734, ..T }, RECT { left: 1280, top: 734, ..T }));
    }
    #[test] fn a_tela_do_lado() {
        let v = [RECT { left: 2560, top: -560, right: 3640, bottom: 2000 }, T];
        assert_eq!([vizinha(&v, 1, 1, false), vizinha(&v, 0, 1, false), vizinha(&v, 0, 1, true), vizinha(&v, 0, -1, false), vizinha(&v[..1], 0, 1, true)], [Some(0), None, Some(1), Some(1), None]);
    }
    #[test] fn chega_inteira_na_outra_tela() {
        let p = RECT { left: 2560, top: -560, right: 3640, bottom: 2000 };
        for r in [T, RECT { left: 2300, top: 1200, right: 2900, bottom: 1700 }, RECT { left: -50, top: 0, right: 400, bottom: 300 }] { let q = levar(r, T, p); assert!(q.left >= p.left && q.top >= p.top && q.right <= p.right && q.bottom <= p.bottom, "{q:?}"); }
    }
}
