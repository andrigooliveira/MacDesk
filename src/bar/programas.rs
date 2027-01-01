//! As janelas dos programas: quais contam, de quem sao, e como abrir, trazer e minimizar.
use crate::ajustes::de_largo;
use crate::files::alheias::{classe, h, programa_inteiro};
use crate::snap::tomada::{cruzar, larg, alt};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::PropertiesSystem::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{GUID, HSTRING, PWSTR};

pub const INICIAR: &str = "macbar:start"; pub const LIXEIRA: &str = "macbar:trash";
pub fn explorer() -> String { format!("{}\\explorer.exe", std::env::var("SystemRoot").unwrap_or("C:\\Windows".into())) }
pub fn e_explorer(c: &str) -> bool { c.eq_ignore_ascii_case(&explorer()) }

/// Conta rapida, que ja descarta dicas, menus e janelas de apoio.
pub fn pode_ser(n: isize) -> bool {
    unsafe {
        if !IsWindowVisible(h(n)).as_bool() || GetWindowLongPtrW(h(n), GWL_STYLE) as u32 & WS_CHILD.0 != 0 { return false; }
        let e = GetWindowLongPtrW(h(n), GWL_EXSTYLE) as u32;
        e & WS_EX_APPWINDOW.0 != 0 || e & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) == 0 && GetWindow(h(n), GW_OWNER).unwrap_or_default().is_invalid()
    }
}
pub fn coberta(n: isize) -> bool { let mut c = 0u32; unsafe { DwmGetWindowAttribute(h(n), DWMWA_CLOAKED, &mut c as *mut _ as *mut _, 4).is_ok() && c != 0 && !super::genio::esconde(n) } }
/// A mesma regra da barra do Windows.
pub fn e_programa(n: isize) -> bool { pode_ser(n) && !coberta(n) && classe(n) != "Windows.UI.Core.CoreWindow" && unsafe { GetWindowTextLengthW(h(n)) > 0 } }
/// Da frente para tras.
pub fn abertas() -> Vec<isize> { crate::files::alheias::de_cima().into_iter().filter(|n| e_programa(*n)).collect() }
pub fn titulo(n: isize) -> String { let mut b = [0u16; 256]; unsafe { GetWindowTextW(h(n), &mut b); } de_largo(&b) }
pub fn minimizada(n: isize) -> bool { unsafe { IsIconic(h(n)).as_bool() } }
/// O que se ve dela, sem a borda invisivel de redimensionar.
pub fn quadro(n: isize) -> RECT { let mut r = RECT::default(); unsafe { if DwmGetWindowAttribute(h(n), DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as *mut _, 16).is_err() { let _ = GetWindowRect(h(n), &mut r); } } r }
pub fn encosta(a: RECT, b: RECT) -> bool { let c = cruzar(a, b); larg(c) > 0 && alt(c) > 0 }
/// Um video ou um jogo cobre este monitor inteiro.
pub fn tela_cheia(m: RECT, abertas: &[isize]) -> bool {
    let cobre = |n: isize| { let q = quadro(n); q.left <= m.left && q.top <= m.top && q.right >= m.right && q.bottom >= m.bottom && unsafe { GetWindowLongPtrW(h(n), GWL_STYLE) as u32 & WS_CAPTION.0 != WS_CAPTION.0 } };
    let (x, y) = ((m.left + m.right) / 2, (m.top + m.bottom) / 2);
    let f = unsafe { GetForegroundWindow().0 as isize };
    (abertas.contains(&f) && cobre(f)) || abertas.iter().find(|n| !minimizada(**n) && crate::snap::tomada::tem(quadro(**n), x, y)).is_some_and(|n| cobre(*n))
}

// ---- De quem e uma janela ----

