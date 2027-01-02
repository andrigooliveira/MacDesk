//! A janela de Propriedades, no nosso desenho. Ler um arquivo pode demorar (rede, pasta enorme): tudo vem de outra linha e a janela se completa aos poucos.
use crate::idioma::{tr, trf};
use crate::ajustes::{TESTE, de_largo, largo, tema_claro};
use crate::casco;
use crate::itens::LIXEIRA;
use crate::menu::{HALO, entregar_desenho, moldura};
use crate::tela::*;
use std::os::windows::fs::MetadataExt;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Security::Authorization::*;
use windows::Win32::Security::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Time::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::PropertiesSystem::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, Interface, PCWSTR, PWSTR, w};

const COMPUTADOR: &str = "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}";
const LEITURA: u32 = 1;
const OCULTO: u32 = 2;
/// Nao e um atributo do arquivo: vai dentro do atalho.
const ADMIN: u32 = 0x8000_0000;
/// So o indice esta no computador: abrir baixaria o arquivo inteiro.
const NUVEM: u32 = 0x441000;

// ---- O que se sabe ----

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Quadro { titulo: &'static str, linhas: Vec<(String, String)>, fechado: bool }
/// `ligado` None: uns sim, outros nao.
#[derive(Clone, Debug, PartialEq)]
struct Chave { nome: &'static str, qual: u32, ligado: Option<bool> }
#[derive(Clone, Default, Debug)]
pub struct Dados { nome: String, resumo: String, quadros: Vec<Quadro>, chaves: Vec<Chave>, bloqueado: bool, pasta: Option<(&'static str, String)>, reais: Vec<String>, somar: bool }
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Soma { bytes: u64, disco: u64, arquivos: u64, pastas: u64, negadas: u64 }

/// O que separa os milhares e os centavos: cada lingua escreve "1.234,5" do seu jeito.
fn sinais() -> (char, char) { let mut c = tr("1.234,5").chars(); (c.nth(1).unwrap_or('.'), c.nth(3).unwrap_or(',')) }
fn milhar(n: u64) -> String { let t = n.to_string(); let mut r = String::new(); for (i, c) in t.chars().enumerate() { if i > 0 && (t.len() - i) % 3 == 0 { r.push(sinais().0); } r.push(c); } r }
pub fn curto(n: u64) -> String {
    if n < 1024 { return trf(if n == 1 { "{0} byte" } else { "{0} bytes" }, &[&n.to_string()]); }
    let (mut v, mut u) = (n as f64, 0);
    while v >= 1023.95 && u < 5 { v /= 1024.0; u += 1; }
    format!("{} {}", if v >= 100.0 { format!("{v:.0}") } else { format!("{v:.1}").trim_end_matches(".0").replace('.', &sinais().1.to_string()) }, tr(["", "KB", "MB", "GB", "TB", "PB"][u]))
}
fn tamanho(n: u64) -> String { if n < 1024 { curto(n) } else { trf("{0} ({1} bytes)", &[&curto(n), &milhar(n)]) } }
/// Os textos ja traduzidos, com {0} onde entra o numero; sem {0}, ele vem na frente.
pub fn quantos(n: u64, um: &str, varios: &str) -> String { let t = if n == 1 { um } else { varios }; if t.contains("{0}") { t.replace("{0}", &milhar(n)) } else { format!("{} {t}", milhar(n)) } }
fn conteudo(s: &Soma) -> String { format!("{}, {}", quantos(s.arquivos, tr("{0} arquivo"), tr("{0} arquivos")), quantos(s.pastas, tr("{0} pasta"), tr("{0} pastas"))) }
/// "30/12/2026 22:15", para onde ha pouco lugar.
pub fn data_curta(t: u64) -> Option<String> {
    unsafe {
        let (mut s, mut l) = (SYSTEMTIME::default(), SYSTEMTIME::default());
        FileTimeToSystemTime(&FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 }, &mut s).ok()?;
        SystemTimeToTzSpecificLocalTime(None, &s, &mut l).ok()?;
        Some(trf("{0}/{1}/{2} {3}", &[&format!("{:02}", l.wDay), &format!("{:02}", l.wMonth), &l.wYear.to_string(), &format!("{:02}:{:02}", l.wHour, l.wMinute)]))
    }
}
pub fn data(t: u64) -> Option<String> {
    if t == 0 { return None; }
    const MESES: [&str; 12] = ["{0} de janeiro de {1}, {2}", "{0} de fevereiro de {1}, {2}", "{0} de março de {1}, {2}", "{0} de abril de {1}, {2}", "{0} de maio de {1}, {2}", "{0} de junho de {1}, {2}", "{0} de julho de {1}, {2}", "{0} de agosto de {1}, {2}", "{0} de setembro de {1}, {2}", "{0} de outubro de {1}, {2}", "{0} de novembro de {1}, {2}", "{0} de dezembro de {1}, {2}"];
    unsafe {
        let (mut s, mut l) = (SYSTEMTIME::default(), SYSTEMTIME::default());
        FileTimeToSystemTime(&FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 }, &mut s).ok()?;
        SystemTimeToTzSpecificLocalTime(None, &s, &mut l).ok()?;
        Some(trf(*MESES.get(l.wMonth as usize - 1)?, &[&l.wDay.to_string(), &l.wYear.to_string(), &format!("{:02}:{:02}", l.wHour, l.wMinute)]))
    }
}
fn tipo_de(c: &str) -> String {
    let t = tipo_do_windows(c);
    // Alguns programas deixam ali o nome interno deles, como "Adobe.Algo.Generic".
    if t.contains('.') && !t.contains(' ') || t.is_empty() { Path::new(c).extension().map_or(tr("Arquivo").into(), |e| trf("Arquivo {0}", &[&e.to_string_lossy().to_uppercase()])) } else { t }
}
fn tipo_do_windows(c: &str) -> String { unsafe { let mut i = SHFILEINFOW::default(); SHGetFileInfoW(&HSTRING::from(c), Default::default(), Some(&mut i), size_of::<SHFILEINFOW>() as u32, SHGFI_TYPENAME); de_largo(&i.szTypeName) } }
fn abre_com(ext: &str) -> Option<String> {
    let (mut b, mut n) = ([0u16; 260], 260u32);
    unsafe { AssocQueryStringW(ASSOCF_INIT_IGNOREUNKNOWN, ASSOCSTR_FRIENDLYAPPNAME, &HSTRING::from(ext), None, Some(PWSTR(b.as_mut_ptr())), &mut n).ok().ok()?; }
    Some(de_largo(&b)).filter(|t| !t.is_empty())
}
/// O destino e o que vai junto com ele.
fn do_atalho(c: &str) -> Option<(String, String)> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(c), STGM_READ).ok()?;
        let (mut d, mut a) = ([0u16; 1024], [0u16; 1024]);
        l.GetPath(&mut d, std::ptr::null_mut(), 0).ok()?;
        let _ = l.GetArguments(&mut a);
        Some((de_largo(&d), de_largo(&a)))
    }
}
fn como_admin(c: &str, por: Option<bool>) -> windows::core::Result<bool> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let a: IPersistFile = l.cast()?;
        a.Load(&HSTRING::from(c), if por.is_some() { STGM_READWRITE } else { STGM_READ })?;
        let x: IShellLinkDataList = l.cast()?;
        let (f, sinal) = (x.GetFlags()?, SLDF_RUNAS_USER.0 as u32);
        if let Some(liga) = por { x.SetFlags(if liga { f | sinal } else { f & !sinal })?; a.Save(PCWSTR::null(), true)?; }
        Ok(por.unwrap_or(f & sinal != 0))
    }
}
/// So atalho de programa tem como pedir isso.
fn de_programa(c: &str) -> bool { c.to_lowercase().ends_with(".lnk") && do_atalho(c).is_some_and(|d| d.0.to_lowercase().ends_with(".exe")) }
fn do_endereco(c: &str) -> Option<String> { let b = std::fs::read(c).ok()?; String::from_utf8_lossy(&b).lines().find_map(|l| l.strip_prefix("URL=").map(|u| u.trim().to_string())) }

