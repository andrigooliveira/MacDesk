//! O Alt+F4 na area de trabalho: desligar, reiniciar, repouso, sair da conta ou bloquear, no meio da tela.
use super::{CASA, ajustes, colar, desenhos, dock, emojis, iniciar, painel, topo};
use crate::snap::peca::{self, Botoes, E, HALO, Jan, Molde, Peca};
use crate::tela::*;
use std::cell::Cell;
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const UM: f32 = 104.0; const VAO: f32 = 8.0; const MARGEM: f32 = 20.0; const TOPO: f32 = 66.0; const ALTA: f32 = 104.0;
const LARGO: f32 = MARGEM * 2.0 + UM * 5.0 + VAO * 4.0; const ALTO: f32 = TOPO + ALTA + 46.0;
const DE: [(&str, &str); 5] = [("power", "Desligar"), ("restart", "Reiniciar"), ("moon", "Repouso"), ("signout", "Sair da conta"), ("lock", "Bloquear")];
thread_local! { static ABERTO: Cell<isize> = const { Cell::new(0) }; }
pub fn fechar() { let j = Jan(ABERTO.take()); if j.viva() { j.fechar(); } }
pub fn alternar() {
    if Jan(ABERTO.get()).viva() { return fechar(); }
    iniciar::fechar(); painel::fechar(); colar::fechar(); emojis::fechar();
    let Some(m) = dock::principal() else { return };
    let (l, a) = (((LARGO + HALO * 2.0) * m.k).ceil() as i32, ((ALTO + HALO * 2.0) * m.k).ceil() as i32);
    let (x, y) = ((m.area.left + m.area.right - l) / 2, (m.area.top + m.area.bottom - a) / 2);
    let Ok(j) = peca::abrir(Molde { titulo: "MacBar Sair".into(), onde: RECT { left: x, top: y, right: x + l, bottom: y + a }, k: m.k, foco: true, casa: CASA, ..Default::default() }, Sair::default()) else { return };
    ABERTO.set(j.0);
    j.pintar_ja();
    j.mostrar(true);
}
/// Nada com o teclado que seja um programa: a area de trabalho, a dock, uma janela nossa que nao se ve, ou ninguem.
pub fn no_vazio() -> bool {
    use crate::files::alheias::classe;
    unsafe {
        let f = GetForegroundWindow();
        if f.is_invalid() || ["Progman", "WorkerW", "MacDesk.Area"].contains(&classe(f.0 as isize).as_str()) { return true; }
        // Minimizada ou em outra area, ela ainda e a dona do teclado: a pessoa nao a ve, e fecharia sem saber.
        if IsIconic(f).as_bool() || !IsWindowVisible(f).as_bool() { return true; }
        let mut p = 0;
        GetWindowThreadProcessId(f, Some(&mut p));
        p == std::process::id() && GetWindowLongPtrW(f, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0
    }
}
/// O Windows pede aos programas que fechem, e quem tem algo a salvar pode segurar.
fn fazer(i: usize) {
    fechar();
    match i { 2 => return topo::energia(1), 4 => return topo::energia(0), _ => {} }
    if topo::de_verdade() { crate::task::acoes::executar("shutdown.exe", ["/s /t 0", "/r /t 0", "", "/l"][i], false); }
}
#[derive(Default)]
struct Sair { qual: usize, b: Botoes<usize> }
impl Peca for Sair {
    fn pintar(&mut self, d: &Tela, _: f32, _: f32) {
        let t = ajustes::tema();
        let c = area(HALO, HALO, LARGO, ALTO);
        super::fundo(d, c, 20.0);
        d.texto("O que o computador deve fazer?", area(c.x, c.y + 22.0, c.w, 24.0), 16.0, true, Lado::Meio, t.texto);
        self.b.v.clear();
        for (i, (s, n)) in DE.into_iter().enumerate() {
            let q = area(c.x + MARGEM + i as f32 * (UM + VAO), c.y + TOPO, UM, ALTA);
            if i == self.qual { d.cheio(q, 14.0, t.aberto); } else if self.b.sobre == Some(i) { d.cheio(q, 14.0, t.sobre); }
            d.colorido(desenhos::de(s), area(q.x + (UM - 38.0) / 2.0, q.y + 18.0, 38.0, 38.0));
            d.texto(n, area(q.x, q.y + 68.0, UM, 20.0), 13.0, i == self.qual, Lado::Meio, t.texto);
            self.b.v.push((q, i, ""));
        }
        d.texto("Setas escolhem, Enter confirma, Esc cancela", area(c.x, c.y + TOPO + ALTA + 13.0, c.w, 18.0), 11.5, false, Lado::Meio, t.fraco);
    }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Move(x, y) => if !self.b.mover(x, y) { return true; },
            E::Saiu => if !self.b.sair() { return true; },
            E::Desce(x, y, _) => if self.b.descer(x, y).is_none() && !area(HALO, HALO, LARGO, ALTO).tem(x, y) { peca::adiar(fechar); },
            E::Sobe(x, y) => if let Some(i) = self.b.subir(x, y) { peca::adiar(move || fazer(i)); },
            E::Tecla(k @ (VK_LEFT | VK_RIGHT | VK_TAB)) => { let volta = k == VK_LEFT || k == VK_TAB && unsafe { GetKeyState(VK_SHIFT.0 as i32) < 0 }; self.qual = (self.qual + if volta { DE.len() - 1 } else { 1 }) % DE.len(); }
            E::Tecla(VK_RETURN) => { let i = self.qual; peca::adiar(move || fazer(i)); }
            E::Tecla(VK_ESCAPE) | E::Foco(false) | E::Fechar => peca::adiar(fechar),
            E::Tema => {}
            _ => return false,
        }
        j.redesenhar();
        true
    }
}
pub fn fotos(destino: &str, k: f32, tom: &str) -> windows::core::Result<()> { peca::foto(&format!("{destino}\\sair-{tom}.bmp"), &mut Sair::default(), LARGO + HALO * 2.0, ALTO + HALO * 2.0, k, if tom == "claro" { 0xFF9AA5B1 } else { 0xFF10202E }) }
