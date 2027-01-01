//! Os monitores e o papel de parede de cada um. A escolha e nossa e fica num arquivo nosso: quem a guarda no Windows e o Explorer, e com ele fechado nao da nem para ler.
use crate::ajustes::{Ajustes, TESTE, de_largo, largo};
use std::sync::atomic::Ordering::SeqCst;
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
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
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
            v.push(Monitor { id: aparelho(&i.szDevice), area: i.monitorInfo.rcMonitor, livre: i.monitorInfo.rcWork, k: x as f32 / 96.0, principal: i.monitorInfo.dwFlags & 1 != 0 });
        }
        true.into()
    }
}
/// O nome do monitor mesmo, como o Explorer o chama: nao muda quando outro e desligado; o "DISPLAY1" muda.
fn aparelho(saida: &[u16]) -> String {
    let mut d = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
    let achou = unsafe { EnumDisplayDevicesW(PCWSTR(saida.as_ptr()), 0, &mut d, 1).as_bool() };
    let id = de_largo(&d.DeviceID);
    if achou && !id.is_empty() { id } else { de_largo(saida) }
}
pub fn monitores() -> Vec<Monitor> {
    let mut v: Vec<Monitor> = vec![];
    unsafe { let _ = EnumDisplayMonitors(None, None, Some(cada), LPARAM(&mut v as *mut _ as isize)); }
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

pub const MODOS: [(DESKTOP_WALLPAPER_POSITION, &str); 6] = [(DWPOS_FILL, "Preencher"), (DWPOS_FIT, "Ajustar"), (DWPOS_STRETCH, "Esticar"), (DWPOS_CENTER, "Centralizar"), (DWPOS_TILE, "Lado a lado"), (DWPOS_SPAN, "Estender pelos monitores")];

// ---- A escolha ----

/// `cor`: 0xRRGGBB. `tempo`: de quantos em quantos milesimos troca sozinho; 0, nao troca. `desde`: a ultima troca, em segundos.
#[derive(Clone, PartialEq, Debug)]
pub struct Escolha { pub modo: i32, pub cor: u32, pub tempo: u32, pub embaralha: bool, pub pasta: String, pub desde: u64, /** A dos monitores sem uma so deles. */ pub todos: String, pub por: Vec<(String, String)>, /** O que o Windows dizia usar na ultima vez: se mudar, alguem trocou por la. */ pub windows: String }
impl Default for Escolha { fn default() -> Self { Escolha { modo: DWPOS_FILL.0, cor: 0x1E3A5F, tempo: 0, embaralha: false, pasta: String::new(), desde: 0, todos: String::new(), por: vec![], windows: String::new() } } }
fn arquivo() -> std::path::PathBuf { Ajustes::pasta().join("papel.txt") }
fn agora() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
impl Escolha {
    fn texto(&self) -> String {
        let mut s = format!("modo={}\ncor={:06X}\ntempo={}\nembaralha={}\npasta={}\ndesde={}\nwindows={}\ntodos={}\n", self.modo, self.cor, self.tempo, self.embaralha as u8, self.pasta, self.desde, self.windows, self.todos);
        for (id, c) in &self.por { s += &format!("monitor={id}|{c}\n"); }
        s
    }
    /// Linha que nao se entende fica no valor padrao.
    fn ler(t: &str) -> Escolha {
        let mut e = Escolha::default();
        for (k, v) in t.lines().filter_map(|l| l.split_once('=')) {
            match k {
                "modo" => if let Some(n) = v.parse().ok().filter(|n| MODOS.iter().any(|m| m.0.0 == *n)) { e.modo = n; },
                "cor" => if let Ok(c) = u32::from_str_radix(v, 16) { e.cor = c & 0xFFFFFF; },
                "tempo" => e.tempo = v.parse().ok().filter(|t| *t == 0 || *t >= 60_000).unwrap_or(0),
                "embaralha" => e.embaralha = v == "1",
                "pasta" => e.pasta = v.into(),
                "desde" => e.desde = v.parse().unwrap_or(0),
                "windows" => e.windows = v.into(),
                "todos" => e.todos = v.into(),
                "monitor" => if let Some((id, c)) = v.split_once('|') { e.por.push((id.into(), c.into())); },
                _ => {}
            }
        }
        e
    }
    /// A nossa; antes da primeira troca por aqui, a do Windows.
    pub fn abrir() -> Escolha { std::fs::read_to_string(arquivo()).map_or_else(|_| do_explorer().unwrap_or_else(do_registro), |t| Escolha::ler(&t)) }
    /// Escreve ao lado e troca, para uma queda no meio nao perder nada.
    pub fn guardar(&self) -> bool {
        let (p, a) = (Ajustes::pasta(), arquivo());
        let _ = std::fs::create_dir_all(&p);
        std::fs::write(p.join("papel.novo"), self.texto()).is_ok() && std::fs::rename(p.join("papel.novo"), a).is_ok()
    }
    pub fn modo(&self) -> DESKTOP_WALLPAPER_POSITION { DESKTOP_WALLPAPER_POSITION(self.modo) }
    pub fn de(&self, id: &str) -> &str { self.por.iter().find(|p| p.0 == id).map_or(&self.todos, |p| &p.1) }
    /// So o que muda o desenho.
    pub fn a_vista(self) -> Escolha { Escolha { tempo: 0, embaralha: false, pasta: String::new(), desde: 0, windows: String::new(), ..self } }
    /// `id`: so neste monitor; None, em todos. Escolher uma imagem para a troca sozinha.
    pub fn por(&mut self, imagem: &str, id: Option<&str>) {
        self.tempo = 0;
        let Some(id) = id else { self.todos = imagem.into(); self.por.clear(); return };
        self.por.retain(|p| p.0 != id);
        self.por.push((id.into(), imagem.into()));
    }
    /// Quanto falta para a proxima troca, em milesimos.
    fn falta(&self, agora: u64) -> u64 { (self.tempo as u64).saturating_sub(agora.saturating_sub(self.desde) * 1000) }
    /// Cada monitor com uma imagem diferente, enquanto houver para todos.
    fn girar(&mut self, v: &[String], ids: &[String], agora: u64, sorte: u64) {
        self.desde = agora;
        if v.is_empty() || ids.is_empty() { return; }
        let onde = |c: &str| v.iter().position(|x| x == c);
        let usadas: Vec<usize> = ids.iter().filter_map(|i| onde(self.de(i))).collect();
        let novas: Vec<usize> = if self.embaralha {
            // Embaralha as que nao estao na tela; faltando, entram as que estao.
            let mut r: Vec<usize> = (0..v.len()).filter(|i| !usadas.contains(i)).collect();
            let mut s = sorte | 1;
            for i in (1..r.len()).rev() { s ^= s << 13; s ^= s >> 7; s ^= s << 17; r.swap(i, (s % (i as u64 + 1)) as usize); }
            r.extend(usadas);
            r
        } else { let de = usadas.last().map_or(0, |i| i + 1); (0..v.len()).map(|i| (de + i) % v.len()).collect() };
        self.por = ids.iter().enumerate().map(|(n, i)| (i.clone(), v[novas[n % novas.len()]].clone())).collect();
        self.todos = self.por[0].1.clone();
    }
}
/// Na hora, passa para as proximas da pasta. Diz se trocou e em quanto tempo olhar de novo.
pub fn rodar(ids: &[String]) -> (bool, Option<u32>) {
    let mut e = Escolha::abrir();
    if e.tempo == 0 { return (false, None); }
    let espera = |e: &Escolha| Some(e.falta(agora()).clamp(1000, 3_600_000) as u32);
    // Relogio atrasado de repente nao pode prender a troca.
    if e.desde <= agora() && e.falta(agora()) > 0 { return (false, espera(&e)); }
    let v = imagens(&e.pasta).1;
    e.girar(&v, ids, agora(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64));
    (e.guardar() && !v.is_empty(), espera(&e))
}

// ---- O Windows ----

fn no_registro(nome: &str, chave: &str) -> String {
    let (mut b, mut n) = ([0u16; 1024], 2048u32);
    let ok = unsafe { RegGetValueW(HKEY_CURRENT_USER, PCWSTR(largo(chave).as_ptr()), PCWSTR(largo(nome).as_ptr()), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n)) };
    if ok.is_ok() { de_largo(&b) } else { String::new() }
}
fn o_do_windows() -> String { no_registro("WallPaper", r"Control Panel\Desktop") }
/// So o Explorer sabe a imagem de cada monitor. Com ele fechado, None.
fn do_explorer() -> Option<Escolha> {
    unsafe {
        let d: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL).ok()?;
        let ler = |id: PCWSTR| { let s = d.GetWallpaper(id).ok()?; let t = s.to_string().ok(); CoTaskMemFree(Some(s.0 as *const _)); t.filter(|t| !t.is_empty()) };
        let c = d.GetBackgroundColor().ok()?.0;
        let mut e = Escolha { modo: d.GetPosition().ok()?.0, cor: (c & 255) << 16 | c & 0xFF00 | c >> 16 & 255, todos: ler(PCWSTR::null()).unwrap_or_default(), windows: o_do_windows(), ..Default::default() };
        for m in monitores() { if let Some(c) = ler(PCWSTR(largo(&m.id).as_ptr())) { e.por.push((m.id, c)); } }
        // Ele acabou de abrir e ainda nao sabe: gravar isso apagaria a imagem.
        (!e.todos.is_empty() || !e.por.is_empty()).then_some(e)
    }
}
fn do_registro() -> Escolha {
    let c: Vec<u32> = no_registro("Background", r"Control Panel\Colors").split(' ').filter_map(|n| n.parse().ok()).collect();
    let imagem = o_do_windows();
    let modo = if no_registro("TileWallpaper", r"Control Panel\Desktop") == "1" { DWPOS_TILE } else { match no_registro("WallpaperStyle", r"Control Panel\Desktop").as_str() { "0" => DWPOS_CENTER, "2" => DWPOS_STRETCH, "6" => DWPOS_FIT, "22" => DWPOS_SPAN, _ => DWPOS_FILL } };
    Escolha { modo: modo.0, cor: if let [r, g, b] = c[..] { (r & 255) << 16 | (g & 255) << 8 | b & 255 } else { 0 }, todos: imagem.clone(), windows: imagem, ..Default::default() }
}
/// Passa a escolha do Windows para o nosso arquivo enquanto o Explorer ainda responde; depois, segue quem trocar por la, como um navegador.
pub fn acompanhar() {
    if TESTE.load(SeqCst) { return; }
    if !arquivo().exists() { if let Some(e) = do_explorer() { e.guardar(); } return; }
    let (mut e, w) = (Escolha::abrir(), o_do_windows());
    if e.seguir(&w, std::path::Path::new(&w).is_file()) { e.guardar(); }
}
impl Escolha {
    /// Diz se ha o que guardar.
    fn seguir(&mut self, w: &str, existe: bool) -> bool {
        if w == self.windows { return false; }
        self.windows = w.into();
        let nossa = self.todos.eq_ignore_ascii_case(w) || self.por.iter().any(|p| p.1.eq_ignore_ascii_case(w));
        if existe && !nossa { self.por(w, None); }
        true
    }
}
/// Uma copia para o Windows, para a area dele estar igual se voltar. Se ele nao aceitar, nada se perde.
pub fn espelhar(e: Escolha) {
    if TESTE.load(SeqCst) { return; }
    crate::casco::em_outra_linha(move || unsafe {
        let primeira = if e.todos.is_empty() { e.por.first().map_or("", |p| &p.1) } else { &e.todos };
        if crate::sozinho::so() {
            if !primeira.is_empty() { let _ = SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(largo(primeira).as_mut_ptr() as *mut _), SPIF_UPDATEINIFILE); }
            return;
        }
        let Ok(d) = CoCreateInstance::<_, IDesktopWallpaper>(&DesktopWallpaper, None, CLSCTX_ALL) else { return };
        let _ = d.SetBackgroundColor(COLORREF((e.cor & 255) << 16 | e.cor & 0xFF00 | e.cor >> 16 & 255));
        let _ = d.SetPosition(e.modo());
        for m in monitores() { let c = e.de(&m.id); if !c.is_empty() { let _ = d.SetWallpaper(PCWSTR(largo(&m.id).as_ptr()), PCWSTR(largo(c).as_ptr())); } }
    });
}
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

