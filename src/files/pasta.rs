//! Le, ordena, agrupa, busca e pesa pastas. Usa so o que o Windows ja devolve ao listar: nada abre os arquivos.
use crate::idioma::{tr, trf};
use super::zip;
use std::cmp::Ordering;
use std::collections::HashSet;
use std::io::{Error, Result};
use std::os::windows::fs::MetadataExt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Time::*;
use windows::core::{HSTRING, PCWSTR};

/// O lugar que mostra os discos.
pub const COMPUTADOR: &str = "computador:";
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Por { #[default] Nome, Data, Tipo, Tamanho }
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Junta { #[default] Nada, Nome, Data, Tipo, Tamanho }
const OCULTO: u32 = 2; const DO_SISTEMA: u32 = 4; const LIGACAO: u32 = 0x400; const NA_NUVEM: u32 = 0x1000 | 0x400000 | 0x40000;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Item { pub nome: String, pub caminho: String, pub pasta: bool, pub tamanho: u64,
    /// Em um disco, o espaco livre.
    pub livre: u64, pub quando: u64, pub atributos: u32,
    /// Em uma busca, a pasta onde ele esta.
    pub onde: Option<String>, pub no_zip: bool, pub grupo: (i32, String), pub(super) chave: Vec<u8> }
impl Item {
    pub fn ext(&self) -> String { if self.pasta { String::new() } else { Path::new(&self.nome).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() } }
    /// Atalhos aparecem sem o final.
    pub fn mostra(&self) -> &str { if matches!(self.ext().as_str(), "lnk" | "url") { &self.nome[..self.nome.len() - 4] } else { &self.nome } }
    pub fn oculto(&self) -> bool { self.atributos & OCULTO != 0 }
    /// Ler o conteudo faria baixar.
    pub fn nuvem(&self) -> bool { self.atributos & NA_NUVEM != 0 }
    pub fn disco(&self) -> bool { self.caminho.len() <= 3 && self.caminho.ends_with(":\\") }
    /// Pasta com icone proprio, como Downloads.
    pub fn enfeitada(&self) -> bool { self.pasta && self.atributos & (1 | DO_SISTEMA) != 0 }
    pub fn cheio(&self) -> f64 { if self.tamanho == 0 { 0.0 } else { (1.0 - self.livre as f64 / self.tamanho as f64).clamp(0.0, 1.0) } }
}

pub fn acima(c: &str) -> Option<String> {
    if c == COMPUTADOR { return None; }
    let c = c.trim_end_matches('\\');
    if c.len() == 2 { return Some(COMPUTADOR.into()); }
    // De um compartilhamento da rede nao ha para onde subir.
    let n = c.rfind('\\')?;
    if c.starts_with(r"\\") && c[2..].matches('\\').count() < 2 { return None; }
    Some(if n == 2 { c[..3].into() } else { c[..n].into() })
}

fn um(e: &std::fs::DirEntry) -> Option<Item> { let m = e.metadata().ok()?; let a = m.file_attributes(); Some(Item { nome: e.file_name().to_string_lossy().into_owned(), caminho: e.path().to_string_lossy().into_owned(), pasta: a & 16 != 0, tamanho: if a & 16 != 0 { 0 } else { m.file_size() }, quando: m.last_write_time(), atributos: a, ..Default::default() }) }
fn interessa(i: &Item, ocultos: bool) -> bool { if ocultos { i.atributos & (OCULTO | DO_SISTEMA) != OCULTO | DO_SISTEMA } else { i.atributos & (OCULTO | DO_SISTEMA) == 0 } }
pub fn ler(c: &str, ocultos: bool) -> Result<Vec<Item>> {
    if c == COMPUTADOR { return Ok(discos()); }
    if let Some((z, d)) = zip::partir(c) { return zip::ler(&z, &d); }
    Ok(std::fs::read_dir(c)?.filter_map(|e| um(&e.ok()?)).filter(|i| interessa(i, ocultos)).collect())
}
/// Um disco de rede desligado pode demorar: cada um pergunta por sua conta.
pub fn discos() -> Vec<Item> {
    let tem = unsafe { GetLogicalDrives() };
    std::thread::scope(|s| (0..26u8).filter(|n| tem >> n & 1 == 1).map(|n| s.spawn(move || {
        let raiz = format!("{}:\\", (b'A' + n) as char);
        let (h, mut nome, mut livre, mut total) = (HSTRING::from(&raiz), [0u16; 261], 0u64, 0u64);
        unsafe {
            GetVolumeInformationW(&h, Some(&mut nome), None, None, None, None).ok()?;
            GetDiskFreeSpaceExW(&h, None, Some(&mut total), Some(&mut livre)).ok()?;
            let nome = String::from_utf16_lossy(&nome[..nome.iter().position(|c| *c == 0)?]);
            let nome = if !nome.is_empty() { nome } else if GetDriveTypeW(&h) == 2 { tr("Disco removível").into() } else { tr("Disco local").into() };
            Some(Item { nome: format!("{nome} ({})", &raiz[..2]), caminho: raiz, pasta: true, tamanho: total, livre, ..Default::default() })
        }
    })).collect::<Vec<_>>().into_iter().filter_map(|h| h.join().ok()?).collect())
}

// ---- Ordem e grupos ----

/// Pronta uma vez, cada comparacao e so de bytes; "foto 2" vem antes de "foto 10".
fn chave(nome: &str) -> Vec<u8> {
    let v: Vec<u16> = nome.encode_utf16().collect();
    let jeito = LCMAP_SORTKEY | NORM_IGNORECASE.0 | SORT_DIGITSASNUMBERS.0;
    unsafe {
        let n = LCMapStringEx(PCWSTR::null(), jeito, &v, None, None, None, LPARAM(0));
        if n <= 0 { return nome.to_lowercase().into_bytes(); }
        let mut b = vec![0u16; n as usize];
        // Aqui o tamanho conta em bytes, mesmo com o destino em letras: sobra metade, e de proposito.
        let n = LCMapStringEx(PCWSTR::null(), jeito, &v, Some(&mut b), None, None, LPARAM(0)).max(0) as usize;
        b.iter().flat_map(|x| x.to_le_bytes()).take(n).collect()
    }
}
pub fn ordenar(v: &mut [Item], por: Por, desce: bool, junta: Junta) {
    agrupar(v, junta, dia_de(agora()));
    let fazer = |v: &mut [Item]| for i in v { if i.chave.is_empty() { i.chave = chave(if i.disco() { &i.caminho } else { &i.nome }); } };
    if v.len() > 1500 { let n = v.len().div_ceil(std::thread::available_parallelism().map_or(4, |n| n.get().min(8))); std::thread::scope(|s| for p in v.chunks_mut(n) { s.spawn(move || fazer(p)); }); } else { fazer(v); }
    let vira = |o: Ordering| if desce { o.reverse() } else { o };
    v.sort_by(|a, b| {
        a.grupo.cmp(&b.grupo).then(b.pasta.cmp(&a.pasta)).then_with(|| vira(match por {
            Por::Nome => a.chave.cmp(&b.chave),
            Por::Data if a.disco() && b.disco() => a.cheio().total_cmp(&b.cheio()),
            Por::Tipo if a.disco() && b.disco() => a.livre.cmp(&b.livre),
            Por::Data => a.quando.cmp(&b.quando),
            Por::Tamanho => a.tamanho.cmp(&b.tamanho),
            Por::Tipo => a.ext().cmp(&b.ext()),
        })).then_with(|| a.chave.cmp(&b.chave))
    });
}
fn agrupar(v: &mut [Item], junta: Junta, hoje: i64) {
    for i in v {
        i.grupo = match junta {
            Junta::Nada => (0, String::new()),
            Junta::Data => da_data(dia_de(i.quando), hoje),
            Junta::Nome => { let c = i.nome.chars().next().map(sem_acento).unwrap_or('#'); if c.is_ascii_digit() { (0, "0 – 9".into()) } else if c.is_alphabetic() { (1, c.to_uppercase().collect()) } else { (-1, "#".into()) } }
            _ if i.pasta => (-1, tr("Pastas").into()),
            Junta::Tipo => (0, tipo(&i.ext())),
            Junta::Tamanho => {
                const F: [(u64, &str); 7] = [(1 << 30, "Enormes, de 1 GB ou mais"), (128 << 20, "Muito grandes, de 128 MB a 1 GB"), (16 << 20, "Grandes, de 16 a 128 MB"), (1 << 20, "Médios, de 1 a 16 MB"), (16 << 10, "Pequenos, de 16 KB a 1 MB"), (1, "Minúsculos, até 16 KB"), (0, "Vazios")];
                let n = F.iter().position(|f| i.tamanho >= f.0).unwrap_or(6);
                (n as i32, tr(F[n].1).into())
            }
        };
    }
}
pub fn sem_acento(c: char) -> char { let mut b = [0u16; 4]; let n = unsafe { FoldStringW(MAP_COMPOSITE, &[c as u32 as u16], Some(&mut b)) }; if n > 1 { char::from_u32(b[0] as u32).unwrap_or(c) } else { c } }

/// "Documento de Texto", como o Windows chama. Pergunta so pelo final do nome, uma vez cada.
pub fn tipo(ext: &str) -> String {
    use windows::Win32::UI::Shell::*;
    static SABE: std::sync::Mutex<Vec<(String, String)>> = std::sync::Mutex::new(vec![]);
    if let Some(t) = SABE.lock().unwrap().iter().find(|t| t.0 == ext) { return t.1.clone(); }
    let mut i = SHFILEINFOW::default();
    unsafe { SHGetFileInfoW(&HSTRING::from(if ext.is_empty() { "x".into() } else { format!("x.{ext}") }), FILE_ATTRIBUTE_NORMAL, Some(&mut i), size_of::<SHFILEINFOW>() as u32, SHGFI_TYPENAME | SHGFI_USEFILEATTRIBUTES); }
    let t = crate::ajustes::de_largo(&i.szTypeName);
    SABE.lock().unwrap().push((ext.into(), t.clone()));
    t
}

// ---- Datas ----

pub fn agora() -> u64 { let t = unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() }; (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64 }
/// Na hora daqui, com o horario de verao da epoca.
fn aqui(t: u64) -> Option<SYSTEMTIME> { unsafe { let (mut u, mut l) = (SYSTEMTIME::default(), SYSTEMTIME::default()); FileTimeToSystemTime(&FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 }, &mut u).ok()?; SystemTimeToTzSpecificLocalTime(None, &u, &mut l).ok()?; Some(l) } }
/// Dias desde 1/1/1970, pelo calendario.
pub fn dias(a: i64, m: i64, d: i64) -> i64 { let a = if m <= 2 { a - 1 } else { a }; let e = a.div_euclid(400); let n = a - e * 400; let q = (153 * ((m + 9) % 12) + 2) / 5 + d - 1; e * 146097 + n * 365 + n / 4 - n / 100 + q - 719468 }
fn mes_de(dia: i64) -> (i64, i64) { let z = dia + 719468; let e = z.div_euclid(146097); let q = z - e * 146097; let n = (q - q / 1460 + q / 36524 - q / 146096) / 365; let r = q - (365 * n + n / 4 - n / 100); let p = (5 * r + 2) / 153; let m = if p < 10 { p + 3 } else { p - 9 }; (n + e * 400 + (m <= 2) as i64, m) }
fn dia_de(t: u64) -> i64 { aqui(t).map_or(i64::MIN / 2, |s| dias(s.wYear as i64, s.wMonth as i64, s.wDay as i64)) }
fn da_data(dia: i64, hoje: i64) -> (i32, String) {
    let (a, m) = mes_de(hoje);
    // 1/1/1970 foi quinta; aqui a semana comeca no domingo.
    let semana = hoje - (hoje + 4).rem_euclid(7);
    let antes = if m == 1 { dias(a - 1, 12, 1) } else { dias(a, m - 1, 1) };
    let f = [(hoje + 1, "No futuro"), (hoje, "Hoje"), (hoje - 1, "Ontem"), (semana, "Nesta semana"), (semana - 7, "Semana passada"), (dias(a, m, 1), "Neste mês"), (antes, "Mês passado"), (dias(a, 1, 1), "Neste ano"), (i64::MIN, "Há mais tempo")];
    let n = f.iter().position(|f| dia >= f.0).unwrap_or(8);
    (n as i32, tr(f[n].1).into())
}
pub fn data(t: u64) -> String {
    let Some(s) = aqui(t) else { return String::new() };
    let (dia, hoje) = (dia_de(t), dia_de(agora()));
    let hora = format!("{:02}:{:02}", s.wHour, s.wMinute);
    if dia == hoje { trf("Hoje, {0}", &[&hora]) } else if dia == hoje - 1 { trf("Ontem, {0}", &[&hora]) } else { trf("{0}/{1}/{2} {3}", &[&format!("{:02}", s.wDay), &format!("{:02}", s.wMonth), &s.wYear.to_string(), &hora]) }
}
pub fn tamanho(b: u64) -> String {
    let (mut n, mut u) = (b as f64, 0);
    while n >= 1000.0 && u < 4 { n /= 1024.0; u += 1; }
    let t = format!("{n:.*}", if u == 0 || n >= 100.0 { 0 } else if n >= 10.0 { 1 } else { 2 });
    let t = if t.contains('.') { let c = t.trim_end_matches('0').trim_end_matches('.'); c.split_once('.').map_or(c.to_string(), |(a, b)| trf("{0},{1}", &[a, b])) } else { t };
    format!("{t} {}", tr(["bytes", "KB", "MB", "GB", "TB"][u]))
}

// ---- Buscar e pesar ----

/// Atalhos de pasta podem dar voltas sem fim; os da nuvem sao pastas de verdade.
fn desce(i: &Item) -> bool { i.atributos & LIGACAO == 0 || i.atributos & 0x400000 != 0 }
/// Procura pelo nome em toda a arvore e entrega aos poucos.
pub fn buscar(raiz: &str, texto: &str, ocultos: bool, parar: &AtomicBool, achou: &mut dyn FnMut(Vec<Item>)) {
    const MAIS: usize = 5000;
    let palavras: Vec<String> = texto.to_lowercase().split_whitespace().map(Into::into).collect();
    let serve = |i: &Item| { let n = i.nome.to_lowercase(); palavras.iter().all(|p| n.contains(p)) };
    let (mut lote, mut total, mut ultimo) = (vec![], 0, Instant::now());
    if let Some((z, d)) = zip::partir(raiz) { if let Ok(v) = zip::tudo(&z, &d) { lote = v.into_iter().filter(serve).take(MAIS).map(|i| Item { onde: acima(&i.caminho), ..i }).collect(); } if !parar.load(Relaxed) { achou(lote); } return; }
    let mut fila: std::collections::VecDeque<String> = if raiz == COMPUTADOR { discos().into_iter().map(|d| d.caminho).collect() } else { [raiz.to_string()].into() };
    while let Some(p) = fila.pop_front() {
        let Ok(l) = std::fs::read_dir(&p) else { continue };
        for i in l.filter_map(|e| um(&e.ok()?)).filter(|i| interessa(i, ocultos)) {
            if parar.load(Relaxed) { return; }
            if i.pasta && desce(&i) { fila.push_back(i.caminho.clone()); }
            if serve(&i) { lote.push(Item { onde: Some(p.clone()), ..i }); total += 1; }
            if total >= MAIS { return achou(lote); }
        }
        if !lote.is_empty() && ultimo.elapsed().as_millis() > 90 { achou(std::mem::take(&mut lote)); ultimo = Instant::now(); }
    }
    achou(lote);
}
/// Soma os arquivos e tudo o que ha nas pastas. Nada, se pararam no meio.
pub fn pesar(itens: &[Item], parar: &AtomicBool, ate_agora: &mut dyn FnMut(u64)) -> Option<u64> {
    // Em uma busca, uma pasta e um arquivo de dentro dela podem estar escolhidos juntos.
    let pastas: HashSet<String> = itens.iter().filter(|i| i.pasta).map(|i| i.caminho.to_lowercase()).collect();
    let dentro = |i: &Item| { let mut c = i.caminho.to_lowercase(); while let Some(a) = acima(&c) { if pastas.contains(&a) { return true; } c = a; } false };
    let (mut total, mut ultimo) = (0, Instant::now());
    for i in itens.iter().filter(|i| !dentro(i)) {
        if !i.pasta { total += i.tamanho; continue; }
        if let Some((z, d)) = zip::partir(&i.caminho) { total += zip::tudo(&z, &d).map_or(0, |v| v.iter().map(|i| i.tamanho).sum()); continue; }
        let mut fila = vec![i.caminho.clone()];
        while let Some(p) = fila.pop() {
            if parar.load(Relaxed) { return None; }
            for x in std::fs::read_dir(&p).into_iter().flatten().filter_map(|e| um(&e.ok()?)) { total += x.tamanho; if x.pasta && desce(&x) { fila.push(x.caminho); } }
            if ultimo.elapsed().as_millis() > 250 { ate_agora(total); ultimo = Instant::now(); }
        }
    }
    (!parar.load(Relaxed)).then_some(total)
}
/// Por que a pasta nao abriu, em palavras.
pub fn motivo(e: &Error) -> String { match e.kind() { std::io::ErrorKind::PermissionDenied => tr("O Windows não deixa abrir esta pasta.").into(), std::io::ErrorKind::NotFound => tr("Esta pasta não existe mais.").into(), std::io::ErrorKind::InvalidData => e.to_string(), _ => tr("Não deu para abrir esta pasta.").into() } }

#[cfg(test)]
mod testes {
    use super::*;
    fn i(nome: &str, pasta: bool, t: u64) -> Item { Item { nome: nome.into(), caminho: format!("C:\\x\\{nome}"), pasta, tamanho: t, ..Default::default() } }
    fn nomes(v: &[Item]) -> Vec<&str> { v.iter().map(|i| i.nome.as_str()).collect() }
    #[test] fn ordem_natural_com_pastas_antes() {
        let mut v = vec![i("foto 10.png", false, 5), i("Zebra", true, 0), i("foto 2.png", false, 9), i("água.txt", false, 1), i("abelha", true, 0)];
        ordenar(&mut v, Por::Nome, false, Junta::Nada);
        assert_eq!(nomes(&v), ["abelha", "Zebra", "água.txt", "foto 2.png", "foto 10.png"]);
        ordenar(&mut v, Por::Tamanho, true, Junta::Nada);
        assert_eq!(nomes(&v), ["abelha", "Zebra", "foto 2.png", "foto 10.png", "água.txt"]);
        ordenar(&mut v, Por::Nome, false, Junta::Nome);
        assert_eq!(v.iter().map(|i| i.grupo.1.as_str()).collect::<Vec<_>>(), ["A", "A", "F", "F", "Z"]);
    }
    #[test] fn datas_viram_grupos() {
        // Quinta, 31/12/2026.
        let h = dias(2026, 12, 31);
        assert_eq!((mes_de(h), (h + 4).rem_euclid(7)), ((2026, 12), 4));
        let g = |a, m, d| da_data(dias(a, m, d), h).1;
        assert_eq!([g(2027, 1, 1), g(2026, 12, 31), g(2026, 12, 30), g(2026, 12, 27), g(2026, 12, 26), g(2026, 12, 19), g(2026, 11, 1), g(2026, 1, 1), g(2025, 12, 31)], ["No futuro", "Hoje", "Ontem", "Nesta semana", "Semana passada", "Neste mês", "Mês passado", "Neste ano", "Há mais tempo"]);
        for d in (-200000..200000).step_by(97) { let (a, m) = mes_de(d); let p = dias(a, m, 1); assert!(p <= d && d - p < 31); }
    }
    #[test] fn caminhos_e_tamanhos() {
        assert_eq!([acima("C:\\a\\b"), acima("C:\\a"), acima("C:\\"), acima(COMPUTADOR), acima(r"\\pc\pasta\x"), acima(r"\\pc\pasta")], [Some("C:\\a".into()), Some("C:\\".into()), Some(COMPUTADOR.into()), None, Some(r"\\pc\pasta".into()), None]);
        assert_eq!([tamanho(0), tamanho(999), tamanho(1536), tamanho(1000), tamanho(15 << 20), tamanho(300 << 30)], ["0 bytes", "999 bytes", "1,5 KB", "0,98 KB", "15 MB", "300 GB"]);
        assert_eq!(i("Jogo.lnk", false, 1).mostra(), "Jogo");
    }
    #[test] fn le_busca_e_pesa_de_verdade() {
        let d = std::env::temp_dir().join(format!("macfiles-pasta-{}", std::process::id()));
        std::fs::create_dir_all(d.join("sub/mais")).unwrap();
        for (n, t) in [("um relatório.txt", 10), ("sub/Relatório dois.txt", 20), ("sub/mais/nada.bin", 300)] { std::fs::write(d.join(n), vec![1u8; t]).unwrap(); }
        let r = d.to_string_lossy().to_string();
        let v = ler(&r, false).unwrap();
        assert_eq!(v.len(), 2);
        let nao = AtomicBool::new(false);
        let mut achados = vec![];
        buscar(&r, "RELATÓRIO", false, &nao, &mut |l| achados.extend(l));
        assert_eq!(achados.len(), 2);
        assert!(achados.iter().any(|i| i.onde.as_deref() == Some(&format!("{r}\\sub"))));
        assert_eq!(pesar(&v, &nao, &mut |_| {}), Some(330));
        // O arquivo de dentro nao conta duas vezes.
        achados.extend(v.into_iter().filter(|i| i.pasta));
        assert_eq!(pesar(&achados, &nao, &mut |_| {}), Some(330));
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(motivo(&ler(&r, false).unwrap_err()), "Esta pasta não existe mais.");
        assert!(discos().iter().any(|d| d.caminho == "C:\\" && d.tamanho > d.livre));
    }
}
