//! Grava uma area em MP4 ou GIF. No MP4, o quadro vai da tela ao codificador sem sair da placa de video.
use super::espelho::Espelho;
use super::grafica::{Grafica, Olho};
use super::imagem::Imagem;
use super::som::{Ouvido, TAXA};
use super::tomada::{Monitor, alt, larg};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};
use crate::idioma::{tr, trf};
use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Graphics::DirectX::Direct3D11::IDirect3DSurface;
use windows::Media::Core::*;
use windows::Media::MediaProperties::*;
use windows::Media::Transcoding::*;
use windows::Storage::Streams::{DataWriter, IRandomAccessStream};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::Media::{timeBeginPeriod, timeEndPeriod};
use windows::Win32::System::Com::StructuredStorage::{InitPropVariantFromBuffer, PROPVARIANT};
use windows::Win32::System::Com::*;
use windows::Win32::System::WinRT::CreateRandomAccessStreamOnFile;
use windows::core::{HSTRING, Interface, Ref, Result, w};

const TIQUES: f64 = 1e7;
fn tempo(s: f64) -> TimeSpan { TimeSpan { Duration: (s * TIQUES) as i64 } }
fn dormir(ms: u64) { std::thread::sleep(Duration::from_millis(ms)); }

#[derive(Default)]
struct Relogio { antes: f64, desde: Option<Instant> }
pub struct Gravacao { pub area: RECT, pub mon: Monitor, pub caminho: String, pub gif: bool, pub fps: u32, pub som: bool, pub mic: bool, pub cursor: bool, w: u32, h: u32, relogio: Mutex<Relogio>, parou: AtomicBool, desistiu: AtomicBool, pausado: AtomicBool, viva: AtomicBool }
impl Gravacao {
    pub fn nova(area: RECT, mon: Monitor, caminho: String, gif: bool, fps: u32, som: bool, mic: bool, cursor: bool) -> Gravacao {
        // O codificador so aceita medidas pares.
        let par = |n: i32| (if gif { n } else { n & !1 }).max(16) as u32;
        Gravacao { area, mon, caminho, gif, fps, som: som && !gif, mic: mic && !gif, cursor, w: par(larg(area)).min(larg(mon.area) as u32), h: par(alt(area)).min(alt(mon.area) as u32), relogio: Default::default(), parou: false.into(), desistiu: false.into(), pausado: false.into(), viva: true.into() }
    }
    pub fn passou(&self) -> f64 { let r = self.relogio.lock().unwrap(); r.antes + r.desde.map_or(0.0, |d| d.elapsed().as_secs_f64()) }
    /// Para o som: negativo enquanto nao corre.
    fn correndo(&self) -> f64 { if self.relogio.lock().unwrap().desde.is_some() { self.passou() } else { -1.0 } }
    fn correr(&self, sim: bool) { let mut r = self.relogio.lock().unwrap(); if sim { r.desde.get_or_insert_with(Instant::now); } else if let Some(d) = r.desde.take() { r.antes += d.elapsed().as_secs_f64(); } }
    pub fn terminar(&self) { self.parou.store(true, SeqCst); self.correr(false); }
    pub fn desistir(&self) { self.desistiu.store(true, SeqCst); self.terminar(); }
    pub fn pausar(&self) { if self.fim() { return; } let p = !self.pausado.fetch_xor(true, SeqCst); self.correr(!p); }
    pub fn em_pausa(&self) -> bool { self.pausado.load(SeqCst) }
    pub fn viva(&self) -> bool { self.viva.load(SeqCst) }
    fn fim(&self) -> bool { self.parou.load(SeqCst) }

