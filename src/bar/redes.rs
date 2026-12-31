//! Redes sem fio, radios e aparelhos Bluetooth. Tudo aqui pode demorar: nunca na linha das janelas.
use crate::ajustes::{de_largo, largo};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothDevice, BluetoothLEDevice};
use windows::Devices::Enumeration::*;
use windows::Devices::Radios::*;
use windows::Foundation::IPropertyValue;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::WiFi::*;
use windows::core::{GUID, HSTRING, Interface, PCWSTR, Result};

// ---- Os radios ----

/// Cada um: nada quando o computador nao tem. O modo aviao e tudo desligado.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Radios { pub sem_fio: Option<bool>, pub dentes: Option<bool>, pub aviao: Option<bool> }
fn todos() -> Vec<Radio> { Radio::GetRadiosAsync().and_then(|a| a.join()).map(|v| v.into_iter().collect()).unwrap_or_default() }
fn ligado(r: &Radio) -> bool { r.State().is_ok_and(|e| e == RadioState::On) }
pub fn radios() -> Radios {
    let v = todos();
    let um = |k| v.iter().find(|r| r.Kind().is_ok_and(|t| t == k)).map(ligado);
    Radios { sem_fio: um(RadioKind::WiFi), dentes: um(RadioKind::Bluetooth), aviao: (!v.is_empty()).then(|| !v.iter().any(ligado)) }
}
fn por(quais: impl Fn(&Radio) -> bool, sim: bool) {
    if !Radio::RequestAccessAsync().and_then(|a| a.join()).is_ok_and(|a| a == RadioAccessStatus::Allowed) { return; }
    for r in todos().iter().filter(|r| quais(r)) { let _ = r.SetStateAsync(if sim { RadioState::On } else { RadioState::Off }).and_then(|a| a.join()); }
}
fn e(r: &Radio, k: RadioKind) -> bool { r.Kind().is_ok_and(|t| t == k) }
pub fn por_sem_fio(sim: bool) { por(|r| e(r, RadioKind::WiFi), sim) }
pub fn por_dentes(sim: bool) { por(|r| e(r, RadioKind::Bluetooth), sim) }
/// O Windows nao abre o modo aviao dele a outros programas. O efeito e o mesmo: desliga tudo, e depois religa o que estava ligado.
pub fn por_aviao(sim: bool) {
    static ANTES: Mutex<Vec<i32>> = Mutex::new(vec![]);
    let tipo = |r: &Radio| r.Kind().map_or(-1, |k| k.0);
    if sim { *ANTES.lock().unwrap() = todos().iter().filter(|r| ligado(r)).map(tipo).collect(); return por(|_| true, false); }
    let v = ANTES.lock().unwrap().clone();
    por(|r| v.is_empty() || v.contains(&tipo(r)), true);
}

