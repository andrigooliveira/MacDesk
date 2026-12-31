//! As anotacoes do editor, o recorte e o fundo bonito. Os pontos sao os da imagem original, e tudo continua editavel ate salvar.
use super::imagem::{Imagem, blocos, borrar};
use super::peca::{Mosaico, elipse};
use crate::tela::*;
use std::cell::OnceCell;
use std::mem::ManuallyDrop;
use std::rc::Rc;
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::core::{Interface, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fer { Ponteiro, Seta, Linha, Caixa, Elipse, Lapis, Marcador, Texto, Numero, Esconder, Recortar, Fundo }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cobre { Blocos, Desfoque, Tarja }
pub type P = (f32, f32);
#[derive(Clone, PartialEq, Debug)]
pub struct Marca { pub tipo: Fer, pub pontos: Vec<P>, pub cor: u32,
    /// De 1 a 20, como no controle; `unid` leva para pontos.
    pub tam: f32, pub unid: f32, pub texto: String, pub numero: u32, pub cobre: Cobre }
pub fn dist(a: P, b: P) -> f32 { (a.0 - b.0).hypot(a.1 - b.1) }
fn entre(a: P, b: P) -> Area { super::veu::entre(a, b) }
fn v2(p: P) -> Vector2 { Vector2 { X: p.0, Y: p.1 } }
pub fn letras(texto: &str, tam: f32) -> Option<IDWriteTextLayout> {
    thread_local! { static DW: Option<IDWriteFactory> = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).ok() }; }
    DW.with(|d| unsafe {
        let d = d.as_ref()?;
        let f = d.CreateTextFormat(w!("Segoe UI Variable Text"), None, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, tam, w!("pt-br")).ok()?;
        let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
        d.CreateTextLayout(&texto.encode_utf16().collect::<Vec<_>>(), &f, 100000.0, 100000.0).ok()
    })
}
/// Uma forma feita a mao.
fn forma(d: &Tela, comeco: P, fechada: bool, f: impl FnOnce(&ID2D1GeometrySink)) -> Result<ID2D1PathGeometry> {
    unsafe {
        let g = d.fabrica.CreatePathGeometry()?;
        let s = g.Open()?;
        s.BeginFigure(v2(comeco), if fechada { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
        f(&s);
        s.EndFigure(if fechada { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
        s.Close()?;
        Ok(g)
    }
}
fn pena(d: &Tela, quadrada: bool) -> Result<ID2D1StrokeStyle> { let c = if quadrada { D2D1_CAP_STYLE_SQUARE } else { D2D1_CAP_STYLE_ROUND }; unsafe { d.fabrica.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES { startCap: c, endCap: c, dashCap: c, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 10.0, ..Default::default() }, None) } }
/// O que `f` desenhar sai recortado pela forma e com a mesma transparencia, mesmo onde se sobrepoe.
fn camada(d: &Tela, g: Option<ID2D1Geometry>, forca: f32, f: impl FnOnce()) {
    unsafe {
        let Ok(c) = d.rt.CreateLayer(None) else { return };
        let inf = D2D_RECT_F { left: -1e9, top: -1e9, right: 1e9, bottom: 1e9 };
        let mut p = D2D1_LAYER_PARAMETERS { contentBounds: inf, geometricMask: ManuallyDrop::new(g), maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, maskTransform: Matrix3x2::identity(), opacity: forca, ..Default::default() };
        d.rt.PushLayer(&p, &c);
        f();
        d.rt.PopLayer();
        ManuallyDrop::drop(&mut p.geometricMask);
    }
}
fn clara(c: u32) -> bool { (c >> 16 & 255) as f32 * 0.3 + (c >> 8 & 255) as f32 * 0.59 + (c & 255) as f32 * 0.11 > 150.0 }

impl Marca {
    pub fn traco(&self) -> f32 { self.tam * self.unid }
    pub fn letra(&self) -> f32 { (9.0 + self.tam * 3.2) * self.unid }
    fn raio(&self) -> f32 { (8.0 + self.tam * 1.7) * self.unid }
    pub fn duas_pontas(&self) -> bool { matches!(self.tipo, Fer::Seta | Fer::Linha) }
    pub fn em_caixa(&self) -> bool { matches!(self.tipo, Fer::Caixa | Fer::Elipse | Fer::Esconder) }
    pub fn quadro(&self) -> Area { entre(self.pontos[0], *self.pontos.last().unwrap()) }
    /// Um toque sem arrastar nao deixa nada.
    pub fn vazia(&self) -> bool { match self.tipo { Fer::Texto => self.texto.trim().is_empty(), Fer::Numero => false, Fer::Lapis | Fer::Marcador => self.pontos.len() < 2, _ => dist(self.pontos[0], *self.pontos.last().unwrap()) < 4.0 } }
    pub fn limites(&self) -> Area {
        let p = self.pontos[0];
        match self.tipo {
            Fer::Texto => { let mut m = DWRITE_TEXT_METRICS::default(); if let Some(l) = letras(&self.texto, self.letra()) { unsafe { let _ = l.GetMetrics(&mut m); } } area(p.0, p.1, m.widthIncludingTrailingWhitespace.max(8.0), m.height.max(8.0)) }
            Fer::Numero => { let r = self.raio(); area(p.0 - r, p.1 - r, r * 2.0, r * 2.0) }
            _ => self.pontos.iter().fold(area(p.0, p.1, 0.0, 0.0), |a, p| a.junto(area(p.0, p.1, 0.0, 0.0))),
        }
    }
    pub fn mover(&mut self, d: P) { for p in &mut self.pontos { *p = (p.0 + d.0, p.1 + d.1); } }
    /// O ponto esta no traco. `solto` aceita tambem o lado de dentro.
    pub fn acerta(&self, p: P, folga: f32, solto: bool) -> bool {
        let f = folga + self.traco() / 2.0;
        if matches!(self.tipo, Fer::Texto | Fer::Numero | Fer::Esconder) { return self.limites().folga(4.0).tem(p.0, p.1); }
        if self.em_caixa() { let r = self.quadro(); return r.folga(f).tem(p.0, p.1) && (solto || !(r.w > f * 2.0 && r.h > f * 2.0 && r.folga(-f).tem(p.0, p.1))); }
        let longe = |a: P, b: P| { let (dx, dy) = (b.0 - a.0, b.1 - a.1); let l = dx * dx + dy * dy; let t = if l == 0.0 { 0.0 } else { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l).clamp(0.0, 1.0) }; dist(p, (a.0 + dx * t, a.1 + dy * t)) };
        self.pontos.windows(2).any(|v| longe(v[0], v[1]) <= f * if self.tipo == Fer::Marcador { 3.0 } else { 1.0 })
    }
    fn curva(&self, d: &Tela) -> Result<ID2D1PathGeometry> {
        let p = &self.pontos;
        forma(d, p[0], false, |s| unsafe { for i in 1..p.len().saturating_sub(1) { s.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT { point1: v2(p[i]), point2: v2(((p[i].0 + p[i + 1].0) / 2.0, (p[i].1 + p[i + 1].1) / 2.0)) }); } s.AddLine(v2(*p.last().unwrap())); })
    }
    /// A seta cresce da ponta fina ate a cabeca.
    fn seta(&self, d: &Tela) -> Result<ID2D1PathGeometry> {
        let (a, b, g) = (self.pontos[0], self.pontos[1], self.traco());
        let l = dist(a, b);
        if l < 1.0 { return Err(E_FAIL.into()); }
        let (dx, dy) = ((b.0 - a.0) / l, (b.1 - a.1) / l);
        let cabeca = (l * 0.6).min(g * 3.4 + 6.0);
        let (meia, asa) = ((g * 0.62).min(cabeca * 0.3), cabeca * 0.56);
        let em = |p: P, ao_longo: f32, ao_lado: f32| (p.0 + dx * ao_longo - dy * ao_lado, p.1 + dy * ao_longo + dx * ao_lado);
        forma(d, em(a, 0.0, meia * 0.35), true, |s| for p in [em(b, -cabeca * 0.82, meia), em(b, -cabeca, asa), b, em(b, -cabeca, -asa), em(b, -cabeca * 0.82, -meia), em(a, 0.0, -meia * 0.35)] { unsafe { s.AddLine(v2(p)); } })
    }
    fn desenhar(&self, d: &Tela, m: &Materia) -> Result<()> {
        let (cor, g, redonda) = (tinta(self.cor), self.traco(), pena(d, false)?);
        // Um contorno leve da cor oposta: a marca aparece em qualquer fundo.
        let claro = clara(self.cor);
        let (borda, forca) = if claro { (tinta(0xFF000000), 0.4) } else { (tinta(0xFFFFFFFF), 0.8) };
        let fina = Tinta { a: forca, ..borda };
        unsafe {
            match self.tipo {
                Fer::Linha => d.rt.DrawLine(v2(self.pontos[0]), v2(self.pontos[1]), d.cor(cor), g, &redonda),
                Fer::Seta => if let Ok(s) = self.seta(d) { d.rt.FillGeometry(&s, d.cor(cor), None); d.rt.DrawGeometry(&s, d.cor(fina), 1.2 * self.unid, &redonda); },
                Fer::Caixa => d.contorno(self.quadro().folga(g / 2.0), 3.0 * self.unid, cor, g),
                Fer::Elipse => elipse(d, self.quadro(), None, Some((cor, g))),
                Fer::Lapis => d.rt.DrawGeometry(&self.curva(d)?, d.cor(cor), g, &redonda),
                Fer::Marcador => d.rt.DrawGeometry(&self.curva(d)?, d.cor(Tinta { a: 0.42, ..cor }), g * 3.0 + 6.0 * self.unid, &pena(d, true)?),
                Fer::Texto => {
                    let (l, p) = (letras(&self.texto, self.letra()).ok_or(E_FAIL)?, self.pontos[0]);
                    let r = (self.letra() / 18.0).max(1.0);
                    camada(d, None, forca, || for n in 0..16 { let a = n as f32 * std::f32::consts::TAU / 16.0; d.rt.DrawTextLayout(v2((p.0 + a.cos() * r, p.1 + a.sin() * r)), &l, d.cor(borda), D2D1_DRAW_TEXT_OPTIONS_NONE); });
                    d.rt.DrawTextLayout(v2(p), &l, d.cor(cor), D2D1_DRAW_TEXT_OPTIONS_NONE);
                }
                Fer::Numero => {
                    let (r, p) = (self.raio(), self.pontos[0]);
                    let a = area(p.0 - r, p.1 - r, r * 2.0, r * 2.0);
                    elipse(d, a, Some(cor), Some((fina, 1.6 * self.unid)));
                    if let Some(l) = letras(&self.numero.to_string(), r * 1.15) { let mut t = DWRITE_TEXT_METRICS::default(); l.GetMetrics(&mut t)?; d.rt.DrawTextLayout(v2((p.0 - t.width / 2.0, p.1 - t.height / 2.0)), &l, d.cor(tinta(if claro { 0xFF000000 } else { 0xFFFFFFFF })), D2D1_DRAW_TEXT_OPTIONS_NONE); }
                }
                Fer::Esconder if self.cobre == Cobre::Tarja => d.cheio(self.quadro(), 0.0, cor),
                Fer::Esconder => d.cortar(self.quadro(), || m.de(d, if self.cobre == Cobre::Blocos { 1 } else { 2 }).por(d, m.tudo())),
                _ => {}
            }
        }
        Ok(())
    }
}

/// A imagem e as versoes dela em blocos e desfocada, feitas so quando alguem usa. `placas` valem para uma superficie so.
pub struct Materia { pub foto: Rc<Imagem>, pub unid: f32, feitas: Rc<[OnceCell<Imagem>; 2]>, placas: [OnceCell<Mosaico>; 3] }
impl Materia {
    pub fn nova(foto: Rc<Imagem>, unid: f32) -> Materia { Materia { foto, unid, feitas: Default::default(), placas: Default::default() } }
    /// Para outra superficie, sem refazer o que ja foi feito.
    pub fn outra(&self) -> Materia { Materia { foto: self.foto.clone(), unid: self.unid, feitas: self.feitas.clone(), placas: Default::default() } }
    pub fn tudo(&self) -> Area { area(0.0, 0.0, self.foto.w as f32, self.foto.h as f32) }
    fn de(&self, d: &Tela, n: usize) -> &Mosaico {
        self.placas[n].get_or_init(|| Mosaico::novo(d, if n == 0 { &self.foto } else { self.feitas[n - 1].get_or_init(|| {
            let lado = ((11.0 * self.unid).round() as usize).max(6);
            let mut i = (*self.foto).clone();
            // O desfoque tambem passa pelos blocos: so desfocar deixaria o texto recuperavel.
            blocos(&mut i, lado);
            if n == 2 { let (w, h) = (i.w as usize, i.h as usize); borrar(&mut i.p, w, h, lado as f64 * 1.1); }
            i
        }) }))
    }
}

/// O fundo bonito em volta da captura.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cena { pub estilo: usize, pub margem: f32, pub cantos: f32 }
pub const ESTILOS: [(u32, u32); 8] = [(0xFF3FB2FF, 0xFF0A5CFF), (0xFF8E7BFF, 0xFFE15BD6), (0xFFFF9A5C, 0xFFFF4D7E), (0xFF34D9A8, 0xFF1283B8), (0xFFFFD36B, 0xFFFF7A45), (0xFF3A3F58, 0xFF12131C), (0xFFF4F6FA, 0xFFD5DBE6), (0xFFFFFFFF, 0xFFFFFFFF)];
impl Cena {
    pub fn ler(t: &str) -> Cena { let v: Vec<f32> = t.split(';').filter_map(|n| n.trim().parse().ok()).collect(); if let [e, m, c] = v[..] { Cena { estilo: (e.max(0.0) as usize).min(ESTILOS.len() - 1), margem: m.clamp(8.0, 200.0), cantos: c.clamp(0.0, 40.0) } } else { Cena { estilo: 0, margem: 56.0, cantos: 12.0 } } }
    pub fn escrever(self) -> String { format!("{};{};{}", self.estilo, self.margem, self.cantos) }
}
/// De um canto ao outro.
pub fn degrade(d: &Tela, a: Area, raio: f32, cores: (u32, u32)) {
    unsafe {
        let p = [D2D1_GRADIENT_STOP { position: 0.0, color: tinta(cores.0) }, D2D1_GRADIENT_STOP { position: 1.0, color: tinta(cores.1) }];
        let Ok(s) = d.rt.CreateGradientStopCollection(&p, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
        // Num retangulo, a cor do meio passa pelos outros dois cantos.
        let (mx, my) = (a.x + a.w / 2.0, a.y + a.h / 2.0);
        let l = a.w * a.h / (a.w * a.w + a.h * a.h).max(1.0);
        let l = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2 { X: mx - a.h * l, Y: my - a.w * l }, endPoint: Vector2 { X: mx + a.h * l, Y: my + a.w * l } };
        if let Ok(b) = d.rt.CreateLinearGradientBrush(&l, None, &s) { d.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: a.d2d(), radiusX: raio, radiusY: raio }, &b); }
    }
}

