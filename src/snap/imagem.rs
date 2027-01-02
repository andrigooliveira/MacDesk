//! Uma imagem na memoria e o que se faz com ela: recortar, borrar, gravar, ler e copiar.
use crate::ajustes::{TESTE, largo};
use crate::tela::{Tela, quadro};
use std::sync::atomic::Ordering::SeqCst;
use crate::idioma::tr;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::StructuredStorage::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::core::{Result, w};

/// Pontos BGRA, ja multiplicados pela transparencia. `alfa`: ha partes transparentes.
#[derive(Clone, PartialEq)]
pub struct Imagem { pub w: u32, pub h: u32, pub alfa: bool, pub p: Vec<u8> }
impl Imagem {
    pub fn nova(w: u32, h: u32, alfa: bool) -> Imagem { Imagem { w, h, alfa, p: vec![0; w as usize * h as usize * 4] } }
    /// So o pedaco que existe, com um ponto pelo menos.
    pub fn recortar(&self, x: i32, y: i32, w: i32, h: i32) -> Imagem {
        let (a, b) = (x.clamp(0, self.w as i32 - 1), y.clamp(0, self.h as i32 - 1));
        let (w, h) = ((x + w - a).clamp(1, self.w as i32 - a) as usize, (y + h - b).clamp(1, self.h as i32 - b) as usize);
        let (l, a, b) = (self.w as usize * 4, a as usize * 4, b as usize);
        let mut p = Vec::with_capacity(w * h * 4);
        for y in b..b + h { p.extend_from_slice(&self.p[y * l + a..][..w * 4]); }
        Imagem { w: w as u32, h: h as u32, alfa: self.alfa, p }
    }
    pub fn ponto(&self, x: i32, y: i32) -> (u8, u8, u8) { let i = (y.clamp(0, self.h as i32 - 1) as usize * self.w as usize + x.clamp(0, self.w as i32 - 1) as usize) * 4; (self.p[i + 2], self.p[i + 1], self.p[i]) }
    /// Menor, pela media dos pontos.
    pub fn reduzir(&self, k: f64) -> Imagem {
        if k >= 1.0 { return self.clone(); }
        let (w, h) = (((self.w as f64 * k).round() as u32).max(1), ((self.h as f64 * k).round() as u32).max(1));
        let r = unsafe { com(|f| { let e = f.CreateBitmapScaler()?; e.Initialize(&fonte(f, self)?, w, h, WICBitmapInterpolationModeFant)?; let mut i = Imagem::nova(w, h, self.alfa); e.CopyPixels(std::ptr::null(), w * 4, &mut i.p)?; Ok(i) }) };
        r.unwrap_or_else(|_| self.clone())
    }
    /// Sobre branco, para o que nao conhece transparencia.
    pub fn lisa(&self) -> Imagem {
        if !self.alfa { return self.clone(); }
        let mut i = self.clone();
        for p in i.p.chunks_exact_mut(4) { let s = 255 - p[3]; for c in &mut p[..3] { *c = c.saturating_add(s); } p[3] = 255; }
        Imagem { alfa: false, ..i }
    }
    pub fn png(&self) -> Result<Vec<u8>> { unsafe { com(|f| comprimir(f, self, false)) } }
    pub fn comprimida(&self, jpg: bool) -> Result<Vec<u8>> { unsafe { com(|f| if jpg { comprimir(f, &self.lisa(), true) } else { comprimir(f, self, false) }) } }
    /// Grava ao lado e troca: uma queda no meio nao estraga o que ja existia.
    pub fn gravar(&self, caminho: &str) -> std::io::Result<()> {
        let jpg = caminho.to_lowercase().ends_with(".jpg") || caminho.to_lowercase().ends_with(".jpeg");
        let b = self.comprimida(jpg).map_err(|e| std::io::Error::other(e.message()))?;
        let novo = format!("{caminho}.tmp");
        std::fs::write(&novo, b)?;
        std::fs::rename(&novo, caminho)
    }
    pub fn abrir(caminho: &str) -> Option<Imagem> {
        Imagem::de_bytes(&std::fs::read(caminho).ok()?)
    }
    pub fn de_bytes(b: &[u8]) -> Option<Imagem> {
        unsafe { com(|f| {
            let s = f.CreateStream()?;
            s.InitializeFromMemory(b)?;
            let q = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
            let c = f.CreateFormatConverter()?;
            c.Initialize(&q, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
            let (mut w, mut h) = (0, 0);
            c.GetSize(&mut w, &mut h)?;
            if w == 0 || h == 0 || w as u64 * h as u64 > 500_000_000 { return Err(E_FAIL.into()); }
            let mut i = Imagem::nova(w, h, false);
            c.CopyPixels(std::ptr::null(), w * 4, &mut i.p)?;
            i.alfa = i.p.chunks_exact(4).any(|p| p[3] != 255);
            Ok(i)
        }) }.ok()
    }
    /// O que `f` desenhar em um quadro deste tamanho, em pontos reais. Vai em faixas: o Windows nao aceita um quadro muito alto.
    pub fn desenhar(w: u32, h: u32, alfa: bool, f: impl Fn(&Tela)) -> Option<Imagem> {
        const FAIXA: u32 = 4096;
        unsafe {
            let t = Tela::nova(true).ok()?;
            let dc = CreateCompatibleDC(None);
            let mut i = Imagem { w, h, alfa, p: Vec::with_capacity(w as usize * h as usize * 4) };
            let mut ok = true;
            for y in (0..h).step_by(FAIXA as usize) {
                let a = (h - y).min(FAIXA);
                let Some((b, p)) = quadro(dc, w as i32, a as i32) else { ok = false; break };
                let antes = SelectObject(dc, b.into());
                ok &= t.pintar(dc, w as i32, a as i32, 1.0, crate::tela::tinta(0), || t.em(0.0, -(y as f32), 1.0, || f(&t))).is_ok();
                let _ = GdiFlush();
                i.p.extend_from_slice(std::slice::from_raw_parts(p, w as usize * a as usize * 4));
                SelectObject(dc, antes);
                let _ = DeleteObject(b.into());
            }
            let _ = DeleteDC(dc);
            if !alfa { for p in i.p.chunks_exact_mut(4) { p[3] = 255; } }
            ok.then_some(i)
        }
    }
    /// Um pedaco pequeno e borrado, para o fundo fosco dos paineis.
    pub fn fosca(&self, raio: f64) -> Imagem { let mut i = self.reduzir(0.25); let (w, h) = (i.w as usize, i.h as usize); borrar(&mut i.p, w, h, raio * 0.25); i }
}
unsafe fn com<T>(f: impl FnOnce(&IWICImagingFactory) -> Result<T>) -> Result<T> { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); f(&CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?) } }
unsafe fn fonte(f: &IWICImagingFactory, i: &Imagem) -> Result<IWICBitmap> { unsafe { f.CreateBitmapFromMemory(i.w, i.h, if i.alfa { &GUID_WICPixelFormat32bppPBGRA } else { &GUID_WICPixelFormat32bppBGR }, i.w * 4, &i.p) } }
unsafe fn comprimir(f: &IWICImagingFactory, i: &Imagem, jpg: bool) -> Result<Vec<u8>> {
    unsafe {
        let s = CreateStreamOnHGlobal(HGLOBAL::default(), true)?;
        let e = f.CreateEncoder(if jpg { &GUID_ContainerFormatJpeg } else { &GUID_ContainerFormatPng }, std::ptr::null())?;
        e.Initialize(&s, WICBitmapEncoderNoCache)?;
        let (mut q, mut o) = (None, None);
        e.CreateNewFrame(&mut q, &mut o)?;
        let q = q.ok_or(E_FAIL)?;
        if let Some(o) = o.as_ref().filter(|_| jpg) { let mut n = largo("ImageQuality"); let _ = o.Write(1, &PROPBAG2 { pstrName: windows::core::PWSTR(n.as_mut_ptr()), ..Default::default() }, &windows::Win32::System::Variant::VARIANT::from(0.92f32)); }
        q.Initialize(o.as_ref())?;
        q.SetSize(i.w, i.h)?;
        let mut formato = if i.alfa { GUID_WICPixelFormat32bppBGRA } else { GUID_WICPixelFormat24bppBGR };
        q.SetPixelFormat(&mut formato)?;
        q.WriteSource(&WICConvertBitmapSource(&formato, &fonte(f, i)?)?, std::ptr::null())?;
        q.Commit()?;
        e.Commit()?;
        let g = GetHGlobalFromStream(&s)?;
        let mut t = STATSTG::default();
        s.Stat(&mut t, STATFLAG_NONAME)?;
        let p = GlobalLock(g) as *const u8;
        if p.is_null() { return Err(E_FAIL.into()); }
        let b = std::slice::from_raw_parts(p, t.cbSize as usize).to_vec();
        let _ = GlobalUnlock(g);
        Ok(b)
    }
}

