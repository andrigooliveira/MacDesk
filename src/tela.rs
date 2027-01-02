//! O desenho: formas, textos e cores do MacBar, em Direct2D por software (sem carregar o driver de video).
use crate::idioma::tr;
use crate::ajustes::largo;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Gdi::*;
use windows::core::{HSTRING, Interface, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

pub type Tinta = D2D1_COLOR_F;
/// 0xAARRGGBB, como no Theme.cs dos outros apps.
pub const fn tinta(c: u32) -> Tinta { Tinta { a: (c >> 24) as f32 / 255.0, r: (c >> 16 & 255) as f32 / 255.0, g: (c >> 8 & 255) as f32 / 255.0, b: (c & 255) as f32 / 255.0 } }

#[derive(Clone, Copy)]
pub struct Tema { pub fundo: Tinta, pub texto: Tinta, pub fraco: Tinta, pub cartao: Tinta, pub borda: Tinta, pub sobre: Tinta, pub aberto: Tinta, pub trilho: Tinta, pub destaque: Tinta, pub alerta: Tinta, pub lado: Tinta, pub menu: Tinta }
pub fn tema(claro: bool) -> Tema {
    let c = |escuro, cl| tinta(if claro { cl } else { escuro });
    Tema { fundo: c(0xFF1E1E20, 0xFFECECEF), texto: c(0xFFFFFFFF, 0xFF1D1D1F), fraco: c(0xA0FFFFFF, 0xA61D1D1F), cartao: c(0x16FFFFFF, 0xB8FFFFFF), borda: c(0x18FFFFFF, 0x18000000),
        sobre: c(0x1EFFFFFF, 0x10000000), aberto: c(0x30FFFFFF, 0x1C000000), trilho: c(0x40FFFFFF, 0x28000000), destaque: tinta(0xFF0A84FF), alerta: c(0xFFFFB340, 0xFFB25000), lado: c(0xFF262628, 0xFFE2E2E7), menu: c(0xFF2B2B2E, 0xFFF4F4F6) }
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Area { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
pub const fn area(x: f32, y: f32, w: f32, h: f32) -> Area { Area { x, y, w, h } }
impl Area {
    pub fn tem(self, x: f32, y: f32) -> bool { x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h }
    pub fn cruza(self, o: Area) -> bool { self.x < o.x + o.w && o.x < self.x + self.w && self.y < o.y + o.h && o.y < self.y + self.h }
    pub fn folga(self, f: f32) -> Area { area(self.x - f, self.y - f, self.w + f * 2.0, self.h + f * 2.0) }
    pub fn junto(self, o: Area) -> Area { let (x, y) = (self.x.min(o.x), self.y.min(o.y)); area(x, y, (self.x + self.w).max(o.x + o.w) - x, (self.y + self.h).max(o.y + o.h) - y) }
    pub fn d2d(self) -> D2D_RECT_F { D2D_RECT_F { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + self.h } }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Lado { Esq, Meio, Dir }

pub struct Tela { pub rt: ID2D1RenderTarget, dc: Option<ID2D1DCRenderTarget>, pub fabrica: ID2D1Factory, pub imagens: std::cell::RefCell<std::collections::HashMap<usize, ID2D1Bitmap>>, pincel: ID2D1SolidColorBrush, dw: IDWriteFactory, simbolos: Vec<u16>, formatos: std::cell::RefCell<Vec<(u32, IDWriteTextFormat)>> }

/// Nossas janelas: so a sombra do Windows em volta, sem a linha da borda.
pub fn sem_borda(h: HWND) { use windows::Win32::Graphics::Dwm::*; unsafe { let _ = DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR, &DWMWA_COLOR_NONE as *const _ as *const _, 4); } }
/// Quanto cada camada passa do cartao, e o escuro somado ate ela. So entra a que muda ao menos um tom da tela.
fn camadas() -> Vec<(f32, f32)> {
    // Um desfoque de 16 e uma curva normal de desvio 8.
    let normal = |x: f32| 1.0 / (1.0 + (-1.702 * x).exp());
    let (mut v, mut tem) = (vec![], 0.0);
    for i in 0..=48 { let f = 16.0 - i as f32 * 0.5; let alvo = 0.22 * (normal(-f / 8.0) - normal(-2.0)).max(0.0); if alvo - tem >= 1.0 / 255.0 { v.push((f, alvo)); tem = alvo; } }
    v
}
impl Tela {
    /// `alfa`: para a janela que deixa ver o que esta atras.
    pub fn nova(alfa: bool) -> Result<Tela> {
        unsafe {
            let fabrica: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let p = D2D1_RENDER_TARGET_PROPERTIES { r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE, pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: if alfa { D2D1_ALPHA_MODE_PREMULTIPLIED } else { D2D1_ALPHA_MODE_IGNORE } }, dpiX: 96.0, dpiY: 96.0, ..Default::default() };
            let rt = fabrica.CreateDCRenderTarget(&p)?;
            Ok(Tela { dc: Some(rt.clone()), ..Tela::de(rt.cast()?)? })
        }
    }
    /// Os mesmos desenhos em outro lugar, como a placa de video.
    pub fn de(rt: ID2D1RenderTarget) -> Result<Tela> {
        unsafe {
            let fabrica = rt.GetFactory()?;
            let pincel = rt.CreateSolidColorBrush(&tinta(0xFFFFFFFF), None)?;
            Ok(Tela { rt, dc: None, fabrica, imagens: Default::default(), pincel, dw: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?, 
                // O Windows 10 so tem a fonte antiga, com os mesmos codigos.
                simbolos: largo(if std::path::Path::new(&std::env::var("SystemRoot").unwrap_or_default()).join("Fonts\\SegoeIcons.ttf").exists() { "Segoe Fluent Icons" } else { "Segoe MDL2 Assets" }), formatos: Default::default() })
        }
    }
    pub fn prender(&self, dc: HDC, r: &RECT) -> Result<()> { unsafe { self.dc.as_ref().ok_or(E_NOTIMPL)?.BindDC(dc, r) } }
    pub fn pintar(&self, dc: HDC, w: i32, h: i32, escala: f32, fundo: Tinta, f: impl FnOnce()) -> Result<()> {
        unsafe {
            self.prender(dc, &RECT { left: 0, top: 0, right: w, bottom: h })?;
            self.rt.BeginDraw();
            self.rt.SetTransform(&Matrix3x2::scale(escala, escala));
            self.rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            self.rt.Clear(Some(&fundo));
            f();
            self.rt.EndDraw(None, None)
        }
    }
    /// O mesmo desenho, mas so o que cai em `r`, em pontos de tela.
    pub fn pintar_em(&self, dc: HDC, r: &RECT, escala: f32, fundo: Tinta, f: impl FnOnce()) -> Result<()> {
        unsafe {
            self.prender(dc, r)?;
            self.rt.BeginDraw();
            self.rt.SetTransform(&(Matrix3x2::scale(escala, escala) * Matrix3x2::translation(-r.left as f32, -r.top as f32)));
            self.rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            self.rt.Clear(Some(&fundo));
            f();
            self.rt.EndDraw(None, None)
        }
    }
    pub fn cor(&self, c: Tinta) -> &ID2D1SolidColorBrush { unsafe { self.pincel.SetColor(&c); } &self.pincel }
    pub fn cheio(&self, a: Area, raio: f32, c: Tinta) { unsafe { self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: a.d2d(), radiusX: raio, radiusY: raio }, self.cor(c)); } }
    /// A sombra de menus e paineis: preta a 22%, 4 para baixo, com desfoque de 16. Camadas finas que somam para dentro.
    pub fn sombra(&self, a: Area, raio: f32) {
        let mut tem = 0.0;
        for (f, alvo) in camadas() { self.cheio(area(a.x - f, a.y - f + 4.0, a.w + f * 2.0, a.h + f * 2.0), (raio + f).max(0.0), Tinta { r: 0.0, g: 0.0, b: 0.0, a: (alvo - tem) / (1.0 - tem) }); tem = alvo; }
    }
    pub fn contorno(&self, a: Area, raio: f32, c: Tinta, grossura: f32) {
        let m = grossura / 2.0;
        unsafe { self.rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: area(a.x + m, a.y + m, a.w - grossura, a.h - grossura).d2d(), radiusX: raio, radiusY: raio }, self.cor(c), grossura, None); }
    }
    pub fn bola(&self, x: f32, y: f32, r: f32, c: Tinta) { self.cheio(area(x - r, y - r, r * 2.0, r * 2.0), r, c) }
    /// Azulejo colorido com um simbolo branco, como nos ajustes do Mac.
    pub fn azulejo(&self, a: Area, cores: (u32, u32), simbolo: &str) {
        self.ladrilho(a, a.w * 0.27, cores);
        self.simbolo(simbolo, a, a.w * 0.58, tinta(0xFFFFFFFF));
    }
    pub fn ladrilho(&self, a: Area, raio: f32, cores: (u32, u32)) {
        unsafe {
            let p = [D2D1_GRADIENT_STOP { position: 0.0, color: tinta(cores.0) }, D2D1_GRADIENT_STOP { position: 1.0, color: tinta(cores.1) }];
            let Ok(s) = self.rt.CreateGradientStopCollection(&p, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
            let l = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2 { X: a.x, Y: a.y }, endPoint: Vector2 { X: a.x, Y: a.y + a.h } };
            if let Ok(b) = self.rt.CreateLinearGradientBrush(&l, None, &s) { self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: a.d2d(), radiusX: raio, radiusY: raio }, &b); }
        }
    }
    /// Icone colorido do MacBar (Icons.cs), numa grade de 24: camadas "cor|desenho" ou, para um traco, "cor~espessura|desenho".
    pub fn colorido(&self, camadas: &str, a: Area) {
        unsafe {
            let mut antes = Matrix3x2::default();
            self.rt.GetTransform(&mut antes);
            self.rt.SetTransform(&(Matrix3x2::scale(a.w / 24.0, a.h / 24.0) * Matrix3x2::translation(a.x, a.y) * antes));
            for c in camadas.split(';') { let _ = self.camada(c); }
            self.rt.SetTransform(&antes);
        }
    }
    fn camada(&self, c: &str) -> Result<()> {
        let (estilo, desenho) = c.split_once('|').unwrap_or(("", c));
        let (cor, traco) = estilo.split_once('~').map_or((estilo, None), |(c, g)| (c, g.parse::<f32>().ok()));
        let (cima, baixo) = match cor { "F" => (0xFFFFE395, 0xFFFFC93C), "H" => (0xFFF2B02E, 0xFFD98F0B), "T" => (0xFF5FE3D0, 0xFF0E8A86), "P" => (0xFFCDA6FF, 0xFF7B46D6), "B" => (0xFF5CC8FF, 0xFF0067C0), "S" => (0xFFC4EEFF, 0xFF58BEF7), "D" => (0xFF2F86E8, 0xFF0B4A9E), "G" => (0xFF7BE08A, 0xFF1B9A4C), "O" => (0xFFFFC15C, 0xFFF0741A), "R" => (0xFFFF8A80, 0xFFD13438), "K" => (0xFFFF9AD0, 0xFFD6408F), "Y" => (0xFFFFE680, 0xFFF5B301), "N" => (0xFFDDE2E8, 0xFF98A2AF), "M" => (0xFF8F99A6, 0xFF4D5662), _ => (0xFFFFFFFF, 0xFFE8EEF6) };
        unsafe {
            let g = self.fabrica.CreatePathGeometry()?;
            let s = g.Open()?;
            riscar(desenho, &s);
            s.Close()?;
            let b = g.GetBounds(None)?;
            let m = traco.unwrap_or(0.0) / 2.0;
            let p = [D2D1_GRADIENT_STOP { position: 0.0, color: tinta(cima) }, D2D1_GRADIENT_STOP { position: 1.0, color: tinta(baixo) }];
            let l = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2 { X: 0.0, Y: b.top - m }, endPoint: Vector2 { X: 0.0, Y: b.bottom + m } };
            let pincel = self.rt.CreateLinearGradientBrush(&l, None, &self.rt.CreateGradientStopCollection(&p, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?)?;
            let Some(t) = traco else { self.rt.FillGeometry(&g, &pincel, None); return Ok(()) };
            let redondo = self.fabrica.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 10.0, ..Default::default() }, None)?;
            self.rt.DrawGeometry(&g, &pincel, t, &redondo);
        }
        Ok(())
    }
    /// Desenha deslocado e em outra escala, dentro do que ja vale.
    pub fn em(&self, x: f32, y: f32, k: f32, f: impl FnOnce()) {
        unsafe {
            let mut antes = Matrix3x2::default();
            self.rt.GetTransform(&mut antes);
            self.rt.SetTransform(&(Matrix3x2::scale(k, k) * Matrix3x2::translation(x, y) * antes));
            f();
            self.rt.SetTransform(&antes);
        }
    }
    /// Pontos BGRA ja multiplicados pela transparencia.
    pub fn imagem(&self, w: u32, h: u32, pontos: &[u8]) -> Option<ID2D1Bitmap> {
        let p = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0 };
        unsafe { self.rt.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(pontos.as_ptr() as *const _), w * 4, &p).ok() }
    }
    pub fn por(&self, b: &ID2D1Bitmap, a: Area, forca: f32) { unsafe { self.rt.DrawBitmap(b, Some(&a.d2d()), forca, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None); } }
    /// Quantos pontos da tela cabem em um do desenho.
    pub fn escala(&self) -> f32 { unsafe { let (mut x, mut y) = (96.0, 96.0); self.rt.GetDpi(&mut x, &mut y); let mut m = Matrix3x2::default(); self.rt.GetTransform(&mut m); x / 96.0 * m.M11 } }
    /// Uma miniatura, com os cantos redondos.
    pub fn retrato(&self, b: &ID2D1Bitmap, a: Area, raio: f32, forca: f32) {
        unsafe {
            let t = b.GetSize();
            let Ok(p) = self.rt.CreateBitmapBrush(b, None, None) else { return };
            p.SetTransform(&(Matrix3x2::scale(a.w / t.width, a.h / t.height) * Matrix3x2::translation(a.x, a.y)));
            p.SetOpacity(forca);
            self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: a.d2d(), radiusX: raio, radiusY: raio }, &p);
        }
    }
    /// A imagem enche a area, cortando o que sobra, com os cantos redondos.
    pub fn preencher(&self, b: &ID2D1Bitmap, a: Area, raio: f32) {
        unsafe {
            let t = b.GetSize();
            let Ok(p) = self.rt.CreateBitmapBrush(b, None, None) else { return };
            let k = (a.w / t.width).max(a.h / t.height);
            p.SetTransform(&(Matrix3x2::scale(k, k) * Matrix3x2::translation(a.x + (a.w - t.width * k) / 2.0, a.y + (a.h - t.height * k) / 2.0)));
            self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: a.d2d(), radiusX: raio, radiusY: raio }, &p);
        }
    }
    pub fn pedaco(&self, b: &ID2D1Bitmap, de: Area, para: Area) { unsafe { self.rt.DrawBitmap(b, Some(&para.d2d()), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, Some(&de.d2d())); } }
    /// O que for desenhado dentro nao passa desta area.
    pub fn cortar(&self, a: Area, f: impl FnOnce()) { unsafe { self.rt.PushAxisAlignedClip(&a.d2d(), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); f(); self.rt.PopAxisAlignedClip(); } }
    /// Um nome em ate duas linhas; a segunda leva o resto e termina em reticencias se nao couber.
    pub fn quebrar(&self, t: &str, w: f32, tam: f32) -> Vec<String> { self.quebrar_em(t, w, tam, 2) }
    /// Em ate `max` linhas; a ultima leva o que sobrar.
    pub fn quebrar_em(&self, t: &str, w: f32, tam: f32, max: usize) -> Vec<String> { self.quebrar_de(t, w, tam, max, false) }
    pub fn quebrar_de(&self, t: &str, w: f32, tam: f32, max: usize, forte: bool) -> Vec<String> {
        let l: Vec<u16> = t.encode_utf16().collect();
        let Some(f) = self.formato(tam, forte, Lado::Esq, false) else { return vec![t.into()] };
        unsafe {
            let Ok(x) = self.dw.CreateTextLayout(&l, &f, w, 1000.0) else { return vec![t.into()] };
            let _ = x.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
            let (mut m, mut n) = ([DWRITE_LINE_METRICS::default(); 64], 0);
            if x.GetLineMetrics(Some(&mut m), &mut n).is_err() || n < 2 { return vec![t.into()]; }
            let (mut de, mut v) = (0, vec![]);
            for i in 0..(n as usize).min(max) { let ate = if i + 1 == max { l.len() } else { (de + m[i].length as usize).min(l.len()) }; v.push(String::from_utf16_lossy(&l[de..ate]).trim().into()); de = ate; }
            v
        }
    }
    pub fn simbolo(&self, s: &str, a: Area, tam: f32, c: Tinta) { self.escrever(s, a, tam, false, Lado::Meio, c, true) }
    pub fn linha(&self, x: f32, y: f32, w: f32, c: Tinta) { self.cheio(area(x, y, w, 1.0), 0.0, c) }
    fn formato(&self, tam: f32, forte: bool, lado: Lado, simbolo: bool) -> Option<IDWriteTextFormat> {
        let chave = (tam * 10.0) as u32 * 16 + simbolo as u32 * 8 + forte as u32 * 4 + lado as u32;
        if let Some(f) = self.formatos.borrow().iter().find(|f| f.0 == chave) { return Some(f.1.clone()); }
        unsafe {
            let fonte = if simbolo { windows::core::PCWSTR(self.simbolos.as_ptr()) } else if tam >= 20.0 { w!("Segoe UI Variable Display") } else { w!("Segoe UI Variable Text") };
            let f = self.dw.CreateTextFormat(fonte, None, if forte { DWRITE_FONT_WEIGHT_SEMI_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL }, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, tam, &HSTRING::from(tr("pt-br"))).ok()?;
            let _ = f.SetTextAlignment(match lado { Lado::Esq => DWRITE_TEXT_ALIGNMENT_LEADING, Lado::Meio => DWRITE_TEXT_ALIGNMENT_CENTER, Lado::Dir => DWRITE_TEXT_ALIGNMENT_TRAILING });
            let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            if let Ok(e) = self.dw.CreateEllipsisTrimmingSign(&f) { let _ = f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &e); }
            self.formatos.borrow_mut().push((chave, f.clone()));
            Some(f)
        }
    }
    /// Um emoji com as cores dele, no meio da area. Os simbolos comuns saem na cor dada.
    pub fn emoji(&self, s: &str, a: Area, tam: f32, c: Tinta) {
        let chave = u32::MAX - (tam * 10.0) as u32;
        let ja = self.formatos.borrow().iter().find(|f| f.0 == chave).map(|f| f.1.clone());
        let Some(f) = ja.or_else(|| unsafe {
            let f = self.dw.CreateTextFormat(w!("Segoe UI Emoji"), None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, tam, &HSTRING::from(tr("pt-br"))).ok()?;
            let _ = f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER); let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER); let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            self.formatos.borrow_mut().push((chave, f.clone()));
            Some(f)
        }) else { return };
        let mut l = largo(s);
        l.pop();
        unsafe { self.rt.DrawText(&l, &f, &a.d2d(), self.cor(c), D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, DWRITE_MEASURING_MODE_NATURAL); }
    }
    /// O texto fica centrado na altura da area e termina em reticencias se nao couber.
    pub fn texto(&self, t: &str, a: Area, tam: f32, forte: bool, lado: Lado, c: Tinta) { self.escrever(t, a, tam, forte, lado, c, false) }
    /// Onde o texto termina, para por algo logo depois.
    pub fn medida(&self, t: &str, tam: f32, forte: bool) -> f32 {
        let mut l = largo(t);
        l.pop();
        let Some(f) = self.formato(tam, forte, Lado::Esq, false) else { return 0.0 };
        unsafe { let mut m = DWRITE_TEXT_METRICS::default(); if let Ok(x) = self.dw.CreateTextLayout(&l, &f, 4000.0, 100.0) { let _ = x.GetMetrics(&mut m); } m.widthIncludingTrailingWhitespace }
    }
    /// Um texto corrido, quebrado nesta largura, em letras de largura igual. Vem com a altura dele.
    pub fn folha(&self, t: &str, w: f32, tam: f32) -> Option<(IDWriteTextLayout, f32)> {
        unsafe {
            let mut l = largo(t);
            l.pop();
            let f = [w!("Cascadia Mono"), w!("Consolas")].into_iter().find_map(|f| { let mut c = None; self.dw.GetSystemFontCollection(&mut c, false).ok()?; let (mut n, mut tem) = (0, windows::core::BOOL(0)); c?.FindFamilyName(f, &mut n, &mut tem).ok()?; tem.as_bool().then_some(f) })?;
            let f = self.dw.CreateTextFormat(f, None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, tam, &HSTRING::from(tr("pt-br"))).ok()?;
            let x = self.dw.CreateTextLayout(&l, &f, w, 1e6).ok()?;
            let mut m = DWRITE_TEXT_METRICS::default();
            x.GetMetrics(&mut m).ok()?;
            Some((x, m.height))
        }
    }
    pub fn por_folha(&self, f: &IDWriteTextLayout, x: f32, y: f32, c: Tinta) { unsafe { self.rt.DrawTextLayout(Vector2 { X: x, Y: y }, f, self.cor(c), D2D1_DRAW_TEXT_OPTIONS_CLIP); } }
    fn escrever(&self, t: &str, a: Area, tam: f32, forte: bool, lado: Lado, c: Tinta, simbolo: bool) {
        if a.w <= 0.0 || t.is_empty() { return; }
        let mut l = largo(t);
        l.pop();
        if let Some(f) = self.formato(tam, forte, lado, simbolo) { unsafe { self.rt.DrawText(&l, &f, &a.d2d(), self.cor(c), D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL); } }
    }
}

