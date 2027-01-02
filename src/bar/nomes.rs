//! Descobre qual icone da colecao e o de um programa, juntando o que o Windows sabe dele.
use crate::idioma::tr;
use super::ajustes;
use super::programas;
use crate::files::pasta::sem_acento;
use crate::json::J;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, LazyLock, Mutex};

const RUIDO: &str = " x64 x86 amd64 arm64 64bit 32bit bit bits win64 win32 win shipping launcher client cliente desktop app application aplicativo community professional enterprise ultimate standard premium edition extreme portable beta alpha preview insiders insider canary nightly stable release lts browser navegador for para windows pc software inc llc ltd corporation classic new gui ui exe main helper cc ";
const CASAS: &str = " microsoft windows adobe google mozilla jetbrains autodesk apple the ";
fn ha(lista: &str, p: &str) -> bool { lista.contains(&format!(" {p} ")) }
pub fn simples(t: &str) -> String { t.chars().map(sem_acento).flat_map(char::to_lowercase).collect() }
/// So letras, numeros e os sinais que distinguem um nome: "Notepad++" e "C#".
pub fn junto(t: &str) -> String { simples(t).chars().filter(|c| c.is_alphanumeric() || "+#".contains(*c)).collect() }
/// "WhatsAppDesktop" vira "Whats App Desktop".
fn separar(t: &str) -> String {
    let c: Vec<char> = t.chars().collect();
    let mut s = String::new();
    for i in 0..c.len() { if i > 0 && c[i].is_ascii_uppercase() && (c[i - 1].is_ascii_lowercase() || c[i - 1].is_ascii_digit() || c[i - 1].is_ascii_uppercase() && c.get(i + 1).is_some_and(|x| x.is_ascii_lowercase())) { s.push(' '); } s.push(c[i]); }
    s
}
fn palavras(t: &str) -> Vec<String> {
    let (mut s, mut fecha) = (String::new(), None);
    for c in simples(t).chars() { match (fecha, c) { (Some(f), c) => if f == c { fecha = None; s.push(' '); }, (None, '(') => fecha = Some(')'), (None, '[') => fecha = Some(']'), (None, '®' | '™' | '©') => s.push(' '), (None, c) => s.push(c) } }
    s.split(|c: char| c.is_whitespace() || "_-–—:|/\\,".contains(c)).map(|p| p.trim_matches(['.', '\'', '"', '!']).to_string()).filter(|p| !p.is_empty()).collect()
}
fn versao(p: &str) -> bool { let p = p.strip_prefix('v').unwrap_or(p); let p = p.strip_suffix(|c: char| c.is_ascii_lowercase()).unwrap_or(p); !p.is_empty() && p.split('.').all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) }
/// Do nome inteiro ao mais enxuto: "Adobe Photoshop 2027 (Beta)" passa por "adobephotoshop" e "photoshop".
fn variantes(t: &str) -> Vec<String> {
    if t.trim().is_empty() { return vec![]; }
    let (mut v, p) = (vec![junto(t)], palavras(t));
    for f in (1..=p.len()).rev() {
        v.push(junto(&p[..f].concat()));
        if f > 1 && ha(CASAS, &p[0]) { v.push(junto(&p[1..f].concat())); }
        if !ha(RUIDO, &p[f - 1]) && !versao(&p[f - 1]) { break; }
    }
    v
}

// ---- A colecao ----

#[derive(Default)]
struct Colecao { exatos: HashMap<String, String>, parecidos: HashMap<String, String> }
static COLECAO: Mutex<Option<Arc<Colecao>>> = Mutex::new(None);
static ESCOLHAS: Mutex<Option<Arc<HashMap<String, String>>>> = Mutex::new(None);
static SABIDOS: Mutex<Option<HashMap<String, Arc<Fatos>>>> = Mutex::new(None);
static CONHECIDOS: LazyLock<HashMap<String, &str>> = LazyLock::new(|| include_str!("conhecidos.txt").split([';', '\n']).filter_map(|e| e.trim().split_once('=')).map(|(a, b)| (a.to_lowercase(), b)).collect());
fn colecao() -> Arc<Colecao> {
    COLECAO.lock().unwrap().get_or_insert_with(|| {
        let mut v: Vec<String> = std::fs::read_dir(ajustes::pasta().join("icones")).into_iter().flatten().flatten().filter_map(|f| f.file_name().into_string().ok()?.strip_suffix(".png").map(str::to_string)).collect();
        v.sort_by_key(|n| n.to_lowercase());
        let mut c = Colecao::default();
        for n in v { c.exatos.entry(n.to_lowercase()).or_insert(n.clone()); c.parecidos.entry(junto(&n)).or_insert(n); }
        Arc::new(c)
    }).clone()
}
/// Chave do programa e nome do icone escolhido; vazio e o do proprio programa.
fn escolhas() -> Arc<HashMap<String, String>> {
    ESCOLHAS.lock().unwrap().get_or_insert_with(|| { let Some(J::Lista(v)) = ajustes::ler("icones.json") else { return Default::default() }; Arc::new(v.iter().filter_map(|j| Some((j.em("Key")?.txt()?.to_string(), j.em("Icon")?.txt()?.to_string()))).collect()) }).clone()
}
/// A pasta de icones ou as escolhas mudaram.
pub fn esquecer() { *COLECAO.lock().unwrap() = None; *ESCOLHAS.lock().unwrap() = None; }