/// Um SVG, desenhado ja no tamanho pedido para nao perder nitidez. So vale o que esta nele: o Direct2D nao busca nada de fora.
pub fn vetor(arquivo: &str, maior: u32) -> std::result::Result<Imagem, String> {
    let b = std::fs::read(arquivo).map_err(|e| e.to_string())?;
    if b.len() > 8 << 20 { return Err(tr("o SVG é grande demais").into()); }
    let (w, h) = medida_do_vetor(&String::from_utf8_lossy(&b)).ok_or(tr("o SVG está vazio ou não tem tamanho"))?;
    let k = maior as f32 / w.max(h);
    let feito = std::cell::Cell::new(false);
    let i = Imagem::desenhar(((w * k).round() as u32).max(1), ((h * k).round() as u32).max(1), true, |t| unsafe {
        use windows::Win32::Graphics::Direct2D::{Common::D2D_SIZE_F, ID2D1DeviceContext5}; use windows::core::Interface;
        let Some(s) = windows::Win32::UI::Shell::SHCreateMemStream(Some(&b)) else { return };
        let Ok(c) = t.rt.cast::<ID2D1DeviceContext5>() else { return };
        let Ok(v) = c.CreateSvgDocument(&s, D2D_SIZE_F { width: w, height: h }) else { return };
        t.em(0.0, 0.0, k, || c.DrawSvgDocument(&v));
        feito.set(true);
    });
    i.filter(|i| feito.get() && i.p.chunks_exact(4).any(|p| p[3] != 0)).ok_or(tr("este SVG usa recursos que não dá para desenhar").into())
}
/// Largura e altura, ou as do quadro que ele diz mostrar.
fn medida_do_vetor(t: &str) -> Option<(f32, f32)> {
    let de = t.find("<svg")?; let c = &t[de..de + t[de..].find('>')?];
    let valor = |n: &str| { let i = c.match_indices(n).map(|m| m.0).find(|i| c[..*i].ends_with(|x: char| x.is_whitespace()) && c[i + n.len()..].trim_start().starts_with('='))?; let r = c[i + n.len()..].trim_start()[1..].trim_start(); let a = r.chars().next().filter(|a| "\"'".contains(*a))?; r[1..].split(a).next() };
    let num = |t: &str| t.trim().trim_end_matches("px").parse::<f32>().ok().filter(|n| n.is_finite() && *n > 0.0);
    if let (Some(w), Some(h)) = (valor("width").and_then(num), valor("height").and_then(num)) { return Some((w, h)); }
    let v: Vec<f32> = valor("viewBox")?.split(|c: char| c.is_whitespace() || c == ',').filter_map(|n| n.parse().ok()).collect();
    (v.len() == 4 && v[2] > 0.0 && v[3] > 0.0).then(|| (v[2], v[3]))
}
/// Desfoque quase gaussiano: duas medias corridas em cada direcao. O custo nao depende do raio.
pub fn borrar(p: &mut [u8], w: usize, h: usize, raio: f64) {
    let s = raio / 2.0;
    let r = (((6.0 * s * s + 1.0).sqrt() - 1.0) / 2.0).round() as i64;
    if r < 1 || w == 0 || h == 0 { return; }
    let mut q = vec![0u8; p.len()];
    for _ in 0..2 { for y in 0..h { linha(p, &mut q, y * w * 4, w, 4, r); } for x in 0..w { linha(&q, p, x * 4, h, w * 4, r); } }
}
fn linha(de: &[u8], para: &mut [u8], base: usize, n: usize, passo: usize, r: i64) {
    let (fim, total) = (n as i64 - 1, (2 * r + 1) as u32);
    let em = |i: i64| base + i.clamp(0, fim) as usize * passo;
    let mut soma = [0u32; 4];
    for i in -r..=r { let e = em(i); for c in 0..4 { soma[c] += de[e + c] as u32; } }
    for i in 0..n as i64 {
        let e = em(i);
        for c in 0..4 { para[e + c] = ((soma[c] + total / 2) / total) as u8; }
        let (entra, sai) = (em(i + r + 1), em(i - r));
        for c in 0..4 { soma[c] = soma[c] + de[entra + c] as u32 - de[sai + c] as u32; }
    }
}
pub fn blocos(i: &mut Imagem, lado: usize) {
    let (w, h) = (i.w as usize, i.h as usize);
    for y in (0..h).step_by(lado) { for x in (0..w).step_by(lado) {
        let (b, d) = ((y + lado).min(h), (x + lado).min(w));
        let (mut s, n) = ([0u32; 4], ((b - y) * (d - x)) as u32);
        for l in y..b { for p in i.p[(l * w + x) * 4..(l * w + d) * 4].chunks_exact(4) { for c in 0..4 { s[c] += p[c] as u32; } } }
        let cor = s.map(|s| (s / n) as u8);
        for l in y..b { for p in i.p[(l * w + x) * 4..(l * w + d) * 4].chunks_exact_mut(4) { p.copy_from_slice(&cor); } }
    } }
}
/// Uma forma preta e borrada, para a sombra: `f` desenha a forma.
pub fn sombra(w: u32, h: u32, raio: f64, forca: f64, f: impl Fn(&Tela)) -> Option<Imagem> {
    let mut i = Imagem::desenhar(w, h, true, f)?;
    borrar(&mut i.p, w as usize, h as usize, raio);
    for p in i.p.chunks_exact_mut(4) { p.copy_from_slice(&[0, 0, 0, (p[3] as f64 * forca) as u8]); }
    Some(i)
}

