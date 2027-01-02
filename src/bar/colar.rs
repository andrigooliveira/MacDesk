//! O nosso Win+V: o historico da area de transferencia que o proprio Windows guarda. Escolher um cola onde a pessoa estava.
//! O Windows so mostra o historico a quem esta na frente, por isso a leitura comeca depois que o painel aparece. Nada e guardado aqui.
use crate::idioma::tr;
use super::icones::{self, Icone};
use super::{CASA, ajustes, programas, tecla};
use crate::snap::peca::{self, Botoes, E, HALO, Jan, Molde, Peca, pilula};
use crate::snap::tomada::{alt, larg, mouse, sob_o_mouse};
use crate::tela::*;
use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::time::Duration;
use windows::ApplicationModel::DataTransfer::*;
use windows::Storage::Streams::DataReader;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Result, w};

const LARGO: f32 = 340.0; const ALTO: f32 = 430.0; const TOPO: f32 = 46.0; const MARGEM: f32 = 12.0; const LINHA: f32 = 17.0; const VAO: f32 = 6.0;
#[derive(Clone)]
enum Que { Texto(String), Figura(Arc<Icone>), Arquivos }
#[derive(Clone)]
struct Um { id: String, que: Que }
#[derive(Clone)]
enum Lido { Lendo, Desligado, Negado, Itens(Vec<Um>) }
#[derive(Clone, Copy, PartialEq, Debug)]
enum A { Item(usize), Tirar(usize), Limpar, Ligar }
thread_local! { static ABERTO: Cell<isize> = const { Cell::new(0) }; static LIDO: RefCell<Lido> = const { RefCell::new(Lido::Lendo) }; }
fn aberto() -> Option<Jan> { Some(Jan(ABERTO.get())).filter(|j| j.viva()) }
pub fn fechar() { let j = Jan(ABERTO.take()); if j.viva() { j.fechar(); } LIDO.set(Lido::Lendo); }
pub fn alternar() {
    if aberto().is_some() { return fechar(); }
    super::iniciar::fechar(); super::painel::fechar();
    let antes = unsafe { GetForegroundWindow().0 as isize };
    let (m, c) = (sob_o_mouse(), mouse());
    let (l, a) = (((LARGO + HALO * 2.0) * m.k).ceil() as i32, ((ALTO + HALO * 2.0) * m.k).ceil() as i32);
    let f = (HALO * m.k) as i32;
    // Perto do mouse, sem sair da tela: so a sombra pode passar.
    let x = (c.x - larg(RECT { right: l, ..Default::default() }) / 2).clamp(m.livre.left - f, (m.livre.right - l + f).max(m.livre.left - f));
    let y = (c.y - f).clamp(m.livre.top - f, (m.livre.top + alt(m.livre) - a + f).max(m.livre.top - f));
    LIDO.set(Lido::Lendo);
    let Ok(j) = peca::abrir(Molde { titulo: "MacBar Área de transferência".into(), onde: RECT { left: x, top: y, right: x + l, bottom: y + a }, k: m.k, foco: true, casa: CASA, ..Default::default() }, Colar { antes, qual: 0, rola: 0.0, resta: 0.0, b: Botoes::default(), saiu: false }) else { return };
    ABERTO.set(j.0);
    j.pintar_ja();
    j.mostrar(true);
    reler();
}
fn chegou(l: Lido) { super::entregar(Box::new(move || if let Some(j) = aberto() { LIDO.set(l); j.redesenhar(); })); }
fn reler() { crate::casco::em_outra_linha(|| chegou(ler())); }

// ---- O que o Windows guarda ----