// ---- O que se sabe de um programa ----

/// `exe` e vazio nos programas da loja.
#[derive(Default, Debug)]
pub struct Fatos { id: String, pub exe: String, jogo: Option<String>, produto: String, descricao: String, empresa: String }
pub fn fatos(chave: &str) -> Arc<Fatos> {
    let c = chave.to_lowercase();
    if let Some(f) = SABIDOS.lock().unwrap().get_or_insert_default().get(&c) { return f.clone(); }
    let f = Arc::new(ler_fatos(chave));
    SABIDOS.lock().unwrap().get_or_insert_default().insert(c, f.clone());
    f
}
fn ler_fatos(chave: &str) -> Fatos {
    let exe = caminho(chave);
    if exe.is_empty() { return Fatos { id: pacote(chave).into(), ..Default::default() }; }
    let mut v = crate::task::icones::campos(&programas::arquivo(&exe), &["ProductName", "FileDescription", "CompanyName"]).into_iter();
    let mut p = || v.next().unwrap_or_default();
    Fatos { id: Path::new(&exe).file_stem().map_or(String::new(), |n| n.to_string_lossy().into()), jogo: jogo(&exe), produto: p(), descricao: p(), empresa: p(), exe }
}
fn caminho(chave: &str) -> String {
    if chave.contains(":\\") { return chave.into(); }
    if chave.contains('!') || chave.contains("_crx_") || chave.starts_with("macbar:") || chave.starts_with("macdesk:") { return String::new(); }
    let (alvo, args) = programas::ligacao(&format!("shell:AppsFolder\\{chave}"));
    let b = alvo.to_lowercase();
    if (b.ends_with(".exe") || b.ends_with(".msc")) && Path::new(&alvo).is_file() && puro(&alvo, &args) { programas::desembrulhar(&alvo, &args) } else { String::new() }
}
/// O atalho abre o proprio programa? Com argumentos de verdade e outra coisa: "Prompt do Node.js" e o cmd.
pub fn puro(alvo: &str, args: &str) -> bool {
    let opcao = |p: &str| { let q = p.trim_start_matches(['-', '/']); let letra = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || "_-".contains(c)); q.len() < p.len() && match q.split_once('=') { Some((a, b)) => letra(a) && letra(b), None => letra(q) } };
    let dentro = Path::new(alvo).parent().map_or(String::new(), |p| format!("{}\\", p.display()).to_lowercase());
    args.split_whitespace().all(opcao) || args.contains("--processStart") || !dentro.is_empty() && args.trim().trim_matches('"').to_lowercase().starts_with(&dentro)
}
/// O programa que um arquivo abre, com a mesma chave da dock. Um atalho que nao da em um programa sozinho responde por si.
pub fn do_arquivo(a: &str) -> Option<String> {
    let b = a.to_lowercase();
    if b.ends_with(".exe") { return Some(programas::normal(a)); }
    if b.ends_with(".url") || b.ends_with(".appref-ms") { return Some(a.into()); }
    if !b.ends_with(".lnk") { return None; }
    let (alvo, args) = programas::ligacao(a);
    Some(if alvo.to_lowercase().ends_with(".exe") && Path::new(&alvo).is_file() && puro(&alvo, &args) { programas::desembrulhar(&alvo, &args) } else { a.into() })
}
/// nome_assinatura!App vira nome.
fn pacote(chave: &str) -> &str { let Some((f, _)) = chave.split_once('!') else { return chave }; f.rfind('_').filter(|c| *c > 0).map_or(f, |c| &f[..c]) }
/// O executavel dos jogos muda de nome entre versoes; a pasta de instalacao nao.
fn jogo(exe: &str) -> Option<String> {
    let b = exe.to_ascii_lowercase();
    ["steamapps\\common", "xboxgames", "epic games", "gog games", "gog galaxy\\games", "ea games", "ubisoft game launcher\\games", "riot games", "games", "jogos"].iter().filter_map(|m| { let m = format!("\\{m}\\"); let i = b.find(&m)?; let r = &exe[i + m.len()..]; Some((i, r[..r.find('\\')?].to_string())) }).filter(|j| !j.1.is_empty()).min_by_key(|j| j.0).map(|j| j.1)
}
/// O mesmo programa por qualquer caminho: a pasta de alguns muda a cada atualizacao.
pub fn mesmo(chave: &str) -> String { let f = fatos(chave); if f.exe.is_empty() { chave.to_lowercase() } else { sem_versao(&f.exe).to_lowercase() } }
fn sem_versao(exe: &str) -> String {
    let p: Vec<&str> = exe.split('\\').collect();
    let mut s = String::new();
    for (i, t) in p.iter().enumerate() {
        if i + 1 == p.len() || i == 0 { if i > 0 { s.push('\\'); } s += t; continue; }
        let numeros = |q: &str| { let q = q.strip_prefix(['v', 'V']).unwrap_or(q); q.contains('.') && q.split('.').all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) };
        if numeros(t) { continue; }
        let corte = t.char_indices().map(|c| c.0).find(|c| { let q = &t[*c..]; numeros(q) || q.starts_with([' ', '-', '_']) && numeros(&q[1..]) }).unwrap_or(t.len());
        let mut t = t[..corte].to_string();
        let ano = (0..t.len()).find(|i| t.is_char_boundary(*i) && t[*i..].starts_with("20") && t.as_bytes().get(i + 2..i + 4).is_some_and(|b| b.iter().all(u8::is_ascii_digit)) && { let fora = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric() && c != '_'); fora(t[..*i].chars().last()) && fora(t[i + 4..].chars().next()) });
        if let Some(i) = ano { let de = if t[..i].ends_with([' ', '-']) { i - 1 } else { i }; t.replace_range(de..i + 4, ""); }
        s.push('\\'); s += &t;
    }
    s
}