/// Tira a pasta de versao do Squirrel: Figma\app-1.2\Figma.exe vira Figma\Figma.exe.
pub fn normal(exe: &str) -> String {
    let p: Vec<&str> = exe.split('\\').collect();
    if p.len() > 2 && p[p.len() - 2].strip_prefix("app-").is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit())) { let mut p = p; p.remove(p.len() - 2); return p.join("\\"); }
    exe.into()
}
/// O executavel que existe de fato, ou o endereco do programa da loja.
pub fn arquivo(chave: &str) -> String {
    if !chave.contains(":\\") { return format!("shell:AppsFolder\\{chave}"); }
    let p = Path::new(chave);
    if p.exists() { return chave.into(); }
    let (Some(d), Some(n)) = (p.parent(), p.file_name()) else { return chave.into() };
    std::fs::read_dir(d).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("app-")).map(|e| e.path().join(n)).filter(|f| f.is_file()).max_by_key(|f| f.metadata().and_then(|m| m.modified()).ok()).map_or(chave.into(), |f| f.display().to_string())
}
/// Troca o Update.exe do Squirrel pelo programa que ele abre.
pub fn desembrulhar(alvo: &str, args: &str) -> String {
    let dele = args.split_once("--processStart").map(|(_, r)| r.trim_start_matches([' ', '=', '"'])).and_then(|r| { let f = r.to_lowercase().find(".exe")?; Some(r[..f + 4].to_string()) }).filter(|n| !n.contains(['"', ' ']));
    match (dele, Path::new(alvo).parent()) { (Some(n), Some(d)) => normal(&d.join(n).display().to_string()), _ => normal(alvo) }
}
fn do_cofre(s: &IPropertyStore, k: &PROPERTYKEY) -> String { unsafe { s.GetValue(k).ok().and_then(|v| PropVariantToStringAlloc(&v).ok()).map_or(String::new(), |p: PWSTR| { let t = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as *const _)); t }) } }
fn chave_de(g: u128, p: u32) -> PROPERTYKEY { PROPERTYKEY { fmtid: GUID::from_u128(g), pid: p } }
pub fn identidade(n: isize) -> String { unsafe { SHGetPropertyStoreForWindow::<IPropertyStore>(h(n)).map_or(String::new(), |s| do_cofre(&s, &chave_de(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3, 5))) } }
/// Para onde aponta um item da lista de programas do Windows, e com quais argumentos.
pub fn ligacao(caminho: &str) -> (String, String) {
    let k = chave_de;
    unsafe { SHGetPropertyStoreFromParsingName::<_, _, IPropertyStore>(&HSTRING::from(caminho), None, GPS_DEFAULT).map_or(Default::default(), |s| (do_cofre(&s, &k(0xB9B4B3FC_2B51_4A42_B5D8_324146AFCF25, 2)), do_cofre(&s, &k(0x436F2667_14E2_4FEB_B30A_146C53B5B674, 100)))) }
}
fn da_loja(n: isize) -> String {
    unsafe {
        let mut p = 0;
        GetWindowThreadProcessId(h(n), Some(&mut p));
        let Ok(q) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, p) else { return String::new() };
        let (mut b, mut t) = ([0u16; 256], 256);
        let r = GetApplicationUserModelId(q, &mut t, Some(PWSTR(b.as_mut_ptr())));
        let _ = CloseHandle(q);
        if r == ERROR_SUCCESS { de_largo(&b) } else { String::new() }
    }
}
/// O caminho do .exe ou o identificador da loja.
pub fn chave(n: isize) -> String {
    let exe = programa_inteiro(n).unwrap_or_default();
    let b = exe.to_lowercase();
    let eu = std::env::current_exe().is_ok_and(|e| e.display().to_string().eq_ignore_ascii_case(&exe));
    // As nossas janelas moram todas no mesmo programa: vale o modulo.
    if eu { let c = classe(n); return if c.starts_with("MacFiles") { explorer() } else { format!("macdesk:{}", c.split('.').next().unwrap_or("MacDesk")) }; }
    let id = identidade(n);
    if id.contains("_crx_") || b.ends_with("\\applicationframehost.exe") { return id; }
    // So vale para quem mora em WindowsApps: um processo filho herda o identificador de quem o abriu.
    if b.contains("\\windowsapps\\") { let l = da_loja(n); if !l.is_empty() { return l; } }
    if b.ends_with("\\macfiles.exe") { return explorer(); }
    normal(&exe)
}
thread_local! { static SABIDAS: RefCell<HashMap<isize, (String, Instant)>> = RefCell::default(); }
/// Descobrir abre o processo: vale por alguns segundos, porque um programa pode se identificar depois de abrir.
pub fn chave_guardada(n: isize) -> String {
    if let Some(c) = SABIDAS.with_borrow(|s| s.get(&n).filter(|c| c.1.elapsed().as_secs() < 5).map(|c| c.0.clone())) { return c; }
    let c = chave(n);
    SABIDAS.with_borrow_mut(|s| s.insert(n, (c.clone(), Instant::now())));
    c
}
pub fn so_vivas(v: &[isize]) { SABIDAS.with_borrow_mut(|s| s.retain(|n, _| v.contains(n))); }
pub fn nome(chave: &str) -> String {
    if let Some(m) = chave.strip_prefix("macdesk:") { return m.into(); }
    if e_explorer(chave) { return "MacFiles".into(); }
    if !chave.contains(":\\") { return crate::casco::nome_de(&format!("shell:AppsFolder\\{chave}")).unwrap_or(chave.into()); }
    if Path::new(chave).is_dir() { return crate::casco::nome_de(chave).unwrap_or_else(|| crate::obra::nome(chave)); }
    let d = crate::task::icones::versao(&arquivo(chave)).0;
    if d.trim().is_empty() { Path::new(chave).file_stem().map_or(chave.into(), |n| n.to_string_lossy().into()) } else { d.trim().into() }
}

