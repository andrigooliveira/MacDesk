//! A busca de versao nova, de hora em hora ou a pedido, e a troca do programa. So troca quando a pessoa pede.
//! A versao e o resumo do arquivo vem assinados com uma chave que nao fica no GitHub: quem entrasse na conta de la nao conseguiria empurrar outro programa.
use crate::idioma::{tr, trf};
use crate::bar::{self, banner, baixar, topo};
use std::io::{Error, Result, Write};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::{Duration, Instant};
use windows::Win32::Security::Cryptography::*;
use windows::core::w;

const REPO: &str = "andrigooliveira/MacDesk"; const PACOTE: &str = "MacDesk-Instalador.exe";
const VERSAO: &str = env!("CARGO_PKG_VERSION"); const HORA: Duration = Duration::from_secs(3600); const MAXIMO: usize = 200_000_000;
const CHAVE: &str = "2d60e38d271510fd0fa58e934eb8ad121128db5f50a0668c6e59743f20a8a7d51f9864bad56be46944f9d9952af45167454883b782b4ef34ce9b6663ab0de8c3";

#[derive(Clone, PartialEq, Debug)]
pub struct Nova { pub versao: String, resumo: String }
#[derive(Clone, PartialEq, Debug)]
enum Estado { Parado, Buscando, EmDia, Ha(Nova), Trocando, Falhou(String) }
static ESTADO: Mutex<Estado> = Mutex::new(Estado::Parado);
/// Achada e ainda nao avisada: num jogo em tela cheia, o aviso espera.
static AVISAR: AtomicBool = AtomicBool::new(false);
fn estado() -> Estado { ESTADO.lock().unwrap().clone() }
fn mudar(e: Estado) { *ESTADO.lock().unwrap() = e; bar::entregar(Box::new(topo::redesenhar)); bar::opcoes::reler(); }

/// O que a barra mostra, se houver.
pub fn na_barra() -> Option<&'static str> { match *ESTADO.lock().unwrap() { Estado::Ha(_) => Some(tr("Atualizar")), Estado::Trocando => Some(tr("Atualizando…")), _ => None } }
/// Nos Ajustes: como esta, e o nome do botao.
pub fn nos_ajustes() -> (String, Option<&'static str>) {
    match estado() {
        Estado::Parado => (tr("Busca automática a cada hora").into(), Some(tr("Buscar Agora"))), Estado::Buscando => (tr("Buscando…").into(), None), Estado::EmDia => (tr("O MacDesk está atualizado").into(), Some(tr("Buscar Agora"))),
        Estado::Ha(n) => (trf("MacDesk {0} disponível", &[&n.versao]), Some(tr("Atualizar Agora"))), Estado::Trocando => (tr("Baixando e instalando…").into(), None), Estado::Falhou(e) => (e, Some(tr("Tentar de Novo"))),
    }
}
/// O botao dos Ajustes: busca ou, se ja ha uma, atualiza.
pub fn agir() { if let Estado::Ha(n) = estado() { trocar(n); } else { crate::casa::linha("atualizar", || { buscar(true); }); } }
/// O clique na barra ou no aviso. Na linha da barra.
pub fn perguntar() {
    let Estado::Ha(n) = estado() else { return };
    use crate::snap::peca;
    peca::adiar(move || if peca::modal(|| unsafe { crate::menu::confirmar(bar::desenhos::de("restart"), &trf("Atualizar para o MacDesk {0}?", &[&n.versao]), tr("Atualizar"), tr("Depois"), 60) }) { trocar(n); });
}

// ---- Buscar ----