/// O que o proprio arquivo conta: medidas, duracao, autor, versao.
fn detalhes(c: &str) -> Vec<(String, String)> {
    const QUAIS: [(&str, &str); 17] = [("System.Image.Dimensions", "Dimensões"), ("System.Photo.DateTaken", "Tirada em"), ("System.Photo.CameraModel", "Câmera"), ("System.Media.Duration", "Duração"), ("System.Video.FrameWidth", "Largura"), ("System.Video.FrameHeight", "Altura"), ("System.Video.FrameRate", "Quadros"), ("System.Audio.EncodingBitrate", "Taxa do som"), ("System.Music.Artist", "Artista"), ("System.Music.AlbumTitle", "Álbum"), ("System.Title", "Título"), ("System.Author", "Autor"), ("System.Document.PageCount", "Páginas"), ("System.FileDescription", "Descrição"), ("System.Software.ProductName", "Produto"), ("System.FileVersion", "Versão"), ("System.Company", "Empresa")];
    let Some(i) = casco::item(c).ok().and_then(|i| i.cast::<IShellItem2>().ok()) else { return vec![] };
    QUAIS.iter().filter_map(|(nome, nosso)| unsafe {
        let mut k = PROPERTYKEY::default();
        PSGetPropertyKeyFromName(&HSTRING::from(*nome), &mut k).ok()?;
        let v = i.GetProperty(&k).ok()?;
        if v.is_empty() { return None; }
        let p = PSFormatForDisplayAlloc(&k, &v, PDFF_DEFAULT).ok()?;
        let t = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        // O Windows poe marcas invisiveis de direcao em volta das datas e medidas.
        let t: String = t?.chars().filter(|c| !matches!(*c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}')).collect();
        (!t.trim().is_empty()).then(|| (tr(*nosso).to_string(), t.trim().to_string()))
    }).collect()
}

fn direito(m: u32) -> &'static str {
    if m & 0x1F01FF == 0x1F01FF || m & 0x1000_0000 != 0 { "Controle total" }
    else if m & 0x2 != 0 || m & 0x4000_0000 != 0 { "Ler e escrever" }
    else if m & 0x20 != 0 && m & 0x1 != 0 { "Ler e executar" }
    else if m & 0x1 != 0 || m & 0x8000_0000 != 0 { "Só ler" }
    else { "Especial" }
}
/// Quem pode o que, na ordem do Windows; o mesmo nome aparece uma vez so.
fn acesso(c: &str) -> Vec<(String, String)> {
    unsafe {
        let (mut acl, mut s) = (std::ptr::null_mut(), PSECURITY_DESCRIPTOR::default());
        if GetNamedSecurityInfoW(&HSTRING::from(c), SE_FILE_OBJECT, DACL_SECURITY_INFORMATION, None, None, Some(&mut acl), None, &mut s) != ERROR_SUCCESS { return vec![]; }
        let mut v: Vec<(String, u32, bool)> = vec![];
        for n in 0..if acl.is_null() { 0 } else { (*acl).AceCount as u32 } {
            let mut p = std::ptr::null_mut();
            if GetAce(acl, n, &mut p).is_err() { continue; }
            // Permitir (0) e negar (1) tem o mesmo formato.
            let a = &*(p as *const ACCESS_ALLOWED_ACE);
            if a.Header.AceType > 1 { continue; }
            let nega = a.Header.AceType == 1;
            let sid = PSID(&a.SidStart as *const _ as *mut _);
            let (mut nome, mut dominio, mut l, mut m, mut uso) = ([0u16; 260], [0u16; 260], 260, 260, SID_NAME_USE::default());
            let nome = if LookupAccountSidW(None, sid, Some(PWSTR(nome.as_mut_ptr())), &mut l, Some(PWSTR(dominio.as_mut_ptr())), &mut m, &mut uso).is_ok() { de_largo(&nome) } else {
                let mut t = PWSTR::null();
                if ConvertSidToStringSidW(sid, &mut t).is_err() { continue; }
                let r = t.to_string().unwrap_or_default();
                LocalFree(Some(HLOCAL(t.0 as *mut _)));
                r
            };
            match v.iter_mut().find(|x| x.0 == nome && x.2 == nega) { Some(x) => x.1 |= a.Mask, None => v.push((nome, a.Mask, nega)) }
        }
        LocalFree(Some(HLOCAL(s.0)));
        v.into_iter().map(|(n, m, nega)| (n, if nega { trf("Negado: {0}", &[&tr(direito(m)).to_lowercase()]) } else { tr(direito(m)).into() })).collect()
    }
}

