//! Os icones da dock: lidos em outra linha, no tamanho em que aparecem.
use super::nomes::{self, Icone as Qual};
use super::programas;
use crate::casco;
use crate::snap::imagem::Imagem;
use crate::tela::{Area, Tela};
use windows::Win32::Graphics::Direct2D::*;
use windows::core::Interface;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

pub struct Icone { pub id: usize, pub w: u32, pub h: u32, pub pontos: Vec<u8> }
fn novo(w: u32, h: u32, pontos: Vec<u8>) -> Arc<Icone> { static N: AtomicUsize = AtomicUsize::new(1 << 40); Arc::new(Icone { id: N.fetch_add(1, SeqCst), w, h, pontos }) }
/// Um quadrado ja lido.
pub fn pronto(px: u32, pontos: Vec<u8>) -> Arc<Icone> { novo(px, px, pontos) }
/// Pontos do icone no maior aumento, em degraus para o ajuste de tamanho nao recarregar a cada passo.
pub fn maior(icone: f32, amplia: f32, k: f32) -> u32 { (((icone * (1.0 + amplia) * k * 1.15 / 32.0).ceil() * 32.0) as u32).clamp(96, 288) }
pub fn ler(chave: &str, nome: &str, px: u32) -> Option<Arc<Icone>> {
    if chave == programas::INICIAR { return None; }
    if chave != programas::LIXEIRA { if let Some(i) = match nomes::qual(chave, nome) { Qual::Deste(n) => da_colecao(&super::ajustes::pasta().join("icones").join(format!("{n}.png")).display().to_string(), px), Qual::Proprio(a) => da_colecao(&a, px), Qual::Original => None } { return Some(i); } }
    let c = match chave { programas::LIXEIRA => "shell:RecycleBinFolder".into(), c if c.starts_with("macdesk:") => std::env::current_exe().ok()?.display().to_string(), c => programas::arquivo(c) };
    casco::so_icone(&c, px as i32).map(|(w, h, p)| novo(w, h, p))
}
pub fn da_pasta(nome: &str, px: u32) -> Option<Arc<Icone>> { da_colecao(&super::ajustes::pasta().join("icones").join(format!("{nome}.png")).display().to_string(), px) }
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
/// Um arquivo de uma pasta: o programa com o icone que tem na dock; o resto, com a miniatura.
pub fn de_arquivo(caminho: &str, nome: &str, pasta: bool, px: u32) -> Option<Arc<Icone>> {
    if !pasta { if let Some(k) = nomes::do_arquivo(caminho) { if let Qual::Deste(n) = nomes::qual(&k, nome) { return da_colecao(&super::ajustes::pasta().join("icones").join(format!("{n}.png")).display().to_string(), px); } } }
    // O que esta so na nuvem nao e baixado por isso.
    let nuvem = std::fs::metadata(caminho).is_ok_and(|m| std::os::windows::fs::MetadataExt::file_attributes(&m) & 0x441000 != 0);
    if nuvem || pasta { casco::so_icone(caminho, px as i32) } else { casco::miniatura(caminho, px as i32) }.map(|(w, h, p)| novo(w, h, p))
}
pub fn por(d: &Tela, i: &Icone, a: Area, forca: f32) {
    // Um icone que nao e quadrado fica inteiro, no meio.
    let f = (a.w / i.w as f32).min(a.h / i.h as f32); let (w, h) = (i.w as f32 * f, i.h as f32 * f); let a = crate::tela::area(a.x + (a.w - w) / 2.0, a.y + (a.h - h) / 2.0, w, h);
    if !d.imagens.borrow().contains_key(&i.id) { let Some(b) = d.imagem(i.w, i.h, &i.pontos) else { return }; d.imagens.borrow_mut().insert(i.id, b); }
    let v = d.imagens.borrow();
    let b = &v[&i.id];
    match d.rt.cast::<ID2D1DeviceContext>() { Ok(c) => unsafe { c.DrawBitmap(b, Some(&a.d2d()), forca, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None) }, Err(_) => d.por(b, a, forca) }
}
/// Enche a area, com os cantos redondos.
pub fn redondo(d: &Tela, i: &Icone, a: Area, raio: f32) { if !d.imagens.borrow().contains_key(&i.id) { let Some(b) = d.imagem(i.w, i.h, &i.pontos) else { return }; d.imagens.borrow_mut().insert(i.id, b); } d.preencher(&d.imagens.borrow()[&i.id], a, raio); }
/// Uma imagem que chegou inteira, reduzida ao que se usa.
pub fn da_imagem(b: &[u8], px: u32) -> Option<Arc<Icone>> { let i = Imagem::de_bytes(b)?; let m = i.w.min(i.h); let i = if m > px { i.reduzir(px as f64 / m as f64) } else { i }; Some(novo(i.w, i.h, i.p)) }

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
