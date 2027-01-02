//! Os arquivos da pasta: a lista, a leitura antecipada e as fotos ja decodificadas. Tudo fora da linha da janela.
use crate::idioma::tr;
use crate::ajustes::largo;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::StructuredStorage::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::StrCmpLogicalW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result, w};

pub const FOTOS: [&str; 17] = ["jpg", "jpeg", "jpe", "jfif", "png", "bmp", "dib", "gif", "tif", "tiff", "ico", "webp", "heic", "heif", "avif", "jxr", "wdp"];
/// Os que o Windows abre. Sem "ts", que e tanto video quanto TypeScript.
pub const VIDEOS: [&str; 12] = ["mp4", "m4v", "mov", "mkv", "webm", "avi", "wmv", "mpg", "mpeg", "m2ts", "mts", "3gp"];
fn ext(c: &str) -> String { Path::new(c).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() }
pub fn video(c: &str) -> bool { VIDEOS.contains(&ext(c).as_str()) }
pub fn serve(c: &str) -> bool { video(c) || FOTOS.contains(&ext(c).as_str()) }
pub fn nome(c: &str) -> String { crate::obra::nome(c) }
fn em_ordem(v: &mut [String]) { v.sort_by(|a, b| unsafe { StrCmpLogicalW(PCWSTR(largo(&nome(a)).as_ptr()), PCWSTR(largo(&nome(b)).as_ptr())) }.cmp(&0)); }
/// Os da pasta, na ordem do Explorer, e qual deles abrir.
pub fn listar(caminho: &str) -> (Vec<String>, Option<usize>) {
    use std::os::windows::fs::MetadataExt;
    let limpo = caminho.trim_matches('"');
    let c = std::path::absolute(limpo).unwrap_or_else(|_| limpo.into());
    let pasta = if c.is_dir() { Some(c.as_path()) } else { c.parent() };
    let mut v: Vec<String> = pasta.and_then(|p| std::fs::read_dir(p).ok()).into_iter().flatten().flatten()
        .filter(|a| serve(&a.file_name().to_string_lossy()) && a.metadata().is_ok_and(|m| m.is_file() && m.file_attributes() & 6 == 0)).map(|a| a.path().display().to_string()).collect();
    if c.is_dir() { em_ordem(&mut v); let i = (!v.is_empty()).then_some(0); return (v, i); }
    let c = c.display().to_string();
    let igual = |a: &String| a.to_lowercase() == c.to_lowercase();
    // O pedido entra mesmo escondido ou com outro final.
    if !v.iter().any(igual) { v.push(c.clone()); }
    em_ordem(&mut v);
    let i = v.iter().position(igual);
    (v, i)
}

// ---- Decodificar ----