fn do_bloco(c: &str) -> u64 {
    unsafe {
        let (mut r, mut s, mut b) = ([0u16; 261], 0, 0);
        if GetVolumePathNameW(&HSTRING::from(c), &mut r).is_err() || GetDiskFreeSpaceW(PCWSTR(r.as_ptr()), Some(&mut s), Some(&mut b), None, None).is_err() { return 4096; }
        (s as u64 * b as u64).max(1)
    }
}
/// Comprimidos, com buracos ou so na nuvem ocupam menos do que tem.
fn no_disco(c: &Path, m: &std::fs::Metadata, bloco: u64) -> u64 {
    let n = if m.file_attributes() & (0x200 | 0x800 | NUVEM) == 0 { m.len() } else { unsafe { let mut alto = 0; let b = GetCompressedFileSizeW(&HSTRING::from(c.as_os_str()), Some(&mut alto)); if b == u32::MAX && GetLastError() != ERROR_SUCCESS { m.len() } else { (alto as u64) << 32 | b as u64 } } };
    n.div_ceil(bloco) * bloco
}
/// Conta tudo o que ha dentro, sem entrar em ligacoes para outras pastas. Avisa cinco vezes por segundo e para quando a janela fecha.
fn contar(caminhos: &[String], vivo: &AtomicBool, mut avisar: impl FnMut(Soma)) -> Option<Soma> {
    let (mut s, mut fila, mut t) = (Soma::default(), vec![], Instant::now());
    let bloco = caminhos.first().map_or(4096, |c| do_bloco(c));
    for c in caminhos { let Ok(m) = std::fs::symlink_metadata(c) else { continue }; if m.is_dir() { if caminhos.len() > 1 { s.pastas += 1; } fila.push(std::path::PathBuf::from(c)); } else { s.arquivos += 1; s.bytes += m.len(); s.disco += no_disco(Path::new(c), &m, bloco); } }
    while let Some(p) = fila.pop() {
        let Ok(l) = std::fs::read_dir(&p) else { s.negadas += 1; continue };
        for a in l.flatten() {
            if t.elapsed() > Duration::from_millis(200) { if !vivo.load(SeqCst) { return None; } avisar(s); t = Instant::now(); }
            let Ok(m) = a.metadata() else { continue };
            if m.is_dir() { s.pastas += 1; fila.push(a.path()); } else { s.arquivos += 1; s.bytes += m.len(); s.disco += no_disco(&a.path(), &m, bloco); }
        }
    }
    Some(s)
}
fn na_soma(d: &mut Dados, s: &Soma, fim: bool) {
    let mais = if fim { "" } else { "…" };
    let Some(q) = d.quadros.first_mut() else { return };
    for (nome, v) in q.linhas.iter_mut() {
        if *nome == tr("Tamanho") { *v = tamanho(s.bytes) + mais; } else if *nome == tr("Em disco") { *v = tamanho(s.disco) + mais; } else if *nome == tr("Contém") { *v = conteudo(s) + mais; }
    }
    if fim && s.negadas > 0 { q.linhas.push((tr("Sem acesso").into(), quantos(s.negadas, tr("{0} pasta não pôde ser lida"), tr("{0} pastas não puderam ser lidas")))); }
    d.resumo = format!("{} · {}{mais}", d.resumo.split(" · ").next().unwrap_or(""), curto(s.bytes));
}

