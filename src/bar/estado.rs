//! O que a barra do topo mostra do computador: bateria, rede, som e o que esta tocando. Lido em uma linha so disso.
use super::som;
use super::icones::{self, Icone};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Duration;
use windows::Media::Control::*;
use windows::Foundation::TimeSpan;
use windows::Storage::Streams::DataReader;
use windows::Networking::Connectivity::NetworkInformation;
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
pub fn economia() -> bool { let mut p = SYSTEM_POWER_STATUS::default(); unsafe { GetSystemPowerStatus(&mut p).is_ok() && p.SystemStatusFlag == 1 } }
pub fn bateria() -> Option<(u8, bool)> { let mut p = SYSTEM_POWER_STATUS::default(); unsafe { GetSystemPowerStatus(&mut p).ok()?; } da_bateria(&p) }
pub fn rede() -> Rede {
    let Ok(p) = NetworkInformation::GetInternetConnectionProfile() else { return Rede::Nada };
    if p.IsWlanConnectionProfile().unwrap_or(false) { Rede::SemFio(p.GetSignalBars().and_then(|b| b.Value()).unwrap_or(5)) } else { Rede::Cabo }
}
/// Sobe ou desce o som e devolve como ficou.
pub fn mexer_no_som(passo: f32) { crate::casco::em_outra_linha(move || { if let Some((v, _)) = som::geral() { som::por_geral(v + passo); } let s = som::geral(); super::entregar(Box::new(move || super::topo::chegou_som(s))); }); }

fn sessao() -> Result<GlobalSystemMediaTransportControlsSession> { GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.join()?.GetCurrentSession() }
pub fn musica() -> Option<Musica> {
    let s = sessao().ok()?;
    let p = s.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
    let titulo = p.Title().ok()?.to_string();
    if titulo.trim().is_empty() { return None; }
    let toca = s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|e| e == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);
    Some(Musica { titulo, artista: p.Artist().map(|a| a.to_string()).unwrap_or_default(), toca, fonte: s.SourceAppUserModelId().map(|a| a.to_string()).unwrap_or_default() })
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Toque { Volta, Pausa, Avanca }
pub fn mandar(t: Toque) { let _ = sessao().and_then(|s| match t { Toque::Volta => s.TrySkipPreviousAsync(), Toque::Pausa => s.TryTogglePlayPauseAsync(), Toque::Avanca => s.TrySkipNextAsync() }).and_then(|a| a.join()); }
pub fn tocar(t: Toque) {
    crate::casco::em_outra_linha(move || {
        mandar(t);
        // O programa leva um instante para publicar a mudanca.
        std::thread::sleep(Duration::from_millis(400));
        let m = musica();
        super::entregar(Box::new(move || super::topo::chegou_musica(m)));
    });
}

/// Em segundos, e se da para pular.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tempo { pub em: f64, pub total: f64, pub pula: bool }
const SEGUNDO: f64 = 10_000_000.0;
/// O programa so conta onde esta de vez em quando: o resto e o tempo que passou.
fn onde_esta(em: f64, passou: f64, total: f64, toca: bool, ritmo: f64) -> f64 { (if toca && passou > 0.0 && passou < 86400.0 { em + passou * ritmo } else { em }).clamp(0.0, total) }
/// Nada quando o programa nao informa a duracao, como em uma radio.
pub fn tempo() -> Option<Tempo> {
    let s = sessao().ok()?;
    let (t, i) = (s.GetTimelineProperties().ok()?, s.GetPlaybackInfo().ok()?);
    let (de, ate, em) = (t.StartTime().ok()?.Duration, t.EndTime().ok()?.Duration, t.Position().ok()?.Duration);
    let total = (ate - de) as f64 / SEGUNDO;
    if total < 1.0 { return None; }
    let passou = (crate::files::pasta::agora() as i64 - t.LastUpdatedTime().ok()?.UniversalTime) as f64 / SEGUNDO;
    let toca = i.PlaybackStatus().is_ok_and(|e| e == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);
    Some(Tempo { em: onde_esta((em - de) as f64 / SEGUNDO, passou, total, toca, i.PlaybackRate().and_then(|r| r.Value()).unwrap_or(1.0)), total, pula: i.Controls().and_then(|c| c.IsPlaybackPositionEnabled()).unwrap_or(false) })
}
pub fn pular(s: f64) { let _ = sessao().and_then(|x| { let de = x.GetTimelineProperties()?.StartTime()?; x.TryChangePlaybackPositionAsync(TimeSpan { Duration: de.Duration + (s * SEGUNDO) as i64 }.Duration)?.join() }); }
pub fn capa() -> Option<Arc<Icone>> {
    let b = (|| { let c = sessao()?.TryGetMediaPropertiesAsync()?.join()?.Thumbnail()?.OpenReadAsync()?.join()?; let n = c.Size()?.min(20_000_000) as u32; let l = DataReader::CreateDataReader(&c)?; let n = l.LoadAsync(n)?.join()?; let mut v = vec![0u8; n as usize]; l.ReadBytes(&mut v)?; Ok::<_, windows::core::Error>(v) })().ok()?;
    icones::da_imagem(&b, 128)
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
            let mut e = Estado { som: som::geral(), ..antes.clone() };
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
        let e = Estado { rede: rede(), bateria: bateria(), som: som::geral(), musica: musica() };
        assert!(e.som.is_none_or(|s| (0.0..=1.0).contains(&s.0)) && e.bateria.is_none_or(|b| b.0 <= 100) && e.musica.as_ref().is_none_or(|m| !m.titulo.trim().is_empty()));
        println!("rede {:?}, bateria {:?}, som {:?}, musica {}", e.rede, e.bateria, e.som, e.musica.is_some());
    }
    #[test] fn conta_o_tempo() { assert_eq!((onde_esta(10.0, 5.0, 60.0, true, 1.0), onde_esta(10.0, 5.0, 60.0, false, 1.0), onde_esta(58.0, 5.0, 60.0, true, 2.0), onde_esta(10.0, 9e9, 60.0, true, 1.0)), (15.0, 10.0, 60.0, 10.0)); }
    #[test] fn le_a_bateria() {
        let p = |f, q, t| SYSTEM_POWER_STATUS { BatteryFlag: f, BatteryLifePercent: q, ACLineStatus: t, ..Default::default() };
        assert_eq!(da_bateria(&p(128, 255, 1)), None);
        assert_eq!(da_bateria(&p(255, 50, 1)), None);
        assert_eq!(da_bateria(&p(8, 63, 1)), Some((63, true)));
        assert_eq!(da_bateria(&p(0, 40, 0)), Some((40, false)));
    }
}