/// `w` e `h`: o tamanho de verdade. Os pontos podem ser uma versao do tamanho da tela.
pub struct Foto { pub pontos: Vec<u8>, pub pw: u32, pub ph: u32, pub w: u32, pub h: u32, pub cheia: bool }
/// O maior lado que a placa de video aceita.
const TETO: u32 = 16384;
pub fn decodificar(dados: &[u8], limite: (u32, u32)) -> Result<Foto> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let fluxo = f.CreateStream()?;
        fluxo.InitializeFromMemory(dados)?;
        let d = f.CreateDecoderFromStream(&fluxo, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
        let mut q = d.GetFrame(0)?;
        let medida = |q: &IWICBitmapFrameDecode| { let (mut w, mut h) = (0, 0); let _ = q.GetSize(&mut w, &mut h); (w, h) };
        // Um icone traz varios tamanhos: vale o maior.
        if d.GetContainerFormat()? == GUID_ContainerFormatIco { for i in 1..d.GetFrameCount()? { if let Ok(o) = d.GetFrame(i) { if medida(&o).0 > medida(&q).0 { q = o; } } } }
        let (w, h) = medida(&q);
        if w == 0 || h == 0 { return Err(E_FAIL.into()); }
        let giro = giro(&q);
        let deitada = giro >= 5;
        let (lw, lh) = match limite { (0, 0) => (TETO, TETO), (a, b) if deitada => (b.clamp(1, TETO), a.clamp(1, TETO)), (a, b) => (a.clamp(1, TETO), b.clamp(1, TETO)) };
        let s = (lw as f64 / w as f64).min(lh as f64 / h as f64);
        let corta = s < if limite == (0, 0) { 1.0 } else { 0.95 };
        let (pw, ph) = if corta { (((w as f64 * s).round() as u32).max(1), ((h as f64 * s).round() as u32).max(1)) } else { (w, h) };
        let mut fonte: IWICBitmapSource = windows::core::Interface::cast(&q)?;
        // O JPEG ja sai menor de dentro do decodificador: varias vezes mais rapido.
        if corta { let r = f.CreateBitmapScaler()?; r.Initialize(&fonte, pw, ph, WICBitmapInterpolationModeFant)?; fonte = windows::core::Interface::cast(&r)?; }
        if let Some(c) = cores(&f, &q, &fonte) { fonte = c; }
        let c = f.CreateFormatConverter()?;
        c.Initialize(&fonte, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut pontos = vec![0u8; pw as usize * ph as usize * 4];
        c.CopyPixels(std::ptr::null(), pw * 4, &mut pontos)?;
        let (pontos, pw, ph) = girar(pontos, pw, ph, giro);
        let (w, h) = if deitada { (h, w) } else { (w, h) };
        // Pedida inteira, e o que ha de melhor, mesmo que a placa nao aceite toda.
        Ok(Foto { pontos, pw, ph, w, h, cheia: !corta || limite == (0, 0) })
    }
}
unsafe fn giro(q: &IWICBitmapFrameDecode) -> u16 {
    unsafe {
        let mut v = PROPVARIANT::default();
        if q.GetMetadataQueryReader().and_then(|r| r.GetMetadataByName(w!("System.Photo.Orientation"), &mut v)).is_err() { return 1; }
        PropVariantToUInt16(&v).unwrap_or(1)
    }
}
/// As cores de uma camera ou de um celular, trazidas para as da tela. None quando ja estao certas.
unsafe fn cores(f: &IWICImagingFactory, q: &IWICBitmapFrameDecode, fonte: &IWICBitmapSource) -> Option<IWICBitmapSource> {
    unsafe {
        let de = f.CreateColorContext().ok()?;
        let mut n = 0;
        q.GetColorContexts(&mut [Some(de.clone())], &mut n).ok()?;
        if n == 0 || de.GetType().ok()? != WICColorContextProfile { return None; }
        let mut t = 0;
        let _ = de.GetProfileBytes(&mut [], &mut t);
        let mut b = vec![0u8; t as usize];
        de.GetProfileBytes(&mut b, &mut t).ok()?;
        let tem = |p: &[u8]| b.windows(p.len()).any(|j| j == p);
        if tem(b"sRGB") || tem(b"s\0R\0G\0B") { return None; }
        let para = f.CreateColorContext().ok()?;
        para.InitializeFromExifColorSpace(1).ok()?;
        let c = f.CreateColorTransformer().ok()?;
        c.Initialize(fonte, &de, &para, &GUID_WICPixelFormat32bppBGRA).ok()?;
        windows::core::Interface::cast(&c).ok()
    }
}
/// O giro que a camera anotou, de 1 a 8.
fn girar(v: Vec<u8>, w: u32, h: u32, giro: u16) -> (Vec<u8>, u32, u32) {
    if !(2..=8).contains(&giro) { return (v, w, h); }
    let (w, h) = (w as usize, h as usize);
    let (nw, nh) = if giro >= 5 { (h, w) } else { (w, h) };
    let mut r = vec![0u8; v.len()];
    for y in 0..nh { for x in 0..nw {
        let (a, b) = match giro { 2 => (w - 1 - x, y), 3 => (w - 1 - x, h - 1 - y), 4 => (x, h - 1 - y), 5 => (y, x), 6 => (y, h - 1 - x), 7 => (w - 1 - y, h - 1 - x), _ => (w - 1 - y, x) };
        let (de, para) = ((b * w + a) * 4, (y * nw + x) * 4);
        r[para..para + 4].copy_from_slice(&v[de..de + 4]);
    } }
    (r, nw as u32, nh as u32)
}

