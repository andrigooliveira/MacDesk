//! Um zip visto como pasta: "C:\fotos.zip\ferias". So leitura: o que sai e sempre uma copia.
use crate::idioma::tr;
use super::inflar::{inflar, soma};
use super::pasta::Item;
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufWriter, Error, ErrorKind, Read, Result, Seek, SeekFrom, Write};
use std::os::windows::fs::MetadataExt;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::Globalization::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Time::*;

#[derive(Clone, Debug)]
struct Dentro { caminho: String, pasta: bool, tamanho: u64, quando: u64, onde: u64, apertado: u64, jeito: u16, senha: bool, crc: u32 }
struct Lista { quando: u64, tamanho: u64, pastas: HashMap<String, Vec<Dentro>> }
static VISTOS: Mutex<Vec<(String, Arc<Lista>)>> = Mutex::new(vec![]);
fn ruim() -> Error { Error::new(ErrorKind::InvalidData, tr("Este zip está danificado ou incompleto.")) }
fn sumiu() -> Error { Error::new(ErrorKind::NotFound, tr("Este item não está mais no zip.")) }

/// O arquivo zip e o caminho dentro dele. Uma pasta tambem pode se chamar "algo.zip".
pub fn partir(c: &str) -> Option<(String, String)> {
    let b = c.as_bytes();
    (0..b.len().saturating_sub(3)).filter(|i| b[*i..*i + 4].eq_ignore_ascii_case(b".zip") && b.get(i + 4).is_none_or(|x| *x == b'\\')).map(|i| i + 4).find(|f| std::path::Path::new(&c[..*f]).is_file()).map(|f| (c[..f].into(), c[f..].trim_matches('\\').into()))
}
/// O nome como pode existir no Windows. Nada sai da pasta escolhida: ".." e letras de disco viram nomes comuns.
fn limpar(n: &str) -> String {
    n.split(['/', '\\']).filter(|p| !p.is_empty() && *p != ".").map(|p| {
        let s: String = p.chars().map(|c| if c < ' ' || "<>:\"|?*".contains(c) { '_' } else { c }).collect();
        let s = s.trim_end_matches([' ', '.']);
        if s.is_empty() { "_".to_string() } else { s.into() }
    }).collect::<Vec<_>>().join("\\")
}
/// Zips antigos nao dizem em que alfabeto estao os nomes: UTF-8 se servir, e senao o do DOS.
fn nome(b: &[u8]) -> String { if let Ok(s) = std::str::from_utf8(b) { return s.into(); } unsafe { let mut v = vec![0u16; b.len() + 1]; let n = MultiByteToWideChar(CP_OEMCP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), b, Some(&mut v)); String::from_utf16_lossy(&v[..n.max(0) as usize]) } }
fn data(dia: u16, hora: u16) -> u64 { let a = SYSTEMTIME { wYear: 1980 + (dia >> 9), wMonth: dia >> 5 & 15, wDay: dia & 31, wHour: hora >> 11, wMinute: hora >> 5 & 63, wSecond: (hora & 31) * 2, ..Default::default() }; let (mut b, mut u) = (SYSTEMTIME::default(), FILETIME::default()); unsafe { if TzSpecificLocalTimeToSystemTime(None, &a, &mut b).is_err() || SystemTimeToFileTime(&b, &mut u).is_err() { return 0; } } (u.dwHighDateTime as u64) << 32 | u.dwLowDateTime as u64 }
fn n16(b: &[u8], i: usize) -> Result<u16> { Ok(u16::from_le_bytes(b.get(i..i + 2).ok_or_else(ruim)?.try_into().unwrap())) }
fn n32(b: &[u8], i: usize) -> Result<u32> { Ok(u32::from_le_bytes(b.get(i..i + 4).ok_or_else(ruim)?.try_into().unwrap())) }
fn n64(b: &[u8], i: usize) -> Result<u64> { Ok(u64::from_le_bytes(b.get(i..i + 8).ok_or_else(ruim)?.try_into().unwrap())) }
fn pedaco(f: &mut File, em: u64, n: usize) -> Result<Vec<u8>> { let mut v = vec![0; n]; f.seek(SeekFrom::Start(em))?; f.read_exact(&mut v).map_err(|_| ruim())?; Ok(v) }