pub fn ligar() {
    if crate::ajustes::TESTE.load(SeqCst) { return; }
    crate::casa::linha("atualizar", || {
        std::thread::sleep(Duration::from_secs(60));
        // Se chegou ate aqui, esta versao funciona: a anterior pode ir.
        if let Ok(app) = std::env::current_exe() { let _ = std::fs::remove_file(app.with_extension("velho")); }
        let mut ultima: Option<Instant> = None;
        loop {
            if ultima.is_none_or(|q| q.elapsed() >= HORA) { ultima = Some(Instant::now()); buscar(false); }
            if AVISAR.load(SeqCst) && !banner::ocupada() { AVISAR.store(false, SeqCst); if let Estado::Ha(n) = estado() { bar::entregar(Box::new(move || banner::atualizacao(&n.versao))); } }
            std::thread::sleep(Duration::from_secs(20));
        }
    });
}
fn buscar(pedida: bool) {
    let antes = estado();
    if matches!(antes, Estado::Buscando | Estado::Trocando) { return; }
    if pedida { mudar(Estado::Buscando); }
    let mut t = vec![];
    let r = trazer("versao.json", None, &mut t).and_then(|_| ler(&String::from_utf8_lossy(&t)));
    match r {
        Ok(n) if maior(&n.versao, VERSAO) => { if antes != Estado::Ha(n.clone()) { AVISAR.store(!pedida, SeqCst); } mudar(Estado::Ha(n)); }
        Ok(_) => mudar(Estado::EmDia),
        // Sem internet na busca da hora: a proxima tenta, sem incomodar.
        Err(e) => if pedida { mudar(Estado::Falhou(trf("Não deu para buscar: {0}", &[&e.to_string()]))); },
    }
}
fn ler(t: &str) -> Result<Nova> {
    let j = crate::json::ler(t).ok_or(Error::other(tr("resposta inesperada")))?;
    let c = |n: &str| j.em(n).and_then(|v| v.txt()).unwrap_or("").to_string();
    let n = Nova { versao: c("versao"), resumo: c("sha256").to_lowercase() };
    if partes(&n.versao).is_none() || !assinada(CHAVE, &n, &c("assinatura")) { return Err(Error::other(tr("a versão publicada não tem a assinatura certa"))); }
    Ok(n)
}
fn partes(v: &str) -> Option<[u32; 3]> { let p: Vec<u32> = v.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?; p.try_into().ok() }
fn maior(a: &str, b: &str) -> bool { partes(a) > partes(b) }
/// Direto do GitHub. Enquanto o repositorio for privado, pelo `gh` ja entrado na conta da pessoa: a senha continua com ele.
fn trazer(nome: &str, versao: Option<&str>, sair: &mut Vec<u8>) -> Result<()> {
    let onde = match versao { Some(v) => format!("/{REPO}/releases/download/v{v}/{nome}"), None => format!("/{REPO}/releases/latest/download/{nome}") };
    if baixar::buscar(&onde, sair, &|_| {}).is_ok() { return Ok(()); }
    sair.clear();
    let mut c = std::process::Command::new("gh");
    c.args(["release", "download"]);
    if let Some(v) = versao { c.arg(format!("v{v}")); }
    let r = c.args(["--repo", REPO, "--pattern", nome, "--output", "-"]).stdin(std::process::Stdio::null()).creation_flags(0x0800_0000).output().map_err(|_| Error::other(tr("sem acesso à página das versões")))?;
    if !r.status.success() || r.stdout.is_empty() || r.stdout.len() > MAXIMO { return Err(Error::other(tr("sem acesso à página das versões"))); }
    sair.write_all(&r.stdout)
}

// ---- Conferir ----

fn bytes(h: &str) -> Option<Vec<u8>> { (h.len() % 2 == 0 && h.is_ascii()).then(|| (0..h.len() / 2).map(|i| u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).ok()).collect())? }
fn resumo(b: &[u8]) -> [u8; 32] { let mut r = [0u8; 32]; unsafe { let _ = BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, b, &mut r); } r }
fn hexa(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
/// ECDSA P-256: a chave e X e Y, e a assinatura, r e s.
fn assinada(chave: &str, n: &Nova, assinatura: &str) -> bool {
    let (Some(k), Some(a)) = (bytes(chave), bytes(assinatura)) else { return false };
    if k.len() != 64 || a.len() != 64 || n.resumo.len() != 64 { return false; }
    let mut b = [0x31534345u32.to_le_bytes(), 32u32.to_le_bytes()].concat();
    b.extend(k);
    unsafe {
        let mut h = BCRYPT_KEY_HANDLE::default();
        if BCryptImportKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, None, w!("ECCPUBLICBLOB"), &mut h, &b, 0).is_err() { return false; }
        let sim = BCryptVerifySignature(h, None, &resumo(format!("MacDesk|{}|{}", n.versao, n.resumo).as_bytes()), &a, BCRYPT_FLAGS(0)).is_ok();
        let _ = BCryptDestroyKey(h);
        sim
    }
}

// ---- Trocar ----

