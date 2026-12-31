//! O video, pelo tocador do proprio Windows: o que toca depende dos codecs dele.
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Media::Core::MediaSource;
use windows::Media::Playback::*;
use windows::Storage::StorageFile;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, Result};

/// Os recados vao com o numero do pedido: os de um video ja fechado sao ignorados.
pub enum Recado { Pronto, Quadro, Fim, Falha(i32), Tocador(Tocador) }
pub struct Tocador { m: MediaPlayer, fonte: MediaSource, pendente: Arc<AtomicBool> }
impl Drop for Tocador { fn drop(&mut self) { let _ = self.m.SetSource(None); let _ = self.fonte.Close(); let _ = self.m.Close(); } }

fn mandar(h: isize, mensagem: u32, vez: usize, r: Recado) -> bool {
    let p = Box::into_raw(Box::new(r));
    unsafe { if PostMessageW(Some(HWND(h as *mut _)), mensagem, WPARAM(vez), LPARAM(p as isize)).is_err() { drop(Box::from_raw(p)); return false; } }
    true
}
/// Abrir pode demorar: fica em outra linha.
pub fn abrir(h: isize, mensagem: u32, vez: usize, caminho: String, volume: f64, mudo: bool) {
    crate::casa::linha("view", move || {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        match preparar(h, mensagem, vez, &caminho, volume, mudo) { Ok(t) => { mandar(h, mensagem, vez, Recado::Tocador(t)); } Err(e) => { mandar(h, mensagem, vez, Recado::Falha(e.code().0)); } }
    });
}
fn preparar(h: isize, mensagem: u32, vez: usize, caminho: &str, volume: f64, mudo: bool) -> Result<Tocador> {
    let fonte = MediaSource::CreateFromStorageFile(&StorageFile::GetFileFromPathAsync(&HSTRING::from(caminho))?.join()?)?;
    let m = MediaPlayer::new()?;
    m.SetIsVideoFrameServerEnabled(true)?;
    m.SetAutoPlay(false)?;
    m.SetVolume(volume)?;
    m.SetIsMuted(mudo)?;
    // Fora do painel de midia do Windows.
    m.CommandManager()?.SetIsEnabled(false)?;
    let pendente = Arc::new(AtomicBool::new(false));
    m.MediaOpened(&TypedEventHandler::new(move |_, _| { mandar(h, mensagem, vez, Recado::Pronto); Ok(()) }))?;
    m.MediaEnded(&TypedEventHandler::new(move |_, _| { mandar(h, mensagem, vez, Recado::Fim); Ok(()) }))?;
    m.MediaFailed(&TypedEventHandler::new(move |_, e: windows::core::Ref<MediaPlayerFailedEventArgs>| { let c = e.as_ref().and_then(|e| e.ExtendedErrorCode().ok()).map_or(0, |c| c.0); mandar(h, mensagem, vez, Recado::Falha(c)); Ok(()) }))?;
    // Com a janela ocupada, um desenho atende a todos os quadros que chegaram enquanto isso.
    let p = pendente.clone();
    m.VideoFrameAvailable(&TypedEventHandler::new(move |_, _| { if !p.swap(true, SeqCst) && !mandar(h, mensagem, vez, Recado::Quadro) { p.store(false, SeqCst); } Ok(()) }))?;
    m.SetSource(&fonte)?;
    Ok(Tocador { m, fonte, pendente })
}
const TIQUES: f64 = 1e7;
impl Tocador {
    fn sessao(&self) -> Result<MediaPlaybackSession> { self.m.PlaybackSession() }
    /// Largura e altura; zero quando o Windows so sabe tocar o som.
    pub fn medida(&self) -> (u32, u32) { self.sessao().and_then(|s| Ok((s.NaturalVideoWidth()?, s.NaturalVideoHeight()?))).unwrap_or_default() }
    pub fn duracao(&self) -> f64 { self.sessao().and_then(|s| s.NaturalDuration()).map_or(0.0, |t| t.Duration as f64 / TIQUES) }
    pub fn onde(&self) -> f64 { self.sessao().and_then(|s| s.Position()).map_or(0.0, |t| t.Duration as f64 / TIQUES) }
    pub fn ir(&self, s: f64) { let _ = self.sessao().and_then(|q| q.SetPosition(TimeSpan { Duration: (s * TIQUES) as i64 })); }
    pub fn tocar(&self, sim: bool) { let _ = if sim { self.m.Play() } else { self.m.Pause() }; }
    pub fn volume(&self, v: f64, mudo: bool) { let _ = self.m.SetVolume(v); let _ = self.m.SetIsMuted(mudo); }
    pub fn quadro(&self, f: &super::placa::Filme) -> bool { self.pendente.store(false, SeqCst); self.m.CopyFrameToVideoSurface(&f.alvo).is_ok() }
}
/// O ouvido nao e linear: o quadrado deixa util a metade de baixo da barra.
pub fn ganho(por_cento: u32) -> f64 { let v = por_cento as f64 / 100.0; v * v }
pub fn relogio(s: f64) -> String { let s = s.max(0.0) as u64; if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }
/// Enquanto toca, a tela nao apaga.
pub fn acordada(sim: bool) { use windows::Win32::System::Power::*; unsafe { SetThreadExecutionState(if sim { ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED } else { ES_CONTINUOUS }); } }

#[cfg(test)]
mod testes { use super::*; #[test] fn horas() { assert_eq!((relogio(5.9), relogio(61.0), relogio(3723.0)), ("0:05".into(), "1:01".into(), "1:02:03".to_string())); assert_eq!(ganho(50), 0.25); } }