pub fn do_monitor(e: &Escolha, m: &Monitor, todos: RECT) -> Papel {
    let mut p = Papel { imagem: None, onde: Area::default(), repete: false, cor: tinta(0xFF000000 | e.cor) };
    let (c, modo) = (e.de(&m.id), e.modo());
    if c.is_empty() { return p; }
    if let Ok((i, onde)) = unsafe { abrir(c, modo, m.area, todos) } { p.imagem = Some(i); p.onde = onde; p.repete = modo == DWPOS_TILE; }
    p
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
    #[test] fn escolha_vai_e_volta() {
        let mut e = Escolha { modo: DWPOS_SPAN.0, cor: 0x0A64C8, tempo: 600_000, embaralha: true, pasta: r"D:\Fotos = boas".into(), desde: 77, windows: r"C:\w.jpg".into(), ..Default::default() };
        (e.todos, e.por) = (r"C:\a b=c.png".into(), vec![(r"\\?\DISPLAY#X#{1}".into(), r"C:\ç.jpg".into())]);
        assert_eq!(Escolha::ler(&e.texto()), e);
        assert_eq!(Escolha::ler("lixo\nmodo=99\ncor=zz\ntempo=5\nmonitor=x"), Escolha::default());
        assert_eq!((e.de(r"\\?\DISPLAY#X#{1}"), e.de("outro")), (r"C:\ç.jpg", r"C:\a b=c.png"));
        // So num monitor nao mexe nos outros; em todos, apaga os de cada um. Os dois param a troca sozinha.
        e.por("n", Some("outro"));
        assert_eq!((e.de("outro"), e.de("z"), e.por.len(), e.tempo), ("n", r"C:\a b=c.png", 2, 0));
        e.por("t", None);
        assert!(e.de("outro") == "t" && e.por.is_empty());
    }
    #[test] fn segue_quem_troca_pelo_windows() {
        let mut e = Escolha { todos: "nossa".into(), windows: "velha".into(), ..Default::default() };
        // O Windows recusou a copia e segue na velha: vale a nossa.
        assert!(!e.seguir("velha", true) && e.todos == "nossa");
        assert!(e.seguir("NOSSA", true) && e.todos == "nossa");
        assert!(e.seguir("sumida", false) && e.todos == "nossa");
        assert!(e.seguir("velha", true) && e.todos == "velha");
    }
    #[test] fn gira_na_ordem_e_no_sorteio() {
        let v: Vec<String> = ["a", "b", "c", "d", "e"].map(String::from).into();
        let ids = ["1".to_string(), "2".to_string()];
        let mut e = Escolha { tempo: 60_000, ..Default::default() };
        e.girar(&v, &ids, 100, 9); assert_eq!((e.de("1"), e.de("2"), e.falta(130), e.falta(500)), ("a", "b", 30_000, 0));
        e.girar(&v, &ids, 200, 9); e.girar(&v, &ids, 300, 9); assert_eq!((e.de("1"), e.de("2")), ("e", "a"));
        e.embaralha = true;
        for s in 0..50 { let antes = [e.de("1").to_string(), e.de("2").to_string()]; e.girar(&v, &ids, 400, s * 7919); assert!(e.de("1") != e.de("2") && !antes.contains(&e.de("1").into()) && !antes.contains(&e.de("2").into())); }
        e.girar(&v[..1], &ids, 500, 3); assert_eq!((e.de("1"), e.de("2")), ("a", "a"));
        e.girar(&[], &ids, 600, 3); assert_eq!((e.de("1"), e.desde), ("a", 600));
    }
    /// So le o PC de verdade: nome dos monitores contra os que a area ja guardou.
    #[test] #[ignore] fn no_pc() {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        let v = monitores();
        let g = std::fs::read_to_string(Ajustes::pasta().join("area.txt")).unwrap_or_default();
        for m in &v { println!("guardado: {}, lugares: {}", g.contains(&format!("|{}|", m.id)), g.matches(&m.id).count()); }
        for (n, e) in [("explorer", do_explorer()), ("registro", Some(do_registro()))] { match e { None => println!("{n}: nao respondeu"), Some(e) => println!("{n}: modo {} cor {:06X} todos abre {} por {} abrem {}", e.modo, e.cor, medida(&e.todos).is_some(), e.por.len(), e.por.iter().filter(|p| medida(&p.1).is_some()).count()) } }
    }
    #[test] fn encaixa() {
        // Preencher uma imagem quadrada em um monitor deitado corta em cima e embaixo.
        assert_eq!(encaixe(DWPOS_FILL, 500.0, 500.0, M, M), ((0.0, 125.0, 500.0, 250.0), (0.0, 0.0, 1000.0, 500.0)));
        assert_eq!(encaixe(DWPOS_FIT, 500.0, 500.0, M, M).1, (250.0, 0.0, 500.0, 500.0));
        assert_eq!(encaixe(DWPOS_CENTER, 2000.0, 100.0, M, M), ((500.0, 0.0, 1000.0, 100.0), (0.0, 200.0, 1000.0, 100.0)));
        let todos = RECT { right: 2000, ..M };
        assert_eq!(encaixe(DWPOS_SPAN, 2000.0, 500.0, RECT { left: 1000, right: 2000, ..M }, todos).0, (1000.0, 0.0, 1000.0, 500.0));
    }
}