pub fn do_registro(chave: &str, nome: &str) -> Option<String> {
    let (mut b, mut n) = ([0u16; 256], 512u32);
    unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, &HSTRING::from(chave), &HSTRING::from(nome), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n)).is_ok().then(|| de_largo(&b).trim().to_string()) }
}
pub fn do_computador() -> Vec<(String, String)> {
    const NT: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let mut l = vec![(tr("Nome").to_string(), std::env::var("COMPUTERNAME").unwrap_or_default())];
    let build = do_registro(NT, "CurrentBuild").unwrap_or_default();
    // O registro do Windows 11 ainda diz "Windows 10".
    let nome = do_registro(NT, "ProductName").unwrap_or_else(|| "Windows".into());
    let nome = if build.parse::<u32>().is_ok_and(|b| b >= 22000) { nome.replace("Windows 10", "Windows 11") } else { nome };
    l.push((tr("Sistema").into(), format!("{nome} {}", do_registro(NT, "DisplayVersion").unwrap_or_default()).trim().into()));
    l.push((tr("Compilação").into(), build));
    if let Some(p) = do_registro(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString") { l.push((tr("Processador").into(), p)); }
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    if unsafe { GlobalMemoryStatusEx(&mut m) }.is_ok() { l.push((tr("Memória").into(), trf("{0} ({1}% em uso)", &[&curto(m.ullTotalPhys), &m.dwMemoryLoad.to_string()]))); }
    l
}

/// Tudo menos a conta das pastas, que vem depois.
pub fn ler(caminhos: &[String]) -> Dados {
    let mut d = Dados::default();
    let geral = |linhas| Quadro { titulo: "Geral", linhas, fechado: false };
    // A pasta da pessoa e um icone do sistema, mas tem lugar no disco.
    d.reais = caminhos.iter().filter_map(|c| if c.starts_with("::") { unsafe { let p = casco::item(c).ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?; let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as *const _)); s } } else { Some(c.clone()) }).collect();
    let ms: Vec<(String, std::fs::Metadata)> = d.reais.iter().filter_map(|c| Some((c.clone(), std::fs::symlink_metadata(c).ok()?))).collect();
    let l = |a: &str, b: String| (a.to_string(), b);
    if let [um] = caminhos {
        let p = Path::new(um);
        let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy().to_lowercase())).unwrap_or_default();
        d.nome = if um.starts_with("::") { casco::nome_de(um).unwrap_or_default() } else { p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| um.clone()) };
        if matches!(ext.as_str(), ".lnk" | ".url") && !um.starts_with("::") { d.nome.truncate(d.nome.len() - 4); }
        let Some((c, m)) = ms.first() else {
            d.resumo = tr("Item do sistema").into();
            if um.eq_ignore_ascii_case(LIXEIRA) {
                let mut i = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
                let _ = unsafe { SHQueryRecycleBinW(None, &mut i) };
                d.resumo = if i.i64NumItems == 0 { tr("Vazia").into() } else { quantos(i.i64NumItems as u64, tr("{0} item"), tr("{0} itens")) };
                d.quadros.push(geral(vec![l(tr("Itens"), milhar(i.i64NumItems as u64)), l(tr("Tamanho"), tamanho(i.i64Size as u64))]));
            } else if um.eq_ignore_ascii_case(COMPUTADOR) { d.quadros.push(geral(do_computador())); }
            else if !um.starts_with("::") { d.resumo = tr("Não encontrado").into(); }
            return d;
        };
        let (pasta, a) = (m.is_dir(), m.file_attributes());
        let tipo = tipo_de(c);
        d.resumo = if pasta { tipo.clone() } else { format!("{tipo} · {}", curto(m.len())) };
        d.somar = pasta;
        let mut v = vec![l(tr("Tipo"), if ext.is_empty() || pasta { tipo } else { format!("{tipo} ({ext})") })];
        let espera = || tr("Calculando…").to_string();
        v.push(l(tr("Tamanho"), if pasta { espera() } else { tamanho(m.len()) }));
        v.push(l(tr("Em disco"), if pasta { espera() } else { tamanho(no_disco(Path::new(c), m, do_bloco(c))) }));
        if pasta { v.push(l(tr("Contém"), espera())); }
        let mae = Path::new(c).parent().map(|p| p.display().to_string());
        if let Some(p) = &mae { v.push(l(tr("Onde"), p.clone())); }
        for (nome, t) in [(tr("Criado"), m.creation_time()), (tr("Modificado"), m.last_write_time()), (tr("Aberto"), m.last_access_time())] { if let Some(t) = data(t) { v.push(l(nome, t)); } }
        if !pasta && !matches!(ext.as_str(), "" | ".lnk" | ".url" | ".exe") { if let Some(n) = abre_com(&ext) { v.push(l(tr("Abre com"), n)); } }
        d.pasta = mae.map(|p| ("Abrir a pasta", p));
        d.quadros.push(geral(v));
        if ext == ".lnk" { if let Some((destino, junto)) = do_atalho(c) {
            let mut v = vec![];
            if !destino.is_empty() { v.push(l(tr("Destino"), destino.clone())); if !Path::new(&destino).exists() { v.push(l(tr("Situação"), tr("O destino não existe mais").into())); } }
            if !junto.is_empty() { v.push(l(tr("Argumentos"), junto)); }
            if let Some(p) = Path::new(&destino).parent().filter(|p| p.is_dir()) { d.pasta = Some(("Abrir a pasta do destino", p.display().to_string())); }
            if !v.is_empty() { d.quadros.push(Quadro { titulo: "Atalho", linhas: v, fechado: false }); }
        } }
        if ext == ".url" { if let Some(u) = do_endereco(c) { d.quadros.push(Quadro { titulo: "Atalho", linhas: vec![l(tr("Endereço"), u)], fechado: false }); } }
        if !pasta && ext != ".lnk" && a & NUVEM == 0 { let v = detalhes(c); if !v.is_empty() { d.quadros.push(Quadro { titulo: "Detalhes", linhas: v, fechado: false }); } }
        let v = acesso(c);
        if !v.is_empty() { d.quadros.push(Quadro { titulo: "Quem tem acesso", linhas: v, fechado: true }); }
        d.bloqueado = !pasta && std::fs::metadata(format!("{c}:Zone.Identifier")).is_ok() && std::fs::read_to_string(format!("{c}:Zone.Identifier")).is_ok_and(|t| t.lines().any(|l| matches!(l.trim(), "ZoneId=3" | "ZoneId=4")));
    } else {
        let pastas = ms.iter().filter(|m| m.1.is_dir()).count() as u64;
        d.nome = quantos(caminhos.len() as u64, tr("{0} item"), tr("{0} itens"));
        d.somar = true;
        let mut tipos: Vec<String> = ms.iter().map(|m| tipo_de(&m.0)).collect();
        tipos.sort();
        tipos.dedup();
        d.resumo = if tipos.len() == 1 { tipos.remove(0) } else if pastas == 0 { tr("Vários tipos de arquivo").into() } else { tr("Arquivos e pastas").into() };
        let mut v = vec![l(tr("Tamanho"), tr("Calculando…").into()), l(tr("Em disco"), tr("Calculando…").into()), l(tr("Contém"), tr("Calculando…").into())];
        let mut maes: Vec<String> = d.reais.iter().filter_map(|c| Some(Path::new(c).parent()?.display().to_string())).collect();
        maes.sort();
        maes.dedup();
        if maes.len() == 1 { v.push(l(tr("Onde"), maes[0].clone())); d.pasta = Some(("Abrir a pasta", maes.remove(0))); } else { v.push(l(tr("Onde"), tr("Em mais de uma pasta").into())); }
        d.quadros.push(geral(v));
    }
    d.chaves = chaves(&ms);
    d
}
fn chaves(ms: &[(String, std::fs::Metadata)]) -> Vec<Chave> {
    let junto = |qual: u32, v: Vec<bool>, nome| Some(Chave { nome, qual, ligado: if v.iter().all(|x| *x) { Some(true) } else if v.iter().any(|x| *x) { None } else { Some(false) } }).filter(|_| !v.is_empty());
    let tem = |q: u32, so_arquivos: bool| ms.iter().filter(|m| !so_arquivos || !m.1.is_dir()).map(|m| m.1.file_attributes() & q != 0).collect::<Vec<_>>();
    // Numa pasta, "somente leitura" so quer dizer que ela tem icone proprio.
    let admin = if ms.iter().all(|m| de_programa(&m.0)) { ms.iter().filter_map(|m| como_admin(&m.0, None).ok()).collect() } else { vec![] };
    [junto(ADMIN, admin, "Executar como administrador"), junto(LEITURA, tem(LEITURA, true), "Somente leitura"), junto(OCULTO, tem(OCULTO, false), "Oculto")].into_iter().flatten().collect()
}
/// Quantos nao deram certo.
fn marcar(caminhos: &[String], qual: u32, liga: bool) -> usize {
    caminhos.iter().filter(|c| {
        if qual == ADMIN { return como_admin(c, Some(liga)).is_err(); }
        let Ok(m) = std::fs::symlink_metadata(c) else { return true };
        if qual == LEITURA && m.is_dir() { return false; }
        let a = m.file_attributes() & 0x31A7;
        let novo = if liga { a | qual } else { a & !qual };
        if novo == a { return false; }
        let l = largo(c);
        unsafe {
            let r = SetFileAttributesW(PCWSTR(l.as_ptr()), FILE_FLAGS_AND_ATTRIBUTES(if novo == 0 { 0x80 } else { novo }));
            SHChangeNotify(SHCNE_ATTRIBUTES, SHCNF_PATHW, Some(l.as_ptr() as *const _), None);
            r.is_err()
        }
    }).count()
}