// ---- Ler antes da hora ----

pub enum Chegou { Foto { caminho: String, limite: (u32, u32), foto: std::result::Result<Foto, String> }, Mini { caminho: String, figura: Option<(u32, u32, Vec<u8>)> } }
#[derive(Clone, PartialEq, Debug)]
pub struct Quer { pub caminho: String, pub limite: (u32, u32) }
#[derive(Default)]
struct Fila { quer: Vec<Quer>, fazendo: Vec<Quer>, minis: Vec<String>, minis_quando: Option<Instant>, antes: Vec<String>, fim: bool }
#[derive(Default)]
struct Cofre { itens: HashMap<String, (Arc<Vec<u8>>, Instant)>, total: usize }
const CABE: usize = 512 << 20;
const MAIOR: usize = 128 << 20;
const VALE: Duration = Duration::from_secs(600);
impl Cofre {
    fn tirar(&mut self, c: &str) { if let Some(i) = self.itens.remove(c) { self.total -= i.0.len(); } }
    fn por(&mut self, c: &str, d: Arc<Vec<u8>>) {
        if d.len() > MAIOR { return; }
        self.tirar(c);
        self.total += d.len();
        self.itens.insert(c.into(), (d, Instant::now()));
        while self.total > CABE { let Some(v) = self.itens.iter().filter(|i| i.0 != c).min_by_key(|i| i.1.1).map(|i| i.0.clone()) else { return }; self.tirar(&v); }
    }
    fn varrer(&mut self, agora: Instant) { let v: Vec<String> = self.itens.iter().filter(|i| agora.duration_since(i.1.1) > VALE).map(|i| i.0.clone()).collect(); for c in v { self.tirar(&c); } }
}
struct Dentro { fila: Mutex<Fila>, sino: Condvar, cofre: Mutex<Cofre>, h: isize, mensagem: u32 }
/// Duas linhas decodificam, uma faz miniaturas e outra le a pasta por antecipacao: isso esconde a demora de um disco na nuvem.
pub struct Leitor(Arc<Dentro>);
impl Drop for Leitor { fn drop(&mut self) { self.0.fila.lock().unwrap().fim = true; self.0.sino.notify_all(); } }
impl Leitor {
    pub fn novo(h: isize, mensagem: u32) -> Leitor {
        let d = Arc::new(Dentro { fila: Default::default(), sino: Condvar::new(), cofre: Default::default(), h, mensagem });
        for f in [fotos as fn(&Dentro), fotos, minis, antecipar] { let d = d.clone(); crate::casa::linha("view", move || unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); f(&d); }); }
        Leitor(d)
    }
    /// O que decodificar, na ordem, e a pasta em volta para ler depois.
    pub fn pedir(&self, quer: Vec<Quer>, antes: Vec<String>) { { let mut f = self.0.fila.lock().unwrap(); f.quer = quer; f.antes = antes; } self.0.sino.notify_all(); }
    /// Passa na frente dos outros.
    pub fn urgente(&self, q: Quer) { { let mut f = self.0.fila.lock().unwrap(); if f.quer.contains(&q) || f.fazendo.contains(&q) { return; } f.quer.insert(0, q); } self.0.sino.notify_all(); }
    /// Com a seta segurada, a fita so passa: espera um instante antes de ler.
    pub fn pedir_minis(&self, v: Vec<String>) { { let mut f = self.0.fila.lock().unwrap(); f.minis = v; f.minis_quando = Some(Instant::now() + Duration::from_millis(120)); } self.0.sino.notify_all(); }
    pub fn esquecer(&self, c: &str) { self.0.cofre.lock().unwrap().tirar(c); }
    pub fn dados(&self, c: &str) -> std::io::Result<Arc<Vec<u8>>> { self.0.dados(c) }
}
impl Dentro {
    fn dados(&self, c: &str) -> std::io::Result<Arc<Vec<u8>>> {
        if let Some(i) = self.cofre.lock().unwrap().itens.get_mut(c) { i.1 = Instant::now(); return Ok(i.0.clone()); }
        let d = Arc::new(std::fs::read(c)?);
        self.cofre.lock().unwrap().por(c, d.clone());
        Ok(d)
    }
    fn mandar(&self, c: Chegou) { let p = Box::into_raw(Box::new(c)); unsafe { if PostMessageW(Some(HWND(self.h as *mut _)), self.mensagem, WPARAM(0), LPARAM(p as isize)).is_err() { drop(Box::from_raw(p)); } } }
}
fn fotos(d: &Dentro) {
    loop {
        let q = { let mut f = d.fila.lock().unwrap(); loop { if f.fim { return; } if !f.quer.is_empty() { let q = f.quer.remove(0); if f.fazendo.contains(&q) { continue; } f.fazendo.push(q.clone()); break q; } f = d.sino.wait(f).unwrap(); } };
        let foto = match d.dados(&q.caminho) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(tr("O arquivo não existe mais.").to_string()),
            Err(e) => Err(e.to_string()),
            Ok(b) => decodificar(&b, q.limite).map_err(|e| porque(&e)),
        };
        d.mandar(Chegou::Foto { caminho: q.caminho.clone(), limite: q.limite, foto });
        d.fila.lock().unwrap().fazendo.retain(|f| *f != q);
    }
}
fn porque(e: &windows::core::Error) -> String {
    if e.code() == WINCODEC_ERR_COMPONENTNOTFOUND || e.code() == WINCODEC_ERR_COMPONENTINITIALIZEFAILURE { tr("O Windows não sabe ler este tipo de foto, ou o arquivo está danificado.").into() } else { format!("{} ({:#010X})", tr("O arquivo está danificado ou incompleto."), e.code().0) }
}
fn minis(d: &Dentro) {
    let mut falhas: HashMap<String, u8> = HashMap::new();
    loop {
        let c = {
            let mut f = d.fila.lock().unwrap();
            loop {
                if f.fim { return; }
                let falta = f.minis_quando.map(|q| q.saturating_duration_since(Instant::now()));
                match falta { Some(t) if t.is_zero() && !f.minis.is_empty() => break f.minis.remove(0), Some(t) if !t.is_zero() => f = d.sino.wait_timeout(f, t).unwrap().0, _ => f = d.sino.wait(f).unwrap() }
            }
        };
        let figura = if video(&c) { crate::casco::so_miniatura(&c, 160) } else { d.dados(&c).ok().and_then(|b| decodificar(&b, (160, 160)).ok()).map(|f| (f.pw, f.ph, f.pontos)) };
        // O Windows pode recusar a de um video enquanto ainda a faz: tenta mais uma vez.
        if figura.is_none() && video(&c) { let n = falhas.entry(c.clone()).or_default(); *n += 1; if *n < 2 { let mut f = d.fila.lock().unwrap(); f.minis.push(c); if f.minis.len() == 1 { f.minis_quando = Some(Instant::now() + Duration::from_secs(1)); } continue; } }
        d.mandar(Chegou::Mini { caminho: c, figura });
    }
}
fn antecipar(d: &Dentro) {
    loop {
        let c = {
            let mut f = d.fila.lock().unwrap();
            loop {
                if f.fim { return; }
                // A foto da vez primeiro, sem disputar o disco com ela.
                if f.quer.is_empty() && f.fazendo.is_empty() && !f.antes.is_empty() { break f.antes.remove(0); }
                let espera = if f.antes.is_empty() { 60_000 } else { 30 };
                f = d.sino.wait_timeout(f, Duration::from_millis(espera)).unwrap().0;
                d.cofre.lock().unwrap().varrer(Instant::now());
            }
        };
        if d.cofre.lock().unwrap().itens.contains_key(&c) { continue; }
        if d.cofre.lock().unwrap().total >= CABE / 10 * 9 { d.fila.lock().unwrap().antes.clear(); continue; }
        let _ = d.dados(&c);
    }
}
/// O seguinte, o anterior, o depois do seguinte... ate dar a volta.
pub fn em_volta(n: usize, i: usize) -> Vec<usize> {
    let mut v = vec![];
    for d in 1..n { for q in [(i + d) % n, (i + n - d) % n] { if v.len() < n - 1 && !v.contains(&q) { v.push(q); } } if v.len() == n - 1 || v.len() > 400 { break; } }
    v
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn na_ordem_do_explorer() {
        let p = std::env::temp_dir().join(format!("macview-lista-{}", std::process::id()));
        std::fs::create_dir_all(p.join("pasta.jpg")).unwrap();
        for n in ["foto 10.jpg", "foto 2.JPG", "filme.mp4", "nota.txt", "outra.xyz"] { std::fs::write(p.join(n), "x").unwrap(); }
        let (v, i) = listar(&p.join("FOTO 2.jpg").display().to_string());
        assert_eq!((v.iter().map(|c| nome(c)).collect::<Vec<_>>(), i), (vec!["filme.mp4".into(), "foto 2.JPG".into(), "foto 10.jpg".to_string()], Some(1)));
        assert_eq!(listar(&p.display().to_string()).1, Some(0));
        // Um pedido de outro tipo entra na lista.
        assert_eq!(listar(&p.join("outra.xyz").display().to_string()).0.len(), 4);
        std::fs::remove_dir_all(p).unwrap();
    }
    #[test] fn o_giro_da_camera() {
        let v: Vec<u8> = (0..6u8).flat_map(|n| [n; 4]).collect();
        let g = |q| { let (v, w, h) = girar(v.clone(), 3, 2, q); (v.chunks(4).map(|p| p[0]).collect::<Vec<_>>(), w, h) };
        assert_eq!(g(1), (vec![0, 1, 2, 3, 4, 5], 3, 2));
        assert_eq!(g(2), (vec![2, 1, 0, 5, 4, 3], 3, 2));
        assert_eq!(g(3), (vec![5, 4, 3, 2, 1, 0], 3, 2));
        assert_eq!(g(4), (vec![3, 4, 5, 0, 1, 2], 3, 2));
        assert_eq!(g(5), (vec![0, 3, 1, 4, 2, 5], 2, 3));
        assert_eq!(g(6), (vec![3, 0, 4, 1, 5, 2], 2, 3));
        assert_eq!(g(7), (vec![5, 2, 4, 1, 3, 0], 2, 3));
        assert_eq!(g(8), (vec![2, 5, 1, 4, 0, 3], 2, 3));
    }
    #[test] fn perto_primeiro() { assert_eq!(em_volta(5, 0), [1, 4, 2, 3]); assert_eq!(em_volta(2, 1), [0]); assert!(em_volta(1, 0).is_empty()); }
    #[test] fn o_cofre_tem_fim() {
        let mut c = Cofre::default();
        for i in 0..6 { c.por(&i.to_string(), Arc::new(vec![0; 100 << 20])); std::thread::sleep(Duration::from_millis(2)); }
        assert!(c.total <= CABE && !c.itens.contains_key("0") && c.itens.contains_key("5"));
        c.varrer(Instant::now() + VALE * 2);
        assert_eq!((c.total, c.itens.len()), (0, 0));
    }
    #[test] fn decodifica_menor_e_inteira() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        // Um BMP de 400 por 200, todo vermelho.
        let (w, h) = (400u32, 200u32);
        let mut b = vec![b'B', b'M'];
        b.extend((54 + w * h * 4).to_le_bytes()); b.extend([0; 4]); b.extend(54u32.to_le_bytes());
        for v in [40u32, w, h] { b.extend(v.to_le_bytes()); }
        b.extend([1, 0, 32, 0]); b.extend([0; 24]); b.extend([0u8, 0, 255, 255].repeat((w * h) as usize));
        let f = decodificar(&b, (100, 100)).unwrap();
        assert_eq!((f.pw, f.ph, f.w, f.h, f.cheia, f.pontos[2]), (100, 50, 400, 200, false, 255));
        let f = decodificar(&b, (0, 0)).unwrap();
        assert_eq!((f.pw, f.ph, f.cheia), (400, 200, true));
        assert!(decodificar(b"isto nao e uma foto", (0, 0)).is_err());
    }
}
