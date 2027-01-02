//! O que vai na barra lateral. O que depende de disco ou do Windows e lido fora da linha da janela.
use crate::idioma::{tr, trf};
use super::figuras::Foto;
use super::pasta::{self, COMPUTADOR, Item, tamanho};
use super::{ajustes, icones};
use crate::ajustes::{de_largo, largo};
use crate::casco;
use std::path::Path;
use std::sync::Arc;
use windows::Win32::Storage::FileSystem::WIN32_FIND_DATAW;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, PSGetPropertyKeyFromName};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::UI::Shell::*;
use windows::core::{HSTRING, Interface, PWSTR, w};

#[derive(Clone, Default)]
pub struct Lugar { pub nome: String, pub caminho: String, pub icone: &'static str, /** Quanto do disco esta cheio, de 0 a 1. */ pub cheio: Option<f32>, pub dica: String, /** So arquivos tem imagem propria. */ pub foto: Option<Arc<Foto>>, pub arquivo: bool }
fn lugar(nome: &str, caminho: String, icone: &'static str) -> Lugar { Lugar { nome: nome.into(), caminho, icone, ..Default::default() } }
fn conhecidos(v: &[(&'static windows::core::GUID, &'static str, &'static str)]) -> Vec<Lugar> { v.iter().filter_map(|(id, nome, icone)| casco::pasta_conhecida(id).filter(|c| Path::new(c).is_dir()).map(|c| lugar(tr(nome), c, icone))).collect() }
pub fn topo() -> Vec<Lugar> { conhecidos(&[(&FOLDERID_Desktop, "Área de Trabalho", icones::MESA), (&FOLDERID_Downloads, "Downloads", icones::BAIXAR)]) }
pub fn galeria() -> Vec<Lugar> { conhecidos(&[(&FOLDERID_Documents, "Documentos", icones::DOCUMENTO), (&FOLDERID_Pictures, "Imagens", icones::FOTO), (&FOLDERID_Videos, "Vídeos", icones::FILME), (&FOLDERID_Music, "Música", icones::MUSICA)]) }
pub fn computador() -> Lugar { lugar(tr("Este computador"), COMPUTADOR.into(), icones::COMPUTADOR) }
pub fn do_disco(d: &Item) -> Lugar { Lugar { cheio: Some(d.cheio() as f32), dica: trf("{0} livres de {1}", &[&tamanho(d.livre), &tamanho(d.tamanho)]), ..lugar(&d.nome, d.caminho.clone(), icones::DISCO) } }
pub fn discos() -> Vec<Lugar> { pasta::discos().iter().map(do_disco).collect() }
pub fn da_pasta(c: &str) -> Lugar { lugar(&super::guia::titulo(c), c.into(), if c.len() <= 3 { icones::DISCO } else { icones::PASTA }) }
/// As fixadas. Na primeira vez, comeca com o que ja estava no Acesso rapido do Windows.
pub fn fixados() -> Vec<Lugar> {
    let v = ajustes::fixados().unwrap_or_else(|| { let v = acesso_rapido().unwrap_or_default(); ajustes::por_fixados(&v); v });
    v.iter().map(|c| da_pasta(c)).collect()
}
fn acesso_rapido() -> Option<Vec<String>> {
    let casa: Vec<String> = topo().into_iter().chain(galeria()).map(|l| l.caminho.to_lowercase()).collect();
    unsafe {
        let e: IEnumShellItems = casco::item("shell:::{679f85cb-0220-4080-b29b-5540cc05aab6}").ok()?.BindToHandler(None, &BHID_EnumItems).ok()?;
        let mut k = PROPERTYKEY::default();
        PSGetPropertyKeyFromName(w!("System.Home.IsPinned"), &mut k).ok()?;
        let mut v = vec![];
        loop {
            let (mut i, mut n) = ([None], 0);
            if e.Next(&mut i, Some(&mut n)).is_err() || n == 0 { break; }
            let Some(i) = i[0].take() else { break };
            let i: IShellItem = i;
            let preso = i.cast::<IShellItem2>().and_then(|i| i.GetBool(&k)).is_ok_and(|b| b.as_bool());
            let Ok(p) = i.GetDisplayName(SIGDN_FILESYSPATH) else { continue };
            let c = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as *const _));
            if preso && Path::new(&c).is_dir() && !casa.contains(&c.to_lowercase()) { v.push(c); }
        }
        let _ = std::marker::PhantomData::<IPropertyStore>;
        Some(v)
    }
}
fn alvo(atalho: &Path) -> Option<String> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(atalho), STGM_READ).ok()?;
        let mut b = [0u16; 1024];
        l.GetPath(&mut b, std::ptr::null_mut::<WIN32_FIND_DATAW>(), 0).ok()?;
        Some(de_largo(&b)).filter(|c| !c.is_empty())
    }
}
/// Os ultimos arquivos e pastas abertos, da lista do proprio Windows. Nada da rede: um servidor desligado prenderia tudo.
pub fn recentes() -> Vec<Lugar> {
    if !ajustes::sim("Recents") { return vec![]; }
    let Some(p) = casco::pasta_conhecida(&FOLDERID_Recent) else { return vec![] };
    let mut v: Vec<_> = std::fs::read_dir(p).into_iter().flatten().flatten().filter(|a| a.path().extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"))).filter_map(|a| Some((a.metadata().ok()?.modified().ok()?, a.path()))).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    let mut r: Vec<Lugar> = vec![];
    for (_, a) in v.into_iter().take(40) {
        let Some(c) = alvo(&a) else { continue };
        if c.len() < 4 || c.as_bytes()[1] != b':' || r.iter().any(|l| l.caminho.eq_ignore_ascii_case(&c)) { continue; }
        let Ok(m) = std::fs::metadata(&c) else { continue };
        let nome = c.rsplit('\\').next().unwrap_or(&c).to_string();
        let foto = if m.is_dir() { None } else { casco::so_icone(&c, 32).map(|(w, h, pontos)| Arc::new(Foto { w, h, pontos, retrato: false })) };
        r.push(Lugar { dica: c.clone(), foto, arquivo: !m.is_dir(), ..lugar(&nome, c, if m.is_dir() { icones::PASTA } else { icones::DOCUMENTO }) });
        if r.len() == 6 { break; }
    }
    r
}
/// So as pastas, pela mesma lista e sem buscar figuras.
pub fn pastas_recentes() -> Vec<Lugar> {
    if !ajustes::sim("Recents") { return vec![]; }
    let Some(p) = casco::pasta_conhecida(&FOLDERID_Recent) else { return vec![] };
    let mut v: Vec<_> = std::fs::read_dir(p).into_iter().flatten().flatten().filter(|a| a.path().extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"))).filter_map(|a| Some((a.metadata().ok()?.modified().ok()?, a.path()))).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    let mut r: Vec<Lugar> = vec![];
    for (_, a) in v.into_iter().take(60) {
        let Some(c) = alvo(&a) else { continue };
        if c.len() < 4 || c.as_bytes()[1] != b':' || r.iter().any(|l| l.caminho.eq_ignore_ascii_case(&c)) || !Path::new(&c).is_dir() { continue; }
        r.push(da_pasta(&c));
        if r.len() == 8 { break; }
    }
    r
}
pub fn usado(c: &str) { let t = largo(c); unsafe { SHAddToRecentDocs(SHARD_PATHW.0 as u32, Some(t.as_ptr() as *const _)); } }
fn texto(chave: &str, nome: &str) -> Option<String> { let (mut b, mut n) = ([0u16; 1024], 2048u32); unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(chave), &HSTRING::from(nome), RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n)).is_ok().then(|| de_largo(&b)) } }
/// Nuvens que se registram ao lado de "Este computador": Dropbox, OneDrive e outras.
pub fn nuvens() -> Vec<Lugar> {
    let mut v: Vec<Lugar> = vec![];
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Desktop\NameSpace"), None, KEY_READ, &mut k).is_err() { return v; }
        for i in 0.. {
            let (mut b, mut n) = ([0u16; 256], 256);
            if RegEnumKeyExW(k, i, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None).is_err() { break; }
            let raiz = format!(r"Software\Classes\CLSID\{}", de_largo(&b));
            let Some(c) = texto(&format!(r"{raiz}\Instance\InitPropertyBag"), "TargetFolderPath") else { continue };
            if !Path::new(&c).is_dir() || v.iter().any(|l| l.caminho == c) { continue; }
            let nome = texto(&raiz, "").filter(|n| !n.is_empty()).unwrap_or_else(|| c.rsplit('\\').next().unwrap_or("").into());
            v.push(lugar(&nome, c, icones::NUVEM));
        }
        let _ = RegCloseKey(k);
    }
    v
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn acha_os_lugares() {
        assert!(topo().iter().any(|l| l.nome == "Área de Trabalho"));
        assert!(discos().iter().any(|l| l.caminho == "C:\\" && l.cheio.is_some() && l.dica.contains("livres de")));
        assert_eq!((da_pasta("C:\\").icone == icones::DISCO, da_pasta("C:\\Windows").nome.as_str()), (true, "Windows"));
        for l in nuvens() { assert!(Path::new(&l.caminho).is_dir()); }
    }
}