// ---- A janela ----

const LARGURA: f32 = 384.0;
const BORDA: f32 = 16.0;
const LETRA: f32 = 12.5;
const DADOS: u32 = WM_APP + 1;
const ICONE: u32 = WM_APP + 2;
const SOMA: u32 = WM_APP + 3;
const FEITO: u32 = WM_APP + 4;
const COPIADO: usize = 1;

#[derive(Clone, PartialEq, Debug)]
enum Toque { Fechar, Copiar(usize, usize), Dobrar(usize), Marcar(usize), Liberar, Abrir(String), Caminho }
struct Vista { tela: Tela, dados: Dados, icone: Option<ID2D1Bitmap>, claro: bool, sobre: Option<Toque>, copiado: Option<(usize, usize)>, nota: String }
struct Info { h: isize, v: Vista, caminhos: Vec<String>, k: f32, alto: i32, vivo: Arc<AtomicBool>, saindo: bool }

/// Mede e, se `pinta`, desenha. Devolve a altura e onde se pode clicar.
fn montar(v: &Vista, alto: f32, pinta: bool) -> Vec<(Area, Toque)> { montar_ate(v, alto, pinta).0 }
fn montar_ate(v: &Vista, alto: f32, pinta: bool) -> (Vec<(Area, Toque)>, f32) {
    let (d, t, dd) = (&v.tela, tema(v.claro), &v.dados);
    let mut r: Vec<(Area, Toque)> = vec![];
    let (x, w) = (HALO, LARGURA);
    if pinta {
        moldura(d, w + HALO * 2.0, alto, v.claro);
    }
    let em = |q: &Toque| v.sobre.as_ref() == Some(q);
    let cartao = tinta(if v.claro { 0xB0FFFFFF } else { 0x12FFFFFF });
    let f = area(x + w - 38.0, HALO + 10.0, 28.0, 28.0);
    if pinta { let e = em(&Toque::Fechar); if e { d.cheio(f, 14.0, tinta(0xFFC42B1C)); } d.simbolo("\u{E8BB}", f, 10.0, if e { tinta(0xFFFFFFFF) } else { t.fraco }); }
    r.push((f, Toque::Fechar));
    // O nome e o que e.
    let q = area(x + 20.0, HALO + 20.0, 56.0, 56.0);
    if pinta {
        if let Some(b) = &v.icone { let s = unsafe { b.GetSize() }; let k = (q.w / s.width).min(q.h / s.height); let (a, h) = (s.width * k, s.height * k); d.por(b, area(q.x + (q.w - a) / 2.0, q.y + (q.h - h) / 2.0, a, h), 1.0); }
        let (tx, tw) = (q.x + q.w + 14.0, w - 20.0 - q.w - 14.0 - 44.0);
        let linhas = if d.medida(&dd.nome, 15.0, true) <= tw { vec![dd.nome.clone()] } else { d.quebrar(&dd.nome, tw / 1.06, 15.0) };
        let mut y = q.y + (q.h - linhas.len() as f32 * 20.0 - 18.0) / 2.0;
        for l in &linhas { d.texto(l, area(tx, y, tw, 20.0), 15.0, true, Lado::Esq, t.texto); y += 20.0; }
        d.texto(&dd.resumo, area(tx, y, tw, 18.0), 12.0, false, Lado::Esq, t.fraco);
    }
    let mut y = q.y + q.h + 16.0;
    let (cx, cw) = (x + BORDA, w - BORDA * 2.0);
    for (n, g) in dd.quadros.iter().enumerate() {
        if n > 0 {
            let a = area(cx, y, cw, 24.0);
            let e = em(&Toque::Dobrar(n));
            if pinta { d.simbolo(if g.fechado { "\u{E76C}" } else { "\u{E70D}" }, area(a.x + 6.0, a.y, 12.0, a.h), 8.0, if e { t.texto } else { t.fraco }); d.texto(tr(g.titulo), area(a.x + 24.0, a.y, a.w - 24.0, a.h), 12.0, true, Lado::Esq, if e { t.texto } else { t.fraco }); }
            r.push((a, Toque::Dobrar(n)));
            y += 26.0;
        }
        if g.fechado { continue; }
        // As medidas antes, para o cartao vir por baixo.
        let maior = g.linhas.iter().map(|l| d.medida(&l.0, LETRA, false)).fold(0.0f32, f32::max).min(150.0).ceil();
        let vw = cw - 24.0 - maior - 16.0;
        let linhas: Vec<Vec<String>> = g.linhas.iter().map(|l| if d.medida(&l.1, LETRA, false) <= vw { vec![l.1.clone()] } else { d.quebrar(&l.1, vw - 2.0, LETRA) }).collect();
        let h: f32 = linhas.iter().map(|l| 12.0 + l.len() as f32 * 17.0).sum();
        if pinta { d.cheio(area(cx, y, cw, h), 10.0, cartao); }
        for (i, (l, valor)) in g.linhas.iter().zip(&linhas).enumerate() {
            let a = area(cx, y, cw, 12.0 + valor.len() as f32 * 17.0);
            let q = Toque::Copiar(n, i);
            if pinta {
                if em(&q) { d.cheio(a, 10.0, t.sobre); } else if i > 0 { d.linha(a.x + 12.0, a.y, a.w - 24.0, t.sobre); }
                d.texto(&l.0, area(a.x + 12.0, a.y + 6.0, maior + 4.0, 17.0), LETRA, false, Lado::Esq, t.fraco);
                if v.copiado == Some((n, i)) { d.texto(tr("Copiado"), area(a.x + a.w - 12.0 - vw, a.y, vw, a.h), LETRA, true, Lado::Dir, t.destaque); }
                else { for (j, p) in valor.iter().enumerate() { d.texto(p, area(a.x + a.w - 12.0 - vw, a.y + 6.0 + j as f32 * 17.0, vw, 17.0), LETRA, false, Lado::Dir, t.texto); } }
            }
            r.push((a, q));
            y += a.h;
        }
        y += 10.0;
    }
    if !dd.chaves.is_empty() || dd.bloqueado {
        let n = dd.chaves.len() + dd.bloqueado as usize;
        y += 2.0;
        if pinta { d.cheio(area(cx, y, cw, n as f32 * 36.0), 10.0, cartao); }
        for (i, c) in dd.chaves.iter().enumerate() {
            let a = area(cx, y, cw, 36.0);
            if pinta {
                if em(&Toque::Marcar(i)) { d.cheio(a, 10.0, t.sobre); } else if i > 0 { d.linha(a.x + 12.0, a.y, a.w - 24.0, t.sobre); }
                d.texto(tr(c.nome), area(a.x + 12.0, a.y, a.w - 80.0, a.h), LETRA, false, Lado::Esq, t.texto);
                if c.ligado.is_none() { d.texto(tr("Alguns"), area(a.x + a.w - 130.0, a.y, 70.0, a.h), 12.0, false, Lado::Dir, t.fraco); }
                let p = area(a.x + a.w - 12.0 - 36.0, a.y + 8.0, 36.0, 20.0);
                d.cheio(p, 10.0, if c.ligado == Some(true) { t.destaque } else { tinta(if v.claro { 0x30000000 } else { 0x40FFFFFF }) });
                d.bola(p.x + match c.ligado { Some(true) => 26.0, None => 18.0, _ => 10.0 }, p.y + 10.0, 8.0, tinta(0xFFFFFFFF));
            }
            r.push((a, Toque::Marcar(i)));
            y += 36.0;
        }
        if dd.bloqueado {
            let a = area(cx, y, cw, 36.0);
            let l = (d.medida(tr("Desbloquear"), 12.0, false).ceil() + 24.0).max(92.0); let b = area(a.x + a.w - 12.0 - l, a.y + 6.0, l, 24.0);
            if pinta {
                if !dd.chaves.is_empty() { d.linha(a.x + 12.0, a.y, a.w - 24.0, t.sobre); }
                d.texto(tr("Bloqueado: veio da internet"), area(a.x + 12.0, a.y, a.w - l - 32.0, a.h), LETRA, false, Lado::Esq, t.texto);
                d.cheio(b, 7.0, if em(&Toque::Liberar) { t.destaque } else { t.sobre });
                d.texto(tr("Desbloquear"), b, 12.0, false, Lado::Meio, if em(&Toque::Liberar) { tinta(0xFFFFFFFF) } else { t.texto });
            }
            r.push((b, Toque::Liberar));
            y += 36.0;
        }
        y += 12.0;
    }
    if !v.nota.is_empty() { if pinta { d.texto(&v.nota, area(cx, y, cw, 20.0), 12.0, false, Lado::Meio, tinta(if v.claro { 0xFFC42B1C } else { 0xFFFF8A80 })); } y += 26.0; }
    let mut botoes: Vec<(&str, Toque)> = vec![];
    if let Some((nome, p)) = &dd.pasta { botoes.push((tr(*nome), Toque::Abrir(p.clone()))); }
    if !dd.reais.is_empty() { botoes.push((if dd.reais.len() > 1 { tr("Copiar caminhos") } else { tr("Copiar caminho") }, Toque::Caminho)); }
    if !botoes.is_empty() {
        let bw = (cw - 8.0 * (botoes.len() - 1) as f32) / botoes.len() as f32;
        for (i, (nome, q)) in botoes.into_iter().enumerate() {
            let a = area(cx + i as f32 * (bw + 8.0), y, bw, 32.0);
            if pinta { let e = em(&q); d.cheio(a, 9.0, if e { t.destaque } else { t.sobre }); d.texto(if q == Toque::Caminho && v.copiado == Some((usize::MAX, 0)) { tr("Copiado") } else { nome }, area(a.x + 6.0, a.y, a.w - 12.0, a.h), LETRA, false, Lado::Meio, if e { tinta(0xFFFFFFFF) } else { t.texto }); }
            r.push((a, q));
        }
        y += 32.0;
    }
    (r, y + BORDA + HALO)
}
/// Para as fotos: a janela inteira, ja com a conta das pastas.
pub fn foto(arquivo: &str, caminhos: &[String], claro: bool, aberto: bool) -> windows::core::Result<()> {
    let mut dados = ler(caminhos);
    if dados.somar { if let Some(s) = contar(&dados.reais, &AtomicBool::new(true), |_| {}) { na_soma(&mut dados, &s, true); } }
    if aberto { dados.quadros.iter_mut().for_each(|q| q.fechado = false); }
    let mut v = Vista { tela: Tela::nova(true)?, dados, icone: None, claro, sobre: None, copiado: None, nota: String::new() };
    v.icone = caminhos.first().and_then(|c| casco::miniatura(c, 128)).and_then(|(w, h, p)| v.tela.imagem(w, h, &p));
    let (w, h) = (LARGURA + HALO * 2.0, montar_ate(&v, 0.0, false).1);
    foto_bmp(arquivo, (w * 1.5) as i32, (h * 1.5) as i32, |dc, a, b| { let _ = v.tela.pintar(dc, a, b, 1.5, tinta(0xFF5B7C99), || { montar(&v, h, true); }); })
}