    /// Grava ate alguem terminar. Devolve o primeiro quadro, para a miniatura, ou nada se a pessoa desistiu.
    pub fn rodar(self: &Arc<Self>) -> std::result::Result<Option<Imagem>, String> {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); timeBeginPeriod(1); }
        let r = self.gravar();
        unsafe { timeEndPeriod(1); }
        self.terminar();
        self.viva.store(false, SeqCst);
        if !matches!(r, Ok(Some(_))) { let _ = std::fs::remove_file(&self.caminho); }
        r
    }
    fn gravar(self: &Arc<Self>) -> std::result::Result<Option<Imagem>, String> {
        let texto = |e: windows::core::Error| if e.message().is_empty() { trf("O Windows recusou ({0}).", &[&format!("{:#x}", e.code().0)]) } else { e.message() };
        // Sem o Explorer, o Windows recusa a captura de monitores.
        let o = Grafica::nova().and_then(|g| Olho::monitor(&g, self.mon.h, self.cursor).map(|o| Vista::Windows(g, o))).or_else(|e| Espelho::novo(self.mon.h, self.cursor).map(|e| Vista::Direta(Box::new(e))).map_err(|_| e)).map_err(texto)?;
        let mut f = Fonte { o, x: (self.area.left - self.mon.area.left).clamp(0, larg(self.mon.area) - self.w as i32) as u32, y: (self.area.top - self.mon.area.top).clamp(0, alt(self.mon.area) - self.h as i32) as u32, w: self.w, h: self.h };
        let fim = Instant::now() + Duration::from_secs(3);
        let primeiro = loop { if let Some(s) = f.novo() { break Some(s); } if self.fim() || Instant::now() > fim { break None; } dormir(5); };
        let Some(primeiro) = primeiro else { return if self.desistiu.load(SeqCst) { Ok(None) } else { Err(tr("O Windows não entregou a imagem da tela.").into()) } };
        let capa = f.grafica().ler(&primeiro, self.w, self.h).map_err(texto)?;
        self.correr(true);
        if self.gif { self.fazer_gif(&mut f, capa.clone()).map_err(texto)?; } else { self.fazer_mp4(f, primeiro)?; }
        if self.desistiu.load(SeqCst) { return Ok(None); }
        let mut i = Imagem { w: self.w, h: self.h, alfa: false, p: capa };
        for p in i.p.chunks_exact_mut(4) { p[3] = 255; }
        Ok(Some(i))
    }

    // ---- MP4 ----

    fn fazer_mp4(self: &Arc<Self>, f: Fonte, primeiro: IDirect3DSurface) -> std::result::Result<(), String> {
        let quebrou: Arc<Mutex<Option<String>>> = Default::default();
        let r = (|| -> Result<Option<String>> {
            let video = VideoStreamDescriptor::Create(&VideoEncodingProperties::CreateUncompressed(&MediaEncodingSubtypes::Bgra8()?, self.w, self.h)?)?;
            let com_som = self.som || self.mic;
            let audio = if com_som { Some(AudioStreamDescriptor::Create(&AudioEncodingProperties::CreatePcm(TAXA, 2, 16)?)?) } else { None };
            let fonte = match &audio { Some(a) => MediaStreamSource::CreateFromDescriptors(&video, a)?, None => MediaStreamSource::CreateFromDescriptor(&video)? };
            fonte.SetBufferTime(tempo(0.0))?;
            fonte.Starting(&TypedEventHandler::new(|_, e: Ref<MediaStreamSourceStartingEventArgs>| { if let Some(e) = e.as_ref() { e.Request()?.SetActualStartPosition(tempo(0.0))?; } Ok(()) }))?;
            // Imagem e som em linhas proprias: um pode esperar sem segurar o outro.
            let (tv, rv) = mpsc::channel::<Quer>();
            let (ts, rs) = mpsc::channel::<Quer>();
            let (eu, q) = (self.clone(), quebrou.clone());
            let mut v = Imagens { f, atual: primeiro, ultimo: -1.0, acabou: false };
            crate::casa::linha("snap", move || { let v = &mut v; for p in rv { if let Err(e) = eu.imagem(v, &p) { *q.lock().unwrap() = Some(e.message()); eu.terminar(); } let _ = p.1.Complete(); } });
            if com_som {
                let eu = self.clone();
                let ouvidos: Vec<Ouvido> = [(self.som, true), (self.mic, false)].into_iter().filter(|o| o.0).map(|o| { let eu = self.clone(); Ouvido::novo(o.1, move || eu.correndo()) }).collect();
                crate::casa::linha("snap", move || { let mut n = 0; for p in rs { let _ = eu.trecho(&ouvidos, &mut n, &p); let _ = p.1.Complete(); } });
            }
            let (tv, ts) = (Mutex::new(tv), Mutex::new(ts));
            fonte.SampleRequested(&TypedEventHandler::new(move |_, e: Ref<MediaStreamSourceSampleRequestedEventArgs>| {
                let Some(e) = e.as_ref() else { return Ok(()) };
                let r = e.Request()?;
                let d = r.GetDeferral()?;
                let de_video = r.StreamDescriptor()?.cast::<VideoStreamDescriptor>().is_ok();
                let _ = if de_video { &tv } else { &ts }.lock().unwrap().send(Quer(r, d));
                Ok(())
            }))?;
            // Acima de 4K o codificador comum nao vai: reduz.
            let (w, h) = (self.w as f64, self.h as f64);
            let k = (4096.0 / w.max(h)).min((4096.0 * 2304.0 / w / h).sqrt()).min(1.0);
            // Parte do perfil pronto do Windows: um montado do zero e recusado quando a placa de video codifica.
            let perfil = MediaEncodingProfile::CreateMp4(VideoEncodingQuality::HD1080p)?;
            if com_som { perfil.SetAudio(&AudioEncodingProperties::CreateAac(TAXA, 2, 192000)?)?; } else { perfil.SetAudio(None)?; }
            let v = perfil.Video()?;
            let (l, a) = ((w * k) as u32 & !1, (h * k) as u32 & !1);
            v.SetWidth(l)?; v.SetHeight(a)?;
            v.FrameRate()?.SetNumerator(self.fps)?; v.FrameRate()?.SetDenominator(1)?;
            v.PixelAspectRatio()?.SetNumerator(1)?; v.PixelAspectRatio()?.SetDenominator(1)?;
            v.SetBitrate((l as f64 * a as f64 * self.fps as f64 * 0.13).clamp(2e6, 45e6) as u32)?;
            // Essa porta so abre arquivo que ja existe.
            if let Err(e) = std::fs::File::create(&self.caminho) { return Ok(Some(e.to_string())); }
            let para: IRandomAccessStream = unsafe { CreateRandomAccessStreamOnFile(&HSTRING::from(&self.caminho), 1)? };
            let m = MediaTranscoder::new()?;
            m.SetHardwareAccelerationEnabled(true)?;
            let t = m.PrepareMediaStreamSourceTranscodeAsync(&fonte, &para, &perfil)?.join()?;
            if !t.CanTranscode()? { return Ok(Some(trf("O Windows não conseguiu preparar o vídeo ({0}).", &[&t.FailureReason()?.0.to_string()]))); }
            t.TranscodeAsync()?.join()?;
            para.Close()?;
            Ok(None)
        })();
        self.terminar();
        let q = quebrou.lock().unwrap().take();
        match r { Err(e) => Err(e.message()), Ok(Some(e)) => Err(e), Ok(None) => q.filter(|_| self.passou() < 0.5).map_or(Ok(()), Err) }
    }
    fn imagem(&self, v: &mut Imagens, p: &Quer) -> Result<()> {
        let por = |v: &Imagens| -> Result<()> { p.0.SetSample(&MediaStreamSample::CreateFromDirect3D11Surface(&v.atual, tempo(v.ultimo))?) };
        if v.ultimo < 0.0 { v.ultimo = 0.0; return por(v); }
        while !self.fim() {
            if self.em_pausa() { dormir(30); continue; }
            let falta = v.ultimo + 1.0 / self.fps as f64 - self.passou();
            if falta > 0.0015 { dormir(((falta * 1000.0) as u64).max(1)); continue; }
            // Com a tela parada, repete o mesmo quadro quatro vezes por segundo.
            match v.f.novo() { Some(s) => v.atual = s, None if self.passou() - v.ultimo < 0.25 => { dormir(4); continue; } None => {} }
            v.ultimo = self.passou().max(v.ultimo + 0.001);
            return por(v);
        }
        // Sem amostra, o Windows entende que acabou.
        if v.acabou { return Ok(()); }
        v.acabou = true;
        v.ultimo = self.passou().max(v.ultimo + 0.001);
        por(v)
    }
    fn trecho(&self, ouvidos: &[Ouvido], n: &mut i64, p: &Quer) -> Result<()> {
        // De 20 em 20 ms, um pouco atrasado para o som ter tempo de chegar.
        const PEDACO: f64 = 0.02; const FOLGA: f64 = 0.08;
        let em = *n as f64 * PEDACO;
        while !self.fim() && self.passou() < em + PEDACO + FOLGA { dormir(8); }
        if self.fim() && em >= self.passou() { return Ok(()); }
        let q = (TAXA as f64 * PEDACO) as usize;
        let mut v = vec![0i16; q * 2];
        for o in ouvidos { o.somar(*n * q as i64, &mut v); }
        *n += 1;
        let d = DataWriter::new()?;
        d.WriteBytes(&v.iter().flat_map(|s| s.to_le_bytes()).collect::<Vec<u8>>())?;
        let a = MediaStreamSample::CreateFromBuffer(&d.DetachBuffer()?, tempo(em))?;
        a.SetDuration(tempo(PEDACO))?;
        p.0.SetSample(&a)
    }

    // ---- GIF ----

    fn fazer_gif(&self, f: &mut Fonte, primeiro: Vec<u8>) -> Result<()> {
        const PASSO: f64 = 1.0 / 15.0;
        let k = (1000.0 / self.w as f64).min(1.0);
        unsafe {
            let w: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let s = w.CreateStream()?;
            s.InitializeFromFilename(&HSTRING::from(&self.caminho), GENERIC_WRITE.0)?;
            let e = w.CreateEncoder(&GUID_ContainerFormatGif, std::ptr::null())?;
            e.Initialize(&s, WICBitmapEncoderNoCache)?;
            // Repete para sempre.
            let m = e.GetMetadataQueryWriter()?;
            m.SetMetadataByName(w!("/appext/Application"), &InitPropVariantFromBuffer(b"NETSCAPE2.0".as_ptr() as *const _, 11)?)?;
            m.SetMetadataByName(w!("/appext/Data"), &InitPropVariantFromBuffer([3u8, 1, 0, 0, 0].as_ptr() as *const _, 5)?)?;
            let gravar = |p: &[u8], segundos: f64| -> Result<()> {
                let i = Imagem { w: self.w, h: self.h, alfa: false, p: p.to_vec() }.reduzir(k);
                let b = w.CreateBitmapFromMemory(i.w, i.h, &GUID_WICPixelFormat32bppBGR, i.w * 4, &i.p)?;
                let cores = w.CreatePalette()?;
                cores.InitializeFromBitmap(&b, 256, false)?;
                let c = w.CreateFormatConverter()?;
                c.Initialize(&b, &GUID_WICPixelFormat8bppIndexed, WICBitmapDitherTypeErrorDiffusion, &cores, 0.0, WICBitmapPaletteTypeCustom)?;
                let (mut q, mut o) = (None, None);
                e.CreateNewFrame(&mut q, &mut o)?;
                let q = q.ok_or(E_FAIL)?;
                q.Initialize(o.as_ref())?;
                q.SetSize(i.w, i.h)?;
                let mut formato = GUID_WICPixelFormat8bppIndexed;
                q.SetPixelFormat(&mut formato)?;
                q.SetPalette(&cores)?;
                q.GetMetadataQueryWriter()?.SetMetadataByName(w!("/grctlext/Delay"), &PROPVARIANT::from((segundos * 100.0).round().clamp(2.0, 65000.0) as u16))?;
                q.WriteSource(&c, std::ptr::null())?;
                q.Commit()
            };
            let (mut preso, mut desde) = (primeiro, 0.0);
            while !self.fim() {
                if self.em_pausa() { dormir(30); continue; }
                let falta = desde + PASSO - self.passou();
                if falta > 0.0 { dormir(((falta * 1000.0) as u64).max(1)); continue; }
                let Some(n) = f.novo() else { dormir(8); continue };
                let n = f.grafica().ler(&n, self.w, self.h)?;
                // Mudou fora da area.
                if n == preso { continue; }
                // Cada quadro so e gravado quando o seguinte chega: ai se sabe quanto ele durou.
                let agora = self.passou();
                gravar(&preso, agora - desde)?;
                (preso, desde) = (n, agora);
            }
            if self.desistiu.load(SeqCst) { return Ok(()); }
            gravar(&preso, (self.passou() - desde).max(0.1))?;
            e.Commit()?;
            s.Commit(STGC_DEFAULT)
        }
    }
}
enum Vista { Windows(Grafica, Olho), Direta(Box<Espelho>) }
struct Fonte { o: Vista, x: u32, y: u32, w: u32, h: u32 }
impl Fonte {
    fn grafica(&self) -> &Grafica { match &self.o { Vista::Windows(g, _) => g, Vista::Direta(e) => e.grafica() } }
    fn novo(&mut self) -> Option<IDirect3DSurface> {
        match &mut self.o {
            Vista::Windows(g, o) => { let q = o.quadro()?; let r = q.Surface().and_then(|s| g.recortar(&s, self.x, self.y, self.w, self.h)).ok(); let _ = q.Close(); r }
            Vista::Direta(e) => e.quadro(self.x, self.y, self.w, self.h),
        }
    }
}
struct Imagens { f: Fonte, atual: IDirect3DSurface, ultimo: f64, acabou: bool }
// A placa foi aberta para varias linhas, e so uma usa isto por vez.
unsafe impl Send for Imagens {}
struct Quer(MediaStreamSourceSampleRequest, MediaStreamSourceSampleRequestDeferral);