// ---- A escolha ----

/// De onde vem o icone de um programa: da busca pelo nome, ou do que a pessoa escolheu.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fonte { Sozinho, Colecao, Imagem, Original }
pub fn olhar(chave: &str, nome: &str) -> (Fonte, Option<String>) {
    if proprio(chave).is_some() { return (Fonte::Imagem, None); }
    let c = colecao();
    if let Some(e) = escolhas().get(&mesmo(chave)) { if e.is_empty() { return (Fonte::Original, None); } if let Some(n) = c.exatos.get(&e.to_lowercase()) { return (Fonte::Colecao, Some(n.clone())); } }
    (Fonte::Sozinho, if ajustes::sim("IconPack") { procurar(&c, chave, nome, &fatos(chave)) } else { None })
}
/// Todos os da colecao, em ordem.
pub fn todos() -> Arc<Vec<String>> { let mut v: Vec<String> = colecao().exatos.values().cloned().collect(); v.sort_by_cached_key(|n| simples(n)); Arc::new(v) }
/// `icone`: o nome de um da colecao; vazio, o do proprio programa; nada, volta ao automatico.
pub fn escolher(chave: &str, nome: &str, icone: Option<&str>) {
    for a in arquivos_proprios(chave) { let _ = std::fs::remove_file(a); }
    anotar(chave, nome, icone);
}
fn anotar(chave: &str, nome: &str, icone: Option<&str>) {
    let m = mesmo(chave);
    let mut v = match ajustes::ler("icones.json") { Some(J::Lista(v)) => v, _ => vec![] };
    v.retain(|j| j.em("Key").and_then(|k| k.txt()) != Some(&m));
    if let Some(i) = icone { v.push(J::Obj([("Key", m.as_str()), ("Name", nome), ("Icon", i)].map(|(c, t)| (c.to_string(), J::Txt(t.into()))).to_vec())); }
    v.sort_by_cached_key(|j| simples(j.em("Name").and_then(|n| n.txt()).unwrap_or("")));
    ajustes::gravar("icones.json", &J::Lista(v));
    esquecer();
}
/// Uma imagem da pessoa, guardada ate 512 pontos.
pub fn por_imagem(chave: &str, arquivo: &str) -> Result<(), String> {
    let i = if arquivo.to_lowercase().ends_with(".svg") { crate::snap::imagem::vetor(arquivo, 512)? } else { crate::snap::imagem::Imagem::abrir(arquivo).ok_or(tr("o arquivo não é uma imagem que dê para abrir"))? };
    let maior = i.w.max(i.h);
    let i = if maior > 512 { i.reduzir(512.0 / maior as f64) } else { i };
    if ajustes::SO_LER.load(std::sync::atomic::Ordering::SeqCst) { return Ok(()); }
    let b = i.png().map_err(|e| e.message())?;
    let a = &arquivos_proprios(chave)[0];
    let _ = std::fs::create_dir_all(ajustes::pasta().join("proprios"));
    std::fs::write(a.with_extension("tmp"), b).and_then(|_| std::fs::rename(a.with_extension("tmp"), a)).map_err(|e| e.to_string())?;
    anotar(chave, "", None);
    Ok(())
}
/// Parecidos, os melhores primeiro, para a pessoa escolher.
pub fn sugerir(chave: &str, nome: &str, quantos: usize) -> Vec<String> {
    let (c, f) = (colecao(), fatos(chave));
    let sabido = CONHECIDOS.get(&f.id.to_lowercase()).copied().unwrap_or("");
    let p: std::collections::HashSet<String> = [nome, f.jogo.as_deref().unwrap_or(""), &f.produto, &f.descricao, sabido, &separar(&f.id)].iter().flat_map(|t| palavras(t)).filter(|p| p.chars().count() > 1).collect();
    let inteiro = junto(nome);
    let nota = |i: &str| { let v = palavras(i); let (tudo, bate) = (v.iter().map(|p| p.chars().count()).sum::<usize>(), v.iter().filter(|x| p.contains(*x)).map(|p| p.chars().count()).sum::<usize>()); let j = junto(i); let perto = if inteiro.chars().count() > 3 && j.chars().count() > 3 && (inteiro.starts_with(&j) || j.starts_with(&inteiro)) { 6 } else { 0 }; if bate + perto == 0 { 0.0 } else { (bate + perto) as f64 + 4.0 * bate as f64 / tudo.max(1) as f64 } };
    let mut v: Vec<(f64, &String)> = c.exatos.values().map(|n| (nota(n), n)).filter(|n| n.0 >= 5.0).collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.chars().count().cmp(&b.1.chars().count())).then(a.1.cmp(b.1)));
    let mut r: Vec<String> = procurar(&c, chave, nome, &f).into_iter().collect();
    for (_, n) in v { if r.len() >= quantos { break; } if !r.contains(n) { r.push(n.clone()); } }
    r
}
pub enum Icone { /** Da colecao. */ Deste(String), /** Uma imagem da pessoa. */ Proprio(String), Original }
pub fn qual(chave: &str, nome: &str) -> Icone {
    if let Some(a) = proprio(chave) { return Icone::Proprio(a); }
    let c = colecao();
    if let Some(e) = escolhas().get(&mesmo(chave)) { if e.is_empty() { return Icone::Original; } if let Some(n) = c.exatos.get(&e.to_lowercase()) { return Icone::Deste(n.clone()); } }
    if !ajustes::sim("IconPack") { return Icone::Original; }
    procurar(&c, chave, nome, &fatos(chave)).map_or(Icone::Original, Icone::Deste)
}
fn proprio(chave: &str) -> Option<String> {
    let p = ajustes::pasta().join("proprios");
    if !p.is_dir() { return None; }
    arquivos_proprios(chave).into_iter().find(|a| a.is_file()).map(|a| a.display().to_string())
}
/// O de agora e o de versoes antigas do MacBar.
fn arquivos_proprios(chave: &str) -> [std::path::PathBuf; 2] { [mesmo(chave), chave.to_lowercase()].map(|c| ajustes::pasta().join("proprios").join(format!("{}.png", &resumo(&c)[..24]))) }
fn resumo(t: &str) -> String {
    use windows::Win32::Security::Cryptography::*;
    let mut r = [0u8; 32];
    unsafe { let _ = BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, t.as_bytes(), &mut r); }
    r.iter().map(|b| format!("{b:02X}")).collect()
}
fn procurar(c: &Colecao, _chave: &str, nome: &str, f: &Fatos) -> Option<String> {
    let exato = |n: &str| c.exatos.get(&n.trim().to_lowercase()).cloned();
    let primeiro = |t: &str| variantes(t).iter().filter(|v| v.chars().count() > 1).find_map(|v| c.parecidos.get(v).cloned());
    if let Some(n) = exato(nome) { return Some(n); }
    if let Some(n) = CONHECIDOS.get(&f.id.to_lowercase()).and_then(|n| exato(n)) { return Some(n); }
    if f.exe.to_lowercase().ends_with("\\microsoft visual studio\\installer\\setup.exe") { return exato("Visual Studio Installer"); }
    let b = f.id.to_lowercase();
    let instala = ["unins", "uninst", "setup", "install", "update", "crash"].iter().any(|p| b.starts_with(p));
    // O nome do arquivo sozinho engana: precisa aparecer tambem na pasta ou nos dados do programa.
    let por_arquivo = || {
        let volta = junto(&format!("{} {} {} {}", Path::new(&f.exe).parent().map_or(String::new(), |p| p.display().to_string()), f.produto, f.descricao, f.empresa));
        variantes(&f.id).into_iter().chain(variantes(&separar(&f.id))).filter(|v| v.chars().count() > 2 && (f.exe.is_empty() || volta.contains(v.as_str()))).find_map(|v| c.parecidos.get(&v).cloned())
    };
    primeiro(nome).or_else(|| primeiro(f.jogo.as_deref()?)).or_else(|| if instala { None } else { primeiro(&f.produto).or_else(|| primeiro(&f.descricao)).or_else(por_arquivo) })
        // "Claude - Conta 2" e o Claude.
        .or_else(|| nome.find(" - ").filter(|c| *c > 0).and_then(|c| primeiro(&nome[..c])))
}