/// Tudo o que o editor pode desfazer.
#[derive(Clone, PartialEq, Debug)]
pub struct Doc { pub marcas: Vec<Marca>, pub corte: Area, pub cena: Option<Cena> }
impl Doc {
    pub fn margem(&self, unid: f32) -> f32 { self.cena.map_or(0.0, |c| (c.margem * unid).round()) }
    /// `inteira`: sem recorte nem fundo, para escolher o recorte.
    pub fn medida(&self, m: &Materia, inteira: bool) -> (f32, f32) { if inteira { let t = m.tudo(); (t.w, t.h) } else { let f = self.margem(m.unid) * 2.0; (self.corte.w + f, self.corte.h + f) } }
    /// Com o canto em 0,0. `fora`: a marca que esta sendo digitada.
    pub fn pintar(&self, d: &Tela, m: &Materia, inteira: bool, fora: Option<usize>) {
        let (c, f) = if inteira { (m.tudo(), 0.0) } else { (self.corte, self.margem(m.unid)) };
        let a = area(f, f, c.w, c.h);
        let raio = self.cena.filter(|_| !inteira).map_or(0.0, |s| s.cantos * m.unid);
        if let Some(s) = self.cena.filter(|_| !inteira) {
            degrade(d, area(0.0, 0.0, c.w + f * 2.0, c.h + f * 2.0), 0.0, ESTILOS[s.estilo]);
            // Uma janela ja traz a propria sombra.
            if !m.foto.alfa {
                const N: usize = 40;
                let mut antes = 0.0;
                for i in 1..=N {
                    let t = i as f32 / N as f32;
                    let q = 0.45 * t * t * (3.0 - 2.0 * t);
                    let r = (1.0 - t * 2.0) * 26.0 * m.unid;
                    let b = area(a.x, a.y + 10.0 * m.unid, a.w, a.h).folga(r);
                    if b.w > 0.0 && b.h > 0.0 { d.cheio(b, (raio + r).max(0.0), Tinta { a: 1.0 - (1.0 - q) / (1.0 - antes), ..tinta(0xFF000000) }); }
                    antes = q;
                }
            }
        }
        let dentro = || d.em(f - c.x, f - c.y, 1.0, || {
            m.de(d, 0).por(d, m.tudo());
            // O que esconde fica por baixo das outras.
            for esconde in [true, false] { for (n, q) in self.marcas.iter().enumerate() { if Some(n) != fora && (q.tipo == Fer::Esconder) == esconde { let _ = q.desenhar(d, m); } } }
        });
        if raio > 0.0 { if let Ok(g) = unsafe { d.fabrica.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT { rect: a.d2d(), radiusX: raio, radiusY: raio }) } { camada(d, g.cast().ok(), 1.0, dentro); } } else { d.cortar(a, dentro); }
    }
    pub fn pronta(&self, m: &Materia) -> Option<Imagem> {
        if self.marcas.is_empty() && self.cena.is_none() { let c = self.corte; return Some(m.foto.recortar(c.x as i32, c.y as i32, c.w as i32, c.h as i32)); }
        let ((w, h), m) = (self.medida(m, false), m.outra());
        Imagem::desenhar(w as u32, h as u32, self.cena.is_none() && m.foto.alfa, |d| self.pintar(d, &m, false, None))
    }
}
/// De 45 em 45 graus.
pub fn alinhar(a: P, b: P) -> P { let q = std::f32::consts::FRAC_PI_4; let g = ((b.1 - a.1).atan2(b.0 - a.0) / q).round() * q; let l = dist(a, b); (a.0 + g.cos() * l, a.1 + g.sin() * l) }
pub fn quadrado(a: P, b: P) -> P { let (x, y) = (b.0 - a.0, b.1 - a.1); let l = x.abs().max(y.abs()); (a.0 + if x < 0.0 { -l } else { l }, a.1 + if y < 0.0 { -l } else { l }) }

