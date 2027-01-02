//! Fazer um zip: a compressao (deflate) e o arquivo em volta dela, com nomes em UTF-8 e tamanhos acima de 4 GB.
use crate::idioma::tr;
use super::inflar::soma;
use std::collections::BinaryHeap;
use std::cmp::Reverse;
use std::fs::File;
use std::io::{BufWriter, Error, ErrorKind, Read, Result, Seek, SeekFrom, Write};
use std::os::windows::fs::MetadataExt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

const JANELA: usize = 32768; const PEDACO: usize = 256 * 1024;
#[derive(Default)]
struct Bits { s: Vec<u8>, b: u64, n: u32 }
impl Bits {
    fn por(&mut self, v: u32, n: u32) { self.b |= (v as u64) << self.n; self.n += n; while self.n >= 8 { self.s.push(self.b as u8); self.b >>= 8; self.n -= 8; } }
    fn fechar(&mut self) { if self.n > 0 { self.s.push(self.b as u8); (self.b, self.n) = (0, 0); } }
}
/// O codigo de cada comprimento ou distancia: o numero, quantos bits a mais e a base.
fn faixa(v: u32, bases: &[(u16, u8)]) -> (usize, u32, u32) { let i = bases.partition_point(|b| b.0 as u32 <= v) - 1; (i, bases[i].1 as u32, v - bases[i].0 as u32) }
const COMPR: [(u16, u8); 29] = [(3, 0), (4, 0), (5, 0), (6, 0), (7, 0), (8, 0), (9, 0), (10, 0), (11, 1), (13, 1), (15, 1), (17, 1), (19, 2), (23, 2), (27, 2), (31, 2), (35, 3), (43, 3), (51, 3), (59, 3), (67, 4), (83, 4), (99, 4), (115, 4), (131, 5), (163, 5), (195, 5), (227, 5), (258, 0)];
const DIST: [(u16, u8); 30] = [(1, 0), (2, 0), (3, 0), (4, 0), (5, 1), (7, 1), (9, 2), (13, 2), (17, 3), (25, 3), (33, 4), (49, 4), (65, 5), (97, 5), (129, 6), (193, 6), (257, 7), (385, 7), (513, 8), (769, 8), (1025, 9), (1537, 9), (2049, 10), (3073, 10), (4097, 11), (6145, 11), (8193, 12), (12289, 12), (16385, 13), (24577, 13)];
/// Quantos bits cada simbolo leva, sem passar de `teto`.
fn alturas(vezes: &[u32], teto: u8) -> Vec<u8> {
    let mut f: Vec<u32> = vezes.to_vec();
    // Uma arvore precisa de pelo menos dois ramos.
    for i in 0..2 { if f.iter().filter(|v| **v > 0).count() < 2 { let k = if f[i] == 0 { i } else { i + 1 }; f[k] = f[k].max(1); } }
    loop {
        let mut pai: Vec<usize> = vec![0; f.len()];
        let mut h: BinaryHeap<Reverse<(u64, usize)>> = f.iter().enumerate().filter(|v| *v.1 > 0).map(|(i, v)| Reverse((*v as u64, i))).collect();
        while h.len() > 1 { let (Reverse(a), Reverse(b)) = (h.pop().unwrap(), h.pop().unwrap()); let n = pai.len(); pai.push(0); (pai[a.1], pai[b.1]) = (n, n); h.push(Reverse((a.0 + b.0, n))); }
        let mut alto = vec![0u8; pai.len()];
        for i in (0..pai.len().saturating_sub(1)).rev() { if pai[i] > 0 { alto[i] = alto[pai[i]].saturating_add(1); } }
        if alto[..f.len()].iter().all(|a| *a <= teto) { alto.truncate(f.len()); return alto; }
        for v in f.iter_mut().filter(|v| **v > 0) { *v = *v / 2 + 1; }
    }
}
fn codigos(alto: &[u8]) -> Vec<u32> {
    let mut quantos = [0u32; 16];
    for a in alto { if *a > 0 { quantos[*a as usize] += 1; } }
    let (mut prox, mut c) = ([0u32; 16], 0u32);
    for i in 1..16 { c = (c + quantos[i - 1]) << 1; prox[i] = c; }
    // O deflate escreve os codigos de tras para a frente.
    alto.iter().map(|a| if *a == 0 { 0 } else { let v = &mut prox[*a as usize]; let c = *v; *v += 1; c.reverse_bits() >> (32 - *a as u32) }).collect()
}
#[derive(Default)]
struct Aperto { w: Bits, antes: Vec<u8> }
impl Aperto {
    fn pedaco(&mut self, novo: &[u8]) {
        let de = self.antes.len();
        let mut d = std::mem::take(&mut self.antes);
        d.extend_from_slice(novo);
        let fichas = procurar(&d, de);
        let (mut vl, mut vd) = ([0u32; 286], [0u32; 30]);
        vl[256] = 1;
        for f in &fichas { if *f < 256 { vl[*f as usize] += 1; } else { vl[257 + faixa((*f >> 16 & 0x1FF) + 3, &COMPR).0] += 1; vd[faixa((*f & 0x7FFF) + 1, &DIST).0] += 1; } }
        let (al, ad) = (alturas(&vl, 15), alturas(&vd, 15));
        let (nl, nd) = (al.iter().rposition(|a| *a > 0).unwrap().max(256) + 1, ad.iter().rposition(|a| *a > 0).unwrap_or(0) + 1);
        let r = repetidos(&[&al[..nl], &ad[..nd]].concat());
        let mut va = [0u32; 19];
        for (s, _) in &r { va[*s as usize] += 1; }
        let aa = alturas(&va, 7);
        const ORDEM: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
        let na = ORDEM.iter().rposition(|i| aa[*i] > 0).unwrap().max(3) + 1;
        let mais = |s: u8| match s { 16 => 2, 17 => 3, 18 => 7, _ => 0u32 };
        let custo: u64 = vl.iter().zip(&al).enumerate().map(|(i, (v, a))| *v as u64 * (*a as u64 + if i > 256 { COMPR[i - 257].1 as u64 } else { 0 })).sum::<u64>() + vd.iter().zip(&ad).enumerate().map(|(i, (v, a))| *v as u64 * (*a as u64 + DIST[i].1 as u64)).sum::<u64>() + r.iter().map(|(s, _)| (aa[*s as usize] as u32 + mais(*s)) as u64).sum::<u64>() + 17 + na as u64 * 3;
        if custo >= (novo.len() * 8) as u64 {
            // Uma foto ou um video ja vem apertado: vai como esta.
            for p in novo.chunks(65535) { self.w.por(0, 3); self.w.fechar(); self.w.s.extend((p.len() as u16).to_le_bytes()); self.w.s.extend((!(p.len() as u16)).to_le_bytes()); self.w.s.extend_from_slice(p); }
        } else {
            let w = &mut self.w;
            w.por(4, 3); w.por(nl as u32 - 257, 5); w.por(nd as u32 - 1, 5); w.por(na as u32 - 4, 4);
            for i in &ORDEM[..na] { w.por(aa[*i] as u32, 3); }
            let ca = codigos(&aa);
            for (s, x) in &r { w.por(ca[*s as usize], aa[*s as usize] as u32); w.por(*x as u32, mais(*s)); }
            let (cl, cd) = (codigos(&al), codigos(&ad));
            for f in &fichas {
                if *f < 256 { w.por(cl[*f as usize], al[*f as usize] as u32); continue; }
                let (i, n, x) = faixa((*f >> 16 & 0x1FF) + 3, &COMPR);
                w.por(cl[257 + i], al[257 + i] as u32); w.por(x, n);
                let (i, n, x) = faixa((*f & 0x7FFF) + 1, &DIST);
                w.por(cd[i], ad[i] as u32); w.por(x, n);
            }
            w.por(cl[256], al[256] as u32);
        }
        let n = d.len();
        self.antes = d.split_off(n.saturating_sub(JANELA));
    }
    fn fim(&mut self) { self.w.por(3, 3); self.w.por(0, 7); self.w.fechar(); }
}
/// As alturas em sequencia, com as repeticoes encurtadas.
fn repetidos(v: &[u8]) -> Vec<(u8, u8)> {
    let (mut r, mut i) = (vec![], 0);
    while i < v.len() {
        let mut n = v[i..].iter().take_while(|x| **x == v[i]).count();
        let x = v[i];
        i += n;
        if x > 0 { r.push((x, 0)); n -= 1; }
        while n > 0 { let (s, k, x) = if x > 0 { if n >= 3 { let k = n.min(6); (16, k, k - 3) } else { (x, 1, 0) } } else if n >= 11 { let k = n.min(138); (18, k, k - 11) } else if n >= 3 { (17, n, n - 3) } else { (0, 1, 0) }; r.push((s, x as u8)); n -= k; }
    }
    r
}
/// O que se repete vira "volte tanto e copie tanto".
fn procurar(d: &[u8], de: usize) -> Vec<u32> {
    let chave = |i: usize| ((d[i] as usize) << 10 ^ (d[i + 1] as usize) << 5 ^ d[i + 2] as usize) & 0x7FFF;
    let fim = d.len();
    // Cada lugar aponta para o anterior com as mesmas tres letras.
    let (mut cabeca, mut elos) = (vec![u32::MAX; 32768], vec![u32::MAX; fim]);
    for (i, e) in elos.iter_mut().enumerate().take(fim.saturating_sub(2)) { let k = chave(i); *e = cabeca[k]; cabeca[k] = i as u32; }
    let melhor = |i: usize| {
        let (mut m, mut onde, max) = (2, 0, (fim - i).min(258));
        if max < 3 { return (0, 0); }
        let (mut c, mut voltas) = (elos[i], 48);
        while c != u32::MAX && voltas > 0 && i - c as usize <= JANELA {
            let q = c as usize;
            if d[q + m.min(max - 1)] == d[i + m.min(max - 1)] { let n = d[q..q + max].iter().zip(&d[i..i + max]).take_while(|(a, b)| a == b).count(); if n > m { (m, onde) = (n, i - q); if n == max { break; } } }
            (c, voltas) = (elos[q], voltas - 1);
        }
        if m < 3 || m == 3 && onde > 4096 { (0, 0) } else { (m, onde) }
    };
    let (mut r, mut i) = (vec![], de);
    while i < fim {
        let (n, q) = melhor(i);
        // Se a proxima letra render mais, esta vai sozinha.
        if n == 0 || n < 32 && i + 1 < fim && melhor(i + 1).0 > n { r.push(d[i] as u32); i += 1; continue; }
        r.push(1 << 31 | ((n - 3) as u32) << 16 | (q - 1) as u32);
        i += n;
    }
    r
}

