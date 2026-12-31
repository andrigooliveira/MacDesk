//! Onde a foto aparece: tamanho, giro e posicao. So contas, para poder testar.
pub const MAIOR: f64 = 32.0;

/// `escala` 1: um ponto da foto por ponto da tela. `x` e `y`: o meio da foto em relacao ao meio do lugar dela, como `vw` e `vh`, sem a escala do Windows.
#[derive(Clone, Copy, Debug)]
pub struct Vista { pub w: f64, pub h: f64, pub vw: f64, pub vh: f64, pub k: f64, pub folga: f64, pub filme: bool, pub escala: f64, pub x: f64, pub y: f64, pub giro: i32, pub ajustada: bool }
impl Default for Vista { fn default() -> Self { Vista { w: 0.0, h: 0.0, vw: 0.0, vh: 0.0, k: 1.0, folga: 16.0, filme: false, escala: 1.0, x: 0.0, y: 0.0, giro: 0, ajustada: true } } }
impl Vista {
    /// O tamanho em escala 1, ja girado.
    pub fn girada(&self) -> (f64, f64) { let (w, h) = (self.w / self.k, self.h / self.k); if self.giro % 180 == 0 { (w, h) } else { (h, w) } }
    /// A escala em que cabe inteira. Foto pequena fica do tamanho dela; video enche o lugar.
    pub fn caber(&self) -> f64 {
        let ((w, h), vw, vh) = (self.girada(), self.vw - self.folga * 2.0, self.vh - self.folga * 2.0);
        if w <= 0.0 || h <= 0.0 || vw <= 0.0 || vh <= 0.0 { return 1.0; }
        (vw / w).min(vh / h).min(if self.filme { MAIOR } else { 1.0 })
    }
    pub fn ajustar(&mut self) { (self.ajustada, self.escala, self.x, self.y) = (true, self.caber(), 0.0, 0.0); }
    /// Muda a escala sem tirar do lugar o ponto sob o mouse.
    pub fn para(&mut self, escala: f64, mx: f64, my: f64) {
        let menor = self.caber();
        let nova = escala.clamp(menor, MAIOR.max(menor));
        let (fx, fy, q) = (mx - self.vw / 2.0, my - self.vh / 2.0, nova / self.escala);
        (self.x, self.y, self.escala) = (fx - (fx - self.x) * q, fy - (fy - self.y) * q, nova);
        self.ajustada = (nova - menor).abs() < 1e-9;
        if self.ajustada { (self.x, self.y) = (0.0, 0.0); }
        self.prender();
    }
    /// Passando pelos 100%, para neles.
    pub fn vezes(&mut self, q: f64, mx: f64, my: f64) {
        let alvo = self.escala * q;
        self.para(if (self.escala < 1.0 && alvo > 1.0) || (self.escala > 1.0 && alvo < 1.0) { 1.0 } else { alvo }, mx, my);
    }
    pub fn trocar(&mut self, mx: f64, my: f64) { if self.ajustada { self.para(if self.caber() < 1.0 { 1.0 } else { 2.0 }, mx, my) } else { self.ajustar() } }
    pub fn girar(&mut self, graus: i32) { self.giro = (self.giro + graus).rem_euclid(360); self.ajustar(); }
    pub fn prender(&mut self) {
        let (w, h) = self.girada();
        let (mx, my) = (((w * self.escala - self.vw) / 2.0).max(0.0), ((h * self.escala - self.vh) / 2.0).max(0.0));
        (self.x, self.y) = (self.x.clamp(-mx, mx), self.y.clamp(-my, my));
    }
    pub fn maior_que_o_lugar(&self) -> bool { let (w, h) = self.girada(); w * self.escala > self.vw + 0.5 || h * self.escala > self.vh + 0.5 }
    /// O lugar mudou de tamanho.
    pub fn caber_em(&mut self, vw: f64, vh: f64, k: f64, folga: f64) {
        (self.vw, self.vh, self.k, self.folga) = (vw, vh, k, folga);
        if self.ajustada || self.escala < self.caber() { self.ajustar(); } else { self.prender(); }
    }
    pub fn nome(&self) -> String { format!("{}%", (self.escala * 100.0).round() as i64) }
}

#[cfg(test)]
mod testes {
    use super::*;
    fn foto(w: f64, h: f64) -> Vista { let mut v = Vista { w, h, ..Default::default() }; v.caber_em(832.0, 632.0, 1.0, 16.0); v }
    #[test] fn cabe_e_nao_cresce() {
        assert_eq!(foto(1600.0, 600.0).escala, 0.5);
        assert_eq!(foto(100.0, 100.0).escala, 1.0);
        let mut f = Vista { w: 100.0, h: 100.0, filme: true, ..Default::default() };
        f.caber_em(832.0, 632.0, 1.0, 16.0);
        assert_eq!(f.escala, 6.0);
    }
    #[test] fn o_ponto_do_mouse_nao_anda() {
        let mut v = foto(8000.0, 6000.0);
        let onde = |v: &Vista| ((500.0 - v.vw / 2.0 - v.x) / v.escala, (400.0 - v.vh / 2.0 - v.y) / v.escala);
        v.para(0.5, 500.0, 400.0);
        let a = onde(&v);
        v.para(2.0, 500.0, 400.0);
        let b = onde(&v);
        assert!((a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6);
        assert!(!v.ajustada && v.maior_que_o_lugar());
    }
    #[test] fn para_nos_cem_e_volta() {
        let mut v = foto(1600.0, 600.0);
        v.vezes(1.9, 0.0, 0.0); v.vezes(1.2, 0.0, 0.0);
        assert_eq!(v.escala, 1.0);
        for _ in 0..40 { v.vezes(1.0 / 1.25, 0.0, 0.0); }
        assert!(v.ajustada && v.x == 0.0 && v.escala == 0.5);
        for _ in 0..90 { v.vezes(1.25, 0.0, 0.0); }
        assert_eq!(v.escala, MAIOR);
        v.x = 1e9; v.prender();
        assert_eq!(v.x, (1600.0 * MAIOR - 832.0) / 2.0);
    }
    #[test] fn gira() { let mut v = foto(1600.0, 600.0); v.girar(-90); assert_eq!((v.giro, v.girada(), v.escala), (270, (600.0, 1600.0), 0.375)); v.girar(90); assert_eq!(v.giro, 0); }
}
