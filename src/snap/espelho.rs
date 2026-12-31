//! A tela inteira direto da placa de video. A captura do Windows depende do Explorer para os monitores; esta, nao.
//! Aqui a imagem vem como o monitor a recebe: de lado num monitor em pe, e sem o mouse. Os dois sao acertados na propria placa.
use super::grafica::Grafica;
use windows::Graphics::DirectX::Direct3D11::IDirect3DSurface;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::core::{Interface, Result};
use windows_numerics::Matrix3x2;

/// O desenho do mouse, em BGRA com a transparencia ja aplicada.
struct Seta { w: u32, h: u32, p: Vec<u8> }
pub struct Espelho { g: Grafica, saida: IDXGIOutput1, copia: Option<IDXGIOutputDuplication>, d: ID2D1DeviceContext, base: Option<(ID3D11Texture2D, ID2D1Bitmap1)>, giro: DXGI_MODE_ROTATION, cursor: bool, seta: Option<ID2D1Bitmap1>, onde: Option<(i32, i32)> }

impl Espelho {
    pub fn novo(monitor: isize, cursor: bool) -> Result<Espelho> {
        unsafe {
            let (placa, saida) = achar(monitor)?;
            let g = Grafica::da_placa(&placa)?;
            let f: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, None)?;
            let d = f.CreateDevice(&g.placa()?)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            d.SetUnitMode(D2D1_UNIT_MODE_PIXELS);
            let mut e = Espelho { g, saida, copia: None, d, base: None, giro: DXGI_MODE_ROTATION_IDENTITY, cursor, seta: None, onde: None };
            e.religar()?;
            Ok(e)
        }
    }
    pub fn grafica(&self) -> &Grafica { &self.g }
    fn religar(&mut self) -> Result<()> {
        self.copia = None;
        let c = unsafe { self.saida.DuplicateOutput(&self.g.aparelho())? };
        self.giro = unsafe { c.GetDesc() }.Rotation;
        self.base = None;
        self.copia = Some(c);
        Ok(())
    }
    /// O pedaco pedido, se algo mudou desde a ultima vez.
    pub fn quadro(&mut self, x: u32, y: u32, w: u32, h: u32) -> Option<IDirect3DSurface> {
        // A tela mudou de medida, um jogo tomou a tela, ou o Windows pediu senha: recomeca quando der.
        if self.copia.is_none() && self.religar().is_err() { return None; }
        match self.colher() { Ok(true) => self.compor(x, y, w, h).ok(), Ok(false) => None, Err(_) => { self.copia = None; None } }
    }
    fn colher(&mut self) -> Result<bool> {
        let Some(c) = self.copia.clone() else { return Ok(false) };
        let mut mudou = false;
        // Tudo o que chegou desde a ultima vez; so o mais novo fica.
        for _ in 0..8 {
            let (mut i, mut r) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
            if let Err(e) = unsafe { c.AcquireNextFrame(0, &mut i, &mut r) } { if e.code() == DXGI_ERROR_WAIT_TIMEOUT { break; } return Err(e); }
            let feito = self.guardar(&c, &i, r);
            unsafe { c.ReleaseFrame()?; }
            mudou |= feito?;
        }
        Ok(mudou && self.base.is_some())
    }
    fn guardar(&mut self, c: &IDXGIOutputDuplication, i: &DXGI_OUTDUPL_FRAME_INFO, r: Option<IDXGIResource>) -> Result<bool> {
        let mut mudou = false;
        if i.LastPresentTime != 0 || self.base.is_none() {
            let t: ID3D11Texture2D = r.ok_or(E_FAIL)?.cast()?;
            if self.base.is_none() {
                let mut q = D3D11_TEXTURE2D_DESC::default();
                unsafe { t.GetDesc(&mut q); }
                let b = self.g.textura(q.Width, q.Height, false)?;
                let f = self.folha(&b, D2D1_BITMAP_OPTIONS_NONE, D2D1_ALPHA_MODE_IGNORE)?;
                self.base = Some((b, f));
            }
            self.g.copiar_tudo(&self.base.as_ref().unwrap().0, &t);
            mudou = true;
        }
        if self.cursor && i.LastMouseUpdateTime != 0 {
            self.onde = i.PointerPosition.Visible.as_bool().then_some((i.PointerPosition.Position.x, i.PointerPosition.Position.y));
            if i.PointerShapeBufferSize > 0 {
                let (mut b, mut n, mut s) = (vec![0u8; i.PointerShapeBufferSize as usize], 0, DXGI_OUTDUPL_POINTER_SHAPE_INFO::default());
                unsafe { c.GetFramePointerShape(b.len() as u32, b.as_mut_ptr() as *mut _, &mut n, &mut s)?; }
                self.seta = desenho(&b, &s).and_then(|s| unsafe { self.d.CreateBitmap(D2D_SIZE_U { width: s.w, height: s.h }, Some(s.p.as_ptr() as *const _), s.w * 4, &jeito(D2D1_BITMAP_OPTIONS_NONE, D2D1_ALPHA_MODE_PREMULTIPLIED)).ok() });
            }
            mudou = true;
        }
        Ok(mudou)
    }
    fn folha(&self, t: &ID3D11Texture2D, o: D2D1_BITMAP_OPTIONS, a: D2D1_ALPHA_MODE) -> Result<ID2D1Bitmap1> { unsafe { self.d.CreateBitmapFromDxgiSurface(&t.cast::<IDXGISurface>()?, Some(&jeito(o, a))) } }
    fn compor(&self, x: u32, y: u32, w: u32, h: u32) -> Result<IDirect3DSurface> {
        let (b, f) = self.base.as_ref().ok_or(E_FAIL)?;
        let mut q = D3D11_TEXTURE2D_DESC::default();
        unsafe { b.GetDesc(&mut q); }
        // Uma nova a cada quadro: o codificador ainda pode estar com a anterior.
        let t = self.g.textura(w, h, false)?;
        let alvo = self.folha(&t, D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_ALPHA_MODE_IGNORE)?;
        unsafe {
            let d = &self.d;
            d.SetTarget(&alvo);
            d.BeginDraw();
            d.Clear(Some(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 1.0 }));
            let m = virar(self.giro, q.Width as f32, q.Height as f32);
            d.SetTransform(&Matrix3x2 { M31: m.M31 - x as f32, M32: m.M32 - y as f32, ..m });
            d.DrawBitmap(f, None, 1.0, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None, None);
            if let (Some(s), Some((a, b))) = (&self.seta, self.onde) {
                d.SetTransform(&Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: (a - x as i32) as f32, M32: (b - y as i32) as f32 });
                d.DrawBitmap(s, None, 1.0, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None, None);
            }
            let r = d.EndDraw(None, None);
            d.SetTarget(None);
            r?;
        }
        Grafica::superficie(&t)
    }
}
fn jeito(o: D2D1_BITMAP_OPTIONS, a: D2D1_ALPHA_MODE) -> D2D1_BITMAP_PROPERTIES1 { D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: a }, dpiX: 96.0, dpiY: 96.0, bitmapOptions: o, ..Default::default() } }
/// A placa em que este monitor esta ligado: so ela o entrega.
fn achar(monitor: isize) -> Result<(IDXGIAdapter1, IDXGIOutput1)> {
    unsafe {
        let f: IDXGIFactory1 = CreateDXGIFactory1()?;
        let mut n = 0;
        while let Ok(p) = f.EnumAdapters1(n) {
            let mut m = 0;
            while let Ok(s) = p.EnumOutputs(m) { if s.GetDesc()?.Monitor.0 as isize == monitor { return Ok((p, s.cast()?)); } m += 1; }
            n += 1;
        }
        Err(DXGI_ERROR_NOT_FOUND.into())
    }
}
/// Do jeito que o monitor recebe para o jeito que se ve.
fn virar(g: DXGI_MODE_ROTATION, w: f32, h: f32) -> Matrix3x2 {
    let m = |a, b, c, d, x, y| Matrix3x2 { M11: a, M12: b, M21: c, M22: d, M31: x, M32: y };
    match g { DXGI_MODE_ROTATION_ROTATE90 => m(0.0, 1.0, -1.0, 0.0, h, 0.0), DXGI_MODE_ROTATION_ROTATE180 => m(-1.0, 0.0, 0.0, -1.0, w, h), DXGI_MODE_ROTATION_ROTATE270 => m(0.0, -1.0, 1.0, 0.0, 0.0, w), _ => m(1.0, 0.0, 0.0, 1.0, 0.0, 0.0) }
}
/// Onde o mouse inverteria o que ha embaixo, vai um cinza, que aparece no claro e no escuro.
fn desenho(b: &[u8], s: &DXGI_OUTDUPL_POINTER_SHAPE_INFO) -> Option<Seta> {
    const INVERTE: [u8; 4] = [128, 128, 128, 255];
    let (w, passo) = (s.Width as usize, s.Pitch as usize);
    let mono = s.Type == DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MONOCHROME.0 as u32;
    // No de duas cores, a metade de cima diz o que e transparente e a de baixo, a cor.
    let h = if mono { s.Height as usize / 2 } else { s.Height as usize };
    if w == 0 || h == 0 || b.len() < passo * s.Height as usize || passo < if mono { w.div_ceil(8) } else { w * 4 } { return None; }
    let mut p = Vec::with_capacity(w * h * 4);
    for y in 0..h { for x in 0..w {
        p.extend(if mono {
            let bit = |y: usize| b[y * passo + x / 8] >> (7 - x % 8) & 1 == 1;
            match (bit(y), bit(y + h)) { (false, false) => [0, 0, 0, 255], (false, true) => [255; 4], (true, false) => [0; 4], (true, true) => INVERTE }
        } else {
            let i = y * passo + x * 4;
            let [c, d, e, a] = [b[i], b[i + 1], b[i + 2], b[i + 3]];
            if s.Type == DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MASKED_COLOR.0 as u32 { if a == 0 { [c, d, e, 255] } else if (c, d, e) == (0, 0, 0) { [0; 4] } else { INVERTE } }
            else { let m = |v: u8| (v as u32 * a as u32 / 255) as u8; [m(c), m(d), m(e), a] }
        });
    } }
    Some(Seta { w: w as u32, h: h as u32, p })
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn cada_canto_vai_para_o_lugar() {
        // Um monitor de 2560x1080 em pe: o canto de cima, a esquerda, de quem olha.
        let em = |g, x: f32, y: f32| { let m = virar(g, 2560.0, 1080.0); (x * m.M11 + y * m.M21 + m.M31, x * m.M12 + y * m.M22 + m.M32) };
        assert_eq!((em(DXGI_MODE_ROTATION_ROTATE90, 0.0, 1080.0), em(DXGI_MODE_ROTATION_ROTATE90, 2560.0, 0.0)), ((0.0, 0.0), (1080.0, 2560.0)));
        assert_eq!((em(DXGI_MODE_ROTATION_ROTATE270, 2560.0, 0.0), em(DXGI_MODE_ROTATION_ROTATE270, 0.0, 1080.0)), ((0.0, 0.0), (1080.0, 2560.0)));
        assert_eq!((em(DXGI_MODE_ROTATION_ROTATE180, 2560.0, 1080.0), em(DXGI_MODE_ROTATION_IDENTITY, 7.0, 9.0)), ((0.0, 0.0), (7.0, 9.0)));
    }
    #[test] fn os_tres_tipos_de_mouse() {
        let s = |t: DXGI_OUTDUPL_POINTER_SHAPE_TYPE, w, h, p| DXGI_OUTDUPL_POINTER_SHAPE_INFO { Type: t.0 as u32, Width: w, Height: h, Pitch: p, ..Default::default() };
        let q = desenho(&[0b0011_0000, 0b0101_0000], &s(DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MONOCHROME, 4, 2, 1)).unwrap();
        assert_eq!((q.w, q.h, &q.p[..]), (4, 1, &[0, 0, 0, 255, 255, 255, 255, 255, 0, 0, 0, 0, 128, 128, 128, 255][..]));
        assert_eq!(desenho(&[200, 100, 50, 128], &s(DXGI_OUTDUPL_POINTER_SHAPE_TYPE_COLOR, 1, 1, 4)).unwrap().p, [100, 50, 25, 128]);
        assert_eq!(desenho(&[1, 2, 3, 0, 0, 0, 0, 255], &s(DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MASKED_COLOR, 2, 1, 8)).unwrap().p, [1, 2, 3, 255, 0, 0, 0, 0]);
        // Um tamanho mentiroso nao quebra.
        assert!(desenho(&[0; 4], &s(DXGI_OUTDUPL_POINTER_SHAPE_TYPE_COLOR, 32, 32, 128)).is_none());
    }
    /// Compara com a copia comum da tela, ponto a ponto, em cada monitor.
    #[test] #[ignore] fn igual_ao_que_se_ve() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
        use super::super::tomada::{alt, larg, monitores, pegar};
        for m in monitores() {
            let (w, h) = (larg(m.area) as u32, alt(m.area) as u32);
            let mut e = Espelho::novo(m.h, false).unwrap();
            let q = std::time::Instant::now();
            let s = loop { if let Some(s) = e.quadro(0, 0, w, h) { break s; } assert!(q.elapsed().as_secs() < 3, "nenhum quadro"); std::thread::sleep(std::time::Duration::from_millis(5)); };
            let espera = q.elapsed();
            let a = e.grafica().ler(&s, w, h).unwrap();
            let b = pegar(m.area, false).unwrap().p;
            let iguais = a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(a, b)| (0..3).all(|i| a[i].abs_diff(b[i]) <= 2)).count() as f64 / (w * h) as f64;
            let q = std::time::Instant::now(); for _ in 0..20 { e.compor(0, 0, w, h).unwrap(); }
            println!("{w}x{h} giro {}: primeiro em {espera:?}, iguais {:.1}%, compor {:?} cada", e.giro.0, iguais * 100.0, q.elapsed() / 20);
            assert!(iguais > 0.9);
        }
    }
}
