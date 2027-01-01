//! O que abre junto com o Windows. Ligar e desligar usa o mesmo registro do Gerenciador do Windows.
use crate::task::comum::*;
use crate::task::icones::{self, Icone};
use std::sync::Arc;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::Packaging::Appx::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;
use windows::core::{Interface, PCWSTR, PWSTR};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const APROVADOS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
const LOJA: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData";

/// Onde fica a chave de ligado e desligado.
#[derive(Clone, PartialEq, Debug)]
pub enum Chave { Aprovado { maquina: bool, lista: &'static str, valor: String }, Loja(String) }
#[derive(Clone)]
pub struct Item { pub nome: String, pub empresa: String, pub caminho: String, pub ligado: bool, pub origem: &'static str, pub chave: Chave, pub icone: Option<Arc<Icone>> }

struct Reg(HKEY);
impl Drop for Reg { fn drop(&mut self) { unsafe { let _ = RegCloseKey(self.0); } } }
fn abrir(raiz: HKEY, c: &str) -> Option<Reg> { let mut k = HKEY::default(); unsafe { RegOpenKeyExW(raiz, PCWSTR(largo(c).as_ptr()), None, KEY_READ, &mut k).is_ok().then(|| Reg(k)) } }
fn chaves(k: &Reg) -> Vec<String> {
    (0..).map_while(|i| unsafe { let mut b = [0u16; 256]; let mut n = 256; RegEnumKeyExW(k.0, i, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None).is_ok().then(|| de_largo(&b)) }).collect()
}
/// As chaves dentro desta.
pub fn subchaves(raiz: HKEY, c: &str) -> Vec<String> { abrir(raiz, c).map_or(vec![], |k| chaves(&k)) }
fn valores(k: &Reg) -> Vec<(String, String)> {
    (0..).map_while(|i| unsafe {
        let (mut b, mut d) = (vec![0u16; 16384], vec![0u16; 4096]);
        let (mut n, mut t) = (16384, 8190u32);
        let r = RegEnumValueW(k.0, i, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, Some(d.as_mut_ptr() as *mut u8), Some(&mut t));
        (r.is_ok() || r == ERROR_MORE_DATA).then(|| (de_largo(&b), if r.is_ok() { de_largo(&d) } else { String::new() }))
    }).collect()
}

pub fn expandir(t: &str) -> String { let mut b = vec![0u16; 4096]; let n = unsafe { ExpandEnvironmentStringsW(PCWSTR(largo(t).as_ptr()), Some(&mut b)) }; if n == 0 { t.into() } else { de_largo(&b) } }
/// O programa dentro de uma linha de comando, com ou sem aspas.
pub fn programa(linha: &str) -> String {
    let l = linha.trim();
    if let Some(r) = l.strip_prefix('"') { return r.split('"').next().unwrap_or("").into(); }
    match l.to_ascii_lowercase().find(".exe") { Some(i) => l[..i + 4].into(), None => l.split(' ').next().unwrap_or("").into() }
}
/// Primeiro byte par: ligado. Impar: desligado. Sem registro: ligado.
fn aprovado(maquina: bool, lista: &str, valor: &str) -> bool {
    let (mut b, mut n) = ([0u8; 64], 64u32);
    let r = unsafe { RegGetValueW(if maquina { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER }, PCWSTR(largo(&format!("{APROVADOS}\\{lista}")).as_ptr()), PCWSTR(largo(valor).as_ptr()), RRF_RT_REG_BINARY, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n)) };
    r.is_err() || n == 0 || b[0] & 1 == 0
}
pub fn atalho(lnk: &str) -> Option<String> {
    unsafe {
        let s: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        s.cast::<IPersistFile>().ok()?.Load(PCWSTR(largo(lnk).as_ptr()), STGM_READ).ok()?;
        let mut b = [0u16; 1024];
        s.GetPath(&mut b, std::ptr::null_mut(), 0).ok()?;
        Some(de_largo(&b)).filter(|t| !t.is_empty())
    }
}

/// O nome e o icone do app de um pacote. None se ele nao esta mais instalado.
pub fn do_pacote(familia: &str) -> Option<icones::Arquivo> {
    unsafe {
        let f = largo(familia);
        let (mut n, mut letras) = (0, 0);
        let _ = GetPackagesByPackageFamily(PCWSTR(f.as_ptr()), &mut n, None, &mut letras, None);
        if n == 0 { return None; }
        let (mut nomes, mut texto) = (vec![PWSTR::null(); n as usize], vec![0u16; letras as usize]);
        if GetPackagesByPackageFamily(PCWSTR(f.as_ptr()), &mut n, Some(nomes.as_mut_ptr()), &mut letras, Some(PWSTR(texto.as_mut_ptr()))) != ERROR_SUCCESS { return None; }
        let mut p = std::ptr::null_mut();
        if OpenPackageInfoByFullName(PCWSTR(nomes[0].0), None, &mut p) != ERROR_SUCCESS { return Some(Default::default()); }
        let (mut t, mut q) = (0, 0);
        let _ = GetPackageApplicationIds(p, &mut t, None, Some(&mut q));
        let mut b = vec![0u64; t as usize / 8 + 1];
        let mut achado = None;
        if GetPackageApplicationIds(p, &mut t, Some(b.as_mut_ptr() as *mut u8), Some(&mut q)) == ERROR_SUCCESS {
            achado = std::slice::from_raw_parts(b.as_ptr() as *const PWSTR, q as usize).iter().find_map(|a| icones::da_loja(&a.to_string().unwrap_or_default()).filter(|a| !a.descricao.is_empty()));
        }
        let _ = ClosePackageInfo(p);
        Some(achado.unwrap_or_default())
    }
}

/// Um comando do registro, com o que vem depois do programa, ou um atalho da pasta Inicializar.
#[derive(Clone, PartialEq, Debug)]
pub struct Abre { pub o_que: String, pub com: String }
impl Abre {
    pub fn comando(linha: &str) -> Abre {
        let l = linha.trim();
        let p = programa(l);
        let resto = if l.starts_with('"') { l.get(p.len() + 2..) } else { l.get(p.len()..) };
        Abre { com: resto.unwrap_or("").trim().into(), o_que: p }
    }
    pub fn abrir(&self) { crate::task::acoes::executar(&self.o_que, &self.com, false); }
}
/// O que o Explorer abriria ao entrar no Windows, sem os desligados e sem nos. Os da loja ficam com o Windows.
pub fn para_abrir() -> Vec<Abre> {
    let mut v = vec![];
    for (raiz, maquina, chave, lista) in [(HKEY_LOCAL_MACHINE, true, RUN, "Run"), (HKEY_LOCAL_MACHINE, true, RUN32, "Run32"), (HKEY_CURRENT_USER, false, RUN, "Run")] {
        let Some(k) = abrir(raiz, chave) else { continue };
        for (n, c) in valores(&k) { if !n.is_empty() && !c.is_empty() && aprovado(maquina, lista, &n) { v.push(Abre::comando(&expandir(&c))); } }
    }
    for (base, maquina) in [("ProgramData", true), ("APPDATA", false)] {
        let Some(p) = std::env::var_os(base) else { continue };
        for f in std::fs::read_dir(std::path::Path::new(&p).join(r"Microsoft\Windows\Start Menu\Programs\Startup")).into_iter().flatten().flatten() {
            let n = f.file_name().to_string_lossy().to_string();
            if !n.eq_ignore_ascii_case("desktop.ini") && aprovado(maquina, "StartupFolder", &n) { v.push(Abre { o_que: f.path().to_string_lossy().into(), com: String::new() }); }
        }
    }
    let eu = std::env::current_exe().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    v.retain(|a| a.o_que.to_lowercase() != eu);
    v
}

/// Os de uma vez so, da pessoa: cada um sai da lista antes de abrir, ou depois se o nome comeca com "!". Os do computador pedem administrador.
pub fn abrir_de_uma_vez() {
    const UMA: &str = r"Software\Microsoft\Windows\CurrentVersion\RunOnce";
    let Some(k) = abrir(HKEY_CURRENT_USER, UMA) else { return };
    for (n, c) in valores(&k) {
        if n.is_empty() || c.is_empty() { continue; }
        let tirar = || unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(largo(UMA).as_ptr()), PCWSTR(largo(&n).as_ptr())).is_ok() };
        let depois = n.starts_with('!');
        // Se nao sai da lista, abriria outra vez todo dia.
        if !depois && !tirar() { continue; }
        Abre::comando(&expandir(&c)).abrir();
        if depois { tirar(); }
    }
}
/// O endereco do app que tem esta tarefa no manifesto. So os comuns: os outros tipos nao abrem sem o Explorer.
fn app_da_tarefa(manifesto: &str, familia: &str, tarefa: &str) -> Option<String> {
    let atributo = |t: &str, n: &str| Some(t.split_once(&format!(" {n}=\""))?.1.split('"').next()?.to_string());
    manifesto.split("<Application ").skip(1).find_map(|a| {
        let a = a.split("</Application>").next()?;
        let cabeca = format!(" {}", a.split('>').next()?);
        let e = a.split("<").collect::<Vec<_>>();
        let i = e.iter().position(|x| x.contains("StartupTask ") && x.contains(&format!("TaskId=\"{tarefa}\"")))?;
        let dono = e[..i].iter().rev().find(|x| x.contains("windows.startupTask"))?;
        let (exe, dele) = (atributo(&cabeca, "Executable")?, atributo(dono, "Executable"));
        // Um ajudante a parte nao e o programa.
        (atributo(&cabeca, "EntryPoint").as_deref() == Some("Windows.FullTrustApplication") && dele.is_none_or(|d| d.eq_ignore_ascii_case(&exe))).then_some(format!("{familia}!{}", atributo(&cabeca, "Id")?))
    })
}
/// Os da loja que a pessoa deixou ligados.
pub fn da_loja_para_abrir() -> Vec<String> {
    let mut v = vec![];
    let Ok(g) = windows::Management::Deployment::PackageManager::new() else { return v };
    for familia in subchaves(HKEY_CURRENT_USER, LOJA) {
        let ligadas: Vec<String> = subchaves(HKEY_CURRENT_USER, &format!("{LOJA}\\{familia}")).into_iter().filter(|t| matches!(reg_dword(HKEY_CURRENT_USER, &format!("{LOJA}\\{familia}\\{t}"), "State"), Some(2 | 4))).collect();
        if ligadas.is_empty() { continue; }
        let Ok(p) = g.FindPackagesByUserSecurityIdPackageFamilyName(&Default::default(), &windows::core::HSTRING::from(&familia)) else { continue };
        for p in p {
            let Ok(m) = p.InstalledPath().map(|c| std::fs::read_to_string(format!(r"{c}\AppxManifest.xml")).unwrap_or_default()) else { continue };
            v.extend(ligadas.iter().filter_map(|t| app_da_tarefa(&m, &familia, t)));
        }
    }
    v.sort(); v.dedup();
    v
}
/// Sem trazer o Explorer de volta se nao der.
pub fn ativar(app: &str) -> bool { use windows::Win32::UI::Shell::*; unsafe { CoCreateInstance::<_, IApplicationActivationManager>(&ApplicationActivationManager, None, CLSCTX_ALL).and_then(|a| a.ActivateApplication(PCWSTR(largo(app).as_ptr()), PCWSTR::null(), AO_NONE)).is_ok() } }