/// As ordens M, L, H, V, C, A e Z de um desenho SVG, sempre em posicoes absolutas.
fn riscar(d: &str, s: &ID2D1GeometrySink) {
    let (mut onde, mut aberta) = (Vector2 { X: 0.0, Y: 0.0 }, false);
    for parte in d.split_inclusive(|c: char| c.is_ascii_alphabetic()).zip(d.split(|c: char| c.is_ascii_alphabetic()).skip(1)) {
        let ordem = parte.0.chars().last().unwrap_or('Z');
        let v: Vec<f32> = parte.1.split([',', ' ']).filter_map(|n| n.parse().ok()).collect();
        let n = match ordem { 'H' | 'V' => 1, 'C' => 6, 'A' => 7, _ => 2 };
        let ponto = |v: &[f32]| Vector2 { X: v[0], Y: v[1] };
        unsafe {
            if ordem == 'Z' { if aberta { s.EndFigure(D2D1_FIGURE_END_CLOSED); aberta = false; } continue; }
            for v in v.chunks_exact(n) {
                match ordem {
                    'M' => { if aberta { s.EndFigure(D2D1_FIGURE_END_OPEN); } onde = ponto(v); s.BeginFigure(onde, D2D1_FIGURE_BEGIN_FILLED); aberta = true; continue; }
                    'C' => { onde = ponto(&v[4..]); s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: ponto(v), point2: ponto(&v[2..]), point3: onde }); continue; }
                    'A' => { onde = ponto(&v[5..]); s.AddArc(&D2D1_ARC_SEGMENT { point: onde, size: D2D_SIZE_F { width: v[0], height: v[1] }, rotationAngle: v[2], sweepDirection: if v[4] == 1.0 { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE }, arcSize: if v[3] == 1.0 { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL } }); continue; }
                    'H' => onde.X = v[0],
                    'V' => onde.Y = v[0],
                    _ => onde = ponto(v),
                }
                s.AddLine(onde);
            }
        }
    }
    if aberta { unsafe { s.EndFigure(D2D1_FIGURE_END_OPEN); } }
}

