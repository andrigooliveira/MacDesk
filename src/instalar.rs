//! Como o MacDesk entra e sai do computador. Tudo na conta da pessoa: nao pede administrador. O instalador e o proprio programa, com outro nome.
//! MACDESK_SETUP_TESTE leva tudo para uma pasta de testes e nao mexe no que esta aberto.
use crate::idioma::{tr, trf};
use crate::ajustes::{Ajustes, de_largo, largo};
use crate::atualizar::{com_calma, por_no_lugar};
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, Interface, PWSTR, w};

const EXE: &str = "MacDesk.exe"; const LNK: &str = "MacDesk.lnk"; const TIRAR: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\";
#[derive(Clone)]
pub struct Lugares { pub padrao: PathBuf, mesa: PathBuf, menu: PathBuf, nome: &'static str, pub teste: bool }
type Conta<'a> = &'a dyn Fn(f32, &str);

fn conhecida(id: &windows::core::GUID) -> PathBuf { crate::casco::pasta_conhecida(id).map(PathBuf::from).unwrap_or_default() }
fn io<T>(r: std::io::Result<T>, o_que: &str) -> Result<T, String> { r.map_err(|e| if e.kind() == std::io::ErrorKind::PermissionDenied { trf("{0}: o Windows não deixou. Escolha outra pasta.", &[o_que]) } else { format!("{o_que}: {e}") }) }
/// A mesma pasta ou o mesmo arquivo, escrito de qualquer jeito.
fn igual(a: &Path, b: &Path) -> bool { let l = |p: &Path| std::fs::canonicalize(p).unwrap_or(p.into()).to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase(); l(a) == l(b) }
fn texto(chave: &str, nome: &str) -> String { let (mut b, mut n) = ([0u16; 1024], 2048u32); unsafe { if RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(chave), &HSTRING::from(nome), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n)).is_err() { return String::new(); } } de_largo(&b) }
fn por(chave: &str, nome: &str, tipo: REG_VALUE_TYPE, v: &[u8]) -> Result<(), String> { unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(chave), &HSTRING::from(nome), tipo.0, Some(v.as_ptr() as *const _), v.len() as u32).ok().map_err(|e| trf("Registro: {0}", &[&e.message()])) } }
fn letras(t: &str) -> Vec<u8> { largo(t).iter().flat_map(|c| c.to_le_bytes()).collect() }
/// Uma atualizacao por dentro do programa: Aplicativos instalados mostra a versao certa.
pub fn contar_versao(pasta: &Path, v: &str) { let c = format!("{TIRAR}MacDesk"); let p = texto(&c, "InstallLocation"); if !p.is_empty() && igual(Path::new(&p), pasta) { let _ = por(&c, "DisplayVersion", REG_SZ, &letras(v)); } }
/// O programa instalado faz na propria copia o que depende do endereco dele, e termina.
fn la_dentro(app: &Path, o_que: &str) { let _ = std::process::Command::new(app).arg(o_que).status(); }
/// Na primeira vez entram todos, menos o widget da TV. Quem ja usava fica com as escolhas que tinha.
pub fn estrear() { if !Ajustes::pasta().join("modulos.txt").exists() { for m in ["bar", "files", "snap", "task"] { crate::casa::ligar(m, true); } } crate::ajustes::abrir_junto(true); }
/// Devolve ao Windows as pastas, o Print Screen e o inicio.
pub fn esquecer() { crate::files::ligacao::ligar(false); crate::snap::atalhos::tomar_print(false); crate::ajustes::esquecer_inicio(); }

