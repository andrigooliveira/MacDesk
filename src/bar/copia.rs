//! Os ajustes em um arquivo so, para levar a outro computador. Os caminhos dentro da pasta da pessoa viram uma marca, que la vira a pasta de quem importou.
//! As buscas recentes ficam de fora: contam o que a pessoa fez, e nao como ela gosta do MacBar.
use super::ajustes;
use crate::files::inflar::soma;
use crate::files::zip;
use crate::idioma::tr;
use crate::json::{self, J};
use std::io::{Error, ErrorKind, Result, Write};
use std::path::Path;

const CASA: &str = "%USERPROFILE%"; const PROPRIOS: &str = "proprios/"; const MAXIMO: u64 = 40 << 20;
const NOMES: [&str; 6] = ["settings.json", "dock.json", "inicio.json", "pastas.json", "icones.json", "idioma.txt"];
#[derive(Debug)]
pub struct Pacote { arquivos: Vec<(String, Vec<u8>)>, /** Programas da dock que nao estao aqui. */ pub faltam: usize }
fn erro(t: &'static str) -> Error { Error::new(ErrorKind::InvalidData, tr(t)) }
fn casa() -> String { std::env::var("USERPROFILE").unwrap_or_default() }
/// Troca um comeco de caminho em todos os textos, sem diferenca de maiusculas.
fn trocar(j: J, de: &str, para: &str) -> J {
    match j {
        J::Txt(t) => J::Txt(match t.get(..de.len()) { Some(c) if !de.is_empty() && c.eq_ignore_ascii_case(de) && matches!(t.as_bytes().get(de.len()), None | Some(b'\\')) => format!("{para}{}", &t[de.len()..]), _ => t }),
        J::Lista(v) => J::Lista(v.into_iter().map(|j| trocar(j, de, para)).collect()),
        J::Obj(v) => J::Obj(v.into_iter().map(|(c, j)| (c, trocar(j, de, para))).collect()),
        j => j,
    }
}
fn figura(n: &str) -> bool { n.strip_prefix(PROPRIOS).and_then(|n| n.strip_suffix(".png")).is_some_and(|n| n.len() == 24 && n.bytes().all(|b| b.is_ascii_hexdigit())) }

/// Um zip sem compressao: sao poucos textos, e as figuras ja vem comprimidas.
fn juntar(v: &[(String, Vec<u8>)]) -> Vec<u8> {
    let (mut s, mut fim) = (vec![], vec![]);
    for (n, b) in v {
        let onde = s.len() as u32;
        // Versao, marcas (nome em UTF-8), jeito, hora, data, soma e os dois tamanhos: iguais no arquivo e no indice.
        let mut meio = vec![];
        for x in [20u16, 0x800, 0, 0, 0x21] { meio.extend(x.to_le_bytes()); }
        for x in [soma(0, b), b.len() as u32, b.len() as u32] { meio.extend(x.to_le_bytes()); }
        meio.extend((n.len() as u16).to_le_bytes()); meio.extend([0, 0]);
        s.extend(b"PK\x03\x04"); s.extend(&meio); s.extend(n.as_bytes()); s.extend(b);
        fim.extend(b"PK\x01\x02"); fim.extend(20u16.to_le_bytes()); fim.extend(&meio); fim.extend([0; 10]); fim.extend(onde.to_le_bytes()); fim.extend(n.as_bytes());
    }
    let (onde, n) = (s.len() as u32, v.len() as u16);
    let t = fim.len() as u32;
    s.extend(fim); s.extend(b"PK\x05\x06\0\0\0\0"); s.extend(n.to_le_bytes()); s.extend(n.to_le_bytes()); s.extend(t.to_le_bytes()); s.extend(onde.to_le_bytes()); s.extend([0, 0]);
    s
}
pub fn salvar(arquivo: &str) -> Result<()> { salvar_de(&ajustes::pasta(), arquivo) }
fn salvar_de(pasta: &Path, arquivo: &str) -> Result<()> {
    let mut v = vec![];
    for n in NOMES {
        let Ok(t) = std::fs::read_to_string(pasta.join(n)) else { if n == NOMES[0] { v.push((n.into(), b"{}".to_vec())); } continue };
        let b = if n.ends_with(".json") { let Some(j) = json::ler(t.trim_start_matches('\u{FEFF}')) else { continue }; trocar(j, &casa(), CASA).escrever().into_bytes() } else { t.into_bytes() };
        v.push((n.to_string(), b));
    }
    for f in std::fs::read_dir(pasta.join("proprios")).into_iter().flatten().flatten() { let n = format!("{PROPRIOS}{}", f.file_name().to_string_lossy()); if figura(&n) { v.push((n, std::fs::read(f.path())?)); } }
    let novo = format!("{arquivo}.tmp");
    let mut f = std::fs::File::create(&novo)?;
    f.write_all(&juntar(&v))?;
    drop(f);
    std::fs::rename(&novo, arquivo).inspect_err(|_| { let _ = std::fs::remove_file(&novo); })
}

/// Um caminho de rede faria este computador se apresentar a outro so de conferir.
fn daqui(c: &str) -> bool { let b = c.as_bytes(); b.len() > 3 && b[0].is_ascii_alphabetic() && &b[1..3] == b":\\" && !c.contains('"') }
fn existe(chave: &str) -> bool {
    if chave.contains('"') { return false; }
    if chave.contains(":\\") { return daqui(chave) && Path::new(&super::programas::arquivo(chave)).exists(); }
    if chave.starts_with("macdesk:") || chave.starts_with("macbar:") { return true; }
    // O Windows chama alguns programas pela pasta onde foram instalados: "{6D80...}\\Steam\\Steam.exe".
    let resto = match chave.strip_prefix('{').and_then(|c| c.split_once("}\\")) { Some((id, r)) if id.len() == 36 && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') && !r.split('\\').any(|p| p.is_empty() || p == "..") => r, Some(_) => return false, None if chave.contains('\\') => return false, None => chave };
    !resto.contains('/') && crate::casco::nome_de(&format!("shell:AppsFolder\\{chave}")).is_some()
}
/// Confere tudo antes de trocar qualquer coisa. So passam os nomes conhecidos, e so os programas e as pastas que existem aqui.
pub fn ler(arquivo: &str) -> Result<Pacote> { conferir(zip::na_memoria(arquivo, &|n| NOMES.contains(&n) || figura(n), MAXIMO)?, &existe) }
fn conferir(v: Vec<(String, Vec<u8>)>, existe: &dyn Fn(&str) -> bool) -> Result<Pacote> {
    if !v.iter().any(|a| a.0 == NOMES[0]) { return Err(erro("este arquivo não é de ajustes do MacBar")); }
    let (mut arquivos, mut faltam) = (vec![], 0);
    for (n, b) in v {
        if !n.ends_with(".json") { arquivos.push((n, b)); continue; }
        let j = std::str::from_utf8(&b).ok().and_then(|t| json::ler(t.trim_start_matches('\u{FEFF}'))).ok_or_else(|| erro("o arquivo está danificado"))?;
        let j = trocar(j, CASA, &casa());
        let j = match (n.as_str(), j) {
            ("settings.json", J::Obj(v)) => J::Obj(v),
            ("settings.json", _) => return Err(erro("o arquivo está danificado")),
            (_, J::Lista(mut l)) => {
                // Aqui os caminhos se guardam em minusculas, e a pasta da pessoa pode ter voltado com maiusculas.
                if n == "icones.json" { for j in &mut l { if let J::Obj(v) = j { for (c, j) in v { if c == "Key" { if let J::Txt(t) = j { *t = t.to_lowercase(); } } } } } }
                let antes = l.len();
                let t = |j: &J, c: &str| j.em(c).and_then(|k| k.txt()).unwrap_or("").to_string();
                let l: Vec<J> = l.into_iter().filter(|j| match n.as_str() { "icones.json" => !t(j, "Key").is_empty(), "pastas.json" => { let p = t(j, "Path"); daqui(&p) && Path::new(&p).is_dir() } _ => existe(&t(j, "Key")) }).collect();
                if n == "dock.json" { faltam = antes - l.len(); }
                J::Lista(l)
            }
            _ => return Err(erro("o arquivo está danificado")),
        };
        arquivos.push((n, j.escrever().into_bytes()));
    }
    Ok(Pacote { arquivos, faltam })
}
/// Os de agora vao para uma pasta ao lado, e entram os do arquivo.
pub fn aplicar(p: &Pacote) -> Result<()> { aplicar_em(&ajustes::pasta(), p) }
fn aplicar_em(pasta: &Path, p: &Pacote) -> Result<()> {
    let antes = pasta.join("antes-de-importar");
    if antes.is_dir() { std::fs::remove_dir_all(&antes)?; }
    std::fs::create_dir_all(antes.join("proprios"))?;
    for n in NOMES { if pasta.join(n).is_file() { std::fs::copy(pasta.join(n), antes.join(n))?; } }
    let figuras = pasta.join("proprios");
    std::fs::create_dir_all(&figuras)?;
    for f in std::fs::read_dir(&figuras)?.flatten() { if f.path().extension().is_some_and(|e| e == "png") { std::fs::rename(f.path(), antes.join("proprios").join(f.file_name()))?; } }
    for (n, b) in &p.arquivos { std::fs::write(pasta.join(n), b)?; }
    // O que o arquivo nao tem volta ao padrao, em vez de misturar com o que havia aqui. A dock fica: sem o arquivo ela seria refeita.
    for n in NOMES { if !["dock.json", "idioma.txt"].contains(&n) && !p.arquivos.iter().any(|a| a.0 == n) && pasta.join(n).is_file() { std::fs::remove_file(pasta.join(n))?; } }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn vai_e_volta() {
        let base = std::env::temp_dir().join(format!("macbar-copia-{}", std::process::id()));
        let (a, b) = (base.join("a"), base.join("b"));
        std::fs::create_dir_all(a.join("proprios")).unwrap(); std::fs::create_dir_all(b.join("proprios")).unwrap();
        let c = casa();
        let caminho = format!("{c}\\x.exe").replace('\\', "\\\\");
        std::fs::write(a.join("settings.json"), "{\"IconSize\": 41, \"Outro\": [1]}").unwrap();
        std::fs::write(a.join("dock.json"), format!("[{{\"Key\":\"{caminho}\",\"Name\":\"X\"}},{{\"Key\":\"sumido\",\"Name\":\"S\"}}]")).unwrap();
        std::fs::write(a.join("buscas.json"), "[]").unwrap();
        let fig = "0123456789ABCDEF01234567.png";
        std::fs::write(a.join("proprios").join(fig), [7u8; 900]).unwrap(); std::fs::write(a.join("proprios/x.png"), b"n").unwrap();
        let z = base.join("t.macbar").display().to_string();
        salvar_de(&a, &z).unwrap();
        let cru = zip::na_memoria(&z, &|_| true, MAXIMO).unwrap();
        assert_eq!(cru.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["settings.json", "dock.json", "proprios/0123456789ABCDEF01234567.png"]);
        assert!(String::from_utf8_lossy(&cru[1].1).contains("%USERPROFILE%"));
        let p = conferir(cru, &|k| k != "sumido").unwrap();
        assert_eq!(p.faltam, 1);
        let i = format!("[{{\"Key\":\"%USERPROFILE%\\\\pasta\",\"Name\":\"P\",\"Icon\":\"Jogos\"}}]");
        let q = conferir(vec![("settings.json".into(), b"{}".to_vec()), ("icones.json".into(), i.into_bytes())], &|_| true).unwrap();
        assert!(String::from_utf8_lossy(&q.arquivos[1].1).contains(&format!("{c}\\pasta").to_lowercase().replace('\\', "\\\\")));
        std::fs::write(b.join("settings.json"), "{}").unwrap(); std::fs::write(b.join("inicio.json"), "[]").unwrap(); std::fs::write(b.join("proprios/velho.png"), b"v").unwrap();
        aplicar_em(&b, &p).unwrap();
        assert!(std::fs::read_to_string(b.join("dock.json")).unwrap().contains(&caminho));
        assert!(b.join("proprios").join(fig).is_file() && !b.join("proprios/velho.png").exists() && b.join("antes-de-importar/proprios/velho.png").is_file());
        assert!(!b.join("inicio.json").exists() && b.join("antes-de-importar/inicio.json").is_file());
        assert!(zip::na_memoria(&z, &|_| true, 100).is_err());
        let _ = std::fs::remove_dir_all(base);
    }
    #[test] fn recusa_o_que_nao_e_nosso() {
        assert!(!existe("{6D809377-6AF0-444B-8957-A3773F02200E}\\..\\x.exe") && !existe("\\\\servidor\\x.exe") && !existe("{x}\\\\servidor\\x") && !existe("pasta\\x"));
        if let Some(a) = super::super::busca::ler_apps().iter().find(|a| a.a.chave.starts_with('{') && a.a.chave.contains("}\\")) { assert!(existe(&a.a.chave), "{}", a.a.chave); }
        assert!(conferir(vec![("dock.json".into(), b"[]".to_vec())], &|_| true).is_err());
        assert!(conferir(vec![("settings.json".into(), b"[]".to_vec())], &|_| true).is_err());
        assert!(!figura("proprios/../../x.png") && !figura("proprios/0123.png") && !daqui("\\\\servidor\\x") && daqui("C:\\x"));
        assert_eq!(trocar(J::Txt("C:\\Us\\ana2".into()), "C:\\Us\\ana", "X"), J::Txt("C:\\Us\\ana2".into()));
    }
}
