//! O fundo dos paineis: liso, fosco ou de vidro que curva o que esta atras.
//! A curva, o reflexo e o brilho da borda vem do liquid-dom, de Andras Prifer (licenca MIT): https://github.com/AndrewPrifer/liquid-dom
use super::ajustes;
use super::imagem::{Imagem, borrar};
use super::tomada::{alt, larg, pegar};
use windows::Win32::Foundation::RECT;

#[derive(Clone, Copy, PartialEq)]
pub struct Receita { pub liquido: bool, pub cor: [f32; 3], pub tinta: f32, pub borrao: f32, pub fundura: f32, pub borda: f32, pub cores: f32, pub brilho: bool }
pub fn cor_do_tema(claro: bool) -> [f32; 3] { if claro { [1.0; 3] } else { [24.0 / 255.0, 24.0 / 255.0, 28.0 / 255.0] } }
/// Nada: fundo liso.
pub fn receita() -> Option<Receita> {
    let f = ajustes::txt("Backdrop");
    if f == "Solid" { return None; }
    let l = f == "Liquid";
    let n = |c: &str, de: f64, ate: f64, padrao: f64| { let v = ajustes::num(c); (if v == 0.0 && c == "GlassBezel" { padrao } else { v }).clamp(de, ate) as f32 };
    Some(Receita { liquido: l, cor: cor_do_tema(ajustes::claro()), tinta: 0.55 + 0.45 * n("GlassTint", 0.0, 0.9, 0.2), borrao: if l { n("GlassBlur", 0.0, 30.0, 6.0) } else { n("Frost", 4.0, 60.0, 24.0) }, fundura: n("GlassDepth", 0.0, 160.0, 90.0), borda: n("GlassBezel", 4.0, 40.0, 16.0), cores: n("GlassDispersion", 0.0, 0.1, 0.02), brilho: l && ajustes::sim("Outline") })
}
/// `r`: o painel na tela. Guarda o que viu, para so refazer quando algo muda.
#[derive(Default)]
pub struct Vidro { visto: Option<(RECT, Receita, Vec<u8>)>, pub pronto: Option<Imagem> }
impl Vidro {
    pub fn olhar(&mut self, r: RECT, raio: f32, k: f32) -> bool {
        let Some(q) = receita() else { return self.pronto.take().is_some() };
        // Uma folga em volta, para o desfoque e a curva terem de onde tirar.
        let f = if q.liquido { (q.fundura * 0.6 + 24.0) as i32 } else { (q.borrao * 1.5) as i32 };
        let Some(i) = pegar(RECT { left: r.left - f, top: r.top - f, right: r.right + f, bottom: r.bottom + f }, false) else { return false };
        if self.visto.as_ref().is_some_and(|v| v.0 == r && v.1 == q && v.2 == i.p) { return false; }
        self.pronto = Some(fazer(&i, f as f32, larg(r) as u32, alt(r) as u32, raio * k, k, q));
        self.visto = Some((r, q, i.p));
        true
    }
}
/// `i`: o que esta atras, com `folga` pontos a mais de cada lado.
fn fazer(i: &Imagem, folga: f32, w: u32, h: u32, raio: f32, k: f32, q: Receita) -> Imagem { da_metade(i.reduzir(0.5), (folga, folga), w, h, raio, k, q) }
/// O mesmo, com a imagem ja na metade do tamanho. `folga`: onde a peca comeca nela, na medida cheia.
pub fn da_metade(mut b: Imagem, (fx, fy): (f32, f32), w: u32, h: u32, raio: f32, k: f32, q: Receita) -> Imagem {
    let (bw, bh) = (b.w as usize, b.h as usize);
    borrar(&mut b.p, bw, bh, q.borrao as f64 / 2.0);
    let pega = |x: f32, y: f32| -> [f32; 3] {
        let (x, y) = (((x + fx) / 2.0 - 0.5).clamp(0.0, bw as f32 - 1.001), ((y + fy) / 2.0 - 0.5).clamp(0.0, bh as f32 - 1.001));
        let (a, c, u, v) = (x as usize, y as usize, x.fract(), y.fract());
        let (e, l) = ((c * bw + a) * 4, bw * 4);
        std::array::from_fn(|n| { let n = 2 - n; let p = |i: usize| b.p.get(i + n).copied().unwrap_or(0) as f32; ((p(e) * (1.0 - u) + p(e + 4) * u) * (1.0 - v) + (p(e + l) * (1.0 - u) + p(e + l + 4) * u) * v) / 255.0 })
    };
    let t = q.cor;
    let (mw, mh) = (w as f32 / 2.0, h as f32 / 2.0);
    let raio = raio.min(mw).min(mh);
    let borda = ((if q.liquido { q.borda } else { 1.0 }) * k).min(mw.min(mh) * 0.9);
    let brilho = if q.brilho { 0.45 } else { 0.0 };
    let luz = |c: [f32; 3]| c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722;
    let passo = |a: f32, b: f32, x: f32| { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    let mut s = Imagem::nova(w, h, true);
    let linhas = (h as usize).div_ceil(8).max(1);
    std::thread::scope(|e| for (n, faixa) in s.p.chunks_mut(linhas * w as usize * 4).enumerate() {
        e.spawn(move || for (i, p) in faixa.chunks_exact_mut(4).enumerate() {
            let (x, y) = ((i % w as usize) as f32 + 0.5, (n * linhas + i / w as usize) as f32 + 0.5);
            let (cx, cy) = (x - mw, y - mh);
            let (qx, qy) = (cx.abs() - (mw - raio), cy.abs() - (mh - raio));
            let fora = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
            let d = fora + qx.max(qy).min(0.0) - raio;
            if d > 0.5 { continue; }
            let (mut dx, mut dy) = if qx > 0.0 && qy > 0.0 { (qx / fora.max(1e-4), qy / fora.max(1e-4)) } else if qx > qy { (1.0, 0.0) } else { (0.0, 1.0) };
            if cx < 0.0 { dx = -dx; }
            if cy < 0.0 { dy = -dy; }
            let u = 1.0 - (-d / borda).clamp(0.0, 1.0);
            let mut c = if q.liquido && u > 0.0 {
                let alto = (1.0 - u.powi(4)).max(1e-4).sqrt();
                let sobe = (2.0 * u.powi(3) / alto).min(2.2);
                let m = 1.0 / (sobe * sobe + 1.0).sqrt();
                let (nl, nz) = (sobe * m, m);
                let altura = q.fundura + alto * borda;
                // A luz que entra reta e sai torta pela borda.
                let dobra = |ior: f32| { let eta = 1.0 / ior; let r = 1.0 - eta * eta * (1.0 - nz * nz); let g = eta * nz - r.max(0.0).sqrt(); let (l, z) = (g * nl, -eta + g * nz); l / (-z).max(1e-4) * altura };
                std::array::from_fn(|n| { let v = dobra(1.5 + q.cores * (1.0 - n as f32)); pega(x + dx * v, y + dy * v)[n] })
            } else { pega(x, y) };
            let l = luz(c);
            c = c.map(|v| (l + (v - l) * 1.2).clamp(0.0, 1.0));
            let mut r: [f32; 3] = std::array::from_fn(|n| c[n] + (t[n] - c[n]) * q.tinta);
            if brilho > 0.0 && d > -3.0 {
                let espelho = pega(x + dx * 18.0, y + dy * 18.0);
                let mistura = passo(0.2, 0.85, luz(espelho)) * (1.0 - passo(0.35, 0.85, l));
                let g = ((dx - dy) * std::f32::consts::FRAC_1_SQRT_2).powi(2).clamp(0.0, 1.0);
                let b = (d + 2.0).clamp(0.0, 1.0) * (0.35 + 0.65 * g);
                r = std::array::from_fn(|n| r[n] + (espelho[n] - r[n]) * mistura * b + b * brilho);
            }
            let dentro = u * u * 0.1 * brilho * 2.0;
            let a = (0.5 - d).clamp(0.0, 1.0);
            for n in 0..3 { p[2 - n] = ((r[n] + dentro).clamp(0.0, 1.0) * a * 255.0) as u8; }
            p[3] = (a * 255.0) as u8;
        });
    });
    s
}
#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn cantos_abertos_e_meio_fechado() {
        let i = Imagem { w: 200, h: 160, alfa: false, p: vec![120; 200 * 160 * 4] };
        for liquido in [false, true] {
            let v = fazer(&i, 40.0, 120, 80, 20.0, 1.0, Receita { liquido, cor: cor_do_tema(false), tinta: 0.6, borrao: 6.0, fundura: 90.0, borda: 16.0, cores: 0.02, brilho: liquido });
            assert_eq!((v.p[3], v.p[(40 * 120 + 60) * 4 + 3]), (0, 255));
            assert!(v.p.chunks_exact(4).all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]));
        }
    }
}
