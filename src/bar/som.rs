//! O volume geral, o de cada programa, a saida em uso e os fones Bluetooth. Quem chama ja esta fora da linha das janelas.
use crate::idioma::tr;
use super::icones::{self, Icone};
use super::programas;
use crate::ajustes::largo;
use std::sync::Arc;
use windows::Win32::Foundation::*;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::KernelStreaming::{IKsControl, KSIDENTIFIER, KSIDENTIFIER_0, KSIDENTIFIER_0_0};
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::core::{GUID, Interface, PCWSTR, PWSTR, Result};

#[derive(Clone, PartialEq, Debug)]
pub struct Saida { pub id: String, pub nome: String, pub atual: bool }
/// Um programa com som aberto. `exe` vazio: os sons do sistema.
#[derive(Clone)]
pub struct Programa { pub exe: String, pub nome: String, pub icone: Option<Arc<Icone>>, pub nivel: f32, pub mudo: bool }

fn enumerador() -> Result<IMMDeviceEnumerator> { unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) } }
/// A saida pode trocar a qualquer hora: vale sempre a de agora.
fn aparelho() -> Result<IAudioEndpointVolume> { unsafe { enumerador()?.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None) } }
/// De 0 a 1, e se esta mudo.
pub fn geral() -> Option<(f32, bool)> { let a = aparelho().ok()?; unsafe { Some((a.GetMasterVolumeLevelScalar().ok()?, a.GetMute().ok()?.as_bool())) } }
/// Avisa na hora em que o volume muda, por qualquer programa ou tecla.
#[windows::core::implement(windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolumeCallback)]
struct Ouvinte(std::sync::mpsc::Sender<()>);
impl windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolumeCallback_Impl for Ouvinte_Impl { fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> { let _ = self.0.send(()); Ok(()) } }
pub struct Escuta(IAudioEndpointVolume, windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolumeCallback);
impl Drop for Escuta { fn drop(&mut self) { unsafe { let _ = self.0.UnregisterControlChangeNotify(&self.1); } } }
/// Vale para a saida em uso agora: ao trocar, e preciso pedir de novo.
pub fn escutar(quem: std::sync::mpsc::Sender<()>) -> Option<Escuta> { let a = aparelho().ok()?; let o: windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolumeCallback = Ouvinte(quem).into(); unsafe { a.RegisterControlChangeNotify(&o).ok()?; } Some(Escuta(a, o)) }
pub fn por_geral(v: f32) { if let Ok(a) = aparelho() { unsafe { let _ = a.SetMasterVolumeLevelScalar(v.clamp(0.0, 1.0), std::ptr::null()); if v > 0.0 { let _ = a.SetMute(false, std::ptr::null()); } } } }
pub fn mudo_geral() { if let Ok(a) = aparelho() { unsafe { let m = a.GetMute().is_ok_and(|m| m.as_bool()); let _ = a.SetMute(!m, std::ptr::null()); } } }
pub fn saidas() -> Vec<Saida> { let a = crate::tv::som::atual(); crate::tv::som::saidas().into_iter().map(|(id, nome)| Saida { atual: a.as_ref() == Some(&id), id, nome }).collect() }
/// Os microfones ligados.
pub fn entradas() -> Vec<Saida> {
    (|| -> Result<Vec<Saida>> { unsafe {
        let e = enumerador()?;
        let id = |d: &IMMDevice| -> Result<String> { let p = d.GetId()?; let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as *const _)); Ok(s) };
        let atual = e.GetDefaultAudioEndpoint(eCapture, eMultimedia).and_then(|d| id(&d)).unwrap_or_default();
        let c = e.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
        Ok((0..c.GetCount()?).filter_map(|i| { let d = c.Item(i).ok()?; let id = id(&d).ok()?; Some(Saida { atual: id == atual, nome: d.OpenPropertyStore(STGM_READ).ok()?.GetValue(&windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName).ok()?.to_string(), id }) }).collect())
    } })().unwrap_or_default()
}
fn microfone() -> Result<IAudioEndpointVolume> { unsafe { enumerador()?.GetDefaultAudioEndpoint(eCapture, eMultimedia)?.Activate(CLSCTX_ALL, None) } }
/// O volume do microfone em uso.
pub fn entrada() -> Option<(f32, bool)> { let a = microfone().ok()?; unsafe { Some((a.GetMasterVolumeLevelScalar().ok()?, a.GetMute().ok()?.as_bool())) } }
pub fn por_entrada(v: f32) { if let Ok(a) = microfone() { unsafe { let _ = a.SetMasterVolumeLevelScalar(v.clamp(0.0, 1.0), std::ptr::null()); if v > 0.0 { let _ = a.SetMute(false, std::ptr::null()); } } } }
pub fn usar(id: &str) { crate::tv::som::usar(id); }

