//! Um campo de texto de uma linha, desenhado por nos: cursor, selecao, copiar, colar e desfazer.
use crate::tela::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::{DataExchange::*, Memory::*};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

#[derive(Default)]
pub struct Campo { t: Vec<char>, ancora: usize, pub cursor: usize, rolou: f32, casas: Vec<f32>, onde: Area2, antes: Vec<(Vec<char>, usize)>, escrevendo: bool, puxando: bool, /** Uma senha: aparece em pontos, entra, mas nao sai daqui. */ pub segredo: bool }
/// Onde desenhar: o comeco do texto, a selecao e o cursor, em pontos do desenho.
pub struct Riscos { pub x: f32, pub sel: Option<(f32, f32)>, pub cursor: f32, pub mostra: String }
type Area2 = (f32, f32, f32, f32);
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fez { Nada, Moveu, Mudou, Enter, Esc }

impl Campo {
    pub fn texto(&self) -> String { self.t.iter().collect() }
    pub fn vazio(&self) -> bool { self.t.is_empty() }
    pub fn por(&mut self, t: &str) { *self = Campo { t: t.chars().collect(), segredo: self.segredo, ..Default::default() }; (self.ancora, self.cursor) = (self.t.len(), self.t.len()); }
    /// Escolhe do comeco ate `n` letras.
    pub fn escolher(&mut self, n: usize) { (self.ancora, self.cursor) = (0, n.min(self.t.len())); }
    pub fn todo(&mut self) { self.escolher(usize::MAX); }
    fn faixa(&self) -> (usize, usize) { (self.ancora.min(self.cursor), self.ancora.max(self.cursor)) }
    fn guardar(&mut self, escrita: bool) { if !(escrita && self.escrevendo) { self.antes.push((self.t.clone(), self.cursor)); if self.antes.len() > 100 { self.antes.remove(0); } } self.escrevendo = escrita; }
    fn trocar(&mut self, novo: &[char]) { let (a, b) = self.faixa(); self.t.splice(a..b, novo.iter().copied()); self.cursor = a + novo.len(); self.ancora = self.cursor; }
    pub fn letra(&mut self, c: char) -> Fez { if c.is_control() { return Fez::Nada; } let junto = self.ancora == self.cursor; self.guardar(junto); self.trocar(&[c]); Fez::Mudou }
    pub fn colar(&mut self, t: &str) -> Fez { let v: Vec<char> = t.lines().next().unwrap_or("").chars().filter(|c| !c.is_control()).collect(); if v.is_empty() { return Fez::Nada; } self.guardar(false); self.trocar(&v); Fez::Mudou }
    fn palavra(&self, de: usize, frente: bool) -> usize {
        let l = |i: usize| self.t[i].is_alphanumeric();
        let mut i = de;
        if frente { while i < self.t.len() && l(i) { i += 1; } while i < self.t.len() && !l(i) { i += 1; } } else { while i > 0 && !l(i - 1) { i -= 1; } while i > 0 && l(i - 1) { i -= 1; } }
        i
    }
    pub fn tecla(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> Fez {
        let n = self.t.len();
        let ir = |s: &mut Self, p: usize| { s.cursor = p; if !shift { s.ancora = p; } s.escrevendo = false; Fez::Moveu };
        match k {
            VK_RETURN => Fez::Enter, VK_ESCAPE => Fez::Esc,
            VK_LEFT if !shift && !ctrl && self.ancora != self.cursor => { let p = self.faixa().0; ir(self, p) }
            VK_RIGHT if !shift && !ctrl && self.ancora != self.cursor => { let p = self.faixa().1; ir(self, p) }
            VK_LEFT => { let p = if ctrl { self.palavra(self.cursor, false) } else { self.cursor.saturating_sub(1) }; ir(self, p) }
            VK_RIGHT => { let p = if ctrl { self.palavra(self.cursor, true) } else { (self.cursor + 1).min(n) }; ir(self, p) }
            VK_HOME | VK_UP => ir(self, 0), VK_END | VK_DOWN => ir(self, n),
            VK_BACK | VK_DELETE => {
                if self.ancora == self.cursor { let p = match (k == VK_BACK, ctrl) { (true, false) => self.cursor.saturating_sub(1), (true, true) => self.palavra(self.cursor, false), (false, false) => (self.cursor + 1).min(n), (false, true) => self.palavra(self.cursor, true) }; if p == self.cursor { return Fez::Nada; } self.guardar(false); self.ancora = p; } else { self.guardar(false); }
                self.trocar(&[]);
                Fez::Mudou
            }
            VK_A if ctrl => { self.todo(); Fez::Moveu }
            VK_C | VK_X if ctrl => {
                let (a, b) = self.faixa();
                if a == b || self.segredo { return Fez::Nada; }
                unsafe { crate::janela::copiar_texto(HWND::default(), &self.t[a..b].iter().collect::<String>()); }
                if k == VK_C { return Fez::Nada; }
                self.guardar(false);
                self.trocar(&[]);
                Fez::Mudou
            }
            VK_V if ctrl => ler_copiado().map_or(Fez::Nada, |t| self.colar(&t)),
            VK_Z if ctrl => match self.antes.pop() { Some((t, c)) => { (self.t, self.cursor, self.ancora, self.escrevendo) = (t, c, c, false); Fez::Mudou } None => Fez::Nada },
            _ => Fez::Nada,
        }
    }
    fn em(&self, x: f32) -> usize { let x = x - self.onde.0 + self.rolou; self.casas.windows(2).take_while(|p| x > (p[0] + p[1]) / 2.0).count() }
    pub fn apertar(&mut self, x: f32, dupla: bool, shift: bool) {
        let p = self.em(x);
        self.escrevendo = false;
        if dupla { let mut a = p; while a > 0 && self.t[a - 1].is_alphanumeric() { a -= 1; } let mut b = p; while b < self.t.len() && self.t[b].is_alphanumeric() { b += 1; } (self.ancora, self.cursor) = (a, b); return; }
        self.cursor = p;
        if !shift { self.ancora = p; }
        self.puxando = true;
    }
    /// Alcanca as teclas que sao dele; as outras (Enter, Esc, subir e descer) ficam para a janela.
    pub fn quer(k: VIRTUAL_KEY, ctrl: bool) -> bool { matches!(k, VK_LEFT | VK_RIGHT | VK_HOME | VK_END | VK_BACK | VK_DELETE) || ctrl && matches!(k, VK_A | VK_C | VK_X | VK_V | VK_Z) }
    /// O ponto cai onde ele foi desenhado.
    pub fn tem(&self, x: f32, y: f32) -> bool { let o = self.onde; x >= o.0 && x < o.0 + o.2 && y >= o.1 && y < o.1 + o.3 }
    /// Verdadeiro se mudou a selecao.
    pub fn puxar(&mut self, x: f32) -> bool { if !self.puxando { return false; } let p = self.em(x); std::mem::replace(&mut self.cursor, p) != p }
    pub fn soltar(&mut self) { self.puxando = false; }
    /// `vivo`: tem o teclado; `aceso`: o cursor aparece neste instante. `meio`: o texto fica no centro, como sob um icone.
    pub fn pintar(&mut self, d: &Tela, t: &Tema, a: Area, tam: f32, vivo: bool, aceso: bool, meio: bool) {
        let r = self.arrumar(a, meio, |s| d.medida(s, tam, false));
        d.cortar(a, || {
            let (y, h) = (a.y + (a.h - tam * 1.5) / 2.0, tam * 1.5);
            if let Some((i, f)) = r.sel.filter(|_| vivo) { d.cheio(area(i, y, f - i, h), 3.0, Tinta { a: 0.45, ..t.destaque }); }
            d.texto(&r.mostra, area(r.x, a.y, *self.casas.last().unwrap() + 40.0, a.h), tam, false, Lado::Esq, t.texto);
            if vivo && aceso { d.cheio(area(r.cursor.round() - 0.5, y, 1.5, h), 0.0, t.texto); }
        });
    }
    /// Mede o texto e diz onde cada coisa cai em `a`. Serve tambem a quem desenha com outras ferramentas.
    pub fn arrumar(&mut self, a: Area, meio: bool, medida: impl Fn(&str) -> f32) -> Riscos {
        // Cada letra tem o seu lugar medido com as de antes, como o texto inteiro e desenhado.
        let s: String = if self.segredo { "•".repeat(self.t.len()) } else { self.texto() };
        self.casas = s.char_indices().map(|c| c.0).chain([s.len()]).map(|n| if n == 0 { 0.0 } else { medida(&s[..n]) }).collect();
        let (c, w) = (self.casas[self.cursor], *self.casas.last().unwrap());
        self.rolou = if w <= a.w - 2.0 { if meio { (w - a.w) / 2.0 } else { 0.0 } } else { self.rolou.clamp(0.0, w - a.w + 2.0).min(c).max(c - a.w + 2.0) };
        self.onde = (a.x, a.y, a.w, a.h);
        let x = a.x - self.rolou;
        let (i, f) = self.faixa();
        Riscos { x, sel: (i != f).then(|| (x + self.casas[i], x + self.casas[f])), cursor: x + c, mostra: s }
    }
}
pub fn ler_copiado() -> Option<String> {
    unsafe {
        OpenClipboard(None).ok()?;
        let r = GetClipboardData(13).ok().and_then(|h| { let g = HGLOBAL(h.0); let p = GlobalLock(g) as *const u16; if p.is_null() { return None; } let n = GlobalSize(g) / 2; let s = crate::ajustes::de_largo(std::slice::from_raw_parts(p, n)); let _ = GlobalUnlock(g); Some(s) });
        let _ = CloseClipboard();
        r
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    fn escrever(c: &mut Campo, t: &str) { for l in t.chars() { c.letra(l); } }
    #[test] fn escreve_apaga_e_desfaz() {
        let mut c = Campo::default();
        escrever(&mut c, "relatório final.txt");
        c.tecla(VK_LEFT, true, false); c.tecla(VK_LEFT, true, true); c.letra('X');
        assert_eq!(c.texto(), "relatório Xtxt");
        c.tecla(VK_Z, true, false);
        assert_eq!(c.texto(), "relatório final.txt");
        // O que foi escrito de uma vez some de uma vez.
        c.tecla(VK_Z, true, false);
        assert!(c.vazio());
        c.por("ab");
        assert_eq!((c.tecla(VK_DELETE, false, false), c.tecla(VK_BACK, false, false), c.texto().as_str()), (Fez::Nada, Fez::Mudou, "a"));
        c.todo(); c.colar("é\u{7}ç\noutra");
        assert_eq!((c.texto().as_str(), c.cursor), ("éç", 2));
    }
    #[test] fn a_senha_entra_mas_nao_sai() {
        let mut c = Campo { segredo: true, ..Default::default() };
        escrever(&mut c, "abc");
        let r = c.arrumar(area(0.0, 0.0, 100.0, 20.0), false, |s| s.chars().count() as f32 * 5.0);
        assert_eq!((r.mostra.as_str(), r.cursor, r.sel), ("•••", 15.0, None));
        c.tecla(VK_A, true, false);
        // Nem copiar nem recortar mexem nela ou na area de copia.
        assert_eq!((c.tecla(VK_C, true, false), c.tecla(VK_X, true, false), c.texto().as_str()), (Fez::Nada, Fez::Nada, "abc"));
        c.letra('z');
        assert_eq!(c.texto(), "z");
        c.por(""); assert!(c.segredo);
    }
    #[test] fn o_mouse_acha_a_letra() {
        let (d, t) = (Tela::nova(true).unwrap(), tema(true));
        let mut c = Campo::default();
        c.por("um texto que passa da largura do campo");
        c.pintar(&d, &t, area(10.0, 0.0, 80.0, 30.0), 12.5, true, true, false);
        assert!(c.rolou > 0.0);
        c.apertar(1000.0, false, false);
        assert_eq!(c.cursor, c.t.len());
        c.tecla(VK_HOME, false, false);
        c.pintar(&d, &t, area(10.0, 0.0, 80.0, 30.0), 12.5, true, true, false);
        assert_eq!(c.rolou, 0.0);
        c.apertar(10.0, false, false); assert_eq!(c.cursor, 0);
        c.apertar(14.0, true, false); assert_eq!(c.faixa(), (0, 2));
        c.apertar(10.0, false, false); assert!(c.puxar(60.0)); c.soltar(); assert!(!c.puxar(10.0));
    }
}