// ---- O que se faz com elas ----

/// O ultimo pedido para cada janela: o Windows so o cumpre um instante depois.
static PEDIDOS: std::sync::Mutex<Vec<(isize, bool, std::time::Instant)>> = std::sync::Mutex::new(Vec::new());
fn pedir(n: isize, sai: bool) { let mut p = PEDIDOS.lock().unwrap(); p.retain(|p| p.0 != n && p.2.elapsed().as_millis() < 2000); p.push((n, sai, std::time::Instant::now())); }
/// Minimizada, ou a caminho disso.
pub fn fora(n: isize) -> bool { PEDIDOS.lock().unwrap().iter().find(|p| p.0 == n && p.2.elapsed().as_millis() < 700).map_or_else(|| minimizada(n), |p| p.1) }
/// Se um programa ignorou o pedido, ou roda como administrador, pede pelo caminho do Alt+Tab do Windows.
fn insistir(n: isize) {
    crate::casco::em_outra_linha(move || {
        std::thread::sleep(std::time::Duration::from_millis(1100));
        if minimizada(n) && PEDIDOS.lock().unwrap().iter().any(|p| p.0 == n && !p.1) { unsafe { SwitchToThisWindow(h(n), true); } }
    });
}
pub fn trazer(n: isize) { let era = fora(n); pedir(n, false); if era { insistir(n); } unsafe { if era { if super::genio::subir(n) { return; } super::genio::antes_de_voltar(n); let _ = ShowWindowAsync(h(n), SW_RESTORE); } } crate::files::alheias::na_frente(n); }
pub fn minimizar(n: isize) { pedir(n, true); if super::genio::minimizar(n) { return; } unsafe { let _ = ShowWindowAsync(h(n), SW_MINIMIZE); } }
pub fn encerrar(n: isize) { unsafe { let _ = PostMessageW(Some(h(n)), WM_CLOSE, WPARAM(0), LPARAM(0)); } }
/// Pelo Explorer, para o programa nao virar filho deste. Com ele fechado, isso o traria de volta: abre direto.
pub fn abrir(chave: &str) {
    if super::areas::ir_ate(chave) { return; }
    if crate::sozinho::so() && let Some(n) = super::genio::presa(chave) { return super::genio::resgatar(n, true); }
    if e_explorer(chave) || Path::new(chave).is_dir() { return crate::casa::pasta(if e_explorer(chave) { "" } else { chave }); }
    if let Some(m) = chave.strip_prefix("macdesk:") { return crate::casa::mostrar_modulo(m); }
    if chave == LIXEIRA { return crate::casco::abrir("shell:RecycleBinFolder"); }
    let p = Path::new(chave);
    let troca = p.parent().map(|d| d.join("Update.exe")).filter(|u| chave.contains(":\\") && !p.is_file() && u.is_file());
    if troca.is_some() || !crate::sozinho::so() { crate::files::alheias::esperar_nova(); }
    let _ = match troca { Some(u) => std::process::Command::new(u).arg("--processStart").arg(p.file_name().unwrap_or_default()).spawn(), None if crate::sozinho::so() => return crate::casco::abrir(&if chave.contains(":\\") { chave.into() } else { format!("shell:AppsFolder\\{chave}") }), None => std::process::Command::new(explorer()).raw(&if chave.contains(":\\") { chave.into() } else { format!("shell:AppsFolder\\{chave}") }).spawn() };
}
trait Cru { fn raw(&mut self, a: &str) -> &mut Self; }
impl Cru for std::process::Command { fn raw(&mut self, a: &str) -> &mut Self { std::os::windows::process::CommandExt::raw_arg(self, format!("\"{a}\"")) } }

