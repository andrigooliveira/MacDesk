//! Os icones da dock: lidos em outra linha, no tamanho em que aparecem.
use super::nomes::{self, Icone as Qual};
use super::programas;
use crate::casco;
use crate::snap::imagem::Imagem;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

pub struct Icone { pub id: usize, pub w: u32, pub h: u32, pub pontos: Vec<u8> }
fn novo(w: u32, h: u32, pontos: Vec<u8>) -> Arc<Icone> { static N: AtomicUsize = AtomicUsize::new(1 << 40); Arc::new(Icone { id: N.fetch_add(1, SeqCst), w, h, pontos }) }
/// Pontos do icone no maior aumento, em degraus para o ajuste de tamanho nao recarregar a cada passo.
pub fn maior(icone: f32, amplia: f32, k: f32) -> u32 { (((icone * (1.0 + amplia) * k * 1.15 / 32.0).ceil() * 32.0) as u32).clamp(96, 288) }
pub fn ler(chave: &str, nome: &str, px: u32) -> Option<Arc<Icone>> {
    if chave == programas::INICIAR { return None; }
    if chave != programas::LIXEIRA { if let Some(i) = match nomes::qual(chave, nome) { Qual::Deste(n) => da_colecao(&super::ajustes::pasta().join("icones").join(format!("{n}.png")).display().to_string(), px), Qual::Proprio(a) => da_colecao(&a, px), Qual::Original => None } { return Some(i); } }
    let c = match chave { programas::LIXEIRA => "shell:RecycleBinFolder".into(), c if c.starts_with("macdesk:") => std::env::current_exe().ok()?.display().to_string(), c => programas::arquivo(c) };
    casco::so_icone(&c, px as i32).map(|(w, h, p)| novo(w, h, p))
}
fn da_colecao(arquivo: &str, px: u32) -> Option<Arc<Icone>> {
    let i = aparar(Imagem::abrir(arquivo)?);
    let i = if i.w > px { i.reduzir(px as f64 / i.w as f64) } else { i };
    Some(novo(i.w, i.h, i.p))
}
/// Os icones do Mac tem uma folga em volta. Corta parte dela, para o desenho ocupar 89% do espaco; o que sobra e o lugar da sombra.
fn aparar(i: Imagem) -> Imagem {
    let (w, h) = (i.w as i32, i.h as i32);
    let (mut e, mut t, mut d, mut b) = (w, h, -1, -1);
    for y in 0..h { for x in 0..w { if i.p[((y * w + x) * 4 + 3) as usize] >= 200 { e = e.min(x); d = d.max(x); t = t.min(y); b = y; } } }
    let lado = ((d - e).max(b - t) as f32 / 0.89).round() as i32;
    if d < 0 || lado >= w.min(h) { return i; }
    i.recortar(((e + d - lado) / 2).clamp(0, w - lado), ((t + b - lado) / 2).clamp(0, h - lado), lado, lado)
}
#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn apara_a_folga() {
        let mut i = Imagem::nova(100, 100, true);
        for y in 30..70 { for x in 30..70 { i.p[(y * 100 + x) * 4 + 3] = 255; } }
        let a = aparar(i);
        assert_eq!((a.w, a.h), (44, 44));
        assert_eq!((maior(40.0, 0.6, 1.0), maior(96.0, 1.5, 2.0)), (96, 288));
    }
}
