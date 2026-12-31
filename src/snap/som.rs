//! Ouve o som do computador ou o microfone e guarda cada trecho no tempo certo da gravacao. E tambem o som do obturador.
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::core::{PCWSTR, Result};

pub const TAXA: u32 = 48000;
const VOLTA: i64 = TAXA as i64 * 4;
struct Fita { v: Vec<i16>, escrito: i64 }
impl Fita {
    fn nova() -> Fita { Fita { v: vec![0; VOLTA as usize * 2], escrito: 0 } }
    /// `agora`: segundos de gravacao, ou negativo enquanto nao corre. Sem `dados`, silencio.
    fn por(&mut self, dados: Option<&[i16]>, quadros: i64, agora: f64) {
        if agora < 0.0 { return; }
        // Sem nada tocando o Windows nao manda trechos: quando volta, pula para o tempo certo.
        let de = (agora * TAXA as f64) as i64 - quadros;
        if de > self.escrito + TAXA as i64 / 20 {
            for i in self.escrito.max(de - VOLTA)..de { let p = (i % VOLTA) as usize * 2; self.v[p] = 0; self.v[p + 1] = 0; }
            self.escrito = de;
        } else if self.escrito > de + TAXA as i64 / 5 { return; }
        for i in 0..quadros as usize {
            let p = (self.escrito % VOLTA) as usize * 2;
            let (a, b) = dados.map_or((0, 0), |d| (d[i * 2], d[i * 2 + 1]));
            (self.v[p], self.v[p + 1]) = (a, b);
            self.escrito += 1;
        }
    }
    /// Soma o trecho ao que ja esta em `para`.
    fn somar(&self, de: i64, para: &mut [i16]) {
        for (i, q) in para.chunks_exact_mut(2).enumerate() {
            let n = de + i as i64;
            if n >= self.escrito || n < self.escrito - VOLTA { continue; }
            let p = (n % VOLTA) as usize * 2;
            for c in 0..2 { q[c] = q[c].saturating_add(self.v[p + c]); }
        }
    }
}
pub struct Ouvido { fita: Arc<Mutex<Fita>>, fim: Arc<AtomicBool> }
impl Drop for Ouvido { fn drop(&mut self) { self.fim.store(true, SeqCst); } }
impl Ouvido {
    /// `computador`: o que esta tocando; senao, o microfone.
    pub fn novo(computador: bool, relogio: impl Fn() -> f64 + Send + 'static) -> Ouvido {
        let (fita, fim) = (Arc::new(Mutex::new(Fita::nova())), Arc::new(AtomicBool::new(false)));
        let (f, x) = (fita.clone(), fim.clone());
        // Aparelho tirado ou microfone negado: a gravacao segue sem ele.
        crate::casa::linha("snap", move || unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let _ = ouvir(computador, relogio, &f, &x); });
        Ouvido { fita, fim }
    }
    pub fn somar(&self, de: i64, para: &mut [i16]) { self.fita.lock().unwrap().somar(de, para); }
}
unsafe fn ouvir(computador: bool, relogio: impl Fn() -> f64, fita: &Mutex<Fita>, fim: &AtomicBool) -> Result<()> {
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let c: IAudioClient = e.GetDefaultAudioEndpoint(if computador { eRender } else { eCapture }, eConsole)?.Activate(CLSCTX_INPROC_SERVER, None)?;
        let f = WAVEFORMATEX { wFormatTag: 1, nChannels: 2, nSamplesPerSec: TAXA, nAvgBytesPerSec: TAXA * 4, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0 };
        c.Initialize(AUDCLNT_SHAREMODE_SHARED, if computador { AUDCLNT_STREAMFLAGS_LOOPBACK } else { 0 } | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 2_000_000, 0, &f, None)?;
        let q: IAudioCaptureClient = c.GetService()?;
        c.Start()?;
        while !fim.load(SeqCst) {
            std::thread::sleep(Duration::from_millis(8));
            while q.GetNextPacketSize()? > 0 {
                let (mut p, mut n, mut b) = (std::ptr::null_mut(), 0, 0);
                q.GetBuffer(&mut p, &mut n, &mut b, None, None)?;
                let mudo = b & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || p.is_null();
                fita.lock().unwrap().por((!mudo).then(|| std::slice::from_raw_parts(p as *const i16, n as usize * 2)), n as i64, relogio());
                q.ReleaseBuffer(n)?;
            }
        }
        c.Stop()
    }
}

/// Dois estalos curtos, feitos na hora.
pub fn obturador() {
    static SOM: OnceLock<Vec<u8>> = OnceLock::new();
    let s = SOM.get_or_init(|| {
        const TAXA: u32 = 44100; const N: u32 = TAXA * 16 / 100;
        let mut v = b"RIFF".to_vec();
        v.extend((36 + N * 2).to_le_bytes()); v.extend(b"WAVEfmt "); v.extend(16u32.to_le_bytes()); v.extend([1, 0, 1, 0]);
        v.extend(TAXA.to_le_bytes()); v.extend((TAXA * 2).to_le_bytes()); v.extend([2, 0, 16, 0]); v.extend(b"data"); v.extend((N * 2).to_le_bytes());
        let (mut acaso, mut baixo) = (7u32, 0.0f64);
        for i in 0..N {
            let t = i as f64 / TAXA as f64;
            let f = 0.55 * (-t * 170.0).exp() + if t > 0.062 { 0.8 * (-(t - 0.062) * 120.0).exp() } else { 0.0 };
            acaso ^= acaso << 13; acaso ^= acaso >> 17; acaso ^= acaso << 5;
            // Tira o chiado.
            baixo += ((acaso as f64 / u32::MAX as f64 * 2.0 - 1.0) * f - baixo) * 0.42;
            v.extend(((baixo * 0.5).clamp(-1.0, 1.0) * i16::MAX as f64).to_le_bytes_i16());
        }
        v
    });
    unsafe { let _ = PlaySoundW(PCWSTR(s.as_ptr() as *const u16), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT); }
}
trait I16 { fn to_le_bytes_i16(self) -> [u8; 2]; }
impl I16 for f64 { fn to_le_bytes_i16(self) -> [u8; 2] { (self as i16).to_le_bytes() } }

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn cada_trecho_no_seu_tempo() {
        let mut f = Fita::nova();
        f.por(Some(&[5; 960]), 480, -1.0);
        assert_eq!(f.escrito, 0);
        f.por(Some(&[5; 960]), 480, 0.01);
        // Um segundo mudo, e volta.
        f.por(Some(&[9; 960]), 480, 1.01);
        let le = |de: i64| { let mut v = [1i16; 2]; f.somar(de, &mut v); v[0] - 1 };
        assert_eq!((le(0), le(24000), le(48000), le(60000)), (5, 0, 9, 0));
        let mut cheio = [i16::MAX; 2];
        f.somar(48000, &mut cheio);
        assert_eq!(cheio, [i16::MAX; 2]);
    }
}