// ---- Redes sem fio ----

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Sinal { pub nome: String, pub cru: Vec<u8>, pub forca: u32, pub segura: bool, pub jeito: i32, pub cifra: i32, /** O nome guardado no Windows; vazio se a rede e nova. */ pub perfil: String, pub ligada: bool }
impl Sinal {
    pub fn conhecida(&self) -> bool { !self.perfil.is_empty() }
    pub fn barras(&self) -> u8 { match self.forca { 0..25 => 1, 25..50 => 2, 50..75 => 3, _ => 4 } }
    /// As de empresa e as antigas pedem usuario ou certificado.
    pub fn simples(&self) -> bool { !self.segura || jeito(self.jeito).is_some() }
    pub fn pede_senha(&self) -> bool { self.segura && jeito(self.jeito) != Some("OWE") }
}
fn jeito(n: i32) -> Option<&'static str> { match n { 4 => Some("WPAPSK"), 7 => Some("WPA2PSK"), 9 => Some("WPA3SAE"), 10 => Some("OWE"), _ => None } }
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Achou { #[default] Lendo, Sim, SemPlaca, Negado, Parado }

/// Abre, escolhe a primeira placa e fecha no fim. O erro -1 e nao haver placa.
fn com<T>(f: impl FnOnce(HANDLE, &GUID, WLAN_INTERFACE_STATE) -> T) -> std::result::Result<T, i64> {
    unsafe {
        let (mut v, mut h, mut l) = (0, HANDLE::default(), std::ptr::null_mut::<WLAN_INTERFACE_INFO_LIST>());
        // O servico parado e o de um computador sem placa.
        if WlanOpenHandle(2, None, &mut v, &mut h) != 0 { return Err(-1); }
        let e = WlanEnumInterfaces(h, None, &mut l);
        let r = if e != 0 || l.is_null() { Err(e as i64) } else {
            let i = ((*l).dwNumberOfItems > 0).then(|| { let i = &(&(*l).InterfaceInfo)[0]; (i.InterfaceGuid, i.isState) });
            WlanFreeMemory(l as *const _);
            i.map(|(g, s)| f(h, &g, s)).ok_or(-1)
        };
        WlanCloseHandle(h, None);
        r
    }
}
/// A ligada primeiro e depois as de sinal mais forte.
pub fn sinais() -> (Achou, Vec<Sinal>) {
    let r = com(|h, g, _| unsafe {
        let mut l = std::ptr::null_mut::<WLAN_AVAILABLE_NETWORK_LIST>();
        let e = WlanGetAvailableNetworkList(h, g, 0, None, &mut l);
        if e != 0 || l.is_null() { return Err(e); }
        let v = std::slice::from_raw_parts((*l).Network.as_ptr(), (*l).dwNumberOfItems as usize).iter().map(|n| {
            let cru = n.dot11Ssid.ucSSID[..(n.dot11Ssid.uSSIDLength as usize).min(32)].to_vec();
            Sinal { nome: String::from_utf8_lossy(&cru).trim_matches('\0').to_string(), cru, forca: n.wlanSignalQuality, segura: n.bSecurityEnabled.as_bool(), jeito: n.dot11DefaultAuthAlgorithm.0, cifra: n.dot11DefaultCipherAlgorithm.0, perfil: de_largo(&n.strProfileName), ligada: n.dwFlags & 1 != 0 }
        }).collect();
        WlanFreeMemory(l as *const _);
        Ok(v)
    });
    match r { Ok(Ok(v)) => (Achou::Sim, juntar(v)), Ok(Err(5)) => (Achou::Negado, vec![]), Err(-1) => (Achou::SemPlaca, vec![]), _ => (Achou::Parado, vec![]) }
}
/// O Windows repete a rede conhecida: uma vez com o perfil e outra sem.
fn juntar(mut v: Vec<Sinal>) -> Vec<Sinal> {
    v.retain(|s| !s.nome.is_empty());
    v.sort_by_key(|s| (!s.ligada, !s.conhecida(), std::cmp::Reverse(s.forca)));
    let mut r: Vec<Sinal> = vec![];
    for s in v { if !r.iter().any(|x| x.nome == s.nome) { r.push(s); } }
    r.sort_by_key(|s| (!s.ligada, std::cmp::Reverse(s.forca)));
    r
}
/// O resultado chega nas proximas leituras.
pub fn procurar() { let _ = com(|h, g, _| unsafe { WlanScan(h, g, None, None, None) }); }
pub fn desligar_rede() { let _ = com(|h, g, _| unsafe { WlanDisconnect(h, g, None) }); }
pub fn esquecer(perfil: &str) { let p = largo(perfil); let _ = com(|h, g, _| unsafe { WlanDeleteProfile(h, g, PCWSTR(p.as_ptr()), None) }); }
/// Liga e espera o resultado. A rede nova fica guardada, e sai se nao der certo.
pub fn ligar_rede(s: &Sinal, senha: &str, sozinha: bool) -> bool {
    let perfil = if s.conhecida() { s.perfil.clone() } else { s.nome.clone() };
    let p = largo(&perfil);
    let foi = com(|h, g, _| unsafe {
        if !s.conhecida() { let (x, mut por_que) = (largo(&ficha(s, senha, sozinha)), 0); let e = WlanSetProfile(h, g, 0, PCWSTR(x.as_ptr()), PCWSTR::null(), true, None, &mut por_que); if e != 0 { return e; } }
        WlanConnect(h, g, &WLAN_CONNECTION_PARAMETERS { wlanConnectionMode: wlan_connection_mode_profile, strProfile: PCWSTR(p.as_ptr()), dot11BssType: dot11_BSS_type_infrastructure, ..Default::default() }, None)
    }) == Ok(0);
    if foi && esperar(&s.nome) { return true; }
    if !s.conhecida() { esquecer(&perfil); }
    false
}
fn esperar(nome: &str) -> bool {
    let c = Instant::now();
    let ligou = || sinais().1.iter().any(|s| s.ligada && s.nome == nome);
    while c.elapsed().as_secs() < 25 {
        std::thread::sleep(Duration::from_millis(500));
        if ligou() { return true; }
        // Nos primeiros segundos ainda aparece o estado anterior.
        if c.elapsed().as_secs() >= 6 && com(|_, _, e| e == wlan_interface_state_connected || e == wlan_interface_state_disconnected).unwrap_or(true) { return ligou(); }
    }
    false
}
fn limpo(t: &str) -> String { t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;") }
fn ficha(s: &Sinal, senha: &str, sozinha: bool) -> String {
    let auth = jeito(s.jeito).filter(|_| s.segura).unwrap_or("open");
    let cifra = if auth == "open" { "none" } else if s.cifra == 2 { "TKIP" } else { "AES" };
    let (nome, hex) = (limpo(&s.nome), s.cru.iter().map(|b| format!("{b:02X}")).collect::<String>());
    let chave = if auth == "open" || auth == "OWE" { String::new() } else { format!("<sharedKey><keyType>{}</keyType><protected>false</protected><keyMaterial>{}</keyMaterial></sharedKey>", if senha.len() == 64 { "networkKey" } else { "passPhrase" }, limpo(senha)) };
    format!("<?xml version=\"1.0\"?><WLANProfile xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\"><name>{nome}</name><SSIDConfig><SSID><hex>{hex}</hex><name>{nome}</name></SSID></SSIDConfig><connectionType>ESS</connectionType><connectionMode>{}</connectionMode><MSM><security><authEncryption><authentication>{auth}</authentication><encryption>{cifra}</encryption><useOneX>false</useOneX></authEncryption>{chave}</security></MSM></WLANProfile>", if sozinha { "auto" } else { "manual" })
}

// ---- Bluetooth ----

#[derive(Clone, PartialEq, Debug)]
pub struct Pareado { pub nome: String, /** Identifica o aparelho em todo o Windows, inclusive no som. */ pub id: GUID, pub ligado: bool, pub simbolo: &'static str, pub bateria: Option<u8> }
const LIGADO: &str = "System.Devices.Aep.IsConnected"; const CAIXA: &str = "System.Devices.Aep.ContainerId"; const MAIOR: &str = "System.Devices.Aep.Bluetooth.Cod.Major"; const MENOR: &str = "System.Devices.Aep.Bluetooth.Cod.Minor";
const CAIXA_NO: &str = "System.Devices.ContainerId"; const CARGA: &str = "{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2";
fn valor(d: &DeviceInformation, nome: &str) -> Option<IPropertyValue> { d.Properties().ok()?.Lookup(&HSTRING::from(nome)).ok()?.cast().ok() }
fn numero(d: &DeviceInformation, nome: &str) -> Option<u32> { let v = valor(d, nome)?; v.GetUInt32().or_else(|_| v.GetInt32().map(|n| n as u32)).or_else(|_| v.GetUInt16().map(u32::from)).or_else(|_| v.GetUInt8().map(u32::from)).ok() }
fn lista(v: &[&str]) -> windows_collections::IIterable<HSTRING> { windows_collections::IIterable::from(v.iter().map(|t| HSTRING::from(*t)).collect::<Vec<_>>()) }
/// Pela classe que o aparelho anuncia.
fn simbolo(maior: u32, menor: u32) -> &'static str { match maior { 1 => "\u{E7F8}", 2 => "\u{E8EA}", 4 => if menor == 5 || menor == 7 { "\u{E7F5}" } else { "\u{E7F6}" }, 5 => if menor & 0x10 != 0 { "\u{E92E}" } else if menor & 0x20 != 0 { "\u{E962}" } else { "\u{E7FC}" }, _ => "\u{E702}" } }
fn cargas() -> Vec<(GUID, u8)> {
    let v = DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(&"System.Devices.DeviceInstanceId:~<\"BTH\"".into(), &lista(&[CARGA, CAIXA_NO]), DeviceInformationKind::Device).and_then(|a| a.join());
    v.into_iter().flatten().filter_map(|d| Some((valor(&d, CAIXA_NO)?.GetGuid().ok()?, numero(&d, CARGA)?.min(100) as u8))).collect()
}
/// Os ligados primeiro. Um aparelho pode aparecer duas vezes, pelos dois jeitos de se ligar.
pub fn pareados() -> Vec<Pareado> {
    let c = cargas();
    let mut v: Vec<Pareado> = vec![];
    for f in [BluetoothDevice::GetDeviceSelectorFromPairingState(true), BluetoothLEDevice::GetDeviceSelectorFromPairingState(true)].into_iter().flatten() {
        let Ok(l) = DeviceInformation::FindAllAsyncAqsFilterAndAdditionalProperties(&f, &lista(&[LIGADO, CAIXA, MAIOR, MENOR])).and_then(|a| a.join()) else { continue };
        for d in l {
            let nome = d.Name().unwrap_or_default().to_string();
            let Some(id) = valor(&d, CAIXA).and_then(|v| v.GetGuid().ok()).filter(|_| !nome.trim().is_empty()) else { continue };
            let p = Pareado { nome, id, ligado: valor(&d, LIGADO).is_some_and(|v| v.GetBoolean().unwrap_or(false)), simbolo: simbolo(numero(&d, MAIOR).unwrap_or(0), numero(&d, MENOR).unwrap_or(0)), bateria: c.iter().find(|c| c.0 == id).map(|c| c.1) };
            match v.iter_mut().find(|x| x.id == id) { Some(x) => if p.ligado && !x.ligado { *x = p; }, None => v.push(p) }
        }
    }
    v.sort_by_key(|p| (!p.ligado, p.nome.to_lowercase()));
    v
}
/// Fones, caixas e controles ligados agora. Teclado e mouse dormem e acordam o dia todo, entao ficam de fora.
pub fn ligados() -> Vec<(GUID, String, &'static str)> {
    let Ok(f) = BluetoothDevice::GetDeviceSelectorFromConnectionStatus(BluetoothConnectionStatus::Connected) else { return vec![] };
    DeviceInformation::FindAllAsyncAqsFilterAndAdditionalProperties(&f, &lista(&[CAIXA, MAIOR, MENOR])).and_then(|a| a.join()).into_iter().flatten()
        .filter_map(|d| Some((valor(&d, CAIXA)?.GetGuid().ok()?, d.Name().ok()?.to_string(), simbolo(numero(&d, MAIOR).unwrap_or(0), numero(&d, MENOR).unwrap_or(0))))).filter(|d| ["\u{E7F5}", "\u{E7F6}", "\u{E7FC}"].contains(&d.2)).collect()
}
/// O nome de um aparelho ligado agora.
pub fn com_quem() -> Option<String> {
    [BluetoothDevice::GetDeviceSelectorFromConnectionStatus(BluetoothConnectionStatus::Connected), BluetoothLEDevice::GetDeviceSelectorFromConnectionStatus(BluetoothConnectionStatus::Connected)].into_iter().flatten()
        .filter_map(|f| DeviceInformation::FindAllAsyncAqsFilter(&f).and_then(|a| a.join()).ok()).flatten().filter_map(|d| d.Name().ok()).map(|n| n.to_string()).find(|n| !n.is_empty())
}
pub fn nome_da_rede() -> Result<String> { windows::Networking::Connectivity::NetworkInformation::GetInternetConnectionProfile()?.ProfileName().map(|n| n.to_string()) }

#[cfg(test)]
mod testes {
    use super::*;
    fn s(nome: &str, forca: u32, perfil: &str, ligada: bool) -> Sinal { Sinal { nome: nome.into(), cru: nome.as_bytes().to_vec(), forca, segura: true, jeito: 7, cifra: 4, perfil: perfil.into(), ligada } }
    #[test] fn junta_as_repetidas() {
        let v = juntar(vec![s("b", 90, "", false), s("a", 40, "", false), s("a", 40, "a", true), s("", 99, "", false), s("c", 95, "c", false)]);
        assert_eq!(v.iter().map(|s| (s.nome.as_str(), s.conhecida())).collect::<Vec<_>>(), [("a", true), ("c", true), ("b", false)]);
        assert_eq!([0, 25, 74, 99].map(|f| s("x", f, "", false).barras()), [1, 2, 3, 4]);
    }
    #[test] fn a_ficha_da_rede() {
        let f = ficha(&s("Casa & Cia", 9, "", false), "se<nha\"1", true);
        assert!(f.contains("<name>Casa &amp; Cia</name>") && f.contains("<hex>436173612026204369") && f.contains("se&lt;nha&quot;1") && f.contains("WPA2PSK") && f.contains(">AES<") && f.contains(">auto<") && f.contains("passPhrase"));
        let f = ficha(&Sinal { segura: false, jeito: 1, ..s("x", 9, "", false) }, "", false);
        assert!(f.contains(">open<") && f.contains(">none<") && !f.contains("sharedKey") && f.contains(">manual<"));
        assert!(!Sinal { jeito: 6, ..s("x", 9, "", false) }.simples() && !Sinal { jeito: 10, ..s("x", 9, "", false) }.pede_senha());
    }
    /// So le.
    #[test] fn le_deste_computador() { let (a, v) = sinais(); let p = pareados(); let c = Instant::now(); let l = ligados(); println!("{} ligados em {} ms", l.len(), c.elapsed().as_millis()); println!("{:?}, {:?}, {} redes, {} pareados", radios(), a, v.len(), p.len()); assert!(a != Achou::Lendo && v.iter().filter(|s| s.ligada).count() <= 1); }
}
