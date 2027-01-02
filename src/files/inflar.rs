//! Desfaz a compressao "deflate", a de quase todo zip.
use crate::idioma::tr;
use std::io::{Error, ErrorKind, Read, Result};

fn ruim() -> Error { Error::new(ErrorKind::InvalidData, tr("Este zip está danificado ou incompleto.")) }
struct Bits<'a> { de: &'a mut dyn Read, buf: Vec<u8>, pos: usize, tem: usize, v: u64, n: u32 }
impl Bits<'_> {
    fn byte(&mut self) -> Result<Option<u8>> { if self.pos == self.tem { self.tem = self.de.read(&mut self.buf)?; self.pos = 0; if self.tem == 0 { return Ok(None); } } self.pos += 1; Ok(Some(self.buf[self.pos - 1])) }
    /// Junta ate `n` bits; perto do fim pode vir menos.
    fn encher(&mut self, n: u32) -> Result<()> { while self.n < n { let Some(b) = self.byte()? else { break }; self.v |= (b as u64) << self.n; self.n += 8; } Ok(()) }
    fn tirar(&mut self, n: u32) -> Result<u32> { self.encher(n)?; if self.n < n { return Err(ruim()); } let r = (self.v & ((1u64 << n) - 1)) as u32; self.v >>= n; self.n -= n; Ok(r) }
}
/// Codigos de ate 15 bits numa tabela direta: o indice sao os proximos 15 bits, o valor e simbolo e tamanho.
struct Arvore(Vec<u16>);
impl Arvore {
    fn nova(tamanhos: &[u8]) -> Result<Arvore> {
        let mut conta = [0u32; 16];
        for t in tamanhos { conta[*t as usize] += 1; }
        conta[0] = 0;
        let (mut prox, mut c) = ([0u32; 16], 0u32);
        for i in 1..16 { c = (c + conta[i - 1]) << 1; prox[i] = c; if c + conta[i] > 1 << i { return Err(ruim()); } }
        let mut v = vec![0u16; 1 << 15];
        for (s, t) in tamanhos.iter().enumerate().filter(|t| *t.1 > 0) {
            let t = *t as u32;
            let de = (prox[t as usize].reverse_bits() >> (32 - t)) as usize;
            prox[t as usize] += 1;
            for i in (de..1 << 15).step_by(1 << t) { v[i] = (s as u16) << 4 | t as u16; }
        }
        Ok(Arvore(v))
    }
    fn ler(&self, b: &mut Bits) -> Result<usize> { b.encher(15)?; let x = self.0[(b.v & 0x7FFF) as usize]; let t = (x & 15) as u32; if t == 0 || t > b.n { return Err(ruim()); } b.v >>= t; b.n -= t; Ok((x >> 4) as usize) }
}
const BASE: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const MAIS: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const LONGE: [u16; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
const JANELA: usize = 32768;

/// Entrega aos pedacos. O que `sair` recusar interrompe tudo.
pub fn inflar(de: &mut dyn Read, sair: &mut dyn FnMut(&[u8]) -> Result<()>) -> Result<()> {
    let mut b = Bits { de, buf: vec![0; 1 << 16], pos: 0, tem: 0, v: 0, n: 0 };
    let mut s: Vec<u8> = Vec::with_capacity(JANELA * 5);
    // Ate onde ja foi entregue; os ultimos 32 KB ficam, porque o que vem depois pode repeti-los.
    let mut foi = 0;
    macro_rules! soltar { () => { if s.len() >= JANELA * 4 { sair(&s[foi..])?; s.drain(..s.len() - JANELA); foi = s.len(); } } }
    loop {
        let ultimo = b.tirar(1)? == 1;
        match b.tirar(2)? {
            0 => {
                let sobra = b.n % 8;
                b.tirar(sobra)?;
                let n = b.tirar(16)?;
                if b.tirar(16)? != n ^ 0xFFFF { return Err(ruim()); }
                for _ in 0..n { s.push(b.tirar(8)? as u8); }
                soltar!();
            }
            t @ (1 | 2) => {
                let (letras, longes) = if t == 1 {
                    let v: Vec<u8> = (0..288).map(|i| match i { 0..=143 => 8, 144..=255 => 9, 256..=279 => 7, _ => 8 }).collect();
                    (Arvore::nova(&v)?, Arvore::nova(&[5; 30])?)
                } else {
                    let (l, d, c) = (b.tirar(5)? as usize + 257, b.tirar(5)? as usize + 1, b.tirar(4)? as usize + 4);
                    let mut t = [0u8; 19];
                    for i in [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15].into_iter().take(c) { t[i] = b.tirar(3)? as u8; }
                    let a = Arvore::nova(&t)?;
                    let mut v: Vec<u8> = vec![];
                    while v.len() < l + d {
                        let (que, n) = match a.ler(&mut b)? { x @ 0..=15 => (x as u8, 1), 16 => (*v.last().ok_or_else(ruim)?, 3 + b.tirar(2)?), 17 => (0, 3 + b.tirar(3)?), _ => (0, 11 + b.tirar(7)?) };
                        for _ in 0..n { v.push(que); }
                    }
                    if v.len() != l + d { return Err(ruim()); }
                    (Arvore::nova(&v[..l])?, Arvore::nova(&v[l..])?)
                };
                loop {
                    match letras.ler(&mut b)? {
                        x @ 0..=255 => s.push(x as u8),
                        256 => break,
                        x => {
                            let i = x - 257;
                            if i >= 29 { return Err(ruim()); }
                            let n = BASE[i] as usize + b.tirar(MAIS[i] as u32)? as usize;
                            let d = longes.ler(&mut b)?;
                            if d >= 30 { return Err(ruim()); }
                            let d = LONGE[d] as usize + b.tirar((d as u32 / 2).saturating_sub(1))? as usize;
                            if d > s.len() { return Err(ruim()); }
                            let de = s.len() - d;
                            for k in 0..n { s.push(s[de + k]); }
                        }
                    }
                    soltar!();
                }
            }
            _ => return Err(ruim()),
        }
        if ultimo { return sair(&s[foi..]); }
    }
}
/// A soma que o zip guarda para cada arquivo.
pub fn soma(antes: u32, b: &[u8]) -> u32 {
    const T: [u32; 256] = { let mut t = [0u32; 256]; let mut i = 0; while i < 256 { let mut c = i as u32; let mut k = 0; while k < 8 { c = if c & 1 == 1 { 0xEDB88320 ^ c >> 1 } else { c >> 1 }; k += 1; } t[i] = c; i += 1; } t };
    !b.iter().fold(!antes, |c, x| T[((c ^ *x as u32) & 255) as usize] ^ c >> 8)
}

#[cfg(test)]
mod testes {
    use super::*;
    fn tudo(b: &[u8]) -> Result<Vec<u8>> { let mut v = vec![]; inflar(&mut &b[..], &mut |p| { v.extend_from_slice(p); Ok(()) })?; Ok(v) }
    #[test] fn blocos_prontos() {
        assert_eq!(tudo(&[1, 3, 0, 0xFC, 0xFF, b'a', b'b', b'c']).unwrap(), b"abc");
        // "aaaaaaaaaa" com a arvore fixa.
        assert_eq!(tudo(&[0x4B, 0x4C, 0x84, 0x01, 0x00]).unwrap(), b"aaaaaaaaaa");
        assert_eq!(soma(0, b"123456789"), 0xCBF43926);
    }
    #[test] fn lixo_da_erro_e_nao_trava() {
        for n in 0..2000u32 { let b: Vec<u8> = (0..60u32).map(|i| (n.wrapping_mul(2654435761).wrapping_add(i * 40503) >> 13) as u8).collect(); let _ = tudo(&b); }
        assert!(tudo(&[]).is_err() && tudo(&[0x4B]).is_err());
    }
}