/// Um bitmap de 32 bits, de cima para baixo, e onde estao os pontos dele.
pub unsafe fn quadro(dc: HDC, w: i32, h: i32) -> Option<(HBITMAP, *mut u8)> {
    unsafe {
        let b = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut pontos = std::ptr::null_mut();
        CreateDIBSection(Some(dc), &b, DIB_RGB_COLORS, &mut pontos, None, 0).ok().map(|b| (b, pontos as *mut u8))
    }
}

/// Um desenho direto para um BMP, sem janela.
pub fn foto_bmp(arquivo: &str, w: i32, h: i32, pintar: impl FnOnce(HDC, i32, i32)) -> Result<()> {
    unsafe {
        let dc = CreateCompatibleDC(None);
        let b = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut pontos = std::ptr::null_mut();
        let bmp = CreateDIBSection(Some(dc), &b, DIB_RGB_COLORS, &mut pontos, None, 0)?;
        SelectObject(dc, bmp.into());
        pintar(dc, w, h);
        let _ = GdiFlush();
        let dados = std::slice::from_raw_parts(pontos as *const u8, (w * h * 4) as usize);
        let mut f = vec![b'B', b'M'];
        f.extend((54 + dados.len() as u32).to_le_bytes()); f.extend([0; 4]); f.extend(54u32.to_le_bytes());
        for v in [40u32, w as u32, -h as u32] { f.extend(v.to_le_bytes()); }
        f.extend([1, 0, 32, 0]); f.extend([0; 24]); f.extend(dados);
        let _ = std::fs::write(arquivo, f);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(bmp.into());
        Ok(())
    }
}