struct Feito { nome: Vec<u8>, soma: u32, apertado: u64, tamanho: u64, onde: u64, hora: u32, modo: u16, pasta: bool, atributos: u32 }
/// Data e hora como o zip guarda.
fn hora(t: u64) -> u32 {
    use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    let (mut u, mut s) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe { if FileTimeToSystemTime(&FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 }, &mut u).is_err() || SystemTimeToTzSpecificLocalTime(None, &u, &mut s).is_err() || s.wYear < 1980 { return 0x21 << 16; } }
    ((s.wYear as u32 - 1980) << 9 | (s.wMonth as u32) << 5 | s.wDay as u32) << 16 | (s.wHour as u32) << 11 | (s.wMinute as u32) << 5 | s.wSecond as u32 / 2
}
fn junto(p: &Path, base: &str, v: &mut Vec<(std::path::PathBuf, String, std::fs::Metadata)>) -> Result<()> {
    let m = std::fs::symlink_metadata(p)?;
    // Um atalho para outra pasta poderia dar voltas sem fim.
    if m.file_type().is_symlink() { return Ok(()); }
    let nome = format!("{base}{}", p.file_name().unwrap_or_default().to_string_lossy());
    let pasta = m.is_dir();
    v.push((p.into(), nome.clone(), m));
    if pasta { for a in std::fs::read_dir(p)? { junto(&a?.path(), &format!("{nome}/"), v)?; } }
    Ok(())
}
/// Um zip com estes arquivos e pastas. Se parar no meio, nada fica no disco.
pub fn zipar(caminhos: &[String], para: &str, parar: &AtomicBool, andou: &mut dyn FnMut(f64)) -> Result<()> {
    let obra = format!("{para}.tmp");
    let r = escrever(caminhos, &obra, parar, andou).and_then(|_| std::fs::rename(&obra, para));
    if r.is_err() { let _ = std::fs::remove_file(&obra); }
    r
}
fn escrever(caminhos: &[String], obra: &str, parar: &AtomicBool, andou: &mut dyn FnMut(f64)) -> Result<()> {
    let mut v = vec![];
    for c in caminhos { junto(Path::new(c), "", &mut v)?; }
    let (total, mut feito) = (v.iter().map(|a| if a.2.is_dir() { 0 } else { a.2.len() }).sum::<u64>().max(1), 0u64);
    let mut z = BufWriter::with_capacity(1 << 20, File::create(obra)?);
    let (mut lista, mut pos): (Vec<Feito>, u64) = (vec![], 0);
    let mut b = vec![0u8; PEDACO];
    for (c, nome, m) in v {
        let pasta = m.is_dir();
        let nome = if pasta { nome + "/" } else { nome }.into_bytes();
        if nome.len() > 0xFFFF { return Err(Error::new(ErrorKind::InvalidInput, tr("Um dos caminhos é longo demais para um zip."))); }
        let grande = m.len() > 0xF000_0000;
        let mut f = Feito { nome, soma: 0, apertado: 0, tamanho: 0, onde: pos, hora: hora(m.last_write_time()), modo: if pasta || m.len() == 0 { 0 } else { 8 }, pasta, atributos: m.file_attributes() & 0x3F };
        let cabeca = |f: &Feito| {
            let mut h = b"PK\x03\x04".to_vec();
            h.extend((if grande { 45u16 } else { 20 }).to_le_bytes()); h.extend(0x800u16.to_le_bytes()); h.extend(f.modo.to_le_bytes()); h.extend(f.hora.to_le_bytes()); h.extend(f.soma.to_le_bytes());
            for t in [f.apertado, f.tamanho] { h.extend((if grande { u32::MAX } else { t as u32 }).to_le_bytes()); }
            h.extend((f.nome.len() as u16).to_le_bytes()); h.extend((if grande { 20u16 } else { 0 }).to_le_bytes()); h.extend(&f.nome);
            if grande { h.extend([1, 0, 16, 0]); h.extend(f.tamanho.to_le_bytes()); h.extend(f.apertado.to_le_bytes()); }
            h
        };
        let h = cabeca(&f);
        z.write_all(&h)?;
        if f.modo == 8 {
            let (mut a, mut q) = (File::open(&c)?, Aperto::default());
            loop {
                if parar.load(SeqCst) { return Err(ErrorKind::Interrupted.into()); }
                let mut n = 0;
                while n < b.len() { let k = a.read(&mut b[n..])?; if k == 0 { break; } n += k; }
                if n == 0 { break; }
                f.soma = soma(f.soma, &b[..n]);
                f.tamanho += n as u64;
                q.pedaco(&b[..n]);
                z.write_all(&q.w.s)?;
                f.apertado += q.w.s.len() as u64;
                q.w.s.clear();
                feito += n as u64;
                andou((feito as f64 / total as f64).min(1.0));
            }
            q.fim();
            z.write_all(&q.w.s)?;
            f.apertado += q.w.s.len() as u64;
            // So agora se sabe quanto deu.
            z.seek(SeekFrom::Start(pos))?; z.write_all(&cabeca(&f))?;
            pos += h.len() as u64 + f.apertado;
            z.seek(SeekFrom::Start(pos))?;
        } else { pos += h.len() as u64; }
        lista.push(f);
    }
    let comeco = pos;
    for f in &lista {
        let mut x: Vec<u8> = vec![];
        let teto = u32::MAX as u64;
        for t in [f.tamanho, f.apertado, f.onde] { if t >= teto { x.extend(t.to_le_bytes()); } }
        if !x.is_empty() { let mut y = vec![1, 0]; y.extend((x.len() as u16).to_le_bytes()); y.extend(x); x = y; }
        let mut h = b"PK\x01\x02".to_vec();
        let versao = if x.is_empty() { 20u16 } else { 45 };
        for t in [versao, versao, 0x800, f.modo] { h.extend(t.to_le_bytes()); }
        h.extend(f.hora.to_le_bytes()); h.extend(f.soma.to_le_bytes());
        for t in [f.apertado, f.tamanho] { h.extend((t.min(teto) as u32).to_le_bytes()); }
        for t in [f.nome.len() as u16, x.len() as u16, 0, 0, 0] { h.extend(t.to_le_bytes()); }
        h.extend((f.atributos | if f.pasta { 16 } else { 0 }).to_le_bytes()); h.extend((f.onde.min(teto) as u32).to_le_bytes());
        h.extend(&f.nome); h.extend(x);
        z.write_all(&h)?;
        pos += h.len() as u64;
    }
    let (tam, n) = (pos - comeco, lista.len() as u64);
    if n >= 0xFFFF || comeco >= u32::MAX as u64 || tam >= u32::MAX as u64 {
        let mut h = b"PK\x06\x06".to_vec();
        h.extend(44u64.to_le_bytes()); h.extend([45, 0, 45, 0]); h.extend([0; 8]);
        for t in [n, n, tam, comeco] { h.extend(t.to_le_bytes()); }
        h.extend(b"PK\x06\x07"); h.extend([0; 4]); h.extend(pos.to_le_bytes()); h.extend(1u32.to_le_bytes());
        z.write_all(&h)?;
    }
    let mut h = b"PK\x05\x06".to_vec();
    h.extend([0; 4]);
    for _ in 0..2 { h.extend((n.min(0xFFFF) as u16).to_le_bytes()); }
    h.extend((tam.min(u32::MAX as u64) as u32).to_le_bytes()); h.extend((comeco.min(u32::MAX as u64) as u32).to_le_bytes()); h.extend([0; 2]);
    z.write_all(&h)?;
    z.into_inner().map_err(|e| e.into_error())?.sync_all()
}

