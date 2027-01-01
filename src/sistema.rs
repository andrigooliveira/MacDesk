//! O que as Configuracoes tem do sistema: VPN, endereco da conexao, data e hora, impressoras, cor de destaque, atualizacoes e as ferramentas classicas.
//! Nada aqui roda na linha das janelas. O que precisa de administrador passa pela pergunta do proprio Windows.
use crate::ajustes::{de_largo, largo, numero};
use crate::bar::redes::Endereco;
use std::sync::{Mutex, OnceLock};
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::*;
use windows::Win32::Graphics::Printing::*;
use windows::Win32::NetworkManagement::Rras::*;
use windows::Win32::Security::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::Time::*;
use windows::Win32::System::UpdateAgent::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BSTR, PCWSTR, PWSTR, w};

const RECUSOU: &str = "O Windows não aceitou essa mudança.";
/// Um programa do Windows, sem janela de texto. Vazio: foi aberto.
fn rodar(programa: &str, com: &str) -> String { if crate::task::acoes::executar(programa, com, false) { String::new() } else { RECUSOU.into() } }
/// Comandos como administrador, um depois do outro, e espera o fim. So recebem numeros e textos nossos.
fn como_administrador(comandos: &[String]) -> String {
    let (c, a) = (largo("cmd.exe"), largo(&format!("/d /c {}", comandos.join(" && "))));
    unsafe {
        let mut i = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI, lpVerb: w!("runas"), lpFile: PCWSTR(c.as_ptr()), lpParameters: PCWSTR(a.as_ptr()), nShow: SW_HIDE.0, ..Default::default() };
        if let Err(e) = ShellExecuteExW(&mut i) { return if e.code() == ERROR_CANCELLED.to_hresult() { "Nada mudou: faltou a sua autorização.".into() } else { RECUSOU.into() }; }
        let mut saiu = 1;
        let fim = WaitForSingleObject(i.hProcess, 30_000);
        let _ = GetExitCodeProcess(i.hProcess, &mut saiu);
        let _ = CloseHandle(i.hProcess);
        if fim == WAIT_OBJECT_0 && saiu == 0 { String::new() } else { RECUSOU.into() }
    }
}
fn texto_do_registro(raiz: HKEY, chave: &str, nome: &str) -> String {
    let (mut b, mut n) = ([0u16; 512], 1024u32);
    let r = unsafe { RegGetValueW(raiz, PCWSTR(largo(chave).as_ptr()), PCWSTR(largo(nome).as_ptr()), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n)) };
    if r.is_ok() { de_largo(&b) } else { String::new() }
}
/// Os programas abertos trocam na hora. Um travado nao segura os outros.
fn avisar_todos(o_que: PCWSTR) { unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(o_que.0 as isize), SMTO_ABORTIFHUNG, 200, None); } }

// ---- VPN ----

/// O nome e se esta ligada.
pub fn vpns() -> Vec<(String, bool)> {
    unsafe {
        let um = RASENTRYNAMEW { dwSize: size_of::<RASENTRYNAMEW>() as u32, ..Default::default() };
        let (mut v, mut n, mut q) = (vec![um; 32], (32 * size_of::<RASENTRYNAMEW>()) as u32, 0);
        if RasEnumEntriesW(PCWSTR::null(), PCWSTR::null(), Some(v.as_mut_ptr()), &mut n, &mut q) != 0 { return vec![]; }
        let uma = RASCONNW { dwSize: size_of::<RASCONNW>() as u32, ..Default::default() };
        let (mut c, mut n, mut ligadas) = (vec![uma; 16], (16 * size_of::<RASCONNW>()) as u32, 0);
        if RasEnumConnectionsW(Some(c.as_mut_ptr()), &mut n, &mut ligadas) != 0 { ligadas = 0; }
        // As estruturas sao compactadas: copia antes de olhar.
        let c: Vec<String> = c.iter().take(ligadas as usize).map(|c| { let n = c.szEntryName; de_largo(&n) }).collect();
        v.iter().take(q as usize).map(|e| { let n = e.szEntryName; let n = de_largo(&n); let sim = c.contains(&n); (n, sim) }).collect()
    }
}
/// Ligar e com a janela do Windows, que conhece o usuario guardado e pede o que faltar.
pub fn vpn(nome: &str, liga: bool) -> String {
    if nome.contains('"') { return RECUSOU.into(); }
    let r = rodar("rasphone.exe", &format!("{} \"{nome}\"", if liga { "-d" } else { "-h" }));
    std::thread::sleep(std::time::Duration::from_millis(1500));
    r
}