#[cfg(test)]
mod testes {
    use super::*;
    fn m(t: Fer, p: Vec<P>) -> Marca { Marca { tipo: t, pontos: p, cor: 0xFFFF0000, tam: 4.0, unid: 1.0, texto: String::new(), numero: 1, cobre: Cobre::Blocos } }
    fn foto() -> Rc<Imagem> { let mut i = Imagem::nova(120, 80, false); for (n, p) in i.p.chunks_exact_mut(4).enumerate() { p.copy_from_slice(&[if n % 2 == 0 { 0 } else { 255 }, 200, 10, 255]); } Rc::new(i) }
    #[test] fn acerta_o_traco_e_nao_o_vazio() {
        let c = m(Fer::Caixa, vec![(10.0, 10.0), (90.0, 70.0)]);
        assert!(c.acerta((10.0, 40.0), 3.0, false) && !c.acerta((50.0, 40.0), 3.0, false) && c.acerta((50.0, 40.0), 3.0, true));
        let l = m(Fer::Linha, vec![(0.0, 0.0), (100.0, 0.0)]);
        assert!(l.acerta((50.0, 4.0), 3.0, false) && !l.acerta((50.0, 20.0), 3.0, true) && !l.acerta((120.0, 0.0), 3.0, true));
    }
    #[test] fn sem_mudanca_sai_igual_e_so_recortada() {
        let q = Materia::nova(foto(), 1.0);
        let d = Doc { marcas: vec![], corte: area(20.0, 10.0, 50.0, 30.0), cena: None };
        assert!(d.pronta(&q).unwrap() == q.foto.recortar(20, 10, 50, 30));
    }
    #[test] fn esconder_apaga_e_a_cena_aumenta() {
        let q = Materia::nova(foto(), 1.0);
        let mut d = Doc { marcas: vec![m(Fer::Esconder, vec![(10.0, 10.0), (60.0, 60.0)])], corte: q.tudo(), cena: None };
        let i = d.pronta(&q).unwrap();
        // Dentro as colunas viraram uma cor so; fora continuam.
        assert_eq!(i.ponto(30, 30), i.ponto(31, 30));
        assert_eq!(i.ponto(100, 70), q.foto.ponto(100, 70));
        d.cena = Some(Cena { estilo: 0, margem: 20.0, cantos: 0.0 });
        let i = d.pronta(&q).unwrap();
        assert_eq!((i.w, i.h, i.alfa), (160, 120, false));
        assert_eq!(i.ponto(120, 90), q.foto.ponto(100, 70));
    }
    #[test] fn cena_vai_e_volta() { let c = Cena { estilo: 7, margem: 160.0, cantos: 40.0 }; assert_eq!(Cena::ler(&c.escrever()), c); assert_eq!(Cena::ler("x").margem, 56.0); }
    #[test] fn alinha() { let p = alinhar((0.0, 0.0), (10.0, 1.0)); assert!(p.1.abs() < 0.01); assert_eq!(quadrado((0.0, 0.0), (-5.0, 9.0)), (-9.0, 9.0)); }
}
