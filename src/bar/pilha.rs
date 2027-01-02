//! O conteudo de uma pasta da dock, em leque ou em grade. Fecha ao clicar fora, abrir algo ou apertar Esc.
use crate::idioma::{tr, trf};
use super::icones::{self, Icone};
use super::{CASA, ajustes, desenhos, nomes, programas};
use crate::janela::Fazer;
use crate::json::J;
use crate::menu::{item, risco};
use crate::snap::peca::{self, Botoes, E, HALO, Jan, Molde, Peca, menu};
use crate::snap::tomada::Monitor;
use crate::tela::*;
use std::cell::RefCell;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::WM_DESTROY;

const LEQUE: usize = 9; const GRADE: usize = 200; const COLUNAS: usize = 5; const DEGRAU: f32 = 58.0; const IMG: f32 = 46.0; const PECA: f32 = 100.0; const LINHA: f32 = 96.0; const ANDAR: usize = 1;
#[derive(Clone)]
pub struct Coisa { caminho: String, nome: String, pasta: bool, icone: Option<Arc<Icone>> }
/// Nada, quando a pasta nao existe mais ou nao pode ser lida.
pub fn ler(pasta: &str, por_nome: bool) -> Option<Vec<Coisa>> {
    use std::os::windows::fs::MetadataExt;
    let mut v: Vec<_> = std::fs::read_dir(pasta).ok()?.flatten().filter_map(|e| { let m = e.metadata().ok()?; (m.file_attributes() & 6 == 0).then(|| (m.is_dir(), m.creation_time(), e.file_name().to_string_lossy().to_string(), e.path().display().to_string())) }).collect();
    // A data de criacao e a de chegada na pasta: um arquivo baixado guarda a de modificacao original.
    if por_nome { v.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| nomes::simples(&a.2).cmp(&nomes::simples(&b.2)))); } else { v.sort_by_key(|x| std::cmp::Reverse(x.1)); }
    Some(v.into_iter().map(|(p, _, n, c)| { let b = n.to_lowercase(); let nome = if !p && (b.ends_with(".lnk") || b.ends_with(".url")) { n[..n.len() - 4].to_string() } else { n }; Coisa { caminho: c, nome, pasta: p, icone: None } }).collect())
}
#[derive(Clone, Copy, PartialEq)]
enum A { Coisa(usize), Pasta, Voltar }
struct Pilha { nome: String, caminho: String, trilha: Vec<String>, v: Option<Vec<Coisa>>, leque: Option<usize>, vira: bool, rola: f32, b: Botoes<A>, desde: Instant, mon: Monitor, centro: f32, base: f32, por_nome: bool }
thread_local! { static ABERTA: RefCell<Option<(String, Jan)>> = const { RefCell::new(None) }; }
pub fn aberta() -> Option<String> { ABERTA.with_borrow(|a| a.as_ref().filter(|a| a.1.viva()).map(|a| a.0.clone())) }
pub fn fechar() { if let Some((_, j)) = ABERTA.take() { j.fechar(); } }