fn alca(h: isize) -> HWND { HWND(h as *mut _) }
unsafe fn dela<'a>(h: HWND) -> Option<&'a mut Info> { unsafe { (GetWindowLongPtrW(h, GWLP_USERDATA) as *mut Info).as_mut() } }
fn classe() -> PCWSTR { if TESTE.load(SeqCst) { w!("MacDesk.Info.Teste") } else { w!("MacDesk.Info") } }
pub fn livre(h: HWND) -> RECT { unsafe { let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }; let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut i); i.rcWork } }

/// Uma janela por escolha; pedir de novo a mesma so a traz para a frente.
pub unsafe fn abrir(caminhos: Vec<String>) {
    if caminhos.is_empty() { return; }
    unsafe {
        let (mut antes, mut n) = (HWND::default(), 0);
        while let Ok(h) = FindWindowExW(None, Some(antes), classe(), None) {
            if h.is_invalid() { break; }
            // So as desta linha de execucao: o estado das outras nao e nosso para ler.
            if GetWindowThreadProcessId(h, None) == windows::Win32::System::Threading::GetCurrentThreadId() && dela(h).is_some_and(|i| i.caminhos == caminhos) { let _ = SetForegroundWindow(h); return; }
            (antes, n) = (h, n + 1);
        }
        let Ok(eu) = GetModuleHandleW(None) else { return };
        RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(mensagens), hInstance: eu.into(), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), lpszClassName: classe(), ..Default::default() });
        let m = crate::snap::tomada::principal();
        let k = m.k;
        let l = ((LARGURA + HALO * 2.0) * k).ceil() as i32;
        // As seguintes nao cobrem as primeiras.
        let passo = (n % 8) * (28.0 * k) as i32;
        // Nasce com 10 de altura, ja no meio, e cresce em volta dele ao desenhar.
        let (x, y) = crate::snap::tomada::no_meio(m.livre, l, 10, passo);
        let Ok(tela) = Tela::nova(true) else { return };
        let Ok(h) = CreateWindowExW(WS_EX_APPWINDOW | WS_EX_LAYERED, classe(), w!("Propriedades"), WS_POPUP | WS_SYSMENU, x, y, l, 10, None, None, Some(eu.into()), None) else { return };
        let vivo = Arc::new(AtomicBool::new(true));
        let v = Vista { tela, dados: Dados::default(), icone: None, claro: tema_claro(), sobre: None, copiado: None, nota: String::new() };
        SetWindowLongPtrW(h, GWLP_USERDATA, Box::into_raw(Box::new(Info { h: h.0 as isize, v, caminhos: caminhos.clone(), k, alto: 0, vivo: vivo.clone(), saindo: false })) as isize);
        let h = h.0 as isize;
        casco::em_outra_linha(move || {
            let d = ler(&caminhos);
            let (somar, reais) = (d.somar, d.reais.clone());
            mandar(h, DADOS, 0, d);
            if let Some(f) = caminhos.first().and_then(|c| casco::miniatura(c, 128)) { mandar(h, ICONE, 0, f); }
            if somar { if let Some(s) = contar(&reais, &vivo, |s| mandar(h, SOMA, 0, s)) { mandar(h, SOMA, 1, s); } }
        });
    }
}
fn mandar<T>(h: isize, m: u32, w: usize, v: T) { let p = Box::into_raw(Box::new(v)); unsafe { if PostMessageW(Some(alca(h)), m, WPARAM(w), LPARAM(p as isize)).is_err() { drop(Box::from_raw(p)); } } }