// ---- O endereco desta conexao ----

pub const DNS: [(&str, &[&str]); 4] = [("Automático", &[]), ("Cloudflare (1.1.1.1)", &["1.1.1.1", "1.0.0.1"]), ("Google (8.8.8.8)", &["8.8.8.8", "8.8.4.4"]), ("Quad9 (9.9.9.9)", &["9.9.9.9", "149.112.112.112"])];
/// Qual das opcoes esta em uso. None: um endereco posto a mao.
pub fn qual_dns(e: &Endereco) -> Option<usize> { if !e.dns_fixo { return Some(0); } (1..DNS.len()).find(|i| e.dns.first().is_some_and(|d| DNS[*i].1.contains(&d.as_str()))) }
fn mascara(prefixo: u8) -> String { std::net::Ipv4Addr::from(u32::MAX.checked_shl(32 - prefixo.min(32) as u32).unwrap_or(0)).to_string() }
fn de_verdade(t: &str) -> bool { t.parse::<std::net::Ipv4Addr>().is_ok() }
fn comandos_dns(i: u32, v: &[&str]) -> Vec<String> {
    if v.is_empty() { return vec![format!("netsh interface ipv4 set dnsservers name={i} source=dhcp")]; }
    v.iter().enumerate().map(|(n, d)| if n == 0 { format!("netsh interface ipv4 set dnsservers name={i} source=static address={d} validate=no") } else { format!("netsh interface ipv4 add dnsservers name={i} address={d} index={} validate=no", n + 1) }).collect()
}
/// Fixo: segura o endereco, o roteador e o DNS de agora.
fn comandos_ip(e: &Endereco, fixo: bool) -> Option<Vec<String>> {
    let i = e.indice;
    if i == 0 { return None; }
    if !fixo { let mut v = vec![format!("netsh interface ipv4 set address name={i} source=dhcp")]; v.extend(comandos_dns(i, &[])); return Some(v); }
    let dns: Vec<&str> = e.dns.iter().map(String::as_str).filter(|d| de_verdade(d)).collect();
    if !de_verdade(&e.ip) || !de_verdade(&e.roteador) || !(1..=30).contains(&e.prefixo) || dns.is_empty() { return None; }
    let mut v = vec![format!("netsh interface ipv4 set address name={i} source=static address={} mask={} gateway={}", e.ip, mascara(e.prefixo), e.roteador)];
    v.extend(comandos_dns(i, &dns));
    Some(v)
}
pub fn por_ip(e: &Endereco, fixo: bool) -> String { comandos_ip(e, fixo).map_or("Não deu para ler o endereço desta conexão.".into(), |c| como_administrador(&c)) }
pub fn por_dns(e: &Endereco, n: usize) -> String { match DNS.get(n) { Some(d) if e.indice != 0 => como_administrador(&comandos_dns(e.indice, d.1)), _ => RECUSOU.into() } }