#[cfg(test)]
mod testes {
    use super::*;
    fn lugar(n: &str) -> String { let d = std::env::temp_dir().join(format!("macfiles-zipar-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d.display().to_string() }
    #[test] fn o_que_entra_sai_igual() {
        let d = lugar("volta");
        let texto: String = (0..40000).map(|i| format!("linha {} de um texto que se repete\r\n", i * 7 % 997)).collect();
        let mut n = 12345u32;
        let ruido: Vec<u8> = (0..300_000).map(|_| { n = n.wrapping_mul(1664525).wrapping_add(1013904223); (n >> 24) as u8 }).collect();
        std::fs::create_dir_all(format!("{d}\\fonte\\dentro\\vazia")).unwrap();
        let casos: [(&str, &[u8]); 7] = [("texto.txt", texto.as_bytes()), ("ruído.bin", &ruido), ("vazio", b""), ("um", b"a"), ("zeros", &[0; 700_000]), ("dentro\\ação.txt", b"abcabcabcabc"), ("dois", b"ab")];
        for (n, b) in casos { std::fs::write(format!("{d}\\fonte\\{n}"), b).unwrap(); }
        let z = format!("{d}\\a.zip");
        let mut partes = vec![];
        zipar(&[format!("{d}\\fonte")], &z, &AtomicBool::new(false), &mut |v| partes.push(v)).unwrap();
        assert_eq!(partes.last(), Some(&1.0));
        assert!(std::fs::metadata(&z).unwrap().len() < 300_000 + texto.len() as u64 / 5, "{}", std::fs::metadata(&z).unwrap().len());
        assert!(!Path::new(&format!("{z}.tmp")).exists());
        let para = super::super::zip::extrair_tudo(&z, &format!("{d}\\"), &AtomicBool::new(false), &mut |_| {}).unwrap();
        assert_eq!(para, format!("{d}\\fonte (2)"));
        for (n, b) in casos { assert!(std::fs::read(format!("{para}\\{n}")).unwrap() == b, "{n}"); }
        assert!(Path::new(&format!("{para}\\dentro\\vazia")).is_dir());
        // O Windows tambem precisa entender o que fizemos.
        let fora = format!("{d}\\fora");
        std::fs::create_dir(&fora).unwrap();
        let r = std::process::Command::new("tar.exe").args(["-xf", &z, "-C", &fora]).status().unwrap();
        assert!(r.success() && std::fs::read(format!("{fora}\\fonte\\texto.txt")).unwrap() == texto.as_bytes() && std::fs::read(format!("{fora}\\fonte\\dentro\\ação.txt")).unwrap() == b"abcabcabcabc");
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test] fn cancelar_nao_deixa_nada() {
        let d = lugar("para");
        std::fs::write(format!("{d}\\a"), [7; 1000]).unwrap();
        assert!(zipar(&[format!("{d}\\a")], &format!("{d}\\a.zip"), &AtomicBool::new(true), &mut |_| {}).is_err());
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
        std::fs::remove_dir_all(d).unwrap();
    }
}
