//! O que a barra do topo mostra do computador: bateria, rede, som e o que esta tocando. Lido em uma linha so disso.
use crate::idioma::tr;
use super::{ajustes, som};
use super::icones::{self, Icone};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::{Duration, Instant};
use windows::Media::Control::*;
use windows::Foundation::TimeSpan;
use windows::Storage::Streams::DataReader;
use windows::Networking::Connectivity::NetworkInformation;
use windows::Win32::System::Com::*;
use windows::Win32::System::Power::*;
use windows::core::{GUID, Result};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Rede { #[default] Nada, Cabo, SemFio(u8) }
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Musica { pub titulo: String, pub artista: String, pub toca: bool, pub fonte: String }
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Estado { pub rede: Rede, /** Quanto por cento, e se esta na tomada. */ pub bateria: Option<(u8, bool)>, /** De 0 a 1, e se esta mudo. */ pub som: Option<(f32, bool)>, pub musica: Option<Musica> }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cor { Texto, Laranja, Vermelho, Verde }
/// Um recado rapido na ilha.
#[derive(Clone, PartialEq, Debug)]
pub struct Nota { pub simbolo: &'static str, pub texto: String, pub lado: String, pub nivel: Option<f32>, pub cor: Cor, pub ms: u32 }
fn nota(simbolo: &'static str, texto: &str, lado: String, cor: Cor) -> Nota { Nota { simbolo, texto: texto.into(), lado, nivel: None, cor, ms: 3500 } }
fn do_volume(a: (f32, bool), b: (f32, bool)) -> Option<Nota> { ((a.0 - b.0).abs() > 0.004 || a.1 != b.1).then(|| Nota { nivel: Some(if b.1 { 0.0 } else { b.0 }), ms: 1700, ..nota(super::topo::do_som(b.0, b.1), "", if b.1 { tr("Mudo").into() } else { format!("{}%", (b.0 * 100.0).round()) }, Cor::Texto) }) }
fn da_carga(a: (u8, bool), b: (u8, bool)) -> Option<Nota> {
    let q = format!("{}%", b.0);
    if a.1 != b.1 { return Some(if b.1 { nota("\u{E945}", tr("Carregando"), q, Cor::Verde) } else { nota("\u{E83F}", tr("Na bateria"), q, Cor::Texto) }); }
    (!b.1 && [20, 10, 5].iter().any(|l| a.0 > *l && b.0 <= *l)).then(|| nota("\u{E851}", tr("Bateria fraca"), q, Cor::Vermelho))
}
fn avisar(n: Nota) { super::entregar(Box::new(move || super::topo::avisar(n, false))); }
/// Quem ligou ou desligou desde a ultima leitura.
fn dos_aparelhos(a: &[(GUID, String, &'static str)], b: Vec<(GUID, String, &'static str)>) {
    for x in a.iter().filter(|x| b.iter().all(|y| y.0 != x.0)) { avisar(nota(x.2, &x.1, tr("Desconectado").into(), Cor::Texto)); }
    for x in b.into_iter().filter(|x| a.iter().all(|y| y.0 != x.0)) {
        // A bateria so aparece um pouco depois.
        crate::casco::em_outra_linha(move || { std::thread::sleep(Duration::from_millis(1200)); let q = super::redes::pareados().into_iter().find(|p| p.id == x.0).and_then(|p| p.bateria); avisar(nota(x.2, &x.1, q.map_or(tr("Conectado").into(), |q| format!("{q}%")), Cor::Texto)); });
    }
}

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
        let mut quando: Option<Instant> = None;
        let mut n = 0u32;
        let (manda, ouve) = std::sync::mpsc::channel();
        let mut escuta = None;
        let mut saida = String::new();
        let mut aparelhos: Option<Vec<(GUID, String, &'static str)>> = None;
        let mut mic: Option<super::microfone::Quem> = None;
        while LENDO.load(SeqCst) {
            let agora = crate::tv::som::atual().unwrap_or_default();
            let troca = agora != saida || escuta.is_none();
            if troca { saida = agora; escuta = som::escutar(manda.clone()); }
            let mut e = Estado { som: som::geral(), ..antes.clone() };
            // Uma tecla de volume segurada avisa dezenas de vezes por segundo: o resto espera a vez dele.
            let inteira = quando.is_none_or(|q: Instant| q.elapsed().as_millis() >= 950);
            if inteira { quando = Some(Instant::now()); }
            if inteira && n % 3 == 0 { e.rede = rede(); e.bateria = bateria(); e.musica = musica(); }
            if n > 0 && !troca { if let Some(x) = antes.som.zip(e.som).and_then(|(a, b)| do_volume(a, b)) { avisar(x); } }
            if let Some(x) = antes.bateria.zip(e.bateria).and_then(|(a, b)| da_carga(a, b)).filter(|_| n > 0) { avisar(x); }
            if inteira && n % 6 == 1 {
                let v = ajustes::sim("IslandNotices").then(super::redes::ligados);
                if let (Some(a), Some(b)) = (&aparelhos, &v) { dos_aparelhos(a, Vec::clone(b)); }
                aparelhos = v;
            }
            if inteira && n % 2 == 0 {
                let m = if ajustes::sim("IslandMic") { super::microfone::quem(mic.as_ref()) } else { None };
                if m.as_ref().map(|m| &m.chave) != mic.as_ref().map(|m| &m.chave) { mic = m.clone(); super::entregar(Box::new(move || super::topo::chegou_mic(m))); }
            }
            if e != antes || n == 0 { antes = e.clone(); if !super::entregar(Box::new(move || super::topo::chegou(e))) { break; } }
            if inteira { n = n.wrapping_add(1).max(1); }
            let falta = quando.map_or(0, |q: Instant| 1000u64.saturating_sub(q.elapsed().as_millis() as u64));
            if ouve.recv_timeout(Duration::from_millis(falta.max(1))).is_ok() { std::thread::sleep(Duration::from_millis(30)); while ouve.try_recv().is_ok() {} }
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
    #[test] fn o_que_vira_aviso() {
        assert!(do_volume((0.5, false), (0.502, false)).is_none());
        assert_eq!(do_volume((0.5, false), (0.56, false)).map(|n| (n.lado, n.nivel)), Some(("56%".into(), Some(0.56))));
        assert_eq!(do_volume((0.5, false), (0.5, true)).map(|n| (n.lado, n.nivel)), Some(("Mudo".into(), Some(0.0))));
        let c = |a, b| da_carga(a, b).map(|n| n.texto);
        assert_eq!((c((50, false), (50, true)), c((50, true), (50, false)), c((21, false), (19, false)), c((19, false), (18, false)), c((21, true), (19, true))), (Some("Carregando".into()), Some("Na bateria".into()), Some("Bateria fraca".into()), None, None));
    }
    #[test] fn le_a_bateria() {
        let p = |f, q, t| SYSTEM_POWER_STATUS { BatteryFlag: f, BatteryLifePercent: q, ACLineStatus: t, ..Default::default() };
        assert_eq!(da_bateria(&p(128, 255, 1)), None);
        assert_eq!(da_bateria(&p(255, 50, 1)), None);
        assert_eq!(da_bateria(&p(8, 63, 1)), Some((63, true)));
        assert_eq!(da_bateria(&p(0, 40, 0)), Some((40, false)));
    }
}
#[cfg(test)]
mod gasto {
    use super::*;
    fn agora() -> f64 { use windows::Win32::System::Threading::*; let mut t = [windows::Win32::Foundation::FILETIME::default(); 4]; let [a, b, k, u] = &mut t; unsafe { let _ = GetProcessTimes(GetCurrentProcess(), a, b, k, u); } let n = |f: &windows::Win32::Foundation::FILETIME| (f.dwLowDateTime as u64 | (f.dwHighDateTime as u64) << 32) as f64 / 1e4; n(&t[2]) + n(&t[3]) }
    /// Milissegundos de processador por chamada de cada leitura que se repete com o programa parado.
    #[test] #[ignore] fn das_leituras() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let v = |nome: &str, n: u32, f: &mut dyn FnMut()| { f(); f(); let a = agora(); let t = std::time::Instant::now(); for _ in 0..n { f(); } println!("{nome:<14} {:>7.2} ms de processador {:>7.2} ms no total", (agora() - a) / n as f64, t.elapsed().as_secs_f64() * 1000.0 / n as f64); };
        v("som geral", 240, &mut || { som::geral(); }); v("som atual", 240, &mut || { let _ = crate::tv::som::atual(); });
        v("rede", 80, &mut || { rede(); }); v("bateria", 80, &mut || { bateria(); }); v("musica", 80, &mut || { musica(); });
        v("bluetooth", 48, &mut || { super::super::redes::ligados(); }); v("microfone", 80, &mut || { super::super::microfone::quem(None); }); v("avisos", 48, &mut || { super::super::avisos::resumo(); });
        use super::super::{dock, faixa, programas};
        let area = dock::principal().unwrap().area; let ab = programas::abertas(); println!("{} janelas", ab.len());
        v("abertas", 400, &mut || { programas::abertas(); }); v("tela cheia", 400, &mut || { programas::tela_cheia(area, &ab); }); v("quadros", 400, &mut || { for n in &ab { programas::quadro(*n); } }); v("faixa", 200, &mut || { faixa::em_uso(area); });
        v("principal", 400, &mut || { dock::principal(); }); v("lixeira", 60, &mut || { crate::casco::lixeira_cheia(); }); v("titulos", 200, &mut || { for n in &ab { programas::titulo(*n); programas::identidade(*n); } });
        let mut m = crate::task::desempenho::Medidor::novo(); m.abrir_gpu(); let t = crate::task::processos::Totais { processos: 0, threads: 0, handles: 0, comprimida: 0 };
        v("task gpu", 80, &mut || { m.gpu_por_processo(); }); v("task medir", 80, &mut || { m.medir(&t); });
    }
}
