//! Os monitores e o papel de parede de cada um, o mesmo que a pessoa escolheu no Windows.
use crate::ajustes::{de_largo, largo};
use crate::tela::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::D2D1_BITMAP_PROPERTIES;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Memory::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PropVariantToUInt16};
use windows::Win32::System::Com::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Shell::*;
use windows::core::{PCWSTR, Result, w};

#[derive(Clone, PartialEq, Debug)]
pub struct Monitor { pub id: String, pub area: RECT, pub livre: RECT, pub k: f32, pub principal: bool }

unsafe extern "system" fn cada(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> windows::core::BOOL {
    unsafe {
        let v = &mut *(l.0 as *mut Vec<Monitor>);
        let mut i = MONITORINFOEXW::default();
        i.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(m, &mut i.monitorInfo).as_bool() {
            let (mut x, mut y) = (96, 96);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            v.push(Monitor { id: de_largo(&i.szDevice), area: i.monitorInfo.rcMonitor, livre: i.monitorInfo.rcWork, k: x as f32 / 96.0, principal: i.monitorInfo.dwFlags & 1 != 0 });
        }
        true.into()
    }
}
pub fn fonte() -> Option<IDesktopWallpaper> { unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL).ok() } }
/// O nome do aparelho nao muda quando outro monitor e desligado; o "DISPLAY1" muda.
pub fn monitores(d: Option<&IDesktopWallpaper>) -> Vec<Monitor> {
    let mut v: Vec<Monitor> = vec![];
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(cada), LPARAM(&mut v as *mut _ as isize));
        let Some(d) = d else { return v };
        for i in 0..d.GetMonitorDevicePathCount().unwrap_or(0) {
            let Ok(p) = d.GetMonitorDevicePathAt(i) else { continue };
            if let Ok(r) = d.GetMonitorRECT(PCWSTR(p.0)) { if let (Some(m), Ok(id)) = (v.iter_mut().find(|m| m.area == r), p.to_string()) { m.id = id; } }
            CoTaskMemFree(Some(p.0 as *const _));
        }
    }
    v
}

