//! Programas da Adobe desenham a propria faixa de menus no topo da janela. Com um deles em uso, a barra solta o espaco reservado;
//! maximizado, ele encosta na borda da tela e a faixa vira o lado esquerdo da barra. O programa organiza o conteudo pela area util e se
//! perde se ela mudar enquanto maximiza: por isso o espaco continua solto mesmo com a janela restaurada.
use super::programas;
use crate::files::alheias::{classe, filhas, h};
use crate::snap::tomada::tem;
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

thread_local! { static SABIDAS: RefCell<HashMap<isize, (isize, isize, Instant)>> = RefCell::default(); }
fn vista(n: isize) -> bool { n != 0 && unsafe { IsWindowVisible(h(n)).as_bool() } }
fn lugar(n: isize) -> Option<RECT> { let mut r = RECT::default(); unsafe { GetWindowRect(h(n), &mut r).ok()?; } Some(r) }
/// A faixa de menus e a de opcoes, que fica logo abaixo. Procurar entre centenas de filhas e caro: "nao tem" vale por tres segundos.
fn achar(n: isize) -> Option<(isize, isize)> {
    let c = SABIDAS.with_borrow(|s| s.get(&n).copied()).filter(|c| vista(c.0) || c.2.elapsed().as_secs() < 3).unwrap_or_else(|| {
        let (mut m, mut o) = (0, 0);
        for f in filhas(n) { if !vista(f) { continue; } match classe(f).as_str() { "OWL.MenuBar" => m = f, "OWL.ControlBarContainer" => o = f, _ => {} } if m != 0 && o != 0 { break; } }
        let c = (m, o, Instant::now());
        SABIDAS.with_borrow_mut(|s| { s.retain(|n, _| unsafe { IsWindow(Some(h(*n))).as_bool() }); s.insert(n, c); });
        c
    });
    vista(c.0).then_some((c.0, c.1))
}
fn maximizada(n: isize) -> bool { unsafe { IsZoomed(h(n)).as_bool() } }
/// A janela em foco; para uma caixa de dialogo, a principal do programa.
fn ativa() -> isize { unsafe { GetAncestor(GetForegroundWindow(), GA_ROOTOWNER).0 as isize } }
/// O programa com faixa de menus em uso neste monitor, ou zero.
pub fn em_uso(m: RECT) -> isize {
    let a = ativa();
    let meio = |r: RECT| tem(m, (r.left + r.right) / 2, (r.top + r.bottom) / 2);
    if a != 0 && !programas::minimizada(a) && meio(programas::quadro(a)) && achar(a).is_some() { return a; }
    // O foco pode estar no outro monitor ou numa janela flutuante: vale o que esta logo abaixo da barra.
    programas::abertas().into_iter().find(|n| !programas::minimizada(*n) && tem(programas::quadro(*n), (m.left + m.right) / 2, m.top + 60)).filter(|n| maximizada(*n) && achar(*n).is_some()).unwrap_or(0)
}
/// A faixa, se ja encostou no topo da tela.
pub fn no_topo(n: isize, m: RECT) -> Option<RECT> { if !maximizada(n) { return None; } lugar(achar(n)?.0).filter(|r| r.top < m.top + 8 && r.bottom > m.top + 12) }
/// O programa se perdeu e pos a faixa de opcoes por cima da de menus?
pub fn coberta(n: isize) -> bool { achar(n).filter(|a| vista(a.1)).and_then(|a| lugar(a.0).zip(lugar(a.1))).is_some_and(|(m, o)| o.top < m.bottom - 6 && o.bottom > m.top + 6) }
/// Restaura e maximiza, para ele refazer o arranjo com a area util ja certa.
pub fn refazer(n: isize) -> bool { unsafe { if ativa() != n || IsHungAppWindow(h(n)).as_bool() { return false; } let _ = ShowWindowAsync(h(n), SW_RESTORE); let _ = ShowWindowAsync(h(n), SW_MAXIMIZE); true } }
pub fn esta_maximizada(n: isize) -> bool { maximizada(n) }
