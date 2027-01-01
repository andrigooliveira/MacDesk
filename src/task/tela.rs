//! O que so o MacTask desenha: o logo, os historicos e os icones dos programas.
use crate::task::desempenho::PONTOS;
use crate::task::icones::{Icone, LADO};
pub use crate::tela::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows_numerics::Vector2;

impl Tela {
    pub fn recorte(&self, a: Area, f: impl FnOnce()) { unsafe { self.rt.PushAxisAlignedClip(&a.d2d(), D2D1_ANTIALIAS_MODE_ALIASED); f(); self.rt.PopAxisAlignedClip(); } }
    /// O menu: so a sombra, sem borda.
    pub fn cartao_de_menu(&self, a: Area, t: &Tema) { self.sombra(a, 12.0); self.cheio(a, 12.0, t.menu); }
    /// Painel que flutua: pergunta ou aviso.
    pub fn flutuante(&self, a: Area, raio: f32, t: &Tema) {
        for i in (1..=7).rev() { let m = i as f32 * 2.0; self.cheio(area(a.x - m, a.y - m + 4.0, a.w + m * 2.0, a.h + m * 2.0), raio + m, tinta(0x0A000000)); }
        self.cheio(a, raio, t.menu);
        self.contorno(a, raio, t.trilho, 1.0);
    }
    /// O icone de um programa, guardado para as proximas vezes.
    pub fn icone(&self, i: &Icone, a: Area) {
        let mut m = self.imagens.borrow_mut();
        if m.len() > 700 { m.clear(); }
        if !m.contains_key(&i.id) { let Some(b) = self.imagem(LADO as u32, LADO as u32, unsafe { std::slice::from_raw_parts(i.pontos.as_ptr() as *const u8, (LADO * LADO * 4) as usize) }) else { return }; m.insert(i.id, b); }
        self.por(&m[&i.id], a, 1.0);
    }
    /// A linha do historico, com o preenchimento claro embaixo.
    pub fn historico(&self, a: Area, v: &[f32], max: f32, c: Tinta, cheio: bool) {
        if v.len() < 2 { return; }
        let passo = a.w / (PONTOS - 1) as f32;
        let ponto = |i: usize| Vector2 { X: a.x + a.w - (v.len() - 1 - i) as f32 * passo, Y: a.y + a.h * (1.0 - (v[i] / max).clamp(0.0, 1.0)) };
        unsafe {
            for cheia in [true, false] {
                if cheia && !cheio { continue; }
                let Ok(g) = self.fabrica.CreatePathGeometry() else { return };
                let Ok(s) = g.Open() else { return };
                s.BeginFigure(ponto(0), if cheia { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
                for i in 1..v.len() { s.AddLine(ponto(i)); }
                if cheia { s.AddLine(Vector2 { X: a.x + a.w, Y: a.y + a.h }); s.AddLine(Vector2 { X: ponto(0).X, Y: a.y + a.h }); }
                s.EndFigure(if cheia { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
                if s.Close().is_err() { return; }
                if cheia { self.rt.FillGeometry(&g, self.cor(Tinta { a: 0.16, ..c }), None); } else { self.rt.DrawGeometry(&g, self.cor(c), 1.5, None); }
            }
        }
    }
}