fn trocar(n: Nova) {
    if crate::ajustes::TESTE.load(SeqCst) { return; }
    mudar(Estado::Trocando);
    crate::casa::linha("atualizar", move || if let Err(e) = instalar(&n) { mudar(Estado::Falhou(trf("Não deu para atualizar: {0}", &[&e.to_string()]))); });
}
fn instalar(n: &Nova) -> Result<()> {
    let mut b = vec![];
    trazer(PACOTE, Some(&n.versao), &mut b)?;
    if hexa(&resumo(&b)) != n.resumo { return Err(Error::other(tr("o arquivo baixado não confere"))); }
    let app = std::env::current_exe()?;
    por_no_lugar(&app, &b)?;
    crate::instalar::contar_versao(app.parent().unwrap_or(Path::new("")), &n.versao);
    // O novo espera este sair.
    if let Err(e) = std::process::Command::new(&app).args(["--voltar", &std::process::id().to_string(), "--iniciar"]).spawn() { let _ = std::fs::rename(&app, app.with_extension("novo")); let _ = std::fs::rename(app.with_extension("velho"), &app); return Err(e); }
    crate::casa::pedir(crate::casa::Pedido::Sair);
    Ok(())
}
/// O Windows nao deixa apagar um programa aberto, mas deixa mudar o nome. O novo chega inteiro antes de o antigo ser tocado.
pub fn por_no_lugar(app: &Path, b: &[u8]) -> Result<()> {
    let (novo, velho) = (app.with_extension("novo"), app.with_extension("velho"));
    std::fs::write(&novo, b)?;
    let _ = std::fs::remove_file(&velho);
    if app.exists() && let Err(e) = com_calma(|| std::fs::rename(app, &velho)) { let _ = std::fs::remove_file(&novo); return Err(e); }
    if let Err(e) = com_calma(|| std::fs::rename(&novo, app)) { let _ = std::fs::rename(&velho, app); let _ = std::fs::remove_file(&novo); return Err(e); }
    Ok(())
}
/// Um arquivo novo pode ficar preso por instantes, enquanto o antivirus o examina.
pub fn com_calma(f: impl Fn() -> Result<()>) -> Result<()> { let mut r = f(); for _ in 0..16 { if r.is_ok() { break; } std::thread::sleep(Duration::from_millis(250)); r = f(); } r }

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn a_versao_maior() { assert!(maior("0.10.0", "0.9.9") && maior("1.0.0", "0.99.0") && !maior("0.2.0", "0.2.0") && !maior("0.1.9", "0.2.0") && !maior("lixo", "0.0.1") && !maior("1.0", "0.1.0")); }
    #[test] fn o_resumo() { assert_eq!(hexa(&resumo(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"); }
    /// Assinada com a chave de verdade; mudar qualquer parte derruba.
    #[test] fn so_com_a_assinatura() {
        let r = "00".repeat(32);
        let n = Nova { versao: "9.9.9".into(), resumo: r.clone() };
        let a = "6a56e8789c55c315d3145afade9283fa2dd1a2af2f62aef1a2fa65ae0d6294d752ab16c3369929e96c0b65a3a1fb8474a0cabe21c0899a5b43e6ce76b481cc74";
        assert!(assinada(CHAVE, &n, a));
        assert!(!assinada(CHAVE, &Nova { versao: "9.9.8".into(), resumo: r.clone() }, a) && !assinada(CHAVE, &Nova { resumo: "01".repeat(32), ..n.clone() }, a) && !assinada(CHAVE, &n, "") && !assinada(CHAVE, &n, &"00".repeat(64)));
        assert!(ler(&format!(r#"{{"versao":"9.9.9","sha256":"{r}","assinatura":"{a}"}}"#)).is_ok() && ler(&format!(r#"{{"versao":"9.9.8","sha256":"{r}","assinatura":"{a}"}}"#)).is_err() && ler("{}").is_err() && ler("Not Found").is_err());
    }
    #[test] fn troca_e_guarda_a_anterior() {
        let p = std::env::temp_dir().join(format!("macdesk-troca-{}", std::process::id()));
        std::fs::create_dir_all(&p).unwrap();
        let app = p.join("MacDesk.exe");
        std::fs::write(&app, "antigo").unwrap();
        por_no_lugar(&app, b"novo").unwrap();
        assert!(std::fs::read(&app).unwrap() == b"novo" && std::fs::read(p.join("MacDesk.velho")).unwrap() == b"antigo" && !p.join("MacDesk.novo").exists());
        std::fs::remove_dir_all(p).unwrap();
    }
}
