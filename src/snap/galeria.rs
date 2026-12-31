//! Onde as capturas ficam: o arquivo de cada uma e a lista das ultimas, a mesma do app separado.
use super::ajustes;
use super::imagem::Imagem;
use crate::ajustes::TESTE;
use crate::json::{self, J};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::SeqCst;
use std::sync::{Arc, Condvar, Mutex};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};

const MAXIMO: usize = 30;
/// `salvo`: esta na pasta da pessoa; senao, so nos recentes.
#[derive(Clone)]
pub struct Tiro { pub caminho: String, pub salvo: bool, pub filme: bool, pub quando: String, pub k: f32, pub pronto: Arc<(Mutex<bool>, Condvar)> }
impl Tiro {
    /// Ate o arquivo estar inteiro no disco.
    pub fn esperar(&self) { let mut p = self.pronto.0.lock().unwrap(); while !*p { p = self.pronto.1.wait(p).unwrap(); } }
    pub fn pronto(&self) { *self.pronto.0.lock().unwrap() = true; self.pronto.1.notify_all(); }
    /// Para a amostra dos Ajustes e para as fotos.
    pub fn de_mentira() -> Tiro { Tiro { caminho: "Captura.png".into(), salvo: true, filme: false, quando: String::new(), k: 1.0, pronto: Arc::new((Mutex::new(true), Condvar::new())) } }
    pub fn nome(&self) -> String { crate::obra::nome(&self.caminho) }
}
static LISTA: Mutex<Option<Vec<Tiro>>> = Mutex::new(None);

fn soltas() -> PathBuf { ajustes::pasta().join("recentes") }
fn arquivo() -> PathBuf { ajustes::pasta().join("recentes.json") }
pub fn pasta() -> String {
    let p = ajustes::txt("Folder");
    if !p.is_empty() { return p; }
    if TESTE.load(SeqCst) { return ajustes::pasta().join("fotos").display().to_string(); }
    Path::new(&crate::casco::pastas_de_imagens().first().cloned().unwrap_or_default()).join("MacSnap").display().to_string()
}
fn ler(t: &str) -> Vec<Tiro> {
    let Some(J::Lista(v)) = json::ler(t) else { return vec![] };
    v.iter().filter_map(|j| Some(Tiro { caminho: j.em("Path")?.txt()?.into(), salvo: j.em("Saved")?.sim(), filme: j.em("Movie").is_some_and(J::sim), quando: j.em("At").and_then(J::txt).unwrap_or("0001-01-01T00:00:00").into(), k: j.em("Scale").and_then(J::num).unwrap_or(1.0).clamp(0.5, 5.0) as f32, pronto: Arc::new((Mutex::new(true), Condvar::new())) })).collect()
}
fn com<T>(f: impl FnOnce(&mut Vec<Tiro>) -> T) -> T {
    let mut l = LISTA.lock().unwrap();
    f(l.get_or_insert_with(|| ler(&std::fs::read_to_string(arquivo()).unwrap_or_default()).into_iter().filter(|t| Path::new(&t.caminho).exists()).collect()))
}
fn guardar(v: &[Tiro]) {
    let t = J::Lista(v.iter().map(|t| J::Obj(vec![("Path".into(), J::Txt(t.caminho.clone())), ("Saved".into(), J::Sim(t.salvo)), ("Movie".into(), J::Sim(t.filme)), ("At".into(), J::Txt(t.quando.clone())), ("Scale".into(), J::Num(t.k as f64))])).collect()).escrever();
    let _ = std::fs::create_dir_all(ajustes::pasta());
    if std::fs::write(arquivo().with_extension("novo"), t).is_ok() { let _ = std::fs::rename(arquivo().with_extension("novo"), arquivo()); }
}
pub fn todos() -> Vec<Tiro> { com(|v| v.clone()) }