/// `centro` e `base`: o icone da dock e o limite de baixo, em pontos do monitor.
pub fn abrir(chave: String, nome: String, mon: Monitor, centro: f32, base: f32) {
    fechar();
    // A pasta e lida antes de aparecer, para a janela ja nascer do tamanho certo.
    crate::casco::em_outra_linha(move || { let v = ler(&chave, modo(&chave).1); super::entregar(Box::new(move || mostrar(chave, nome, mon, centro, base, v))); });
}
/// Leque, grade ou o que couber; e se vai em ordem alfabetica.
pub fn modo(chave: &str) -> (Option<bool>, bool) {
    let v = ajustes::pastas();
    let p = v.iter().find(|p| p.em("Path").and_then(|p| p.txt()).is_some_and(|c| c.eq_ignore_ascii_case(chave)));
    let t = |c: &str| p.and_then(|p| p.em(c)).and_then(|t| t.txt()).unwrap_or("").to_string();
    (match t("View").as_str() { "Fan" => Some(true), "Grid" => Some(false), _ => None }, t("Sort") != "Recent")
}
pub fn por_modo(chave: &str, campo: &str, valor: &str) {
    let mut v = ajustes::pastas();
    for p in &mut v { if p.em("Path").and_then(|p| p.txt()).is_some_and(|c| c.eq_ignore_ascii_case(chave)) { if let J::Obj(o) = p { o.retain(|c| c.0 != campo); o.push((campo.into(), J::Txt(valor.into()))); } } }
    ajustes::por_pastas(v);
}
fn nova(chave: String, nome: String, mon: Monitor, centro: f32, base: f32, v: Option<Vec<Coisa>>) -> Pilha {
    let (leque, por_nome) = modo(&chave);
    let mut p = Pilha { caminho: chave, nome, trilha: vec![], v, leque: None, vira: false, rola: 0.0, b: Botoes::default(), desde: Instant::now(), mon, centro, base, por_nome };
    let cabe = LEQUE.min(((p.espaco() / DEGRAU) as usize).saturating_sub(1));
    let n = p.v.as_ref().map_or(0, |v| v.len());
    if n > 0 && leque.unwrap_or(n <= cabe) { p.leque = Some(n.min(cabe)); p.vira = centro - 290.0 < 8.0; }
    p
}
fn mostrar(chave: String, nome: String, mon: Monitor, centro: f32, base: f32, v: Option<Vec<Coisa>>) {
    let p = nova(chave.clone(), nome, mon, centro, base, v);
    let onde = p.lugar();
    let Ok(j) = peca::abrir(Molde { titulo: "MacBar Pasta".into(), onde, k: mon.k, foco: true, oculta: false, casa: CASA, ..Default::default() }, p) else { return };
    ABERTA.set(Some((chave, j)));
    j.avisar(VESTIR); j.tempo(ANDAR, 12); j.mostrar(true);
}
const VESTIR: usize = 2;
type Vindas = Vec<(String, Arc<Icone>)>;
thread_local! { static VINDAS: RefCell<Vindas> = const { RefCell::new(vec![]) }; }
impl Pilha {
    /// Sem cobrir a barra do topo.
    fn espaco(&self) -> f32 { self.base - 40.0 }
    fn mostradas(&self) -> usize { self.v.as_ref().map_or(0, |v| v.len().min(GRADE)) }
    fn corpo(&self) -> f32 { let n = self.mostradas(); if n == 0 { 70.0 } else { (n.div_ceil(COLUNAS) as f32 * LINHA).min(460.0).min(self.espaco() - 110.0) } }
    fn medida(&self) -> (f32, f32) { match self.leque { Some(n) => (460.0 + if self.vira { 60.0 } else { 0.0 }, (n + 1) as f32 * DEGRAU + 44.0), None => (COLUNAS as f32 * PECA + 24.0 + HALO * 2.0, self.corpo() + 62.0 + self.rodape() + HALO * 2.0) } }
    fn rodape(&self) -> f32 { if self.v.as_ref().is_some_and(|v| v.len() > GRADE) { 24.0 } else { 0.0 } }
    fn origem(&self) -> f32 { if self.vira { 50.0 } else { 290.0 } }
    fn lugar(&self) -> RECT {
        let (w, h) = self.medida();
        let larg = (self.mon.area.right - self.mon.area.left) as f32 / self.mon.k;
        let (x, y) = if self.leque.is_some() { ((self.centro - self.origem()).min(larg - w + 40.0), self.base - h) } else { ((self.centro - w / 2.0).clamp(8.0 - HALO, (larg - 8.0 + HALO - w).max(0.0)), self.base - h + HALO - 4.0) };
        let p = |v: f32| (v * self.mon.k).round() as i32;
        let (l, t) = (self.mon.area.left + p(x), self.mon.area.top + p(y));
        RECT { left: l, top: t, right: l + p(w), bottom: t + p(h) }
    }
    /// O item na posicao `i` do leque, de baixo para cima. A ordem alfabetica se le de cima para baixo.
    fn do_leque(&self, i: usize, n: usize) -> Option<A> { if i == n { Some(A::Pasta) } else { Some(A::Coisa(if self.por_nome { n - 1 - i } else { i })) } }
    fn por_leque(&mut self, d: &Tela, h: f32, n: usize) {
        let t = ajustes::tema();
        let claro = ajustes::claro();
        let fundo = tinta(if claro { 0xF9EBEBEE } else { 0xF7252527 });
        let total = self.v.as_ref().map_or(0, |v| v.len());
        let passou = self.desde.elapsed().as_millis() as f32;
        let mut b = vec![];
        for i in 0..=n {
            let Some(a) = self.do_leque(i, n) else { continue };
            let (curva, f) = (1.15 * (i * i) as f32, i as f32);
            // Sai do icone da dock e sobe ate o lugar, abrindo a curva.
            let p = 1.0 - (1.0 - (passou / (190.0 + 18.0 * f)).min(1.0)).powi(3);
            let (cx, cy) = (self.origem() + curva * p, h - 12.0 - f * DEGRAU - IMG / 2.0 + (f * DEGRAU + 20.0) * (1.0 - p));
            let c = if let A::Coisa(q) = a { self.v.as_ref().and_then(|v| v.get(q)) } else { None };
            let nome = c.map_or_else(|| if total > n { trf("Mais {0} na pasta", &[&(total - n).to_string()]) } else { tr("Abrir pasta").into() }, |c| c.nome.clone());
            let l = d.medida(&nome, 13.0, false).min(230.0).ceil() + 21.0;
            let rotulo = if self.vira { area(cx + IMG / 2.0 + 10.0, cy - 14.0, l, 28.0) } else { area(cx - IMG / 2.0 - 10.0 - l, cy - 14.0, l, 28.0) };
            let img = area(cx - IMG / 2.0, cy - IMG / 2.0, IMG, IMG);
            let sobre = self.b.sobre == Some(a);
            girar(d, if self.vira { img.x } else { img.x + IMG }, cy, f * 0.9, || {
                d.sombra(rotulo, 9.0);
                d.cheio(rotulo, 9.0, if sobre { t.destaque } else { fundo });
                d.texto(&nome, area(rotulo.x + 10.0, rotulo.y, l - 20.0, 27.0), 13.0, false, Lado::Esq, if sobre { tinta(0xFFFFFFFF) } else { t.texto });
                match c { Some(c) => if let Some(i) = &c.icone { icones::por(d, i, img, 1.0) }, None => { d.bola(cx, cy, 19.0, fundo); d.simbolo("\u{E8A7}", img, 15.0, t.texto); } }
            });
            b.push((img.junto(rotulo), a, ""));
        }
        self.b.v = b;
    }
    fn por_grade(&mut self, d: &Tela, w: f32, h: f32) {
        let t = ajustes::tema();
        let a = area(HALO, HALO, w - HALO * 2.0, h - HALO * 2.0);
        super::fundo(d, a, 14.0);
        let mut b = vec![];
        let mut x = a.x + 18.0;
        if !self.trilha.is_empty() { let v = area(x - 6.0, a.y + 12.0, 26.0, 26.0); d.cheio(v, 13.0, if self.b.sobre == Some(A::Voltar) { t.aberto } else { t.sobre }); d.simbolo("\u{E76B}", v, 11.0, t.texto); b.push((v, A::Voltar, tr("Voltar"))); x += 28.0; }
        d.texto(&if self.trilha.is_empty() { self.nome.clone() } else { crate::obra::nome(&self.caminho) }, area(x, a.y + 12.0, 320.0, 26.0), 14.0, true, Lado::Esq, t.texto);
        let l = (d.medida(tr("Abrir pasta"), 13.0, false).ceil() + 24.0).max(98.0);
        let q = area(a.x + a.w - 14.0 - l, a.y + 12.0, l, 26.0);
        peca::pilula(d, &t, q, tr("Abrir pasta"), None, self.b.sobre == Some(A::Pasta), true);
        b.push((q, A::Pasta, ""));
        let corpo = area(a.x + 12.0, a.y + 48.0, COLUNAS as f32 * PECA, self.corpo());
        match self.v.as_ref().filter(|v| !v.is_empty()) {
            None => d.texto(if self.v.is_none() { tr("Não deu para ler esta pasta") } else { tr("Pasta vazia") }, corpo, 13.0, false, Lado::Meio, t.fraco),
            Some(v) => {
                d.cortar(corpo, || for (i, c) in v.iter().take(GRADE).enumerate() {
                    let q = area(corpo.x + (i % COLUNAS) as f32 * PECA, corpo.y + (i / COLUNAS) as f32 * LINHA - self.rola, PECA, LINHA);
                    if !q.cruza(corpo) { continue; }
                    if self.b.sobre == Some(A::Coisa(i)) { d.cheio(q.folga(-1.0), 10.0, t.sobre); }
                    if let Some(i) = &c.icone { icones::por(d, i, area(q.x + (PECA - IMG) / 2.0, q.y + 7.0, IMG, IMG), 1.0); }
                    for (n, l) in d.quebrar(&c.nome, PECA - 10.0, 11.5).iter().take(2).enumerate() { d.texto(l, area(q.x + 5.0, q.y + 58.0 + n as f32 * 15.0, PECA - 10.0, 15.0), 11.5, false, Lado::Meio, t.texto); }
                    b.push((area(q.x, q.y.max(corpo.y), q.w, (q.y + q.h).min(corpo.y + corpo.h) - q.y.max(corpo.y)), A::Coisa(i), ""));
                });
                if v.len() > GRADE { d.texto(&trf("Mais {0} na pasta", &[&(v.len() - GRADE).to_string()]), area(corpo.x, corpo.y + corpo.h, corpo.w, 24.0), 11.5, false, Lado::Meio, t.fraco); }
                let alto = self.mostradas().div_ceil(COLUNAS) as f32 * LINHA;
                if alto > corpo.h { let q = corpo.h / alto; d.cheio(area(a.x + a.w - 8.0, corpo.y + self.rola * q, 4.0, corpo.h * q), 2.0, t.trilho); }
            }
        }
        self.b.v = b;
    }
    fn vestir(&self) {
        let px = (IMG * self.mon.k * 1.25) as u32;
        let v: Vec<(String, String, bool)> = self.v.iter().flatten().take(GRADE).filter(|c| c.icone.is_none()).map(|c| (c.caminho.clone(), c.nome.clone(), c.pasta)).collect();
        let quem = self.caminho.clone();
        crate::casco::em_outra_linha(move || for (c, n, p) in v {
            let Some(i) = icones::de_arquivo(&c, &n, p, px) else { continue };
            let quem = quem.clone();
            // A pasta mudou ou fechou: o resto nao interessa mais.
            if !super::entregar(Box::new(move || { let Some(j) = ABERTA.with_borrow(|a| a.as_ref().map(|a| a.1)).filter(|j| j.viva()) else { return }; let _ = quem; VINDAS.with_borrow_mut(|v| v.push((c, i))); j.avisar(CHEGOU); })) { return; }
        });
    }
    fn ir(&mut self, j: Jan) { self.v = ler(&self.caminho, self.por_nome); self.rola = 0.0; self.b = Botoes::default(); j.por(self.lugar()); self.vestir(); }
    fn fazer(&mut self, a: A, j: Jan) {
        match a {
            A::Voltar => if let Some(c) = self.trilha.pop() { self.caminho = c; self.ir(j); },
            A::Pasta => { let c = self.caminho.clone(); fechar(); peca::adiar(move || programas::abrir(&c)); }
            A::Coisa(i) => { let Some(c) = self.v.as_ref().and_then(|v| v.get(i)).cloned() else { return };
                if c.pasta && self.leque.is_none() { self.trilha.push(std::mem::replace(&mut self.caminho, c.caminho)); return self.ir(j); }
                fechar(); peca::adiar(move || if c.pasta { programas::abrir(&c.caminho) } else { crate::casco::abrir(&c.caminho) }); }
        }
    }
}
const CHEGOU: usize = 3;
fn girar(d: &Tela, x: f32, y: f32, graus: f32, f: impl FnOnce()) {
    use windows_numerics::{Matrix3x2, Vector2};
    unsafe { let mut antes = Matrix3x2::default(); d.rt.GetTransform(&mut antes); d.rt.SetTransform(&(Matrix3x2::rotation_around(graus, Vector2 { X: x, Y: y }) * antes)); f(); d.rt.SetTransform(&antes); }
}
impl Peca for Pilha {
    fn pintar(&mut self, d: &Tela, w: f32, h: f32) { match self.leque { Some(n) => self.por_leque(d, h, n), None => self.por_grade(d, w, h) } }
    fn dica(&self) -> Option<(String, Area)> { let A::Coisa(i) = self.b.sobre? else { return None }; let c = self.v.as_ref()?.get(i)?; (c.nome.chars().count() > 24).then(|| (c.nome.clone(), self.b.onde(A::Coisa(i)).unwrap_or(area(0.0, 0.0, 0.0, 0.0)))) }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Tempo(ANDAR) => { if self.desde.elapsed().as_millis() > 420 { j.parar(ANDAR); } j.redesenhar(); }
            E::Tempo(VESTIR) => self.vestir(),
            E::Tempo(CHEGOU) => { for (c, i) in VINDAS.take() { if let Some(x) = self.v.iter_mut().flatten().find(|x| x.caminho == c) { x.icone = Some(i); } } j.redesenhar(); }
            E::Move(x, y) => if self.b.mover(x, y) { j.redesenhar(); },
            E::Saiu => if self.b.sair() { j.redesenhar(); },
            E::Desce(x, y, _) => if self.b.descer(x, y).is_none() { fechar(); },
            E::Sobe(x, y) => if let Some(a) = self.b.subir(x, y) { self.fazer(a, j); j.redesenhar(); },
            E::Direito(x, y) => if let Some(A::Coisa(i)) = self.b.em(x, y) { peca::adiar(move || { if let Some(0) = menu(vec![item(desenhos::de("open"), tr("Abrir"), false, Fazer::Escolha(0)), risco(), item(desenhos::de("folder"), tr("Abrir a pasta"), false, Fazer::Escolha(1))]).inspect(|n| if *n == 1 { VOLTA.set(Some(A::Pasta)); j.avisar(FAZER); }) { VOLTA.set(Some(A::Coisa(i))); j.avisar(FAZER); } }); },
            E::Tempo(FAZER) => if let Some(a) = VOLTA.take() { self.fazer(a, j); },
            E::Roda(n, ..) => if self.leque.is_none() { let alto = self.mostradas().div_ceil(COLUNAS) as f32 * LINHA; self.rola = (self.rola - n * LINHA * 0.75).clamp(0.0, (alto - self.corpo()).max(0.0)); j.redesenhar(); },
            E::Tecla(VK_ESCAPE) | E::Foco(false) => { if let Some((_, a)) = ABERTA.take() { a.fechar(); } else { j.fechar(); } }
            E::Cru(WM_DESTROY, ..) => VINDAS.set(vec![]),
            _ => return false,
        }
        true
    }
}
const FAZER: usize = 4;
thread_local! { static VOLTA: std::cell::Cell<Option<A>> = const { std::cell::Cell::new(None) }; }