fn indice(f: &mut File) -> Result<Vec<Dentro>> {
    let fim = f.metadata()?.len();
    let n = fim.min(65557) as usize;
    let b = pedaco(f, fim - n as u64, n)?;
    let e = (0..n.saturating_sub(21)).rev().find(|i| b[*i..*i + 4] == *b"PK\x05\x06" && n16(&b, i + 20).is_ok_and(|c| i + 22 + c as usize <= n)).ok_or_else(ruim)?;
    let (mut quantos, mut tam, mut em) = (n16(&b, e + 10)? as u64, n32(&b, e + 12)? as u64, n32(&b, e + 16)? as u64);
    // Os grandes guardam as contas em outro lugar.
    if (quantos == 0xFFFF || tam == 0xFFFFFFFF || em == 0xFFFFFFFF) && e >= 20 && b[e - 20..e - 16] == *b"PK\x06\x07" { let p = n64(&b, e - 12)?; let z = pedaco(f, p, 56)?; if z[..4] != *b"PK\x06\x06" { return Err(ruim()); } (quantos, tam, em) = (n64(&z, 32)?, n64(&z, 40)?, n64(&z, 48)?); }
    if em.checked_add(tam).is_none_or(|x| x > fim) { return Err(ruim()); }
    // Um programa que se extrai sozinho tem algo antes, e as posicoes contam a partir dali.
    let antes = if b[e - 0..].len() >= 22 && quantos != 0 && tam + em < fim - n as u64 + e as u64 && pedaco(f, em, 4).is_ok_and(|x| x != *b"PK\x01\x02") { fim - n as u64 + e as u64 - tam - em } else { 0 };
    let c = pedaco(f, em + antes, tam as usize)?;
    let (mut v, mut i) = (vec![], 0);
    for _ in 0..quantos {
        if c.get(i..i + 4) != Some(b"PK\x01\x02") { return Err(ruim()); }
        let (ln, le, lc) = (n16(&c, i + 28)? as usize, n16(&c, i + 30)? as usize, n16(&c, i + 32)? as usize);
        let cru = c.get(i + 46..i + 46 + ln).ok_or_else(ruim)?;
        let (mut apertado, mut tamanho, mut onde) = (n32(&c, i + 20)? as u64, n32(&c, i + 24)? as u64, n32(&c, i + 42)? as u64);
        let extra = c.get(i + 46 + ln..i + 46 + ln + le).ok_or_else(ruim)?;
        let mut x = 0;
        while x + 4 <= le {
            let (id, t) = (n16(extra, x)?, n16(extra, x + 2)? as usize);
            if id == 1 { let mut p = x + 4; for q in [&mut tamanho, &mut apertado, &mut onde] { if *q == 0xFFFFFFFF { *q = n64(extra, p)?; p += 8; } } }
            x += 4 + t;
        }
        let n = nome(cru);
        v.push(Dentro { pasta: n.ends_with(['/', '\\']), caminho: limpar(&n), tamanho, quando: data(n16(&c, i + 14)?, n16(&c, i + 12)?), onde: onde + antes, apertado, jeito: n16(&c, i + 10)?, senha: n16(&c, i + 8)? & 1 != 0, crc: n32(&c, i + 16)? });
        i += 46 + ln + le + lc;
    }
    Ok(v)
}
fn cima(c: &str) -> &str { c.rfind('\\').map_or("", |n| &c[..n]) }
fn fim(c: &str) -> &str { c.rsplit('\\').next().unwrap_or(c) }
fn abrir(z: &str) -> Result<Arc<Lista>> {
    let m = std::fs::metadata(z)?;
    let (quando, tamanho) = (m.last_write_time(), m.file_size());
    if let Some(l) = VISTOS.lock().unwrap().iter().find(|v| v.0.eq_ignore_ascii_case(z)) { if l.1.quando == quando && l.1.tamanho == tamanho { return Ok(l.1.clone()); } }
    let mut p: HashMap<String, Vec<Dentro>> = [(String::new(), vec![])].into();
    // As chaves sem maiusculas: no Windows "Fotos" e "fotos" sao a mesma pasta.
    fn pasta(p: &mut HashMap<String, Vec<Dentro>>, c: &str, quando: u64) {
        if p.contains_key(&c.to_lowercase()) { return; }
        p.insert(c.to_lowercase(), vec![]);
        pasta(p, cima(c), quando);
        p.get_mut(&cima(c).to_lowercase()).unwrap().push(Dentro { caminho: c.into(), pasta: true, tamanho: 0, quando, onde: 0, apertado: 0, jeito: 0, senha: false, crc: 0 });
    }
    let v = indice(&mut File::open(z)?)?;
    let datas: HashMap<String, u64> = v.iter().filter(|d| d.pasta).map(|d| (d.caminho.to_lowercase(), d.quando)).collect();
    for d in v { if d.caminho.is_empty() { continue; } if d.pasta { pasta(&mut p, &d.caminho, quando); } else { pasta(&mut p, cima(&d.caminho), quando); p.get_mut(&cima(&d.caminho).to_lowercase()).unwrap().push(d); } }
    for d in p.values_mut().flatten().filter(|d| d.pasta) { if let Some(q) = datas.get(&d.caminho.to_lowercase()) { d.quando = *q; } }
    let l = Arc::new(Lista { quando, tamanho, pastas: p });
    let mut g = VISTOS.lock().unwrap();
    g.retain(|v| !v.0.eq_ignore_ascii_case(z));
    if g.len() >= 8 { g.remove(0); }
    g.push((z.into(), l.clone()));
    Ok(l)
}
fn item(z: &str, d: &Dentro) -> Item { Item { nome: fim(&d.caminho).into(), caminho: format!("{z}\\{}", d.caminho), pasta: d.pasta, tamanho: d.tamanho, quando: d.quando, atributos: 128, no_zip: true, ..Default::default() } }
pub fn ler(z: &str, dentro: &str) -> Result<Vec<Item>> { Ok(abrir(z)?.pastas.get(&dentro.to_lowercase()).ok_or_else(sumiu)?.iter().map(|d| item(z, d)).collect()) }
/// Tudo o que ha abaixo desta pasta.
pub fn tudo(z: &str, dentro: &str) -> Result<Vec<Item>> { let d = dentro.to_lowercase(); Ok(abrir(z)?.pastas.iter().filter(|p| d.is_empty() || *p.0 == d || p.0.strip_prefix(&d).is_some_and(|r| r.starts_with('\\'))).flat_map(|p| p.1).map(|d| item(z, d)).collect()) }