pub fn listar() -> Vec<Item> {
    let mut v = vec![];
    let mut por = |nome: String, caminho: String, origem, chave: Chave| {
        let ligado = match &chave { Chave::Aprovado { maquina, lista, valor } => aprovado(*maquina, lista, valor), Chave::Loja(_) => true };
        let a = if caminho.is_empty() { Default::default() } else { icones::ler(&caminho) };
        v.push(Item { nome: if a.descricao.is_empty() { nome } else { a.descricao }, empresa: a.empresa, caminho, ligado, origem, chave, icone: a.icone });
    };
    for (raiz, maquina, chave, lista) in [(HKEY_CURRENT_USER, false, RUN, "Run"), (HKEY_LOCAL_MACHINE, true, RUN, "Run"), (HKEY_LOCAL_MACHINE, true, RUN32, "Run32")] {
        let Some(k) = abrir(raiz, chave) else { continue };
        for (n, c) in valores(&k) { if !n.is_empty() { por(n.clone(), programa(&expandir(&c)), if maquina { "Registro, todos" } else { "Registro" }, Chave::Aprovado { maquina, lista, valor: n }); } }
    }
    for (base, maquina) in [("APPDATA", false), ("ProgramData", true)] {
        let Some(p) = std::env::var_os(base) else { continue };
        for f in std::fs::read_dir(std::path::Path::new(&p).join(r"Microsoft\Windows\Start Menu\Programs\Startup")).into_iter().flatten().flatten() {
            let n = f.file_name().to_string_lossy().to_string();
            if n.eq_ignore_ascii_case("desktop.ini") { continue; }
            let c = f.path().to_string_lossy().to_string();
            let alvo = if n.to_ascii_lowercase().ends_with(".lnk") { atalho(&c).unwrap_or(c) } else { c };
            por(n.rsplit_once('.').map_or(n.clone(), |x| x.0.into()), alvo, if maquina { "Pasta, todos" } else { "Pasta" }, Chave::Aprovado { maquina, lista: "StartupFolder", valor: n });
        }
    }
    let mut lojas = vec![];
    if let Some(k) = abrir(HKEY_CURRENT_USER, LOJA) {
        for pacote in chaves(&k) {
            let Some(s) = abrir(HKEY_CURRENT_USER, &format!("{LOJA}\\{pacote}")) else { continue };
            let tarefas = chaves(&s);
            if tarefas.is_empty() { continue; }
            // O registro guarda ate os que ja foram desinstalados: esses ficam de fora.
            let app = do_pacote(&pacote);
            for tarefa in tarefas {
                let c = format!("{LOJA}\\{pacote}\\{tarefa}");
                if reg_dword(HKEY_CURRENT_USER, &c, "State").is_none() { continue; }
                let curto = pacote.split('_').next().unwrap_or("").rsplit('.').next().unwrap_or("").to_string();
                let Some(a) = &app else { continue };
                let a = a.clone();
                lojas.push(Item { nome: if a.descricao.is_empty() { curto } else { a.descricao }, empresa: String::new(), caminho: String::new(), ligado: reg_dword(HKEY_CURRENT_USER, &c, "State").is_some_and(|s| s == 2 || s == 4), origem: "App da loja", chave: Chave::Loja(c), icone: a.icone });
            }
        }
    }
    v.extend(lojas);
    v
}