pub fn fotos(destino: &str, k: f32, tom: &str) -> windows::core::Result<()> {
    let mon = Monitor { h: 0, area: RECT { left: 0, top: 0, right: 1920, bottom: 1080 }, livre: RECT { left: 0, top: 0, right: 1920, bottom: 1080 }, k: 1.0 };
    let pasta = "C:\\Windows\\Web\\Wallpaper";
    for (nome, muitas) in [("leque", false), ("grade", true)] {
        let c = if muitas { "C:\\Windows" } else { pasta };
        let mut p = nova(c.into(), Path::new(c).file_name().unwrap().to_string_lossy().into(), mon, 900.0, 980.0, ler(c, true));
        for x in p.v.iter_mut().flatten().take(30) { x.icone = icones::de_arquivo(&x.caminho, &x.nome, x.pasta, 64); }
        p.desde = Instant::now() - std::time::Duration::from_secs(2);
        let (w, h) = p.medida();
        p.b.sobre = Some(A::Coisa(1));
        peca::foto(&format!("{destino}\\pasta-{nome}-{tom}.bmp"), &mut p, w, h, k, if tom == "claro" { 0xFFBCD3E8 } else { 0xFF27405A })?;
    }
    Ok(())
}
#[cfg(test)]
mod testes {
    use super::*;
    fn mon() -> Monitor { let r = RECT { left: 0, top: 0, right: 1920, bottom: 1080 }; Monitor { h: 0, area: r, livre: r, k: 1.0 } }
    fn coisas(n: usize) -> Option<Vec<Coisa>> { Some((0..n).map(|i| Coisa { caminho: format!("C:\\{i}"), nome: format!("{i}"), pasta: false, icone: None }).collect()) }
    #[test] fn leque_ou_grade() {
        let p = nova("x".into(), "x".into(), mon(), 900.0, 980.0, coisas(6));
        assert_eq!(p.leque, Some(6));
        // O primeiro em ordem alfabetica fica no alto, e a pasta acima dele.
        assert!(p.do_leque(5, 6) == Some(A::Coisa(0)) && p.do_leque(6, 6) == Some(A::Pasta));
        assert_eq!(nova("x".into(), "x".into(), mon(), 900.0, 980.0, coisas(40)).leque, None);
        assert_eq!(nova("x".into(), "x".into(), mon(), 900.0, 980.0, None).leque, None);
        // Perto da esquerda os nomes vao para o outro lado, e nada sai do monitor.
        assert!(nova("x".into(), "x".into(), mon(), 100.0, 980.0, coisas(3)).vira);
        for (c, n) in [(20.0, 90), (1900.0, 90), (900.0, 0)] { let r = nova("x".into(), "x".into(), mon(), c, 980.0, coisas(n)).lugar(); assert!(r.left >= -24 && r.right <= 1944 && r.top >= 0, "{r:?}"); }
    }
}