#[cfg(test)]
mod testes {
    use super::*;
    /// Grava a tela de verdade, por pouco tempo, num arquivo temporario que some no fim. Cada monitor, inteiro e em parte.
    #[test] #[ignore] fn grava_em_todos_os_monitores() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
        let mut ruins = 0;
        for (n, m) in super::super::tomada::monitores().into_iter().enumerate() {
            let a = m.area;
            for (nome, r) in [("inteiro", a), ("parte", RECT { left: a.left + 101, top: a.top + 57, right: a.left + 742, bottom: a.top + 460 })] {
                for som in [false, true] {
                    let c = std::env::temp_dir().join(format!("macsnap-ensaio-{}-{n}-{nome}-{som}.mp4", std::process::id())).display().to_string();
                    let g = Arc::new(Gravacao::nova(r, m, c.clone(), false, 30, som, false, true));
                    let q = g.clone();
                    let h = std::thread::spawn(move || { dormir(1500); q.terminar(); });
                    let i = g.rodar();
                    let _ = h.join();
                    let b = std::fs::read(&c).unwrap_or_default();
                    let _ = std::fs::remove_file(&c);
                    let certo = i.as_ref().is_ok_and(|i| i.is_some()) && b.len() > 1000 && b.windows(4).any(|v| v == b"moov");
                    println!("monitor {n} {nome} {}x{} som {som}: {} {} bytes {:?}", larg(r), alt(r), if certo { "ok" } else { "FALHOU" }, b.len(), i.err());
                    ruins += !certo as u32;
                }
            }
        }
        assert_eq!(ruins, 0);
    }
}