// ---- Area de transferencia ----

pub enum Copia<'a> { Foto(&'a Imagem), Texto(&'a str), Arquivo(&'a str) }
pub type Preparado = Vec<(u32, Vec<u8>)>;
/// O PNG demora: da para preparar em outra linha. `png`: ja comprimido, se houver.
pub fn preparar(c: Copia, png: Option<Vec<u8>>) -> Preparado {
    match c {
        Copia::Texto(t) => vec![(13, largo(t).iter().flat_map(|c| c.to_le_bytes()).collect())],
        Copia::Arquivo(c) => { let mut b = vec![0u8; 20]; (b[0], b[16]) = (20, 1); b.extend(c.encode_utf16().chain([0, 0]).flat_map(|c| c.to_le_bytes())); vec![(15, b)] }
        Copia::Foto(i) => {
            let l = i.lisa();
            let mut b = Vec::with_capacity(40 + l.p.len());
            for v in [40u32, l.w, l.h] { b.extend(v.to_le_bytes()); }
            b.extend([1, 0, 32, 0]); b.extend([0; 24]);
            for q in l.p.chunks_exact(l.w as usize * 4).rev() { b.extend_from_slice(q); }
            // Quem entende PNG recebe tambem a transparencia.
            let mut v = vec![];
            if let Some(p) = png.or_else(|| i.png().ok()) { v.push((unsafe { RegisterClipboardFormatW(w!("PNG")) }, p)); }
            v.push((8, b));
            v
        }
    }
}
pub fn copiar(h: isize, c: Copia) -> bool { copiar_pronto(h, &preparar(c, None)) }
/// `h`: uma janela nossa, que passa a ser a dona do que foi copiado. No ensaio nada e tocado.
pub fn copiar_pronto(h: isize, v: &Preparado) -> bool {
    if TESTE.load(SeqCst) { return true; }
    unsafe {
        if !(0..10).any(|i| { if i > 0 { std::thread::sleep(std::time::Duration::from_millis(30)); } OpenClipboard(Some(HWND(h as *mut _))).is_ok() }) { return false; }
        let _ = EmptyClipboard();
        let ok = v.iter().filter(|(f, b)| {
            let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, b.len()) else { return false };
            let p = GlobalLock(g) as *mut u8;
            if p.is_null() { let _ = GlobalFree(Some(g)); return false; }
            std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len());
            let _ = GlobalUnlock(g);
            SetClipboardData(*f, Some(HANDLE(g.0))).is_ok() || { let _ = GlobalFree(Some(g)); false }
        }).count();
        let _ = CloseClipboard();
        ok == v.len()
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    fn faixa(alfa: bool) -> Imagem { let mut i = Imagem::nova(40, 30, alfa); for (n, p) in i.p.chunks_exact_mut(4).enumerate() { let a = if alfa && n % 2 == 0 { 0 } else { 255 }; p.copy_from_slice(&if a == 0 { [0; 4] } else { [n as u8, 90, 200, 255] }); } i }
    #[test] fn grava_e_le_igual() {
        let d = std::env::temp_dir().join(format!("snap-img-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for alfa in [false, true] { let (i, c) = (faixa(alfa), d.join(format!("{alfa}.png")).display().to_string()); i.gravar(&c).unwrap(); assert!(Imagem::abrir(&c).unwrap() == i, "alfa {alfa}"); }
        let j = d.join("x.jpg").display().to_string();
        faixa(true).gravar(&j).unwrap();
        let j = Imagem::abrir(&j).unwrap();
        assert_eq!((j.w, j.h, j.alfa), (40, 30, false));
        let _ = std::fs::remove_dir_all(d);
    }
    #[test] fn recorta_so_o_que_existe() {
        let i = faixa(false);
        let r = i.recortar(-5, 28, 10, 10);
        assert_eq!((r.w, r.h), (5, 2));
        assert_eq!(r.p[..4], i.p[28 * 40 * 4..][..4]);
        assert_eq!((i.recortar(99, 99, 5, 5).w, i.reduzir(0.5).w), (1, 20));
    }
    #[test] fn borrao_guarda_a_media_e_bloco_iguala() {
        let mut p = vec![100u8; 20 * 20 * 4];
        borrar(&mut p, 20, 20, 6.0);
        assert!(p.iter().all(|c| *c == 100));
        let mut i = faixa(false);
        blocos(&mut i, 8);
        assert_eq!(i.ponto(0, 0), i.ponto(7, 7));
    }
}
#[cfg(test)]
mod testes_do_vetor {
    use super::*;
    #[test] fn desenha_um_svg() {
        let a = std::env::temp_dir().join(format!("macdesk-{}.svg", std::process::id()));
        std::fs::write(&a, r##"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 10"><rect width="10" height="10" fill="#FF0000"/></svg>"##).unwrap();
        let i = vetor(&a.display().to_string(), 200).unwrap();
        assert_eq!((i.w, i.h), (200, 100));
        assert_eq!((i.ponto(50, 50), i.p[(50 * 200 + 150) * 4 + 3]), ((255, 0, 0), 0));
        std::fs::write(&a, "<svg></svg>").unwrap();
        assert!(vetor(&a.display().to_string(), 200).is_err());
        let _ = std::fs::remove_file(a);
        assert_eq!(medida_do_vetor("<svg stroke-width='3' width='24px' height=\"12\">"), Some((24.0, 12.0)));
    }
}