fn itens() -> Result<Option<Vec<ClipboardHistoryItem>>> { let r = Clipboard::GetHistoryItemsAsync()?.join()?; Ok(if r.Status()? == ClipboardHistoryItemsResultStatus::Success { Some(r.Items()?.into_iter().collect()) } else { None }) }
fn um(i: &ClipboardHistoryItem) -> Result<Option<Um>> {
    let (id, c) = (i.Id()?.to_string(), i.Content()?);
    let tem = |f: Result<windows::core::HSTRING>| f.and_then(|f| c.Contains(&f)).unwrap_or(false);
    let que = if tem(StandardDataFormats::Text()) { let t = c.GetTextAsync()?.join()?.to_string(); if t.trim().is_empty() { return Ok(None); } Que::Texto(t.chars().take(400).collect()) }
        else if tem(StandardDataFormats::Bitmap()) {
            let s = c.GetBitmapAsync()?.join()?.OpenReadAsync()?.join()?;
            let n = s.Size()?.min(60_000_000) as u32;
            let l = DataReader::CreateDataReader(&s)?;
            let mut v = vec![0u8; l.LoadAsync(n)?.join()? as usize];
            l.ReadBytes(&mut v)?;
            match icones::da_imagem(&v, 220) { Some(i) => Que::Figura(i), None => return Ok(None) }
        }
        else if tem(StandardDataFormats::StorageItems()) { Que::Arquivos } else { return Ok(None) };
    Ok(Some(Um { id, que }))
}
fn ler() -> Lido {
    if !Clipboard::IsHistoryEnabled().unwrap_or(false) { return Lido::Desligado; }
    // O painel pode ainda estar chegando a frente.
    for _ in 0..8 { match itens() { Ok(Some(v)) => return Lido::Itens(v.iter().filter_map(|i| um(i).ok().flatten()).collect()), _ => std::thread::sleep(Duration::from_millis(80)) } }
    Lido::Negado
}
fn achar(id: &str) -> Option<ClipboardHistoryItem> { itens().ok()??.into_iter().find(|i| i.Id().is_ok_and(|x| x == *id)) }
fn usar(id: String, antes: isize) {
    crate::casco::em_outra_linha(move || {
        let foi = achar(&id).and_then(|i| Clipboard::SetHistoryItemAsContent(&i).ok()).is_some_and(|s| s == SetHistoryItemAsContentStatus::Success);
        super::entregar(Box::new(move || { fechar(); if foi { colar_em(antes); } }));
    });
}
/// Cola so se a janela de antes voltou mesmo para a frente.
fn colar_em(antes: isize) { voltar_e(antes, || { tecla::mandar(&[(VK_CONTROL, false), (VK_V, false), (VK_V, true), (VK_CONTROL, true)]); }); }
/// Devolve a frente a janela de antes e so entao faz.
pub fn voltar_e(antes: isize, f: impl FnOnce() + Send + 'static) {
    if !crate::files::alheias::viva(antes) { return; }
    programas::trazer(antes);
    std::thread::spawn(move || {
        for _ in 0..12 { std::thread::sleep(Duration::from_millis(30)); if unsafe { GetForegroundWindow().0 as isize } == antes { std::thread::sleep(Duration::from_millis(40)); f(); return; } }
    });
}
fn ligar_historico() {
    use windows::Win32::System::Registry::*;
    let v = 1u32;
    unsafe { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, w!(r"Software\Microsoft\Clipboard"), w!("EnableClipboardHistory"), REG_DWORD.0, Some(&v as *const _ as *const _), 4); }
}

// ---- O painel ----