impl Lugares {
    pub fn daqui() -> Lugares {
        if let Some(b) = std::env::var_os("MACDESK_SETUP_TESTE").filter(|b| !b.is_empty()) { return Lugares::de_teste(Path::new(&b)); }
        Lugares { padrao: conhecida(&FOLDERID_LocalAppData).join(r"Programs\MacDesk"), mesa: conhecida(&FOLDERID_Desktop), menu: conhecida(&FOLDERID_Programs), nome: "MacDesk", teste: false }
    }
    pub fn de_teste(b: &Path) -> Lugares { let l = Lugares { padrao: b.join(r"local\MacDesk"), mesa: b.join("mesa"), menu: b.join("menu"), nome: "MacDesk-teste", teste: true }; for p in [&l.mesa, &l.menu] { let _ = std::fs::create_dir_all(p); } l }
    fn chave(&self) -> String { format!("{TIRAR}{}", self.nome) }
    pub fn instalado(&self) -> Option<PathBuf> { let p = PathBuf::from(texto(&self.chave(), "InstallLocation")); (p.is_absolute() && p.join(EXE).exists()).then_some(p) }
    pub fn tem_atalho(&self) -> bool { self.mesa.join(LNK).exists() }
    /// Em uma pasta que ja tem outras coisas, o programa ganha uma so dele.
    pub fn ajeitar(&self, p: PathBuf) -> PathBuf { if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("MacDesk")) || p.join(EXE).exists() { p } else { p.join("MacDesk") } }

    /// Pede para ele sair do jeito normal e espera o processo acabar.
    fn fechar_app(&self) -> Result<(), String> {
        if self.teste { return Ok(()); }
        unsafe {
            let Ok(h) = FindWindowW(w!("MacDesk.Casa"), None) else { return Ok(()) };
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            let p = OpenProcess(PROCESS_SYNCHRONIZE, false, pid);
            crate::casa::abrir(crate::casa::Pedido::Sair, None);
            let saiu = match p { Ok(p) => { let r = WaitForSingleObject(p, 20000) == WAIT_OBJECT_0; let _ = CloseHandle(p); r } Err(_) => { std::thread::sleep(Duration::from_secs(5)); !IsWindow(Some(h)).as_bool() } };
            if saiu { Ok(()) } else { Err(tr("O MacDesk ainda está aberto. Tente de novo.").into()) }
        }
    }
    pub fn instalar(&self, pasta: &Path, atalho: bool, conta: Conta) -> Result<(), String> {
        conta(0.05, tr("Fechando o MacDesk…"));
        self.fechar_app()?;
        conta(0.4, tr("Copiando…"));
        let (eu, app) = (io(std::env::current_exe(), tr("Instalador"))?, pasta.join(EXE));
        io(std::fs::create_dir_all(pasta), tr("Pasta de instalação"))?;
        if !igual(&eu, &app) { io(std::fs::read(&eu).and_then(|b| por_no_lugar(&app, &b)), tr("Cópia do programa"))?; let _ = std::fs::remove_file(app.with_extension("velho")); }
        conta(0.7, tr("Criando os atalhos…"));
        criar_atalho(&app, &self.menu.join(LNK))?;
        let mesa = self.mesa.join(LNK);
        if atalho { criar_atalho(&app, &mesa)?; } else if leva_a(&mesa, pasta) { let _ = std::fs::remove_file(&mesa); }
        conta(0.9, tr("Registrando no Windows…"));
        let c = self.chave();
        let app_t = app.display().to_string();
        for (n, t) in [("DisplayName", "MacDesk".to_string()), ("DisplayVersion", env!("CARGO_PKG_VERSION").into()), ("Publisher", "Andrigo Oliveira".into()), ("DisplayIcon", app_t.clone()), ("InstallLocation", pasta.display().to_string()), ("UninstallString", format!("\"{app_t}\" --remover"))] { por(&c, n, REG_SZ, &letras(&t))?; }
        for (n, v) in [("EstimatedSize", (std::fs::metadata(&app).map_or(0, |d| d.len()) / 1024) as u32), ("NoModify", 1), ("NoRepair", 1)] { por(&c, n, REG_DWORD, &v.to_le_bytes())?; }
        if !self.teste { la_dentro(&app, "--estrear"); }
        Ok(())
    }
    /// Apaga so o que o instalador pos; os ajustes ficam. Devolve o que sobrou para a pessoa apagar, se sobrou.
    pub fn remover(&self, pasta: &Path, conta: Conta) -> Result<Option<PathBuf>, String> {
        conta(0.05, tr("Fechando o MacDesk…"));
        self.fechar_app()?;
        let (app, mut sobra) = (pasta.join(EXE), None);
        conta(0.5, tr("Devolvendo o Windows…"));
        if !self.teste {
            la_dentro(&app, "--esquecer");
            // Sem o nosso, o Explorer tem de estar la.
            for _ in 0..50 { if crate::sozinho::ha_explorer() { break; } std::thread::sleep(Duration::from_millis(100)); }
            if !crate::sozinho::ha_explorer() { let _ = std::process::Command::new(crate::bar::programas::explorer()).spawn(); }
        }
        conta(0.8, tr("Apagando…"));
        if igual(&std::env::current_exe().unwrap_or_default(), &app) {
            // Aberto, ele nao se apaga, mas muda de lugar: vai para os temporarios. Em outro disco, nem isso.
            if std::fs::rename(&app, std::env::temp_dir().join(format!("MacDesk-removido-{}.exe", std::process::id()))).is_err() { sobra = Some(app.clone()); }
        } else if app.exists() { io(com_calma(|| std::fs::remove_file(&app)), tr("O programa não saiu"))?; }
        for f in ["novo", "velho"] { let _ = std::fs::remove_file(app.with_extension(f)); }
        for l in [self.menu.join(LNK), self.mesa.join(LNK)] { if leva_a(&l, pasta) { let _ = std::fs::remove_file(l); } }
        unsafe { let _ = RegDeleteKeyW(HKEY_CURRENT_USER, &HSTRING::from(self.chave())); }
        let _ = std::fs::remove_dir(pasta); // so sai vazia
        Ok(sobra)
    }
    pub fn abrir_app(&self, pasta: &Path) { if !self.teste { let _ = std::process::Command::new(pasta.join(EXE)).current_dir(pasta).spawn(); } }
}
/// O atalho e desta instalacao, e nao de outra coisa com o mesmo nome.
fn leva_a(lnk: &Path, pasta: &Path) -> bool { crate::task::inicio::atalho(&lnk.to_string_lossy()).is_some_and(|a| Path::new(&a).parent().is_some_and(|p| igual(p, pasta))) }
fn criar_atalho(app: &Path, onde: &Path) -> Result<(), String> {
    let r: windows::core::Result<()> = unsafe { (|| { let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?; l.SetPath(&HSTRING::from(app))?; l.cast::<IPersistFile>()?.Save(&HSTRING::from(onde), true) })() };
    r.map_err(|e| trf("Atalho: {0}", &[&e.message()]))
}
/// A janela do Windows para escolher pasta: a nossa ainda nao mora neste computador.
pub fn escolher_pasta(dono: HWND) -> Option<PathBuf> {
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.SetOptions(FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        d.Show(Some(dono)).ok()?;
        let p: PWSTR = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let t = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        t.map(PathBuf::from)
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn instala_atualiza_e_remove() {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        let base = std::env::temp_dir().join(format!("macdesk-instalar-{}", std::process::id()));
        let l = Lugares::de_teste(&base);
        let passos = std::cell::RefCell::new(vec![]);
        let conta = |f: f32, _: &str| passos.borrow_mut().push(f);
        let pasta = l.ajeitar(base.join("Programas"));
        assert!(pasta.ends_with(r"Programas\MacDesk") && l.ajeitar(pasta.clone()) == pasta && l.instalado().is_none());
        l.instalar(&pasta, true, &conta).unwrap();
        assert!(l.instalado() == Some(pasta.clone()) && l.tem_atalho() && l.menu.join(LNK).exists());
        assert!(passos.borrow().is_sorted() && passos.borrow().iter().all(|p| *p < 1.0));
        // Por cima de uma versao velha, sem levar o que e da pessoa.
        std::fs::write(pasta.join(EXE), "velha").unwrap();
        std::fs::write(pasta.join("meu.txt"), "da pessoa").unwrap();
        l.instalar(&pasta, false, &conta).unwrap();
        assert!(!l.tem_atalho() && std::fs::metadata(pasta.join(EXE)).unwrap().len() == std::fs::metadata(std::env::current_exe().unwrap()).unwrap().len());
        assert!(!pasta.join("MacDesk.velho").exists() && !pasta.join("MacDesk.novo").exists());
        assert_eq!(l.remover(&pasta, &conta), Ok(None));
        assert!(l.instalado().is_none() && !l.menu.join(LNK).exists() && !pasta.join(EXE).exists() && pasta.join("meu.txt").exists());
        std::fs::remove_dir_all(base).unwrap();
    }
}
