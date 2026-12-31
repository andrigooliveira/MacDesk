//! O som acompanha a TV: acha a saida dela, troca o padrao e depois devolve.
use crate::ajustes::largo;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::core::{GUID, HRESULT, IUnknown, Interface, PCWSTR, Result};

fn enumerador() -> Result<IMMDeviceEnumerator> { unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) } }
fn id_de(d: &IMMDevice) -> Result<String> { unsafe { let p = d.GetId()?; let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as *const _)); Ok(s) } }
fn nome_de(d: &IMMDevice) -> Result<String> { unsafe { Ok(d.OpenPropertyStore(STGM_READ)?.GetValue(&PKEY_Device_FriendlyName)?.to_string()) } }

pub fn atual() -> Option<String> { unsafe { id_de(&enumerador().ok()?.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?).ok() } }
pub fn saidas() -> Vec<(String, String)> {
    (|| unsafe {
        let c = enumerador()?.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        Ok::<_, windows::core::Error>((0..c.GetCount()?).filter_map(|i| { let d = c.Item(i).ok()?; Some((id_de(&d).ok()?, nome_de(&d).ok()?)) }).collect())
    })().unwrap_or_default()
}
/// O Windows poe o nome do monitor no nome da saida: "1 - TV-PHILCO (AMD High Definition Audio Device)".
pub fn da_tela(nome: &str) -> Option<String> { saidas().into_iter().find(|s| s.1.contains(nome)).map(|s| s.0) }

/// Sem nome oficial, mas e a que o proprio Windows e os trocadores de saida usam ha anos.
pub fn usar(id: &str) -> bool {
    if crate::tv::telas::TESTE.load(std::sync::atomic::Ordering::SeqCst) { return true; }
    const CLASSE: GUID = GUID::from_u128(0x870AF99C_171D_4F9E_AF0D_E63DF40C2BC9);
    const IID: GUID = GUID::from_u128(0xF8679F50_850A_41CF_9C72_430F290290C8);
    unsafe {
        let Ok(u) = CoCreateInstance::<_, IUnknown>(&CLASSE, None, CLSCTX_ALL) else { return false };
        let mut p: *mut std::ffi::c_void = std::ptr::null_mut();
        if u.query(&IID, &mut p).is_err() || p.is_null() { return false; }
        // Depois das 3 de toda interface vem 10 que nao usamos.
        let tabela = *(p as *const *const usize);
        let trocar: unsafe extern "system" fn(*mut std::ffi::c_void, PCWSTR, i32) -> HRESULT = std::mem::transmute(*tabela.add(13));
        let l = largo(id);
        let ok = (0..3).all(|papel| trocar(p, PCWSTR(l.as_ptr()), papel).is_ok());
        drop(IUnknown::from_raw(p));
        ok
    }
}