struct Colar { antes: isize, qual: usize, rola: f32, resta: f32, b: Botoes<A>, saiu: bool }
fn linhas(d: &Tela, t: &str) -> Vec<String> { let junto = t.split_whitespace().collect::<Vec<_>>().join(" "); d.quebrar_em(&junto, LARGO - MARGEM * 2.0 - 48.0, 12.5, 3).into_iter().filter(|l| !l.is_empty()).collect() }
impl Colar {
    fn quantos(&self) -> usize { LIDO.with_borrow(|l| if let Lido::Itens(v) = l { v.len() } else { 0 }) }
    fn id(&self, i: usize) -> Option<String> { LIDO.with_borrow(|l| if let Lido::Itens(v) = l { v.get(i).map(|u| u.id.clone()) } else { None }) }
    fn escolher(&mut self, i: usize) { if let Some(id) = self.id(i) { self.saiu = true; usar(id, self.antes); } }
    fn tirar(&mut self, i: usize) {
        let Some(id) = self.id(i) else { return };
        LIDO.with_borrow_mut(|l| if let Lido::Itens(v) = l { v.remove(i); });
        self.qual = self.qual.min(self.quantos().saturating_sub(1));
        crate::casco::em_outra_linha(move || if let Some(i) = achar(&id) { let _ = Clipboard::DeleteItemFromHistory(&i); });
    }
    fn fazer(&mut self, a: A) {
        match a {
            A::Item(i) => self.escolher(i), A::Tirar(i) => self.tirar(i),
            // Os fixados pela pessoa continuam: e assim que o Windows limpa.
            A::Limpar => { crate::casco::em_outra_linha(|| { let _ = Clipboard::ClearHistory(); chegou(ler()); }); }
            A::Ligar => { ligar_historico(); crate::casco::em_outra_linha(|| { std::thread::sleep(Duration::from_millis(400)); chegou(ler()); }); }
        }
    }
}
impl Peca for Colar {
    fn pintar(&mut self, d: &Tela, _: f32, _: f32) {
        let t = ajustes::tema();
        let c = area(HALO, HALO, LARGO, ALTO);
        super::fundo(d, c, 16.0);
        let mut b = vec![];
        d.texto(tr("Área de transferência"), area(c.x + 18.0, c.y + 8.0, 220.0, 32.0), 13.5, true, Lado::Esq, t.texto);
        let dentro = area(c.x + MARGEM, c.y + TOPO, c.w - MARGEM * 2.0, c.h - TOPO - MARGEM);
        let recado = |s: &str| for (i, l) in d.quebrar_em(s, dentro.w - 20.0, 13.0, 4).iter().enumerate() { d.texto(l, area(dentro.x + 10.0, dentro.y + 30.0 + i as f32 * 20.0, dentro.w - 20.0, 20.0), 13.0, false, Lado::Meio, t.fraco); };
        match LIDO.with_borrow(|l| l.clone()) {
            Lido::Lendo => recado(tr("Lendo…")),
            Lido::Negado => recado(tr("O Windows não liberou o histórico agora. Feche e tente de novo.")),
            Lido::Desligado => { recado(tr("O histórico está desligado. Ligado, o Windows guarda o que você copia para colar depois.")); let n = tr("Ligar o histórico"); let l = (d.medida(n, 13.0, false).ceil() + 28.0).max(150.0); let q = area(dentro.x + (dentro.w - l) / 2.0, dentro.y + 104.0, l, 30.0); pilula(d, &t, q, n, Some(t.destaque), self.b.sobre == Some(A::Ligar), true); b.push((q, A::Ligar, "")); }
            Lido::Itens(v) if v.is_empty() => recado(tr("Nada copiado ainda")),
            Lido::Itens(v) => {
                let q = area(c.x + c.w - MARGEM - 66.0, c.y + 11.0, 66.0, 26.0);
                pilula(d, &t, q, tr("Limpar"), None, self.b.sobre == Some(A::Limpar), true); b.push((q, A::Limpar, ""));
                let textos: Vec<Vec<String>> = v.iter().map(|u| if let Que::Texto(x) = &u.que { linhas(d, x) } else { vec![] }).collect();
                let altos: Vec<f32> = v.iter().zip(&textos).map(|(u, l)| match u.que { Que::Texto(_) => l.len().max(1) as f32 * LINHA + 18.0, Que::Figura(_) => 96.0, Que::Arquivos => LINHA + 18.0 }).collect();
                self.resta = (altos.iter().map(|a| a + VAO).sum::<f32>() - VAO - dentro.h).max(0.0);
                self.rola = self.rola.clamp(0.0, self.resta);
                let mut y = dentro.y - self.rola;
                let mut nela = vec![];
                d.cortar(dentro, || for (i, u) in v.iter().enumerate() {
                    let q = area(dentro.x, y, dentro.w, altos[i]);
                    y += altos[i] + VAO;
                    if q.y > dentro.y + dentro.h || q.y + q.h < dentro.y { continue; }
                    let sobre = matches!(self.b.sobre, Some(A::Item(n) | A::Tirar(n)) if n == i);
                    d.cheio(q, 10.0, if sobre { t.aberto } else { t.cartao });
                    if i == self.qual { d.contorno(q, 10.0, t.destaque, 2.0); }
                    match &u.que {
                        Que::Texto(_) => for (n, l) in textos[i].iter().enumerate() { d.texto(l, area(q.x + 12.0, q.y + 9.0 + n as f32 * LINHA, q.w - 44.0, LINHA), 12.5, false, Lado::Esq, t.texto); },
                        Que::Figura(f) => icones::por(d, f, area(q.x + 12.0, q.y + 8.0, q.w - 56.0, q.h - 16.0), 1.0),
                        Que::Arquivos => d.texto(tr("Arquivos"), area(q.x + 12.0, q.y + 9.0, q.w - 44.0, LINHA), 12.5, false, Lado::Esq, t.fraco),
                    }
                    nela.push((q, A::Item(i), ""));
                    if sobre { let x = area(q.x + q.w - 28.0, q.y + 5.0, 22.0, 22.0); if self.b.sobre == Some(A::Tirar(i)) { d.cheio(x, 11.0, t.sobre); } d.simbolo("\u{E8BB}", x, 8.5, t.fraco); nela.push((x, A::Tirar(i), tr("Tirar da lista"))); }
                });
                // O que passou da borda nao se clica.
                for (q, a, s) in nela { let (de, ate) = (q.y.max(dentro.y), (q.y + q.h).min(dentro.y + dentro.h)); if ate > de { b.push((area(q.x, de, q.w, ate - de), a, s)); } }
            }
        }
        self.b.v = b;
    }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Move(x, y) => { if self.b.mover(x, y) { j.redesenhar(); } }
            E::Saiu => { if self.b.sair() { j.redesenhar(); } }
            E::Desce(x, y, _) => { if self.b.descer(x, y).is_none() && !area(HALO, HALO, LARGO, ALTO).tem(x, y) { peca::adiar(fechar); } }
            E::Sobe(x, y) => if let Some(a) = self.b.subir(x, y) { self.fazer(a); j.redesenhar(); },
            E::Roda(n, ..) => { self.rola = (self.rola - n * 60.0).clamp(0.0, self.resta); j.redesenhar(); }
            E::Tecla(k) => {
                let n = self.quantos();
                match k {
                    VK_ESCAPE => peca::adiar(fechar),
                    VK_RETURN if n > 0 => self.escolher(self.qual), VK_DELETE if n > 0 => self.tirar(self.qual),
                    VK_DOWN if n > 0 => { self.qual = (self.qual + 1).min(n - 1); self.a_vista(); } VK_UP => { self.qual = self.qual.saturating_sub(1); self.a_vista(); }
                    _ => return false,
                }
                j.redesenhar();
            }
            E::Foco(false) => if !self.saiu { peca::adiar(fechar); },
            E::Tema => j.redesenhar(),
            _ => return false,
        }
        true
    }
}
impl Colar {
    /// O escolhido pelas setas pode estar fora do que se ve: a altura media basta para chegar perto.
    fn a_vista(&mut self) { let n = self.quantos().max(1) as f32; let (cabe, passo) = (ALTO - TOPO - MARGEM, (self.resta + ALTO - TOPO - MARGEM) / n); let y = self.qual as f32 * passo; if y < self.rola { self.rola = y; } else if y + passo * 1.5 > self.rola + cabe { self.rola = (y + passo * 1.5 - cabe).min(self.resta); } }
}
/// Com dados inventados: nada e lido.
pub fn fotos(destino: &str, k: f32, tom: &str) -> Result<()> {
    let t = |s: &str| Um { id: String::new(), que: Que::Texto(s.into()) };
    let nova = || Colar { antes: 0, qual: 0, rola: 0.0, resta: 0.0, b: Botoes { sobre: Some(A::Item(1)), ..Default::default() }, saiu: false };
    let mut v = vec![t("https://exemplo.com/uma/pagina"), t("Um texto mais comprido, com várias palavras, para ver como ele se quebra em até três linhas dentro do cartão sem passar da borda dele"), Um { id: String::new(), que: Que::Arquivos }, t("Rua das Flores, 100")];
    if let Some(i) = icones::ler(&programas::explorer(), "MacFiles", 96) { v.insert(2, Um { id: String::new(), que: Que::Figura(i) }); }
    for (nome, l) in [("colar", Lido::Itens(v)), ("colar-desligado", Lido::Desligado)] { LIDO.set(l); peca::foto(&format!("{destino}\\{nome}-{tom}.bmp"), &mut nova(), LARGO + HALO * 2.0, ALTO + HALO * 2.0, k, if tom == "claro" { 0xFF9AA5B1 } else { 0xFF10202E })?; }
    LIDO.set(Lido::Lendo);
    Ok(())
}
#[cfg(test)]
mod testes {
    /// So conta: o que foi copiado e da pessoa. Na mesma linha de verdade, porque a area de transferencia so atende em uma dessas, e sem travar.
    #[test] fn o_historico_responde() {
        let (m, r) = std::sync::mpsc::channel();
        crate::casco::em_outra_linha(move || { let _ = m.send(match super::ler() { super::Lido::Itens(v) => format!("{} itens", v.len()), super::Lido::Negado => "negado".into(), super::Lido::Desligado => "desligado".into(), super::Lido::Lendo => "?".into() }); });
        println!("historico: {}", r.recv_timeout(std::time::Duration::from_secs(8)).unwrap());
    }
}