/// Os pontos da imagem num arquivo temporario mapeado: na memoria do programa seriam 14 MB por monitor, presos o tempo todo; assim o Windows os guarda e solta como quiser.
pub struct Guardada { vista: MEMORY_MAPPED_VIEW_ADDRESS, arquivo: HANDLE, w: i32, h: i32 }
impl Guardada {
    unsafe fn nova(b: &IWICBitmapSource, w: u32, h: u32) -> Result<Guardada> {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let t = w as usize * h as usize * 4;
        let nome = std::env::temp_dir().join(format!("MacDesk-papel-{}-{}.tmp", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
        unsafe {
            // Some sozinho quando o programa termina, de qualquer jeito.
            let arquivo = CreateFileW(PCWSTR(largo(&nome.display().to_string()).as_ptr()), GENERIC_READ.0 | GENERIC_WRITE.0, FILE_SHARE_MODE(0), None, CREATE_ALWAYS, FILE_ATTRIBUTE_TEMPORARY | FILE_FLAG_DELETE_ON_CLOSE, None)?;
            // Daqui em diante, um erro fecha o que ja abriu.
            let mut g = Guardada { vista: Default::default(), arquivo, w: w as i32, h: h as i32 };
            let m = CreateFileMappingW(arquivo, None, PAGE_READWRITE, (t as u64 >> 32) as u32, t as u32, None)?;
            g.vista = MapViewOfFile(m, FILE_MAP_WRITE, 0, 0, t);
            let _ = CloseHandle(m);
            if g.vista.Value.is_null() { return Err(windows::core::Error::from_thread()); }
            b.CopyPixels(std::ptr::null(), w * 4, std::slice::from_raw_parts_mut(g.vista.Value as *mut u8, t))?;
            Ok(g)
        }
    }
    /// Desenha com o canto em `x`, `y`, so o que cai dentro de `r`.
    fn por(&self, d: &Tela, x: i32, y: i32, r: RECT) {
        let (e, t) = (r.left.max(x), r.top.max(y));
        let (w, h) = (r.right.min(x + self.w) - e, r.bottom.min(y + self.h) - t);
        if w <= 0 || h <= 0 { return; }
        let p = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0 };
        // O pedaco esta dentro da imagem: `e`, `t`, `w` e `h` foram cortados por ela.
        unsafe { let de = (self.vista.Value as *const u8).add((((t - y) * self.w + e - x) * 4) as usize); if let Ok(b) = d.rt.CreateBitmap(D2D_SIZE_U { width: w as u32, height: h as u32 }, Some(de as *const _), self.w as u32 * 4, &p) { d.por(&b, area(e as f32, t as f32, w as f32, h as f32), 1.0); } }
    }
    /// Tira da memoria do programa; se precisar de novo, volta do Windows sem ler a imagem.
    fn soltar(&self) { unsafe { let _ = VirtualUnlock(self.vista.Value, (self.w * self.h * 4) as usize); } }
}
impl Drop for Guardada { fn drop(&mut self) { unsafe { if !self.vista.Value.is_null() { let _ = UnmapViewOfFile(self.vista); } let _ = CloseHandle(self.arquivo); } } }
impl Papel {
    /// Em pontos de tela, contados do canto do monitor.
    pub fn pintar(&self, d: &Tela, r: RECT) {
        let Some(i) = &self.imagem else { return };
        if !self.repete { i.por(d, self.onde.x as i32, self.onde.y as i32, r); return; }
        for y in (r.top / i.h * i.h..r.bottom).step_by(i.h as usize) { for x in (r.left / i.w * i.w..r.right).step_by(i.w as usize) { i.por(d, x, y, r); } }
    }
    pub fn soltar(&self) { if let Some(i) = &self.imagem { i.soltar(); } }
}
pub struct Papel { pub imagem: Option<Guardada>, pub onde: Area, pub repete: bool, pub cor: Tinta }

pub type Quadro = (f64, f64, f64, f64);
/// Que pedaco da imagem aparece e em que parte do monitor, em pontos de tela. `todos`: a area de todos os monitores.
pub fn encaixe(modo: DESKTOP_WALLPAPER_POSITION, w: f64, h: f64, m: RECT, todos: RECT) -> (Quadro, Quadro) {
    let (mw, mh) = ((m.right - m.left) as f64, (m.bottom - m.top) as f64);
    match modo {
        DWPOS_STRETCH => ((0.0, 0.0, w, h), (0.0, 0.0, mw, mh)),
        DWPOS_FIT => { let k = (mw / w).min(mh / h); ((0.0, 0.0, w, h), ((mw - w * k) / 2.0, (mh - h * k) / 2.0, w * k, h * k)) }
        DWPOS_CENTER => { let (a, b) = (w.min(mw), h.min(mh)); (((w - a) / 2.0, (h - b) / 2.0, a, b), ((mw - a) / 2.0, (mh - b) / 2.0, a, b)) }
        DWPOS_TILE => ((0.0, 0.0, w, h), (0.0, 0.0, w, h)),
        DWPOS_SPAN => {
            let (tw, th) = ((todos.right - todos.left) as f64, (todos.bottom - todos.top) as f64);
            let k = (tw / w).max(th / h);
            (((w - tw / k) / 2.0 + (m.left - todos.left) as f64 / k, (h - th / k) / 2.0 + (m.top - todos.top) as f64 / k, mw / k, mh / k), (0.0, 0.0, mw, mh))
        }
        _ => { let k = (mw / w).max(mh / h); (((w - mw / k) / 2.0, (h - mh / k) / 2.0, mw / k, mh / k), (0.0, 0.0, mw, mh)) }
    }
}

fn ler(d: &IDesktopWallpaper, id: PCWSTR) -> Option<String> { unsafe { let s = d.GetWallpaper(id).ok()?; let t = s.to_string().ok(); CoTaskMemFree(Some(s.0 as *const _)); t.filter(|t| !t.is_empty()) } }
/// A imagem deste monitor. Com a mesma em todos, alguns Windows so respondem sem dizer o monitor.
pub fn atual(d: &IDesktopWallpaper, id: &str) -> Option<String> { ler(d, PCWSTR(largo(id).as_ptr())).or_else(|| ler(d, PCWSTR::null())) }
pub const MODOS: [(DESKTOP_WALLPAPER_POSITION, &str); 6] = [(DWPOS_FILL, "Preencher"), (DWPOS_FIT, "Ajustar"), (DWPOS_STRETCH, "Esticar"), (DWPOS_CENTER, "Centralizar"), (DWPOS_TILE, "Lado a lado"), (DWPOS_SPAN, "Estender pelos monitores")];
pub fn modo(d: &IDesktopWallpaper) -> DESKTOP_WALLPAPER_POSITION { unsafe { d.GetPosition().unwrap_or(DWPOS_FILL) } }
/// `id`: so neste monitor; None, em todos.
pub fn trocar(d: &IDesktopWallpaper, imagem: &str, id: Option<&str>) -> bool { let i = id.map(largo); unsafe { d.SetWallpaper(i.as_ref().map_or(PCWSTR::null(), |i| PCWSTR(i.as_ptr())), PCWSTR(largo(imagem).as_ptr())).is_ok() } }
pub fn trocar_modo(d: &IDesktopWallpaper, m: DESKTOP_WALLPAPER_POSITION) -> bool { unsafe { d.SetPosition(m).is_ok() } }
/// 0xRRGGBB.
pub fn cor(d: &IDesktopWallpaper) -> u32 { unsafe { d.GetBackgroundColor() }.map_or(0, |c| (c.0 & 255) << 16 | c.0 & 0xFF00 | c.0 >> 16 & 255) }
pub fn por_cor(d: &IDesktopWallpaper, c: u32) -> bool { unsafe { d.SetBackgroundColor(COLORREF((c & 255) << 16 | c & 0xFF00 | c >> 16 & 255)).is_ok() } }
/// De quanto em quanto tempo ele troca sozinho (0: nao troca) e se em ordem aleatoria.
pub fn rodizio(d: &IDesktopWallpaper) -> (u32, bool) {
    unsafe {
        let (mut o, mut t) = (DESKTOP_SLIDESHOW_OPTIONS::default(), 0);
        let ligado = d.GetStatus().is_ok_and(|s| s.0 & DSS_SLIDESHOW.0 != 0);
        let _ = d.GetSlideshowOptions(&mut o, &mut t);
        (if ligado { t } else { 0 }, o.0 & DSO_SHUFFLEIMAGES.0 != 0)
    }
}
pub fn ajustar_rodizio(d: &IDesktopWallpaper, tempo: u32, embaralha: bool) -> bool { unsafe { d.SetSlideshowOptions(if embaralha { DSO_SHUFFLEIMAGES } else { Default::default() }, tempo).is_ok() } }
pub fn ligar_rodizio(d: &IDesktopWallpaper, pasta: &str, tempo: u32, embaralha: bool) -> bool { crate::casco::conjunto(&[pasta.to_string()]).is_ok_and(|c| unsafe { d.SetSlideshow(&c) }.is_ok()) && ajustar_rodizio(d, tempo, embaralha) }
/// Largura e altura como a foto aparece, sem ler a imagem inteira.
pub fn medida(arquivo: &str) -> Option<(f64, f64)> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let q = f.CreateDecoderFromFilename(PCWSTR(largo(arquivo).as_ptr()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand).ok()?.GetFrame(0).ok()?;
        let (mut w, mut h) = (0, 0);
        q.GetSize(&mut w, &mut h).ok()?;
        let mut v = PROPVARIANT::default();
        let deitada = q.GetMetadataQueryReader().and_then(|r| r.GetMetadataByName(w!("/app1/ifd/{ushort=274}"), &mut v)).is_ok() && matches!(PropVariantToUInt16(&v), Ok(5..=8));
        (w > 0 && h > 0).then_some(if deitada { (h as f64, w as f64) } else { (w as f64, h as f64) })
    }
}
/// As pastas e as imagens de dentro desta, em ordem.
pub fn imagens(pasta: &str) -> (Vec<String>, Vec<String>) {
    use std::os::windows::fs::MetadataExt;
    let (mut p, mut v) = (vec![], vec![]);
    for a in std::fs::read_dir(pasta).into_iter().flatten().flatten() {
        // Escondidos e do sistema ficam de fora.
        let Ok(m) = a.metadata() else { continue };
        if m.file_attributes() & 6 != 0 { continue; }
        let c = a.path();
        if m.is_dir() { p.push(c.display().to_string()); }
        else if c.extension().is_some_and(|e| ["jpg", "jpeg", "png", "bmp", "webp", "jfif", "heic", "tif", "tiff"].contains(&e.to_string_lossy().to_lowercase().as_str())) { v.push(c.display().to_string()); }
    }
    for l in [&mut p, &mut v] { l.sort_by_key(|c| c.to_lowercase()); }
    (p, v)
}

