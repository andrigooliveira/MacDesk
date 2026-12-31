//! O que a barra do topo mostra do computador: bateria, rede, som e o que esta tocando. Lido em uma linha so disso.
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Duration;
use windows::Media::Control::*;
use windows::Networking::Connectivity::NetworkInformation;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Power::*;
use windows::core::Result;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Rede { #[default] Nada, Cabo, SemFio(u8) }
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Musica { pub titulo: String, pub artista: String, pub toca: bool, pub fonte: String }
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Estado { pub rede: Rede, /** Quanto por cento, e se esta na tomada. */ pub bateria: Option<(u8, bool)>, /** De 0 a 1, e se esta mudo. */ pub som: Option<(f32, bool)>, pub musica: Option<Musica> }

fn da_bateria(p: &SYSTEM_POWER_STATUS) -> Option<(u8, bool)> { (p.BatteryFlag != 255 && p.BatteryFlag & 128 == 0 && p.BatteryLifePercent <= 100).then_some((p.BatteryLifePercent, p.ACLineStatus == 1)) }
fn bateria() -> Option<(u8, bool)> { let mut p = SYSTEM_POWER_STATUS::default(); unsafe { GetSystemPowerStatus(&mut p).ok()?; } da_bateria(&p) }
fn rede() -> Rede {
    let Ok(p) = NetworkInformation::GetInternetConnectionProfile() else { return Rede::Nada };
    if p.IsWlanConnectionProfile().unwrap_or(false) { Rede::SemFio(p.GetSignalBars().and_then(|b| b.Value()).unwrap_or(5)) } else { Rede::Cabo }
}
fn aparelho() -> Result<IAudioEndpointVolume> { unsafe { CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)?.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None) } }
/// A saida de som pode trocar a qualquer hora: vale sempre a de agora.
fn som() -> Option<(f32, bool)> { let a = aparelho().ok()?; unsafe { Some((a.GetMasterVolumeLevelScalar().ok()?, a.GetMute().ok()?.as_bool())) } }
/// Sobe ou desce o som e devolve como ficou.
pub fn mexer_no_som(passo: f32) { crate::casco::em_outra_linha(move || { let Ok(a) = aparelho() else { return }; unsafe { let v = a.GetMasterVolumeLevelScalar().unwrap_or(0.0); let _ = a.SetMasterVolumeLevelScalar((v + passo).clamp(0.0, 1.0), std::ptr::null()); } let s = som(); super::entregar(Box::new(move || super::topo::chegou_som(s))); }); }

fn sessao() -> Result<GlobalSystemMediaTransportControlsSession> { GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.join()?.GetCurrentSession() }
fn musica() -> Option<Musica> {
    let s = sessao().ok()?;
    let p = s.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
    let titulo = p.Title().ok()?.to_string();
    if titulo.trim().is_empty() { return None; }
    let toca = s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|e| e == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);
    Some(Musica { titulo, artista: p.Artist().map(|a| a.to_string()).unwrap_or_default(), toca, fonte: s.SourceAppUserModelId().map(|a| a.to_string()).unwrap_or_default() })
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Toque { Volta, Pausa, Avanca }
pub fn tocar(t: Toque) {
    crate::casco::em_outra_linha(move || {
        let _ = sessao().and_then(|s| match t { Toque::Volta => s.TrySkipPreviousAsync(), Toque::Pausa => s.TryTogglePlayPauseAsync(), Toque::Avanca => s.TrySkipNextAsync() }).and_then(|a| a.join());
        // O programa leva um instante para publicar a mudanca.
        std::thread::sleep(Duration::from_millis(400));
        let m = musica();
        super::entregar(Box::new(move || super::topo::chegou_musica(m)));
    });
}

static LENDO: AtomicBool = AtomicBool::new(false);
/// O som a cada segundo; o resto muda devagar. So avisa quando algo mudou.
pub fn ligar() {
    if LENDO.swap(true, SeqCst) { return; }
    crate::casa::linha("bar", || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let mut antes = Estado::default();
        let mut n = 0u32;
        while LENDO.load(SeqCst) {
            let mut e = Estado { som: som(), ..antes.clone() };
            if n % 3 == 0 { e.rede = rede(); e.bateria = bateria(); e.musica = musica(); }
            if e != antes || n == 0 { antes = e.clone(); if !super::entregar(Box::new(move || super::topo::chegou(e))) { break; } }
            n = n.wrapping_add(1);
            std::thread::sleep(Duration::from_secs(1));
        }
        LENDO.store(false, SeqCst);
    });
}
pub fn desligar() { LENDO.store(false, SeqCst); }

#[cfg(test)]
mod testes {
    use super::*;
    /// So le: o que houver neste computador tem de vir com sentido.
    #[test] fn le_deste_computador() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let e = Estado { rede: rede(), bateria: bateria(), som: som(), musica: musica() };
        assert!(e.som.is_none_or(|s| (0.0..=1.0).contains(&s.0)) && e.bateria.is_none_or(|b| b.0 <= 100) && e.musica.as_ref().is_none_or(|m| !m.titulo.trim().is_empty()));
        println!("rede {:?}, bateria {:?}, som {:?}, musica {}", e.rede, e.bateria, e.som, e.musica.is_some());
    }
    #[test] fn le_a_bateria() {
        let p = |f, q, t| SYSTEM_POWER_STATUS { BatteryFlag: f, BatteryLifePercent: q, ACLineStatus: t, ..Default::default() };
        assert_eq!(da_bateria(&p(128, 255, 1)), None);
        assert_eq!(da_bateria(&p(255, 50, 1)), None);
        assert_eq!(da_bateria(&p(8, 63, 1)), Some((63, true)));
        assert_eq!(da_bateria(&p(0, 40, 0)), Some((40, false)));
    }
}