/// Desenha de novo e, se o conteudo cresceu, ajeita a janela para seguir inteira na tela.
unsafe fn pintar(i: &mut Info) {
    unsafe {
        let h = alca(i.h);
        let a = montar_ate(&i.v, 0.0, false).1;
        let t = livre(h);
        // Mais alta que a tela: tudo encolhe junto.
        let k = i.k.min((t.bottom - t.top) as f32 / (a - HALO * 2.0));
        let (w, alto) = (((LARGURA + HALO * 2.0) * k).ceil() as i32, (a * k).ceil() as i32);
        let mut onde = None;
        if alto != i.alto {
            let (mut r, halo) = (RECT::default(), (HALO * k) as i32);
            let _ = GetWindowRect(h, &mut r);
            // A sombra pode passar da area util.
            onde = Some(POINT { x: r.left + (r.right - r.left - w) / 2, y: crate::snap::tomada::crescer(r, alto, RECT { top: t.top - halo, bottom: t.bottom + halo, ..t }) });
            i.alto = alto;
        }
        entregar_desenho(h, &i.v.tela, w, alto, k, onde, || { montar(&i.v, a, true); });
    }
}
fn escala(i: &Info) -> f32 { i.alto as f32 / montar_ate(&i.v, 0.0, false).1.max(1.0) }
fn achar(i: &Info, l: LPARAM) -> Option<Toque> { let k = escala(i); let (x, y) = ((l.0 as i16) as f32 / k, ((l.0 >> 16) as i16) as f32 / k); montar(&i.v, 0.0, false).into_iter().find(|a| a.0.tem(x, y)).map(|a| a.1) }

unsafe fn tocar(i: &mut Info, q: Toque) {
    unsafe {
        let h = alca(i.h);
        i.v.nota.clear();
        match q {
            Toque::Fechar => { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); return; }
            Toque::Copiar(n, l) => { if let Some(v) = i.v.dados.quadros.get(n).and_then(|q| q.linhas.get(l)) { crate::janela::copiar_texto(h, &v.1); i.v.copiado = Some((n, l)); SetTimer(Some(h), COPIADO, 900, None); } }
            Toque::Caminho => { crate::janela::copiar_texto(h, &i.v.dados.reais.join("\r\n")); i.v.copiado = Some((usize::MAX, 0)); SetTimer(Some(h), COPIADO, 900, None); }
            Toque::Dobrar(n) => if let Some(q) = i.v.dados.quadros.get_mut(n) { q.fechado = !q.fechado; },
            Toque::Abrir(p) => casco::abrir(&p),
            // Mudar um arquivo da rede pode demorar.
            Toque::Marcar(n) => if let Some(c) = i.v.dados.chaves.get_mut(n) {
                let (liga, qual, reais, h) = (c.ligado != Some(true), c.qual, i.v.dados.reais.clone(), i.h);
                c.ligado = Some(liga);
                casco::em_outra_linha(move || { let n = marcar(&reais, qual, liga); mandar(h, FEITO, 0, (n, reais)); });
            },
            Toque::Liberar => { let (reais, h) = (i.v.dados.reais.clone(), i.h); casco::em_outra_linha(move || { let n = reais.iter().filter(|c| std::fs::remove_file(format!("{c}:Zone.Identifier")).is_err()).count(); mandar(h, FEITO, 1, (n, reais)); }); }
        }
        pintar(i);
    }
}

