//! A espiada: Espaco mostra o arquivo sem abrir programa nenhum, e as setas trocam o que esta nela.
use crate::idioma::tr;
use super::janela::{self, com};
use super::pasta::{Item, tamanho};
use super::{CASA, acoes, ajustes, lista};
use crate::casco;
use crate::snap::peca::*;
use crate::tela::*;
use crate::view::video::{self as filme, Recado, Tocador};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::Graphics::DirectWrite::IDWriteTextLayout;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const TEXTOS: [&str; 32] = ["txt", "md", "json", "xml", "csv", "log", "ini", "cs", "js", "mjs", "ts", "tsx", "jsx", "css", "html", "py", "rs", "go", "java", "c", "cpp", "h", "yml", "yaml", "toml", "ps1", "bat", "sh", "sql", "srt", "xaml", "csproj"];
const FILMES: [&str; 11] = ["mp4", "mov", "m4v", "wmv", "avi", "mkv", "webm", "mp3", "wav", "m4a", "flac"];
const TOPO: f32 = 44.0; const FOLGA: f32 = 14.0; const RELOGIO: usize = 1;
#[derive(Default)]
enum Miolo { #[default] Nada, Imagem(u32, u32, Vec<u8>), Texto(String), Filme(String) }
#[derive(Default)]
struct Espiada { nome: String, conta: String, miolo: Miolo, vez: usize, imagem: Option<ID2D1Bitmap>, folha: Option<(IDWriteTextLayout, f32)>, rolou: f32, sobra: f32,
    tocador: Option<Tocador>, pronto: bool, filme: Option<crate::view::placa::Filme>, tocando: bool, dura: f64, onde: f64, trilho: Area, puxa: bool }
#[derive(Clone)]
pub struct Aberta { j: Jan, e: Rc<RefCell<Espiada>> }
struct Casca(Rc<RefCell<Espiada>>);

pub fn alternar(j: Jan) {
    if com(j, |n| n.espiada.is_some()) == Some(true) { return fechar(j); }
    let Some(Some(i)) = com(j, |n| n.aqui().lista.focado().cloned()) else { return };
    let e: Rc<RefCell<Espiada>> = Rc::default();
    let Ok(p) = abrir(Molde { titulo: "MacFiles Espiar".into(), k: j.k(), modo: Modo::Placa, oculta: false, casa: CASA, ..Default::default() }, Casca(e.clone())) else { return };
    unsafe {
        // Presa a janela dela: sobe, desce e fecha junto.
        SetWindowLongPtrW(p.h(), GWLP_HWNDPARENT, j.0);
        crate::tela::sem_borda(p.h());
        let _ = DwmSetWindowAttribute(p.h(), DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND as *const _ as *const _, 4);
    }
    com(j, |n| n.espiada = Some(Aberta { j: p, e }));
    trocar(j, Some(i));
}
pub fn fechar(j: Jan) { if let Some(a) = com(j, |n| n.espiada.take()).flatten() { a.e.borrow_mut().parar(); a.j.fechar(); } }
/// Quem foi para outro programa nao espera achar a espiada por cima dele.
pub fn perdeu_foco(j: Jan) { let e = com(j, |n| n.espiada.as_ref().map(|a| a.j)).flatten(); if let Some(e) = e { if unsafe { GetForegroundWindow() } != e.h() { fechar(j); } } }
pub fn redesenhar() { for j in janela::todas() { if let Some(Some(e)) = com(j, |n| n.espiada.as_ref().map(|a| a.j)) { e.redesenhar(); } } }
pub fn trocar(j: Jan, i: Option<Item>) {
    let (Some(i), Some(Some(a))) = (i, com(j, |n| n.espiada.clone())) else { return };
    let vez = { let mut e = a.e.borrow_mut(); e.vez += 1; e.vez };
    casco::em_outra_linha(move || { let m = ler(&i); super::entregar(Box::new(move || chegou(j, vez, i, m))); });
}
fn ler(i: &Item) -> Miolo {
    // De dentro de um zip, uma copia. Muito grande, so o desenho do tipo.
    let c = if i.no_zip { if i.pasta || i.tamanho > 256 << 20 { None } else { acoes::puxar(std::slice::from_ref(&i.caminho), &AtomicBool::new(false), &mut |_| {}).ok().and_then(|v| v.into_iter().next()) } } else { Some(i.caminho.clone()) };
    let Some(c) = c else { return figura(casco::icone_do_tipo(&i.ext(), 256)) };
    let e = i.ext();
    if !i.nuvem() && FILMES.contains(&e.as_str()) { return Miolo::Filme(c); }
    if !i.nuvem() && TEXTOS.contains(&e.as_str()) { return Miolo::Texto(comeco(&c).unwrap_or_else(|e| e.to_string())); }
    figura(casco::retrato(&c, 1024, i.nuvem()).or_else(|| casco::so_icone(&c, 256)))
}
fn figura(f: Option<(u32, u32, Vec<u8>)>) -> Miolo { f.map_or(Miolo::Nada, |(w, h, p)| Miolo::Imagem(w, h, p)) }
/// O comeco de um arquivo de texto, em qualquer das escritas comuns.
fn comeco(c: &str) -> std::io::Result<String> {
    use std::io::Read;
    let mut b = vec![];
    std::fs::File::open(c)?.take(240_000).read_to_end(&mut b)?;
    let t = match &b[..] {
        [0xFF, 0xFE, r @ ..] => String::from_utf16_lossy(&r.as_chunks::<2>().0.iter().map(|p| u16::from_le_bytes(*p)).collect::<Vec<_>>()),
        [0xFE, 0xFF, r @ ..] => String::from_utf16_lossy(&r.as_chunks::<2>().0.iter().map(|p| u16::from_be_bytes(*p)).collect::<Vec<_>>()),
        r => { let r = r.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(r); match std::str::from_utf8(r) { Ok(t) => t.into(), Err(e) if e.error_len().is_none() => String::from_utf8_lossy(&r[..e.valid_up_to()]).into(), Err(_) => r.iter().map(|b| *b as char).collect() } }
    };
    Ok(t.chars().take(60_000).collect())
}
fn chegou(j: Jan, vez: usize, i: Item, m: Miolo) {
    let Some(Some(a)) = com(j, |n| n.espiada.clone()) else { return };
    let mut e = a.e.borrow_mut();
    if e.vez != vez { return; }
    e.parar();
    let k = j.k();
    let r = j.lugar();
    let (jw, jh) = ((r.right - r.left) as f32 / k, (r.bottom - r.top) as f32 / k);
    let (w, h) = ((jw * 0.86).min(980.0), (jh * 0.9).min(760.0));
    let (w, h) = if let Miolo::Imagem(a, b, _) = &m { medida(*a as f32, *b as f32, w, h) } else { (w, h) };
    let filme = if let Miolo::Filme(c) = &m { Some(c.clone()) } else { None };
    *e = Espiada { nome: i.nome.clone(), conta: if i.pasta { lista::o_que_e(&i) } else { format!("{} · {}", lista::o_que_e(&i), tamanho(i.tamanho)) }, miolo: m, vez, ..Default::default() };
    drop(e);
    let (l, b) = ((w * k) as i32, (h * k) as i32);
    let p = a.j;
    unsafe { let _ = SetWindowPos(p.h(), None, (r.left + r.right - l) / 2, (r.top + r.bottom - b) / 2, l, b, SWP_NOACTIVATE | SWP_NOZORDER); }
    p.redesenhar();
    p.mostrar(false);
    if let Some(c) = filme { filme::abrir(p.0, BANDEJA, vez, c, 1.0, false); }
}
/// O tamanho da espiada para esta imagem, sem aumentar o que e pequeno.
fn medida(a: f32, b: f32, w: f32, h: f32) -> (f32, f32) { let k = ((w - FOLGA * 2.0) / a).min((h - TOPO - FOLGA) / b).min(1.0); ((a * k + FOLGA * 2.0).max(380.0), (b * k + TOPO + FOLGA).max(240.0)) }

impl Espiada {
    fn parar(&mut self) { if self.tocando { filme::acordada(false); } (self.tocando, self.pronto, self.tocador, self.filme) = (false, false, None, None); }
    fn tocar(&mut self, j: Jan, sim: bool) { let Some(t) = &self.tocador else { return }; t.tocar(sim); self.tocando = sim; filme::acordada(sim); if sim { j.tempo(RELOGIO, 200); } else { j.parar(RELOGIO); } }
    fn comecar(&mut self, j: Jan) {
        if !self.pronto || self.tocando { return; }
        let Some(t) = &self.tocador else { return };
        let (w, h) = t.medida();
        self.dura = t.duracao();
        // Uma musica nao tem quadro.
        if w > 0 && h > 0 { self.filme = j.filme(w, h); }
        self.tocar(j, true);
    }
    fn recado(&mut self, j: Jan, r: Recado) {
        match r {
            Recado::Tocador(t) => { self.tocador = Some(t); self.comecar(j); }
            Recado::Pronto => { self.pronto = true; self.comecar(j); }
            Recado::Quadro => if let (Some(t), Some(f)) = (&self.tocador, &self.filme) { t.quadro(f); },
            Recado::Fim => { self.tocar(j, false); if let Some(t) = &self.tocador { t.ir(0.0); } self.onde = 0.0; }
            Recado::Falha(_) => { self.parar(); self.miolo = Miolo::Texto(tr("O Windows não sabe tocar este arquivo.").into()); }
        }
        j.redesenhar();
    }
    fn puxar(&mut self, x: f32) { self.onde = parte_em(self.trilho, x) as f64 * self.dura; if let Some(t) = &self.tocador { t.ir(self.onde); } }
    fn pintar(&mut self, d: &Tela, w: f32, h: f32) {
        let t = ajustes::tema();
        d.cheio(area(0.0, 0.0, w, h), 0.0, t.menu);
        let l = (d.medida(&self.nome, 13.0, true) + 2.0).min(w - 60.0);
        d.texto(&self.nome, area(18.0, 6.0, l, 32.0), 13.0, true, Lado::Esq, t.texto);
        d.texto(&self.conta, area(28.0 + l, 6.0, w - 46.0 - l, 32.0), 12.0, false, Lado::Esq, t.fraco);
        let a = area(FOLGA, TOPO, w - FOLGA * 2.0, h - TOPO - FOLGA);
        match &self.miolo {
            Miolo::Nada => {}
            Miolo::Imagem(x, y, p) => { if self.imagem.is_none() { self.imagem = d.imagem(*x, *y, p); } if let Some(b) = &self.imagem { d.por(b, caber(a, *x as f32, *y as f32), 1.0); } }
            Miolo::Texto(s) => {
                if self.folha.is_none() { self.folha = d.folha(s, a.w - 14.0, 12.5); }
                let Some((f, alto)) = &self.folha else { return };
                self.sobra = (alto - a.h).max(0.0);
                self.rolou = self.rolou.clamp(0.0, self.sobra);
                d.cortar(a, || d.por_folha(f, a.x, a.y - self.rolou, t.texto));
                if self.sobra > 0.0 { let q = (a.h * a.h / alto).max(32.0); d.cheio(area(w - 9.0, a.y + (a.h - q) * self.rolou / self.sobra, 4.0, q), 2.0, t.trilho); }
            }
            Miolo::Filme(_) => {
                let v = area(a.x, a.y, a.w, a.h - 34.0);
                if let (Some(f), Some(m)) = (&self.filme, self.tocador.as_ref().map(|t| t.medida())) { d.por(&f.imagem, caber(v, m.0 as f32, m.1 as f32), 1.0); } else { let s = v.h.min(120.0); d.colorido(super::icones::MUSICA, area(v.x + (v.w - s) / 2.0, v.y + (v.h - s) / 2.0, s, s)); }
                let y = a.y + a.h - 26.0;
                d.simbolo(if self.tocando { "\u{E769}" } else { "\u{E768}" }, area(a.x, y, 26.0, 26.0), 13.0, t.texto);
                self.trilho = area(a.x + 30.0, y, (a.w - 140.0).max(40.0), 26.0);
                trilho(d, &t, self.trilho, if self.dura > 0.0 { (self.onde / self.dura).clamp(0.0, 1.0) as f32 } else { 0.0 });
                d.texto(&format!("{} / {}", filme::relogio(self.onde), filme::relogio(self.dura)), area(a.x + a.w - 106.0, y, 106.0, 26.0), 12.0, false, Lado::Dir, t.fraco);
            }
        }
    }
}
fn caber(a: Area, w: f32, h: f32) -> Area { let k = (a.w / w).min(a.h / h).min(1.0); let (w, h) = (w * k, h * k); area(a.x + (a.w - w) / 2.0, a.y + (a.h - h) / 2.0, w, h) }
impl Peca for Casca {
    fn pintar(&mut self, d: &Tela, w: f32, h: f32) { if let Ok(mut e) = self.0.try_borrow_mut() { e.pintar(d, w, h); } }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        // O recado traz algo na mao: e preciso solta-lo mesmo sem poder atender.
        if let E::Cru(BANDEJA, vez, p) = e { let r = unsafe { Box::from_raw(p as *mut Recado) }; if let Ok(mut n) = self.0.try_borrow_mut() { if n.vez == vez && matches!(n.miolo, Miolo::Filme(_)) { n.recado(j, *r); } } return true; }
        let Ok(mut n) = self.0.try_borrow_mut() else { return false };
        match e {
            E::Placa => { (n.imagem, n.folha, n.filme) = (None, None, None); if n.pronto { let m = n.tocador.as_ref().map(|t| t.medida()).filter(|m| m.0 > 0); if let Some((w, h)) = m { adiar({ let c = self.0.clone(); move || { c.borrow_mut().filme = j.filme(w, h); } }); } } }
            E::Medida => n.folha = None,
            E::Roda(q, ..) => { n.rolou -= q * 60.0; j.redesenhar(); }
            E::Desce(x, y, _) => if matches!(n.miolo, Miolo::Filme(_)) { if n.trilho.tem(x, y) { n.puxa = true; n.puxar(x); } else { let sim = !n.tocando; n.tocar(j, sim); } j.redesenhar(); },
            E::Move(x, _) if n.puxa => { n.puxar(x); j.redesenhar(); }
            E::Sobe(..) => n.puxa = false,
            E::Tempo(RELOGIO) => { if let (false, Some(t)) = (n.puxa, &n.tocador) { n.onde = t.onde(); } j.redesenhar(); }
            E::Cru(WM_DESTROY, ..) => n.parar(),
            _ => return false,
        }
        true
    }
    fn zona(&self, _x: f32, y: f32) -> Zona { if y < TOPO { Zona::Titulo } else { Zona::Dentro } }
}
pub fn fotos(destino: &str, tom: &str, k: f32) -> windows::core::Result<()> {
    let texto = include_str!("inflar.rs");
    let mut v: Vec<(&str, Espiada, f32, f32)> = vec![("espiar-texto", Espiada { nome: "inflar.rs".into(), conta: "Arquivo RS · 9 KB".into(), miolo: Miolo::Texto(texto.into()), ..Default::default() }, 860.0, 560.0), ("espiar-musica", Espiada { nome: "Música.mp3".into(), conta: "MP3 · 4 MB".into(), miolo: Miolo::Filme(String::new()), dura: 200.0, onde: 60.0, tocando: true, ..Default::default() }, 640.0, 360.0)];
    let p: Vec<u8> = (0..200 * 300).flat_map(|i| [(i % 300 * 255 / 300) as u8, (i / 300) as u8, 160, 255]).collect();
    let (w, h) = medida(300.0, 200.0, 900.0, 600.0);
    v.push(("espiar-imagem", Espiada { nome: "Uma imagem pequena.png".into(), conta: "PNG · 80 KB".into(), miolo: Miolo::Imagem(300, 200, p), ..Default::default() }, w, h));
    for (n, e, w, h) in v { foto(&format!("{destino}\\{n}-{tom}.bmp"), &mut Casca(Rc::new(RefCell::new(e))), w, h, k, 0xFF000000)?; }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn le_qualquer_escrita() {
        let c = std::env::temp_dir().join(format!("macfiles-espiar-{}.txt", std::process::id()));
        let ler = |b: &[u8]| { std::fs::write(&c, b).unwrap(); comeco(&c.display().to_string()).unwrap() };
        assert_eq!(ler("ação".as_bytes()), "ação");
        assert_eq!(ler(b"\xEF\xBB\xBFoi"), "oi");
        assert_eq!(ler(&[0xFF, 0xFE, b'o', 0, 0xE7, 0]), "oç");
        assert_eq!(ler(b"a\xE7\xE3o"), "ação");
        assert_eq!(ler("é".repeat(130_000).as_bytes()).chars().count(), 60_000);
        std::fs::remove_file(c).unwrap();
    }
    #[test] fn a_pequena_nao_aumenta() { assert_eq!(medida(100.0, 50.0, 900.0, 600.0), (380.0, 240.0)); let (w, h) = medida(4000.0, 2000.0, 900.0, 600.0); assert!((w - 900.0).abs() < 0.1 && h < 600.0); }
}