// ---- Extrair ----

/// Criar um arquivo custa mesmo que ele seja minusculo: na barra, vale como estes bytes a mais.
const CADA: u64 = 64 << 10;
fn cancelado() -> Error { Error::new(ErrorKind::Interrupted, "") }
/// O aviso de "veio da internet" passa do zip para o que sai dele: sem isso o Windows deixaria de conferir um programa baixado.
const MARCA: &str = ":Zone.Identifier";

/// Copia estes itens, com o que ha nas pastas, para o destino. Devolve onde cada um ficou. Nunca passa por cima do que ja existe.
pub fn extrair(z: &str, quais: &[String], para: &str, parar: &AtomicBool, andou: &mut dyn FnMut(f64)) -> Result<Vec<String>> {
    let l = abrir(z)?;
    let (mut arquivos, mut pontas, mut total, mut feito) = (vec![], vec![], 1u64, 0u64);
    fn pegar(l: &Lista, d: &Dentro, em: String, v: &mut Vec<(Dentro, String)>) -> Result<()> { if !d.pasta { v.push((d.clone(), em)); return Ok(()); } std::fs::create_dir_all(&em)?; for x in &l.pastas[&d.caminho.to_lowercase()] { pegar(l, x, format!("{em}\\{}", fim(&x.caminho)), v)?; } Ok(()) }
    std::fs::create_dir_all(para)?;
    for q in quais {
        let d = l.pastas.get(&cima(q).to_lowercase()).and_then(|v| v.iter().find(|d| d.caminho.to_lowercase() == q.to_lowercase())).ok_or_else(sumiu)?;
        let em = format!("{}\\{}", para.trim_end_matches('\\'), fim(&d.caminho));
        pegar(&l, d, em.clone(), &mut arquivos)?;
        pontas.push(em);
    }
    for (d, _) in &arquivos { total = total.saturating_add(d.tamanho.saturating_add(CADA)); }
    let marca = std::fs::read(format!("{z}{MARCA}")).ok();
    let mut f = File::open(z)?;
    for (d, em) in arquivos {
        if parar.load(Relaxed) { return Err(cancelado()); }
        if d.senha { return Err(Error::new(ErrorKind::InvalidData, tr("Este zip tem senha, e o MacFiles ainda não abre zips com senha. Use “Abrir com…” para escolher outro programa."))); }
        let c = pedaco(&mut f, d.onde, 30)?;
        if c[..4] != *b"PK\x03\x04" { return Err(ruim()); }
        f.seek(SeekFrom::Start(d.onde + 30 + n16(&c, 26)? as u64 + n16(&c, 28)? as u64))?;
        {
            // Dois nomes iguais no zip: vale o ultimo, mas so dentro do que nos mesmos criamos.
            let mut s = BufWriter::new(File::create(&em)?);
            let (mut n, mut crc) = (0u64, 0u32);
            let mut sair = |b: &[u8]| -> Result<()> {
                if parar.load(Relaxed) { return Err(cancelado()); }
                n += b.len() as u64;
                // Mais do que o zip prometeu: ou esta estragado, ou quer encher o disco.
                if n > d.tamanho { return Err(ruim()); }
                crc = soma(crc, b);
                s.write_all(b)?;
                feito = feito.saturating_add(b.len() as u64);
                andou((feito as f64 / total as f64).min(1.0));
                Ok(())
            };
            let mut de = (&mut f).take(d.apertado);
            match d.jeito { 0 => { let mut b = vec![0; 1 << 17]; loop { let k = de.read(&mut b)?; if k == 0 { break; } sair(&b[..k])?; } } 8 => inflar(&mut de, &mut sair)?, _ => return Err(Error::new(ErrorKind::InvalidData, tr("Este zip usa uma compressão que o MacFiles não conhece. Use “Abrir com…” para escolher outro programa."))) }
            if n != d.tamanho || crc != d.crc { return Err(ruim()); }
            s.flush()?;
        }
        feito = feito.saturating_add(CADA);
        // Primeiro a marca: escrever nela mudaria a data.
        if let Some(m) = &marca { let _ = std::fs::write(format!("{em}{MARCA}"), m); }
        if d.quando > 116444736000000000 { let t = SystemTime::UNIX_EPOCH + std::time::Duration::from_nanos((d.quando - 116444736000000000) * 100); let _ = File::options().write(true).open(&em).and_then(|f| f.set_modified(t)); }
    }
    Ok(pontas)
}
/// Os arquivos cujo nome serve, inteiros na memoria, com o nome como esta no zip e barras comuns. Mais do que `maximo` bytes ao todo e recusado.
pub fn na_memoria(z: &str, serve: &dyn Fn(&str) -> bool, maximo: u64) -> Result<Vec<(String, Vec<u8>)>> {
    let mut f = File::open(z)?;
    let (mut v, mut total) = (vec![], 0u64);
    for d in indice(&mut f)? {
        let nome = d.caminho.replace('\\', "/");
        if d.pasta || !serve(&nome) { continue; }
        if d.senha { return Err(ruim()); }
        let c = pedaco(&mut f, d.onde, 30)?;
        if c[..4] != *b"PK\x03\x04" { return Err(ruim()); }
        f.seek(SeekFrom::Start(d.onde + 30 + n16(&c, 26)? as u64 + n16(&c, 28)? as u64))?;
        let mut s = vec![];
        // O tamanho escrito no arquivo pode mentir: conta o que sai de verdade.
        let mut sair = |b: &[u8]| -> Result<()> { total += b.len() as u64; if total > maximo { return Err(Error::new(ErrorKind::InvalidData, tr("o arquivo é grande demais"))); } s.extend_from_slice(b); Ok(()) };
        let mut de = (&mut f).take(d.apertado);
        match d.jeito { 0 => { let mut b = vec![0; 1 << 16]; loop { let k = de.read(&mut b)?; if k == 0 { break; } sair(&b[..k])?; } } 8 => inflar(&mut de, &mut sair)?, _ => return Err(ruim()) }
        if soma(0, &s) != d.crc { return Err(ruim()); }
        v.retain(|x: &(String, Vec<u8>)| x.0 != nome);
        v.push((nome, s));
    }
    Ok(v)
}
/// "nome", "nome (2)", "nome (3)"...
pub fn vago(c: &str) -> String {
    let p = std::path::Path::new(c);
    if !p.exists() { return c.into(); }
    let (base, ext) = if p.is_dir() { (c.to_string(), String::new()) } else { let e = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default(); (c[..c.len() - e.len()].into(), e) };
    (2..).map(|n| format!("{base} ({n}){ext}")).find(|c| !std::path::Path::new(c).exists()).unwrap()
}
/// Tudo, na pasta pedida. Um item so na raiz sai direto; varios ganham uma pasta com o nome do zip.
pub fn extrair_tudo(z: &str, pasta: &str, parar: &AtomicBool, andou: &mut dyn FnMut(f64)) -> Result<String> {
    static VEZ: AtomicU32 = AtomicU32::new(0);
    let raiz = abrir(z)?.pastas[""].clone();
    let pasta = pasta.trim_end_matches('\\');
    // Prepara ao lado e so entao poe no lugar: desistir ou falhar no meio nao deixa nada pela metade.
    let obra = format!("{pasta}\\.macfiles-{:x}-{}", std::process::id(), VEZ.fetch_add(1, Relaxed));
    std::fs::create_dir(&obra)?;
    unsafe { let _ = SetFileAttributesW(&windows::core::HSTRING::from(&obra), FILE_ATTRIBUTE_HIDDEN); }
    let r = (|| {
        let v = extrair(z, &raiz.iter().map(|d| d.caminho.clone()).collect::<Vec<_>>(), &obra, parar, andou)?;
        if let [um] = &v[..] { let para = vago(&format!("{pasta}\\{}", fim(um))); std::fs::rename(um, &para)?; return Ok(para); }
        let n = fim(z);
        let para = vago(&format!("{pasta}\\{}", &n[..n.len() - 4]));
        std::fs::create_dir(&para)?;
        for c in v { std::fs::rename(&c, format!("{para}\\{}", fim(&c)))?; }
        Ok(para)
    })();
    let _ = std::fs::remove_dir_all(&obra);
    r
}