unsafe extern "system" fn mensagens(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let Some(i) = dela(h) else { return DefWindowProcW(h, m, w, l) };
        match m {
            DADOS => {
                i.v.dados = *Box::from_raw(l.0 as *mut Dados);
                let _ = SetWindowTextW(h, &HSTRING::from(trf("Propriedades de {0}", &[&i.v.dados.nome])));
                pintar(i);
                let _ = ShowWindow(h, SW_SHOW);
                let _ = SetForegroundWindow(h);
            }
            ICONE => { let (a, b, p) = *Box::from_raw(l.0 as *mut (u32, u32, Vec<u8>)); i.v.icone = i.v.tela.imagem(a, b, &p); pintar(i); }
            SOMA => { let s = Box::from_raw(l.0 as *mut Soma); na_soma(&mut i.v.dados, &s, w.0 == 1); pintar(i); }
            FEITO => {
                let (n, reais) = *Box::from_raw(l.0 as *mut (usize, Vec<String>));
                if n > 0 { i.v.nota = if n == 1 { tr("Não deu para mudar: precisa de permissão.").into() } else { trf("Não deu para mudar {0} itens: precisam de permissão.", &[&n.to_string()]) }; let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONWARNING); }
                else if w.0 == 1 { i.v.dados.bloqueado = false; }
                // As chaves mostram o que ficou de verdade, e nao o que foi pedido.
                i.v.dados.chaves = chaves(&reais.iter().filter_map(|c| Some((c.clone(), std::fs::symlink_metadata(c).ok()?))).collect::<Vec<_>>());
                pintar(i);
            }
            WM_MOUSEMOVE => {
                let q = achar(i, l);
                if q != i.v.sobre { i.v.sobre = q; pintar(i); }
                let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
            }
            WM_MOUSELEAVE => if i.v.sobre.take().is_some() { pintar(i); },
            // Fora dos botoes, a janela inteira serve para arrastar.
            WM_LBUTTONDOWN => if achar(i, l).is_none() { let _ = ReleaseCapture(); SendMessageW(h, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), Some(LPARAM(0))); },
            WM_LBUTTONUP => if let Some(q) = achar(i, l) { tocar(i, q); },
            WM_TIMER if w.0 == COPIADO => { let _ = KillTimer(Some(h), COPIADO); i.v.copiado = None; pintar(i); }
            WM_KEYDOWN => {
                let ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0;
                match VIRTUAL_KEY(w.0 as u16) {
                    VK_ESCAPE => tocar(i, Toque::Fechar),
                    VK_W if ctrl => tocar(i, Toque::Fechar),
                    VK_C if ctrl => if let Some(q @ Toque::Copiar(..)) = i.v.sobre.clone() { tocar(i, q) } else if !i.v.dados.reais.is_empty() { tocar(i, Toque::Caminho) },
                    VK_RETURN | VK_SPACE => if let Some(q) = i.v.sobre.clone() { tocar(i, q) },
                    t @ (VK_TAB | VK_DOWN | VK_UP) => {
                        let v = montar(&i.v, 0.0, false);
                        let atras = t == VK_UP || (t == VK_TAB && GetKeyState(VK_SHIFT.0 as i32) < 0);
                        let n = v.iter().position(|a| Some(&a.1) == i.v.sobre.as_ref());
                        // O primeiro e o de fechar: quem entra pelo teclado comeca no seguinte.
                        let n = match n { None if atras => v.len() - 1, None => 1 % v.len(), Some(n) => (n + if atras { v.len() - 1 } else { 1 }) % v.len() };
                        i.v.sobre = Some(v[n].1.clone());
                        pintar(i);
                    }
                    _ => {}
                }
            }
            WM_DPICHANGED => { i.k = (w.0 & 0xFFFF) as f32 / 96.0; let r = &*(l.0 as *const RECT); let _ = SetWindowPos(h, None, r.left, r.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); i.alto = 0; pintar(i); }
            WM_SETTINGCHANGE => { let c = tema_claro(); if c != i.v.claro { i.v.claro = c; pintar(i); } }
            WM_CLOSE => { if !i.saindo { i.saindo = true; let _ = DestroyWindow(h); } }
            WM_NCDESTROY => { i.vivo.store(false, SeqCst); SetWindowLongPtrW(h, GWLP_USERDATA, 0); drop(Box::from_raw(i as *mut Info)); }
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn numeros() {
        assert_eq!([curto(1), curto(1023), curto(1536), curto(1024 * 1024), curto(150 * 1024 * 1024)], ["1 byte", "1023 bytes", "1,5 KB", "1 MB", "150 MB"]);
        assert_eq!(tamanho(1234567), "1,2 MB (1.234.567 bytes)");
        assert_eq!(direito(0x1F01FF), "Controle total");
        assert_eq!(direito(0x1301BF), "Ler e escrever");
        assert_eq!(direito(0x1200A9), "Ler e executar");
    }
    #[test] fn ler_marcar_e_contar() {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        let base = std::env::temp_dir().join(format!("MacDesk-info-{}", std::process::id()));
        std::fs::create_dir_all(base.join("dentro/mais")).unwrap();
        let a = base.join("a.txt").display().to_string();
        std::fs::write(&a, "x".repeat(5000)).unwrap();
        std::fs::write(base.join("dentro/b.txt"), "xyz").unwrap();
        std::fs::write(base.join("dentro/mais/c.txt"), "").unwrap();
        std::fs::write(format!("{a}:Zone.Identifier"), "[ZoneTransfer]\r\nZoneId=3\r\n").unwrap();
        let d = ler(&[a.clone()]);
        assert!(d.bloqueado && !d.somar && d.nome == "a.txt", "{d:?}");
        let v = |n: &str| d.quadros[0].linhas.iter().find(|l| l.0 == n).unwrap_or_else(|| panic!("falta {n}: {d:?}")).1.clone();
        assert_eq!(v("Tamanho"), "4,9 KB (5.000 bytes)");
        assert_eq!(v("Onde"), base.display().to_string());
        assert!(v("Modificado").contains(" de "));
        assert!(d.quadros.iter().any(|q| q.titulo == "Quem tem acesso" && q.fechado && !q.linhas.is_empty()));
        // Um ligado e outro nao: misto. Depois, os dois.
        let dois = [a.clone(), base.join("dentro").display().to_string()];
        assert_eq!(marcar(&dois[..1], OCULTO, true), 0);
        assert_eq!(ler(&dois).chaves.iter().find(|c| c.qual == OCULTO).unwrap().ligado, None);
        assert_eq!(marcar(&dois, OCULTO, true), 0);
        assert_eq!(ler(&dois).chaves.iter().find(|c| c.qual == OCULTO).unwrap().ligado, Some(true));
        assert_eq!(marcar(&dois, OCULTO, false), 0);
        assert_eq!(marcar(&dois[..1], LEITURA, true), 0);
        assert!(std::fs::metadata(&a).unwrap().permissions().readonly());
        assert_eq!(marcar(&dois[..1], LEITURA, false), 0);
        assert_eq!(ler(&dois[..1]).chaves.iter().map(|c| c.ligado).collect::<Vec<_>>(), [Some(false), Some(false)]);
        let s = contar(&[base.display().to_string()], &AtomicBool::new(true), |_| {}).unwrap();
        assert_eq!((s.bytes, s.arquivos, s.pastas, s.negadas), (5003, 3, 2, 0));
        assert!(s.disco >= 8192);
        // Os do sistema tambem respondem.
        assert!(!ler(&[LIXEIRA.into()]).quadros.is_empty() && ler(&[COMPUTADOR.into()]).quadros[0].linhas.len() >= 4);
        std::fs::remove_dir_all(&base).unwrap();
    }
}
