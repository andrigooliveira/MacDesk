//! Abrir as fotos e os videos aqui com dois cliques. O Windows so deixa a propria pessoa escolher: registramos o app e abrimos a pagina certa.
use super::arquivos::{FOTOS, VIDEOS};
use crate::ajustes::{TESTE, largo};
use std::sync::atomic::Ordering::SeqCst;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;
use windows::core::{PCWSTR, w};

// Os nomes de sempre: a escolha que a pessoa ja fez no Windows aponta para eles.
const FOTO: &str = "ImageViewer.Image";
const VIDEO: &str = "MacView.Video";
/// Se as fotos ja abrem aqui. Na duvida, sim: melhor nao insistir.
pub fn e_o_padrao() -> bool {
    ["jpg", "png"].iter().all(|e| unsafe {
        let (mut b, mut n) = ([0u16; 260], 260);
        let r = AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_PROGID, PCWSTR(largo(&format!(".{e}")).as_ptr()), None, Some(windows::core::PWSTR(b.as_mut_ptr())), &mut n);
        r.is_ok() && crate::ajustes::de_largo(&b).eq_ignore_ascii_case(FOTO)
    })
}
fn escrever(chave: &str, nome: &str, v: &str) -> bool {
    let d = largo(v);
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(largo(chave).as_ptr()), PCWSTR(largo(nome).as_ptr()), REG_SZ.0, Some(d.as_ptr() as *const _), d.len() as u32 * 2).is_ok() }
}
/// So a pedido da pessoa, e so na conta dela.
pub fn escolher() -> bool {
    if TESTE.load(SeqCst) { return true; }
    let Ok(eu) = std::env::current_exe() else { return false };
    let (abrir, icone) = (format!("\"{}\" --ver \"%1\"", eu.display()), format!("\"{}\",3", eu.display()));
    let mut ok = true;
    for (id, nome, figura) in [(FOTO, "Arquivo de imagem", 72), (VIDEO, "Arquivo de vídeo", 23)] {
        let c = format!(r"Software\Classes\{id}");
        for (chave, valor, v) in [(c.clone(), "", nome.to_string()), (c.clone(), "FriendlyTypeName", nome.into()), (format!(r"{c}\DefaultIcon"), "", format!(r"C:\Windows\System32\imageres.dll,-{figura}")), (format!(r"{c}\Application"), "ApplicationName", "MacView".into()), (format!(r"{c}\Application"), "ApplicationIcon", icone.clone()), (format!(r"{c}\shell\open\command"), "", abrir.clone())] { ok &= escrever(&chave, valor, &v); }
    }
    let cap = r"Software\MacView\Capabilities";
    for (n, v) in [("ApplicationName", "MacView"), ("ApplicationDescription", "Visualizador leve de fotos e vídeos, com o jeito do Mac."), ("ApplicationIcon", &icone)] { ok &= escrever(cap, n, v); }
    for (e, id) in FOTOS.iter().map(|e| (e, FOTO)).chain(VIDEOS.iter().map(|e| (e, VIDEO))) {
        ok &= escrever(&format!(r"{cap}\FileAssociations"), &format!(".{e}"), id);
        escrever(&format!(r"Software\Classes\.{e}\OpenWithProgids"), id, "");
    }
    ok &= escrever(r"Software\RegisteredApplications", "MacView", cap);
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
        ShellExecuteW(None, w!("open"), w!("ms-settings:defaultapps?registeredAppUser=MacView"), None, None, windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL);
    }
    ok
}