#[cfg(test)]
mod testes {
    use super::*;
    fn de(v: &[&str]) -> Colecao { let mut c = Colecao::default(); for n in v { c.exatos.insert(n.to_lowercase(), n.to_string()); c.parecidos.insert(junto(n), n.to_string()); } c }
    #[test] fn nomes_enxutos() {
        assert_eq!(junto("Notepad++ é C#"), "notepad++ec#");
        assert_eq!(separar("WhatsAppDesktop"), "Whats App Desktop");
        let v = variantes("Adobe Photoshop 2027 (Beta)");
        assert!(v.contains(&"adobephotoshop".to_string()) && v.contains(&"photoshop".to_string()), "{v:?}");
        assert!(!variantes("Path of Exile").contains(&"pathof".to_string()));
    }
    #[test] fn acha_o_icone() {
        let c = de(&["Adobe Photoshop", "Claude", "Google Chrome", "Fallout 4", "Files"]);
        let f = |id: &str, exe: &str| Fatos { id: id.into(), exe: exe.into(), jogo: jogo(exe), ..Default::default() };
        assert_eq!(procurar(&c, "", "Adobe Photoshop 2027", &f("Photoshop", "C:\\a\\Photoshop.exe")).as_deref(), Some("Adobe Photoshop"));
        assert_eq!(procurar(&c, "", "Claude - Conta 2", &f("x", "")).as_deref(), Some("Claude"));
        assert_eq!(procurar(&c, "", "zzz", &f("chrome", "C:\\a\\chrome.exe")).as_deref(), Some("Google Chrome"));
        assert_eq!(procurar(&c, "", "zzz", &f("qq", "D:\\Steam\\steamapps\\common\\Fallout 4\\qq.exe")).as_deref(), Some("Fallout 4"));
        assert_eq!(procurar(&c, "", "zzz", &f("files", "C:\\nada\\files.exe")), None);
    }
    #[test] fn a_versao_nao_muda_quem_e() {
        assert_eq!(sem_versao("C:\\Program Files\\Adobe\\Adobe Illustrator 2027\\Support\\Illustrator.exe"), "C:\\Program Files\\Adobe\\Adobe Illustrator\\Support\\Illustrator.exe");
        assert_eq!(sem_versao("C:\\Google\\Drive\\99.0.1.0\\GoogleDriveFS.exe"), "C:\\Google\\Drive\\GoogleDriveFS.exe");
        assert_eq!(sem_versao("C:\\Blender Foundation\\Blender 5.1\\blender.exe"), "C:\\Blender Foundation\\Blender\\blender.exe");
        assert_eq!(pacote("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"), "SpotifyAB.SpotifyMusic");
        assert!(puro("C:\\a\\b.exe", "--source-shortcut-location=x") && !puro("C:\\w\\cmd.exe", "/k \"C:\\node\\vars.bat\""));
        assert_eq!(&resumo("abc")[..8], "BA7816BF");
    }
}
