//! Junta quadros de uma pagina que rola em uma imagem so. Os quadros tem todos o mesmo tamanho, em BGRA.
const AMOSTRAS: usize = 96;
pub struct Emenda { w: usize, h: usize, l: usize, partes: Vec<Vec<u8>>, ultimo: Option<Vec<u8>>, passo: usize, pe: usize, pub altura: usize }
impl Emenda {
    pub fn nova(w: usize, h: usize) -> Emenda { Emenda { w, h, l: w * 4, partes: vec![], ultimo: None, passo: 0, pe: 0, altura: 0 } }
    /// Aceita o proximo quadro. Falso: nada andou ou nao deu para encaixar. `maximo`: o quanto pode ter andado, ou 0 se nao se sabe.
    pub fn por(&mut self, q: &[u8], maximo: usize) -> bool {
        let Some(u) = &self.ultimo else { self.ultimo = Some(q.to_vec()); self.partes.push(q.to_vec()); self.altura = self.h; return true };
        let (d, pe) = self.andou(u, q, if maximo > 0 { maximo } else { self.h });
        if d == 0 { return false; }
        if self.partes.len() == 1 { self.partes[0].truncate((self.h - pe) * self.l); self.pe = pe; self.altura = self.h - pe; }
        // O rodape fixo pode mudar de tamanho; vale o do primeiro encaixe, para as faixas continuarem coladas.
        let Some(de) = (self.h - self.pe).checked_sub(d) else { return false };
        self.partes.push(q[de * self.l..(de + d) * self.l].to_vec());
        self.altura += d;
        self.passo = d;
        self.ultimo = Some(q.to_vec());
        true
    }
    /// A imagem inteira, com o rodape fixo uma vez so, no fim.
    pub fn terminar(&self) -> (usize, Vec<u8>) {
        let mut v = Vec::with_capacity((self.altura + self.pe) * self.l);
        for p in &self.partes { v.extend_from_slice(p); }
        if let Some(u) = self.ultimo.as_ref().filter(|_| self.pe > 0) { v.extend_from_slice(&u[(self.h - self.pe) * self.l..]); }
        (self.altura + self.pe, v)
    }
    fn igual(&self, a: &[u8], b: &[u8], y: usize) -> bool { a[y * self.l..][..self.l] == b[y * self.l..][..self.l] }
    /// Quantas linhas o conteudo subiu entre dois quadros, ou 0, e a altura do rodape parado.
    fn andou(&self, a: &[u8], b: &[u8], maximo: usize) -> (usize, usize) {
        let h = self.h;
        let topo = (0..h).take_while(|y| self.igual(a, b, *y)).count();
        if topo == h { return (0, 0); }
        let pe = (0..h - topo).take_while(|y| self.igual(a, b, h - 1 - y)).count();
        let alto = h - pe - topo;
        if alto < 24 { return (0, pe); }
        let (ga, gb) = (self.assinar(a), self.assinar(b));
        let (mut melhor, mut custo) = (f64::MAX, vec![f64::MAX; alto]);
        let sobra = (alto / 12).max(16);
        for d in 0..=(alto - sobra).min(maximo) {
            let (linhas, mut soma, mut n) = (alto - d, 0.0, 0);
            for y in (0..linhas).step_by((linhas / 160).max(1)) {
                let (i, j) = ((topo + d + y) * AMOSTRAS, (topo + y) * AMOSTRAS);
                let l: i32 = ga[i..i + AMOSTRAS].iter().zip(&gb[j..j + AMOSTRAS]).map(|(a, b)| (a - b).abs()).sum();
                // Uma faixa animada nao estraga o resto.
                soma += (l as f64 / AMOSTRAS as f64).min(60.0);
                n += 1;
                if n > 40 && soma / n as f64 > melhor * 4.0 + 40.0 { break; }
            }
            custo[d] = soma / n.max(1) as f64;
            melhor = melhor.min(custo[d]);
        }
        if melhor > 9.0 { return (0, pe); }
        // Linhas parecidas, como as de uma tabela, quase encaixam em varios lugares: ai vale a conta com todos os pontos.
        let mut perto: Vec<usize> = (0..alto).filter(|d| custo[*d] <= melhor + 0.6).collect();
        perto.sort_by(|a, b| custo[*a].total_cmp(&custo[*b]));
        perto.truncate(48);
        if perto.len() > 1 {
            let exatos: Vec<(usize, f64)> = std::thread::scope(|s| {
                let v: Vec<_> = perto.chunks(perto.len().div_ceil(6)).map(|c| s.spawn(move || c.iter().map(|d| (*d, self.exato(a, b, topo, *d, alto - d))).collect::<Vec<_>>())).collect();
                v.into_iter().flat_map(|t| t.join().unwrap_or_default()).collect()
            });
            for (d, c) in &exatos { custo[*d] = *c; }
            melhor = exatos.iter().map(|e| e.1).fold(f64::MAX, f64::min);
        }
        let serve = |c: f64| c <= melhor * 1.05 + 0.0005;
        if serve(custo[0]) { return (0, pe); }
        // Se ainda empatar, o conteudo e mesmo igual: o mais parecido com o passo anterior ou, sem ele, o menor.
        perto.sort();
        let mut r = 0usize;
        for d in perto { if serve(custo[d]) && (r == 0 || self.passo > 0 && d.abs_diff(self.passo) < r.abs_diff(self.passo)) { r = d; } }
        (r, pe)
    }
    fn exato(&self, a: &[u8], b: &[u8], topo: usize, d: usize, linhas: usize) -> f64 {
        let mut soma = 0u64;
        for y in 0..linhas {
            let (x, z) = (&a[(topo + d + y) * self.l..][..self.l], &b[(topo + y) * self.l..][..self.l]);
            if x != z { soma += x.chunks_exact(4).zip(z.chunks_exact(4)).map(|(x, z)| x[1].abs_diff(z[1]).min(60) as u64).sum::<u64>(); }
        }
        soma as f64 / (linhas * self.w) as f64
    }
    /// O brilho de algumas colunas de cada linha.
    fn assinar(&self, p: &[u8]) -> Vec<i32> {
        let mut v = Vec::with_capacity(self.h * AMOSTRAS);
        for y in 0..self.h { for x in 0..AMOSTRAS { let i = y * self.l + ((x as f64 + 0.5) * self.w as f64 / AMOSTRAS as f64) as usize * 4; v.push((p[i] as i32 + p[i + 1] as i32 * 2 + p[i + 2] as i32) >> 2); } }
        v
    }
}
#[cfg(test)]
mod testes {
    use super::*;
    const W: usize = 200;
    fn ruido(x: usize, y: usize) -> u8 { ((x * 73 + y * 151 + (x / 9) * (y / 5) * 37) % 251) as u8 }
    fn pagina(h: usize, cor: impl Fn(usize, usize) -> u8) -> Vec<u8> { let mut v = vec![]; for y in 0..h { for x in 0..W { let c = cor(x, y); v.extend([c, c, c, 255]); } } v }
    /// Cabecalho e rodape parados, com a pagina passando no meio.
    fn janela(p: &[u8], de: usize, h: usize, topo: usize, pe: usize) -> Vec<u8> {
        let mut v = pagina(topo, |x, y| (x + y * 3) as u8);
        v.extend_from_slice(&p[de * W * 4..(de + h - topo - pe) * W * 4]);
        v.extend(pagina(pe, |x, y| (200 + (x * y) % 50) as u8));
        v
    }
    #[test] fn encaixa_com_topo_e_rodape() {
        let p = pagina(900, ruido);
        let mut e = Emenda::nova(W, 300);
        for de in [0, 90, 210, 300] { assert!(e.por(&janela(&p, de, 300, 30, 20), 0), "{de}"); }
        assert!(!e.por(&janela(&p, 300, 300, 30, 20), 0));
        let (h, v) = e.terminar();
        assert_eq!(h, 300 + 300);
        assert!(v[30 * W * 4..580 * W * 4] == p[..550 * W * 4]);
    }
    #[test] fn tabela_repetida_segue_o_passo() {
        let p = pagina(1200, |x, y| if y % 40 < 2 { 90 } else if (y % 40 > 12 && y % 40 < 24) && x % (7 + y / 40) < 3 { 20 } else { 240 });
        let mut e = Emenda::nova(W, 400);
        for de in [0, 120, 240, 360] { assert!(e.por(&janela(&p, de, 400, 0, 0), 0), "{de}"); }
        assert_eq!(e.terminar().0, 760);
    }
}