pub fn exe_de(pid: u32) -> String {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let (mut b, mut n) = ([0u16; 1024], 1024);
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(p);
        if ok { String::from_utf16_lossy(&b[..n as usize]) } else { String::new() }
    }
}
/// Passa pelas sessoes de todas as saidas ligadas.
fn sessoes(mut f: impl FnMut(&str, &ISimpleAudioVolume)) {
    let _ = (|| -> Result<()> { unsafe {
        let c = enumerador()?.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for i in 0..c.GetCount()? {
            let Ok(e) = c.Item(i).and_then(|d| d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)).and_then(|m| m.GetSessionEnumerator()) else { continue };
            for n in 0..e.GetCount().unwrap_or(0) {
                let Ok(s) = e.GetSession(n).and_then(|s| s.cast::<IAudioSessionControl2>()) else { continue };
                if s.GetState().is_ok_and(|e| e == AudioSessionStateExpired) { continue; }
                let exe = if s.IsSystemSoundsSession() == S_OK { String::new() } else { let e = exe_de(s.GetProcessId().unwrap_or(0)); if e.is_empty() { continue; } e };
                if let Ok(v) = s.cast::<ISimpleAudioVolume>() { f(&exe, &v); }
            }
        }
        Ok(())
    } })();
}
/// Em ordem alfabetica, com os sons do sistema por ultimo. `sabidos`: de antes, para nao ler nome e icone de novo.
pub fn dos_programas(sabidos: &[Programa]) -> Vec<Programa> {
    let mut v: Vec<Programa> = vec![];
    sessoes(|exe, s| {
        if v.iter().any(|p| p.exe.eq_ignore_ascii_case(exe)) { return; }
        let (nivel, mudo) = unsafe { (s.GetMasterVolume().unwrap_or(0.0), s.GetMute().is_ok_and(|m| m.as_bool())) };
        let (nome, icone) = match sabidos.iter().find(|p| p.exe.eq_ignore_ascii_case(exe)) {
            Some(p) => (p.nome.clone(), p.icone.clone()),
            None if exe.is_empty() => (tr("Sons do sistema").into(), None),
            None => { let k = programas::normal(exe); let n = programas::nome(&k); let i = icones::ler(&k, &n, 64); (n, i) }
        };
        v.push(Programa { exe: exe.into(), nome, icone, nivel, mudo });
    });
    v.sort_by_key(|p| (p.exe.is_empty(), p.nome.to_lowercase()));
    v
}
/// As sessoes de um programa mudam juntas.
pub fn por_programa(exe: &str, nivel: f32) { sessoes(|e, s| if e.eq_ignore_ascii_case(exe) { unsafe { let _ = s.SetMasterVolume(nivel.clamp(0.0, 1.0), std::ptr::null()); if nivel > 0.0 { let _ = s.SetMute(false, std::ptr::null()); } } }); }
pub fn mudo_programa(exe: &str, mudo: bool) { sessoes(|e, s| if e.eq_ignore_ascii_case(exe) { unsafe { let _ = s.SetMute(mudo, std::ptr::null()); } }); }

// ---- Fones Bluetooth ----

fn recipiente(d: &IMMDevice) -> Option<GUID> {
    let k = PROPERTYKEY { fmtid: GUID::from_u128(0x8C7ED206_3F8A_4827_B3AB_AE9E1FAEFC6C), pid: 2 };
    unsafe { let v = d.OpenPropertyStore(STGM_READ).ok()?.GetValue(&k).ok()?; let r = &v.Anonymous.Anonymous; (r.vt.0 == 72).then(|| *r.Anonymous.puuid) }
}
/// Liga ou desliga um fone, pelo mesmo comando que o painel de som do Windows manda. Falso se ele nao e de som ou nao aceitou.
pub fn ligar_fone(aparelho: GUID, liga: bool) -> bool {
    let pedir = |n: &IMMDeviceEnumerator, d: &IMMDevice| -> Result<()> { unsafe {
        let p = d.Activate::<IDeviceTopology>(CLSCTX_ALL, None)?.GetConnector(0)?.GetDeviceIdConnectedTo()?;
        let id = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as *const _));
        let k: IKsControl = n.GetDevice(PCWSTR(largo(&id).as_ptr()))?.Activate(CLSCTX_ALL, None)?;
        let q = KSIDENTIFIER { Anonymous: KSIDENTIFIER_0 { Anonymous: KSIDENTIFIER_0_0 { Set: GUID::from_u128(0x7FA06C40_B8F6_4C7E_8556_E8C33A12E54D), Id: if liga { 0 } else { 1 }, Flags: 1 } } };
        let mut n = 0;
        k.KsProperty(&q, size_of::<KSIDENTIFIER>() as u32, std::ptr::null_mut(), 0, &mut n)
    } };
    (|| -> Result<bool> { unsafe {
        let n = enumerador()?;
        let c = n.EnumAudioEndpoints(eAll, DEVICE_STATE(DEVICE_STATE_ACTIVE.0 | DEVICE_STATE_UNPLUGGED.0))?;
        let mut foi = false;
        for i in 0..c.GetCount()? { if let Ok(d) = c.Item(i) { if recipiente(&d) == Some(aparelho) { foi |= pedir(&n, &d).is_ok(); } } }
        Ok(foi)
    } })().unwrap_or(false)
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn le_o_som_deste_computador() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let s = saidas();
        assert!(s.is_empty() || s.iter().filter(|s| s.atual).count() == 1);
        let v = dos_programas(&[]);
        assert!(v.iter().all(|p| (0.0..=1.0).contains(&p.nivel) && !p.nome.is_empty()));
        assert_eq!(dos_programas(&v).len(), v.len());
        println!("{} saidas, {} programas com som", s.len(), v.len());
        assert!(!ligar_fone(GUID::from_u128(1), true));
    }
}