fn agora() -> (String, String) {
    unsafe {
        let t = GetLocalTime();
        let mut z = TIME_ZONE_INFORMATION::default();
        let q = GetTimeZoneInformation(&mut z);
        let m = -(z.Bias + if q == 2 { z.DaylightBias } else { z.StandardBias });
        let dia = format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay);
        (format!("{dia} {:02}.{:02}.{:02}", t.wHour, t.wMinute, t.wSecond), format!("{dia}T{:02}:{:02}:{:02}.{:03}{}{:02}:{:02}", t.wHour, t.wMinute, t.wSecond, t.wMilliseconds, if m < 0 { '-' } else { '+' }, m.abs() / 60, m.abs() % 60))
    }
}
/// Um nome livre, com a data. O arquivo ja nasce vazio, para o nome nao ser de mais ninguem.
pub fn novo_caminho(ext: &str, filme: bool, salvo: bool) -> std::io::Result<String> {
    let p = if salvo { PathBuf::from(pasta()) } else { soltas() };
    std::fs::create_dir_all(&p)?;
    let nome = format!("{} {}", if filme { "Gravação" } else { "Captura" }, agora().0);
    for i in 1.. {
        let c = p.join(if i == 1 { format!("{nome}.{ext}") } else { format!("{nome} ({i}).{ext}") });
        match std::fs::File::create_new(&c) { Ok(_) => return Ok(c.display().to_string()), Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {} Err(e) => return Err(e) }
    }
    unreachable!()
}
/// O tiro ja vale; quem chama grava o arquivo e avisa com `pronto`.
pub fn nova_foto(i: &Imagem, k: f32) -> std::io::Result<Tiro> {
    let salvo = ajustes::sim("AutoSave");
    // JPG nao tem transparencia: uma janela com sombra vai sempre em PNG.
    let c = novo_caminho(if ajustes::txt("Format") == "Jpg" && !i.alfa { "jpg" } else { "png" }, false, salvo)?;
    Ok(entrar(Tiro { caminho: c, salvo, filme: false, quando: agora().1, k, pronto: Default::default() }))
}
pub fn novo_filme(caminho: String) -> Tiro { let t = Tiro { caminho, salvo: true, filme: true, quando: agora().1, k: 1.0, pronto: Default::default() }; t.pronto(); entrar(t) }
fn entrar(t: Tiro) -> Tiro {
    com(|v| {
        v.insert(0, t.clone());
        // So apaga o que nunca foi para a pasta da pessoa.
        for s in v.split_off(v.len().min(MAXIMO)) { if !s.salvo && Path::new(&s.caminho).parent() == Some(&soltas()) { let _ = std::fs::remove_file(&s.caminho); } }
        guardar(v);
    });
    t
}
pub fn esquecer(caminho: &str) { com(|v| { v.retain(|t| t.caminho != caminho); guardar(v); }); }
/// O mesmo arquivo, com o que a pessoa mudou.
pub fn trocar(t: &Tiro, i: &Imagem) -> std::io::Result<()> { t.esperar(); i.gravar(&t.caminho) }
/// Leva dos recentes para a pasta da pessoa.
pub fn salvar(t: &Tiro) -> std::io::Result<Tiro> {
    if t.salvo { return Ok(t.clone()); }
    t.esperar();
    let ext = Path::new(&t.caminho).extension().map_or("png".into(), |e| e.to_string_lossy().to_string());
    let para = novo_caminho(&ext, t.filme, true)?;
    // A pasta pode estar em outro disco.
    if std::fs::rename(&t.caminho, &para).is_err() { std::fs::copy(&t.caminho, &para)?; let _ = std::fs::remove_file(&t.caminho); }
    let n = Tiro { caminho: para, salvo: true, ..t.clone() };
    com(|v| { if let Some(x) = v.iter_mut().find(|x| x.caminho == t.caminho) { *x = n.clone(); } guardar(v); });
    Ok(n)
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn le_a_lista_do_app_antigo() {
        let v = ler(r#"[{"Path":"C:\\a\\x.png","Saved":true,"Movie":false,"At":"2026-12-31T01:53:37.4056594-03:00","Scale":1.5},null,{"Saved":true}]"#);
        assert_eq!((v.len(), v[0].nome().as_str(), v[0].salvo, v[0].k), (1, "x.png", true, 1.5));
        assert!(ler("lixo").is_empty());
    }
}