pub fn mudar(chave: &Chave, ligar: bool) -> Result<(), String> {
    let gravar = |raiz: HKEY, c: &str, nome: &str, tipo, dados: &[u8]| unsafe {
        let mut k = HKEY::default();
        RegCreateKeyExW(raiz, PCWSTR(largo(c).as_ptr()), None, None, REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut k, None).ok().map_err(crate::task::acoes::explicar)?;
        let k = Reg(k);
        RegSetValueExW(k.0, PCWSTR(largo(nome).as_ptr()), None, tipo, Some(dados)).ok().map_err(crate::task::acoes::explicar)
    };
    match chave {
        Chave::Aprovado { maquina, lista, valor } => {
            let mut b = [0u8; 12];
            b[0] = if ligar { 2 } else { 3 };
            // O Windows guarda junto quando foi desligado.
            if !ligar { let t = unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() }; b[4..8].copy_from_slice(&t.dwLowDateTime.to_le_bytes()); b[8..].copy_from_slice(&t.dwHighDateTime.to_le_bytes()); }
            gravar(if *maquina { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER }, &format!("{APROVADOS}\\{lista}"), valor, REG_BINARY, &b)
        }
        Chave::Loja(c) => {
            if ligar { gravar(HKEY_CURRENT_USER, c, "UserEnabledStartupOnce", REG_DWORD, &1u32.to_le_bytes())?; }
            gravar(HKEY_CURRENT_USER, c, "State", REG_DWORD, &if ligar { 2u32 } else { 1 }.to_le_bytes())
        }
    }
}