pub fn do_monitor(d: Option<&IDesktopWallpaper>, m: &Monitor, todos: RECT) -> Papel {
    unsafe {
        let mut p = Papel { imagem: None, onde: Area::default(), repete: false, cor: tinta(0xFF1E3A5F) };
        let Some(d) = d else { return p };
        if let Ok(c) = d.GetBackgroundColor() { p.cor = tinta(0xFF000000 | (c.0 & 255) << 16 | c.0 & 0xFF00 | c.0 >> 16 & 255); }
        let Some(arquivo) = atual(d, &m.id) else { return p };
        let modo = d.GetPosition().unwrap_or(DWPOS_FILL);
        if let Ok((i, onde)) = abrir(&arquivo, modo, m.area, todos) { p.imagem = Some(i); p.onde = onde; p.repete = modo == DWPOS_TILE; }
        p
    }
}
unsafe fn abrir(arquivo: &str, modo: DESKTOP_WALLPAPER_POSITION, m: RECT, todos: RECT) -> Result<(Guardada, Area)> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let quadro = f.CreateDecoderFromFilename(PCWSTR(largo(arquivo).as_ptr()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let mut b: IWICBitmapSource = quadro.clone().into();
        // Foto de celular deitada: o giro vem anotado nela.
        let mut v = PROPVARIANT::default();
        let giro = if quadro.GetMetadataQueryReader().and_then(|r| r.GetMetadataByName(w!("/app1/ifd/{ushort=274}"), &mut v)).is_ok() { PropVariantToUInt16(&v).unwrap_or(1) } else { 1 };
        if let Some(t) = match giro { 3 => Some(WICBitmapTransformRotate180), 6 => Some(WICBitmapTransformRotate90), 8 => Some(WICBitmapTransformRotate270), _ => None } {
            let g = f.CreateBitmapFlipRotator()?;
            g.Initialize(&f.CreateBitmapFromSource(&b, WICBitmapCacheOnLoad)?, t)?;
            b = g.into();
        }
        let (mut w, mut h) = (0, 0);
        b.GetSize(&mut w, &mut h)?;
        let (de, para) = encaixe(modo, w as f64, h as f64, m, todos);
        let x = (de.0.round().max(0.0) as i32).min(w as i32 - 1);
        let y = (de.1.round().max(0.0) as i32).min(h as i32 - 1);
        let corte = WICRect { X: x, Y: y, Width: (de.2.round() as i32).clamp(1, w as i32 - x), Height: (de.3.round() as i32).clamp(1, h as i32 - y) };
        if corte.Width != w as i32 || corte.Height != h as i32 { let c = f.CreateBitmapClipper()?; c.Initialize(&b, &corte)?; b = c.into(); }
        let (pw, ph) = ((para.2.round() as u32).max(1), (para.3.round() as u32).max(1));
        if (pw, ph) != (corte.Width as u32, corte.Height as u32) { let s = f.CreateBitmapScaler()?; s.Initialize(&b, pw, ph, WICBitmapInterpolationModeFant)?; b = s.into(); }
        let c = f.CreateFormatConverter()?;
        c.Initialize(&b, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        Ok((Guardada::nova(&c.into(), pw, ph)?, area(para.0.round() as f32, para.1.round() as f32, pw as f32, ph as f32)))
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    const M: RECT = RECT { left: 0, top: 0, right: 1000, bottom: 500 };
    #[test] fn encaixa() {
        // Preencher uma imagem quadrada em um monitor deitado corta em cima e embaixo.
        assert_eq!(encaixe(DWPOS_FILL, 500.0, 500.0, M, M), ((0.0, 125.0, 500.0, 250.0), (0.0, 0.0, 1000.0, 500.0)));
        assert_eq!(encaixe(DWPOS_FIT, 500.0, 500.0, M, M).1, (250.0, 0.0, 500.0, 500.0));
        assert_eq!(encaixe(DWPOS_CENTER, 2000.0, 100.0, M, M), ((500.0, 0.0, 1000.0, 100.0), (0.0, 200.0, 1000.0, 100.0)));
        let todos = RECT { right: 2000, ..M };
        assert_eq!(encaixe(DWPOS_SPAN, 2000.0, 500.0, RECT { left: 1000, right: 2000, ..M }, todos).0, (1000.0, 0.0, 1000.0, 500.0));
    }
}