#[cfg(test)]
mod testes {
    use super::*;
    /// Um zip montado aqui mesmo, sem compressao.
    fn montar(v: &[(&[u8], &[u8])]) -> Vec<u8> {
        let (mut b, mut c) = (vec![], vec![]);
        for (n, d) in v {
            let em = b.len() as u32;
            let mut meio = vec![0u8, 0, 0, 0, 0x21, 0x10, 0x9F, 0x5D];
            for x in [soma(0, d), d.len() as u32, d.len() as u32] { meio.extend(x.to_le_bytes()); }
            meio.extend((n.len() as u16).to_le_bytes());
            meio.extend([0, 0]);
            b.extend(b"PK\x03\x04\x14\0"); b.extend(&meio); b.extend(*n); b.extend(*d);
            c.extend(b"PK\x01\x02\x14\0\x14\0"); c.extend(&meio); c.extend([0; 10]); c.extend(em.to_le_bytes()); c.extend(*n);
        }
        let em = b.len() as u32;
        b.extend(&c);
        b.extend(b"PK\x05\x06\0\0\0\0"); for _ in 0..2 { b.extend((v.len() as u16).to_le_bytes()); } b.extend((c.len() as u32).to_le_bytes()); b.extend(em.to_le_bytes()); b.extend([0, 0]);
        b
    }
    fn lugar(n: &str) -> String { let d = std::env::temp_dir().join(format!("macfiles-zip-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d.to_string_lossy().into() }
    #[test] fn navega_e_nada_escapa() {
        let d = lugar("a");
        let z = format!("{d}\\t.zip");
        std::fs::write(&z, montar(&[(b"Fotos/um.txt", b"1"), (b"fotos/dois.txt", b"22"), (b"../../fora.txt", b"x"), (b"C:/con?.txt", b"y"), (b"a\x87o.txt", b"z")])).unwrap();
        assert_eq!(partir(&format!("{z}\\Fotos")), Some((z.clone(), "Fotos".into())));
        assert_eq!(partir(&d), None);
        let mut n: Vec<_> = ler(&z, "").unwrap().into_iter().map(|i| i.nome).collect();
        n.sort();
        assert_eq!(n, ["C_", "Fotos", "_", "aço.txt"]);
        assert_eq!(ler(&z, "FOTOS").unwrap().len(), 2);
        let nao = AtomicBool::new(false);
        let r = extrair_tudo(&z, &d, &nao, &mut |_| {}).unwrap();
        assert_eq!(r, format!("{d}\\t"));
        assert_eq!(std::fs::read(format!("{r}\\_\\_\\fora.txt")).unwrap(), b"x");
        assert_eq!(extrair_tudo(&z, &d, &nao, &mut |_| {}).unwrap(), format!("{d}\\t (2)"));
        // Desistir nao deixa nada.
        let antes = std::fs::read_dir(&d).unwrap().count();
        assert!(extrair_tudo(&z, &d, &AtomicBool::new(true), &mut |_| {}).is_err());
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), antes);
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test] fn estragado_avisa() {
        let d = lugar("b");
        let bom = montar(&[(b"a.txt", b"conteudo")]);
        let nao = AtomicBool::new(false);
        for n in 0..bom.len() { let z = format!("{d}\\{n}.zip"); let mut b = bom.clone(); b[n] ^= 0x55; std::fs::write(&z, b).unwrap(); if let Ok(v) = extrair(&z, &["a.txt".into()], &format!("{d}\\s{n}"), &nao, &mut |_| {}) { assert_eq!(std::fs::read(&v[0]).unwrap(), b"conteudo"); } }
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// Um zip feito pelo Windows, com compressao de verdade.
    #[test] fn o_do_windows_abre() {
        let d = lugar("c");
        std::fs::create_dir(format!("{d}\\de")).unwrap();
        let t: String = (0..40000).map(|i| format!("linha {} de {}\n", i * 7919 % 1000, i)).collect();
        std::fs::write(format!("{d}\\de\\texto.txt"), &t).unwrap();
        std::fs::write(format!("{d}\\de\\vazio.txt"), "").unwrap();
        let c = format!("Compress-Archive -Path '{d}\\de\\*' -DestinationPath '{d}\\w.zip'");
        use std::os::windows::process::CommandExt;
        assert!(std::process::Command::new("powershell").args(["-NoProfile", "-Command", &c]).creation_flags(0x08000000).status().unwrap().success());
        let r = extrair_tudo(&format!("{d}\\w.zip"), &d, &AtomicBool::new(false), &mut |_| {}).unwrap();
        assert!(std::fs::read_to_string(format!("{r}\\texto.txt")).unwrap() == t);
        assert_eq!(std::fs::metadata(format!("{r}\\vazio.txt")).unwrap().len(), 0);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