/// Se um app abre com o Windows. Vale tambem o que a pessoa desligou no Gerenciador do Windows.
pub fn abre_junto(nome: &str) -> bool { !reg_texto(HKEY_CURRENT_USER, RUN, nome).is_empty() && aprovado(false, "Run", nome) }

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn o_app_da_tarefa() {
        let m = r#"<Applications><Application Id="A" Executable="a.exe" EntryPoint="Windows.FullTrustApplication"><Extensions><desktop:Extension Category="windows.startupTask" Executable="a.exe"><desktop:StartupTask TaskId="t" Enabled="true"/></desktop:Extension></Extensions></Application><Application Id="B" Executable="b.exe" EntryPoint="B.App"><uap5:Extension Category="windows.startupTask"><uap5:StartupTask TaskId="u"/></uap5:Extension></Application></Applications>"#;
        assert_eq!((app_da_tarefa(m, "F", "t").as_deref(), app_da_tarefa(m, "F", "u"), app_da_tarefa(m, "F", "x")), (Some("F!A"), None, None));
        println!("da loja, ligados: {}", da_loja_para_abrir().len());
    }
    #[test] fn acha_o_programa() {
        assert_eq!(programa(r#""C:\a b\x.exe" --y"#), r"C:\a b\x.exe");
        assert_eq!(programa(r"C:\a b\x.EXE /s"), r"C:\a b\x.EXE");
        assert_eq!(programa("rundll32 a,b"), "rundll32");
    }
    #[test] fn separa_o_que_vem_depois() {
        let c = |t: &str| { let a = Abre::comando(t); (a.o_que, a.com) };
        assert_eq!(c(r#""C:\a b\x.exe" --y "z w""#), (r"C:\a b\x.exe".into(), r#"--y "z w""#.into()));
        assert_eq!(c(r"C:\a b\x.EXE /s"), (r"C:\a b\x.EXE".into(), "/s".into()));
        assert_eq!(c("rundll32 a,b"), ("rundll32".into(), "a,b".into()));
        assert_eq!(c(r#""C:\x.exe""#), (r"C:\x.exe".into(), String::new()));
    }
    /// So le: a lista bate com a do Gerenciador, tirando os da loja, e nada desligado entra.
    #[test] fn os_mesmos_da_lista() {
        let l = listar().into_iter().filter(|i| i.ligado && matches!(i.chave, Chave::Aprovado { .. })).count();
        let v = para_abrir();
        assert!(v.len() <= l && l - v.len() <= 1, "{} de {l}", v.len());
        println!("{} para abrir", v.len());
    }
}