// ---- Data e hora ----

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Hora { pub agora: String, pub data: String, /** A chave do fuso. */ pub fuso: String, pub nome: String, pub sozinha: bool, pub de_24: bool }
/// A chave, o nome com a diferenca e os minutos ate Greenwich.
static FUSOS: OnceLock<Vec<(String, String, i32)>> = OnceLock::new();
fn fusos() -> &'static [(String, String, i32)] {
    FUSOS.get_or_init(|| (0..).map_while(|i| unsafe {
        let mut f = DYNAMIC_TIME_ZONE_INFORMATION::default();
        (EnumDynamicTimeZoneInformation(i, &mut f) == 0).then(|| { let c = de_largo(&f.TimeZoneKeyName); let n = texto_do_registro(HKEY_LOCAL_MACHINE, &format!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Time Zones\{c}"), "Display"); let n = if n.is_empty() { de_largo(&f.StandardName) } else { n }; (c, n, f.Bias) })
    }).collect())
}
/// Os fusos, do mais perto do atual para o mais longe.
pub fn perto(de: &str) -> Vec<(String, String)> {
    let base = fusos().iter().find(|f| f.0 == de).map_or(0, |f| f.2);
    let mut v: Vec<_> = fusos().iter().collect();
    v.sort_by_key(|f| (f.0 != de, (f.2 - base).abs(), f.2, f.1.clone()));
    v.into_iter().map(|f| (f.0.clone(), f.1.clone())).collect()
}
/// Os minutos de "(UTC-03:00) Brasília".
pub fn horas(t: &str) -> i32 {
    let Some(r) = t.strip_prefix("(UTC").filter(|r| r.starts_with(['+', '-'])) else { return 0 };
    let n = |a, b| r.get(a..b).and_then(|x| x.parse::<i32>().ok()).unwrap_or(0);
    (n(1, 3) * 60 + n(4, 6)) * if r.starts_with('-') { -1 } else { 1 }
}
fn formatar(data: bool) -> String {
    let mut b = [0u16; 120];
    unsafe { if data { GetDateFormatEx(PCWSTR::null(), DATE_LONGDATE, None, PCWSTR::null(), Some(&mut b), PCWSTR::null()); } else { GetTimeFormatEx(PCWSTR::null(), TIME_NOSECONDS, None, PCWSTR::null(), Some(&mut b)); } }
    de_largo(&b)
}
pub fn hora() -> Hora {
    let mut f = DYNAMIC_TIME_ZONE_INFORMATION::default();
    unsafe { GetDynamicTimeZoneInformation(&mut f); }
    let fuso = de_largo(&f.TimeZoneKeyName);
    let mut b = [0u16; 40];
    unsafe { GetLocaleInfoEx(PCWSTR::null(), LOCALE_SSHORTTIME, Some(&mut b)); }
    Hora { agora: formatar(false), data: formatar(true), nome: fusos().iter().find(|x| x.0 == fuso).map_or_else(|| de_largo(&f.StandardName), |x| x.1.clone()), fuso, sozinha: texto_do_registro(HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Services\W32Time\Parameters", "Type") != "NoSync", de_24: de_largo(&b).contains('H') }
}
pub fn por_fuso(chave: &str) -> String {
    unsafe {
        let Some(f) = (0..).map_while(|i| { let mut f = DYNAMIC_TIME_ZONE_INFORMATION::default(); (EnumDynamicTimeZoneInformation(i, &mut f) == 0).then_some(f) }).find(|f| de_largo(&f.TimeZoneKeyName) == chave) else { return RECUSOU.into() };
        // Toda conta pode trocar o fuso, mas a permissao vem desligada.
        let mut t = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut t).is_err() { return RECUSOU.into(); }
        let mut p = TOKEN_PRIVILEGES { PrivilegeCount: 1, ..Default::default() };
        let ajusta = |p: &TOKEN_PRIVILEGES| { let _ = AdjustTokenPrivileges(t, false, Some(p), 0, None, None); };
        let _ = LookupPrivilegeValueW(PCWSTR::null(), SE_TIME_ZONE_NAME, &mut p.Privileges[0].Luid);
        p.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
        ajusta(&p);
        let r = SetDynamicTimeZoneInformation(&f);
        p.Privileges[0].Attributes = Default::default();
        ajusta(&p);
        let _ = CloseHandle(t);
        if r.is_err() { return RECUSOU.into(); }
        SendMessageTimeoutW(HWND_BROADCAST, WM_TIMECHANGE, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 200, None);
        String::new()
    }
}
pub fn por_24(sim: bool) -> String {
    let p = |q, v| unsafe { SetLocaleInfoW(LOCALE_USER_DEFAULT, q, v).is_ok() };
    let foi = if sim { p(LOCALE_SSHORTTIME, w!("HH:mm")) && p(LOCALE_STIMEFORMAT, w!("HH:mm:ss")) } else { p(LOCALE_SSHORTTIME, w!("h:mm tt")) && p(LOCALE_STIMEFORMAT, w!("h:mm:ss tt")) };
    avisar_todos(w!("intl"));
    if foi { String::new() } else { RECUSOU.into() }
}
pub fn hora_sozinha(sim: bool) -> String { como_administrador(&[format!(r"reg add HKLM\SYSTEM\CurrentControlSet\Services\W32Time\Parameters /v Type /t REG_SZ /d {} /f", if sim { "NTP" } else { "NoSync" }), "(w32tm /config /update || ver)".into()]) }
/// O servico costuma estar parado: comeca por ele.
pub fn acertar_hora() -> String { como_administrador(&["(net start w32time || ver)".into(), "w32tm /resync /force".into()]) }

// ---- Impressoras ----

#[derive(Clone, PartialEq, Debug)]
pub struct Impressora { pub nome: String, pub padrao: bool, pub fila: u32, pub parada: bool }
pub fn impressoras() -> Vec<Impressora> {
    unsafe {
        let mut b = [0u16; 512];
        let mut n = 512;
        let padrao = if GetDefaultPrinterW(Some(PWSTR(b.as_mut_ptr())), &mut n).as_bool() { de_largo(&b) } else { String::new() };
        let (mut cabe, mut q) = (0, 0);
        let quais = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
        let _ = EnumPrintersW(quais, PCWSTR::null(), 2, None, &mut cabe, &mut q);
        if cabe == 0 { return vec![]; }
        // Alinhado para as estruturas.
        let mut v = vec![0u64; cabe as usize / 8 + 1];
        let bytes = std::slice::from_raw_parts_mut(v.as_mut_ptr() as *mut u8, v.len() * 8);
        if EnumPrintersW(quais, PCWSTR::null(), 2, Some(bytes), &mut cabe, &mut q).is_err() { return vec![]; }
        let mut r: Vec<Impressora> = std::slice::from_raw_parts(v.as_ptr() as *const PRINTER_INFO_2W, q as usize).iter().map(|p| {
            let nome = p.pPrinterName.to_string().unwrap_or_default();
            // Sem papel, desligada ou com erro; e a que a pessoa deixou desconectada.
            Impressora { padrao: nome == padrao, fila: p.cJobs, parada: p.Status & 0x1092 != 0 || p.Attributes & 0x400 != 0, nome }
        }).filter(|p| !p.nome.is_empty()).collect();
        r.sort_by_key(|p| (!p.padrao, p.nome.to_lowercase()));
        r
    }
}
pub fn usar_impressora(n: &str) -> String { if unsafe { SetDefaultPrinterW(PCWSTR(largo(n).as_ptr())).as_bool() } { String::new() } else { RECUSOU.into() } }
pub fn fila(n: &str) -> String { if n.contains('"') { return RECUSOU.into(); } rodar("rundll32.exe", &format!("printui.dll,PrintUIEntry /o /n \"{n}\"")) }
pub fn nova_impressora() -> String { rodar("rundll32.exe", "printui.dll,PrintUIEntry /il") }
pub fn tirar_impressora(n: &str) -> String {
    unsafe {
        let (mut h, a) = (PRINTER_HANDLE::default(), PRINTER_DEFAULTSW { DesiredAccess: PRINTER_ALL_ACCESS, ..Default::default() });
        let nome = largo(n);
        if OpenPrinterW(PCWSTR(nome.as_ptr()), &mut h, Some(&a)).is_err() { return if DeletePrinterConnectionW(PCWSTR(nome.as_ptr())).as_bool() { String::new() } else { "O Windows não deixou remover esta impressora.".into() }; }
        let r = DeletePrinter(h);
        let _ = ClosePrinter(h);
        if r.is_ok() { String::new() } else { "O Windows não deixou remover esta impressora.".into() }
    }
}

// ---- Cor de destaque ----

/// 0xRRGGBB.
pub const DESTAQUES: [(&str, u32); 10] = [("Azul", 0x0078D4), ("Azul claro", 0x0099BC), ("Verde-água", 0x018574), ("Verde", 0x107C10), ("Amarelo", 0xFFB900), ("Laranja", 0xDA3B01), ("Vermelho", 0xE81123), ("Rosa", 0xE3008C), ("Roxo", 0x744DA9), ("Grafite", 0x5D5A58)];
const DWM: &str = r"Software\Microsoft\Windows\DWM"; const TONS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent";
fn trocar_ordem(c: u32) -> u32 { (c & 255) << 16 | c & 0xFF00 | c >> 16 & 255 }
pub fn destaque() -> u32 { numero(DWM, "AccentColor").map_or(DESTAQUES[0].1, |c| trocar_ordem(c & 0xFFFFFF)) }
/// Do mais claro ao mais escuro, com a cor no meio, e uma sobra que o Windows guarda no fim.
fn tons(c: u32) -> [u8; 32] {
    let p = [c >> 16 & 255, c >> 8 & 255, c & 255].map(|x| x as f32);
    let mut r = [0u8; 32];
    for (i, f) in [0.6f32, 0.4, 0.2, 0.0, -0.2, -0.4, -0.6, 0.0].into_iter().enumerate() {
        for k in 0..3 { r[i * 4 + k] = if f >= 0.0 { p[k] + (255.0 - p[k]) * f } else { p[k] * (1.0 + f) }.round() as u8; }
        r[i * 4 + 3] = 0xFF;
    }
    r[31] = 0;
    r
}
pub fn por_destaque(c: u32) -> String {
    let por = |chave: &str, nome: &str, tipo: REG_VALUE_TYPE, v: &[u8]| unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(largo(chave).as_ptr()), PCWSTR(largo(nome).as_ptr()), tipo.0, Some(v.as_ptr() as *const _), v.len() as u32).is_ok() };
    let n = |chave: &str, nome: &str, v: u32| por(chave, nome, REG_DWORD, &v.to_le_bytes());
    let t = tons(c);
    let escuro = u32::from_le_bytes([t[16], t[17], t[18], 0xFF]);
    let abgr = 0xFF000000 | trocar_ordem(c);
    let foi = n(DWM, "AccentColor", abgr) && n(DWM, "ColorizationColor", 0xC4000000 | c) && n(DWM, "ColorizationAfterglow", 0xC4000000 | c) && n(TONS, "AccentColorMenu", abgr) && n(TONS, "StartColorMenu", escuro) && por(TONS, "AccentPalette", REG_BINARY, &t) && n(r"Control Panel\Desktop", "AutoColorization", 0);
    avisar_todos(w!("ImmersiveColorSet"));
    if foi { String::new() } else { RECUSOU.into() }
}

// ---- Atualizacoes ----

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Atualizacoes { pub procurando: bool, /** None: ainda nao se procurou. */ pub lista: Option<Vec<String>>, pub reiniciar: bool }
static ACHADAS: Mutex<Atualizacoes> = Mutex::new(Atualizacoes { procurando: false, lista: None, reiniciar: false });
pub fn atualizacoes() -> Atualizacoes {
    let pede = unsafe { let mut k = HKEY::default(); let r = RegOpenKeyExW(HKEY_LOCAL_MACHINE, w!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired"), None, KEY_READ, &mut k).is_ok(); if r { let _ = RegCloseKey(k); } r };
    Atualizacoes { reiniciar: pede, ..ACHADAS.lock().unwrap().clone() }
}
/// So pergunta ao Windows o que falta: nao baixa nem instala nada. Pode levar um minuto.
pub fn procurar_atualizacoes() -> String {
    if std::mem::replace(&mut ACHADAS.lock().unwrap().procurando, true) { return String::new(); }
    let r = (|| -> windows::core::Result<Vec<String>> { unsafe {
        let s: IUpdateSession = CoCreateInstance(&UpdateSession, None, CLSCTX_INPROC_SERVER)?;
        let v = s.CreateUpdateSearcher()?.Search(&BSTR::from("IsInstalled=0 and IsHidden=0"))?.Updates()?;
        (0..v.Count()?).map(|i| Ok(v.get_Item(i)?.Title()?.to_string())).collect()
    } })();
    let mut a = ACHADAS.lock().unwrap();
    a.procurando = false;
    match r { Ok(v) => { a.lista = Some(v); String::new() } Err(_) => "O Windows Update não respondeu. Confira a internet.".into() }
}

// ---- As ferramentas classicas ----

/// As do Painel de Controle que abrem sem o Explorer. As pastas dele, que sao do Explorer, ja tem pagina nossa.
pub const CLASSICAS: [(&str, &str, &str); 13] = [
    ("Propriedades do sistema", "rundll32.exe", "shell32.dll,Control_RunDLL sysdm.cpl"), ("Som, com todos os detalhes", "rundll32.exe", "shell32.dll,Control_RunDLL mmsys.cpl"), ("Mouse e ponteiros", "rundll32.exe", "shell32.dll,Control_RunDLL main.cpl"),
    ("Formatos de data, hora e números", "rundll32.exe", "shell32.dll,Control_RunDLL intl.cpl"), ("Opções da Internet", "rundll32.exe", "shell32.dll,Control_RunDLL inetcpl.cpl"), ("Controles de jogo", "rundll32.exe", "shell32.dll,Control_RunDLL joy.cpl"),
    ("Firewall avançado", "wf.msc", ""), ("Dispositivos", "devmgmt.msc", ""), ("Contas deste computador", "netplwiz.exe", ""), ("Senhas guardadas", "rundll32.exe", "keymgr.dll,KRShowKeyMgr"), ("Recursos do Windows", "OptionalFeatures.exe", ""), ("Restauração do sistema", "rstrui.exe", ""), ("Limpeza de disco", "cleanmgr.exe", ""),
];
pub fn classica(n: usize) -> String { CLASSICAS.get(n).map_or(RECUSOU.into(), |c| rodar(c.1, c.2)) }
/// Um pedido para abrir o Painel de Controle inteiro. Com um item escolhido, segue para o Windows.
pub fn e_o_painel(c: &str) -> bool {
    let c = c.trim().trim_matches('"').to_ascii_lowercase();
    let c = c.strip_prefix("shell:").unwrap_or(&c);
    ["control", "control.exe", "controlpanelfolder", "::{26ee0668-a00a-44d7-9371-beb064c98683}", "::{21ec2020-3aea-1069-a2dd-08002b30309d}", "::{5399e694-6ce5-4d6c-8fce-1d8870fdcba0}"].contains(&c)
}

// ---- Bibliotecas ----

fn pasta_conhecida(t: &str) -> Option<String> {
    let id = windows::core::GUID::try_from(t.strip_prefix("knownfolder:")?.trim_matches(['{', '}'])).ok()?;
    unsafe { let p = SHGetKnownFolderPath(&id, KF_FLAG_DEFAULT, None).ok()?; let t = p.to_string().ok(); CoTaskMemFree(Some(p.0 as *const _)); t }
}
/// As pastas de uma biblioteca, com a de guardar na frente.
fn pastas_de(xml: &str) -> Vec<String> {
    let mut v: Vec<(bool, String)> = xml.split("<searchConnectorDescription").skip(1).filter_map(|p| {
        let url = p.split_once("<url>")?.1.split_once("</url>")?.0.replace("&amp;", "&");
        Some((!p.contains("<isDefaultSaveLocation>true"), if url.starts_with("knownfolder:") { pasta_conhecida(&url)? } else { url }))
    }).collect();
    v.sort_by_key(|p| p.0);
    v.into_iter().map(|p| p.1).collect()
}
/// A pasta que uma biblioteca quer dizer; o conjunto delas e uma pasta comum.
pub fn biblioteca(c: &str) -> Option<String> {
    let b = c.to_ascii_lowercase();
    if ["shell:libraries", "shell:::{031e4825-7b94-4dc3-b131-e946b44c8dd5}", "::{031e4825-7b94-4dc3-b131-e946b44c8dd5}"].contains(&b.as_str()) { return Some(format!(r"{}\Microsoft\Windows\Libraries", std::env::var("APPDATA").ok()?)); }
    if !b.ends_with(".library-ms") { return None; }
    let c = if b.starts_with("shell:") { format!(r"{}\Microsoft\Windows\Libraries\{}", std::env::var("APPDATA").ok()?, c.rsplit(['\\', ':']).next()?) } else { c.to_string() };
    pastas_de(&std::fs::read_to_string(c).ok()?).into_iter().find(|p| std::path::Path::new(p).is_dir())
}

#[cfg(test)]
mod testes {
    use super::*;
    fn e() -> Endereco { Endereco { indice: 7, prefixo: 24, ip: "10.0.0.5".into(), roteador: "10.0.0.1".into(), dns: vec!["fe80::1".into(), "10.0.0.1".into()], ..Default::default() } }
    #[test] fn endereco_fixo_e_automatico() {
        let v = comandos_ip(&e(), true).unwrap();
        assert_eq!(v, ["netsh interface ipv4 set address name=7 source=static address=10.0.0.5 mask=255.255.255.0 gateway=10.0.0.1", "netsh interface ipv4 set dnsservers name=7 source=static address=10.0.0.1 validate=no"]);
        assert!(comandos_ip(&e(), false).unwrap().iter().all(|c| c.ends_with("source=dhcp")));
        // Nada que nao seja um endereco chega a um comando.
        assert!(comandos_ip(&Endereco { ip: "1 & calc".into(), ..e() }, true).is_none() && comandos_ip(&Endereco { roteador: "fe80::1".into(), ..e() }, true).is_none() && comandos_ip(&Endereco { indice: 0, ..e() }, false).is_none());
        assert_eq!([0, 8, 20, 32].map(mascara), ["0.0.0.0", "255.0.0.0", "255.255.240.0", "255.255.255.255"]);
        assert_eq!((qual_dns(&e()), qual_dns(&Endereco { dns_fixo: true, ..e() }), qual_dns(&Endereco { dns_fixo: true, dns: vec!["8.8.4.4".into()], ..e() })), (Some(0), None, Some(2)));
    }
    #[test] fn os_fusos_vem_de_perto() {
        let v = perto("E. South America Standard Time");
        assert!(v.len() > 100 && v[0].0 == "E. South America Standard Time" && v[..8].iter().any(|f| f.0 == "Argentina Standard Time"));
        let h = hora(); assert!(!h.agora.is_empty() && !h.data.is_empty() && !h.nome.is_empty());
    }
    #[test] fn a_hora_de_cada_fuso() { assert_eq!(["(UTC-03:30) X", "(UTC) Y", "(UTC+05:45) Z", "W"].map(horas), [-210, 0, 345, 0]); }
    #[test] fn le_sem_mudar() { let (v, p) = (vpns(), impressoras()); assert!(p.iter().filter(|p| p.padrao).count() <= 1); println!("vpn {} impressoras {} reiniciar {}", v.len(), p.len(), atualizacoes().reiniciar); }
    #[test] fn tons_do_destaque() {
        let t = tons(0x0078D4);
        assert_eq!((&t[12..16], &t[28..]), (&[0, 0x78, 0xD4, 0xFF][..], &[0, 0x78, 0xD4, 0][..]));
        assert!((0..6).all(|i| t[i * 4 + 1] > t[i * 4 + 5]) && trocar_ordem(0x0078D4) == 0xD47800);
    }
    #[test] fn painel_e_bibliotecas() {
        assert!(e_o_painel("control") && e_o_painel("Control.exe ") && e_o_painel("shell:ControlPanelFolder") && !e_o_painel("control mouse") && !e_o_painel("controlar"));
        let x = "<a><searchConnectorDescription><simpleLocation><url>C:\\Um &amp; dois</url></simpleLocation></searchConnectorDescription><searchConnectorDescription publisher=\"x\"><isDefaultSaveLocation>true</isDefaultSaveLocation><simpleLocation><url>knownfolder:{F38BF404-1D43-42F2-9305-67DE0B28FC23}</url></simpleLocation></searchConnectorDescription></a>";
        let v = pastas_de(x);
        assert!(v.len() == 2 && v[0].eq_ignore_ascii_case(&std::env::var("SystemRoot").unwrap()) && v[1] == "C:\\Um & dois");
        assert!(biblioteca("shell:Libraries").is_some() && biblioteca("C:\\x.txt").is_none());
    }
}