/// O numero so vale ao lado do nome do programa: "(2) contrato.docx - Word" e um arquivo.
pub fn novidades(titulo: &str, programa: &str) -> u32 {
    let numero = |t: &str| t.strip_suffix('+').unwrap_or(t).parse::<u32>().ok().filter(|n| *n < 10000);
    let (n, resto, frente) = match titulo.strip_prefix('(').and_then(|t| t.split_once(") ")) { Some((n, r)) => (numero(n), r.trim(), true), None => match titulo.strip_suffix(')').and_then(|t| t.rsplit_once(" (")) { Some((r, n)) => (numero(n), r.trim(), false), None => return 0 } };
    let (r, p) = (resto.to_lowercase(), programa.to_lowercase());
    let dele = !p.is_empty() && if frente { r.starts_with(&p) || r.ends_with(&p) } else { r == p };
    let arquivo = r.split(|c: char| !(c.is_alphanumeric() || c == '.' || c == '_')).any(|w| w.rsplit_once('.').is_some_and(|(a, b)| !a.is_empty() && (2..=5).contains(&b.len())));
    if dele && !arquivo { n.unwrap_or(0) } else { 0 }
}
pub fn navegador(chave: &str) -> bool { let n = crate::obra::nome(chave).to_lowercase(); ["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "vivaldi.exe", "explorer.exe"].contains(&n.as_str()) }

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn o_mesmo_programa() {
        assert_eq!(normal("C:\\u\\Figma\\app-126.1.2\\Figma.exe"), "C:\\u\\Figma\\Figma.exe");
        assert_eq!(normal("C:\\u\\app-data\\x.exe"), "C:\\u\\app-data\\x.exe");
        assert_eq!(desembrulhar("C:\\u\\Discord\\Update.exe", "--processStart Discord.exe"), "C:\\u\\Discord\\Discord.exe");
        assert_eq!(desembrulhar("C:\\u\\a.exe", ""), "C:\\u\\a.exe");
        assert_eq!(nome(&explorer()), "MacFiles");
    }
    #[test] fn o_numero_do_titulo() {
        assert_eq!(novidades("(3) Discord", "Discord"), 3);
        assert_eq!(novidades("WhatsApp (12)", "WhatsApp"), 12);
        assert_eq!(novidades("(2) contrato.docx - Word", "Word"), 0);
        assert_eq!(novidades("Projeto (2)", "Figma"), 0);
    }
}
