//! O nosso Win+ponto: emojis e simbolos, com busca em portugues. Escolher escreve onde a pessoa estava, sem passar pela area de transferencia.
use crate::idioma::tr;
use super::nomes::simples;
use super::{CASA, ajustes, colar, tecla};
use crate::files::campo::{Campo, Fez};
use crate::snap::peca::{self, Botoes, E, HALO, Jan, Molde, Peca, teclas};
use crate::snap::tomada::{alt, mouse, sob_o_mouse};
use crate::tela::*;
use std::cell::Cell;
use std::sync::LazyLock;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const LARGO: f32 = 356.0; const ALTO: f32 = 420.0; const TOPO: f32 = 54.0; const PE: f32 = 44.0; const MARGEM: f32 = 14.0; const COLUNAS: usize = 8; const PECA: f32 = 41.0; const TITULO: f32 = 28.0; const RECENTES: usize = 24;
struct Um { o: &'static str, nome: &'static str }
/// Cada parte com o nome e os dela.
static TODOS: LazyLock<Vec<(&'static str, Vec<Um>)>> = LazyLock::new(|| {
    let mut v: Vec<(&str, Vec<Um>)> = vec![];
    for l in include_str!("emojis.txt").lines() {
        if let Some(t) = l.strip_prefix('#') { v.push((t, vec![])); }
        else if let (Some((o, nome)), Some(p)) = (l.trim().split_once(' '), v.last_mut()) { p.1.push(Um { o, nome }); }
    }
    v
});
const ABAS: [&str; 8] = ["🕘", "😀", "❤️", "🐶", "🍔", "⚽", "💡", "→"];
fn nome(o: &str) -> &'static str { TODOS.iter().flat_map(|p| &p.1).find(|u| u.o == o).map_or("", |u| u.nome) }
/// Todas as palavras tem que estar la; quem comeca com o texto vem antes.
fn procurar(t: &str) -> Vec<&'static str> {
    let q = simples(t.trim());
    let mut v: Vec<(bool, &str)> = TODOS.iter().flat_map(|p| &p.1).filter(|u| u.o == t.trim() || q.split_whitespace().all(|p| u.nome.split(' ').any(|n| n.starts_with(p)))).map(|u| (!u.nome.starts_with(&q), u.o)).collect();
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}
fn arquivo() -> std::path::PathBuf { ajustes::pasta().join("emojis.txt") }
/// So os que existem na nossa lista: o arquivo pode ter sido mexido.
fn recentes() -> Vec<&'static str> { let t = std::fs::read_to_string(arquivo()).unwrap_or_default(); t.lines().filter_map(|l| TODOS.iter().flat_map(|p| &p.1).find(|u| u.o == l.trim()).map(|u| u.o)).take(RECENTES).collect() }
fn guardar(o: &'static str) { let mut v = recentes(); v.retain(|x| *x != o); v.insert(0, o); v.truncate(RECENTES); let _ = std::fs::create_dir_all(ajustes::pasta()); let _ = std::fs::write(arquivo(), v.join("\n")); }

#[derive(Clone, Copy, PartialEq, Debug)]
enum A { Um(usize), Aba(usize), Campo }
struct Emojis { antes: isize, campo: Campo, aceso: bool, /** Titulo e quantos vem depois dele. */ partes: Vec<(String, usize)>, v: Vec<&'static str>, qual: usize, rola: f32, resta: f32, b: Botoes<A>, recentes: Vec<&'static str>, saiu: bool }
thread_local! { static ABERTO: Cell<isize> = const { Cell::new(0) }; }
fn aberto() -> Option<Jan> { Some(Jan(ABERTO.get())).filter(|j| j.viva()) }
pub fn fechar() { let j = Jan(ABERTO.take()); if j.viva() { j.fechar(); } }
pub fn alternar() {
    if aberto().is_some() { return fechar(); }
    super::iniciar::fechar(); super::painel::fechar(); colar::fechar();
    let antes = unsafe { GetForegroundWindow().0 as isize };
    let (m, c) = (sob_o_mouse(), mouse());
    let (l, a) = (((LARGO + HALO * 2.0) * m.k).ceil() as i32, ((ALTO + HALO * 2.0) * m.k).ceil() as i32);
    let f = (HALO * m.k) as i32;
    let x = (c.x - l / 2).clamp(m.livre.left - f, (m.livre.right - l + f).max(m.livre.left - f));
    let y = (c.y - f).clamp(m.livre.top - f, (m.livre.top + alt(m.livre) - a + f).max(m.livre.top - f));
    let Ok(j) = peca::abrir(Molde { titulo: "MacBar Emojis".into(), onde: RECT { left: x, top: y, right: x + l, bottom: y + a }, k: m.k, foco: true, casa: CASA, ..Default::default() }, Emojis::nova(antes, recentes())) else { return };
    ABERTO.set(j.0);
    j.pintar_ja();
    j.mostrar(true);
    j.tempo(1, 530);
}
impl Emojis {
    fn nova(antes: isize, recentes: Vec<&'static str>) -> Emojis { let mut e = Emojis { antes, campo: Campo::default(), aceso: true, partes: vec![], v: vec![], qual: 0, rola: 0.0, resta: 0.0, b: Botoes::default(), recentes, saiu: false }; e.montar(); e }
    fn montar(&mut self) {
        (self.qual, self.rola) = (0, 0.0);
        if !self.campo.texto().trim().is_empty() { self.v = procurar(&self.campo.texto()); self.partes = if self.v.is_empty() { vec![] } else { vec![(tr("Encontrados").into(), self.v.len())] }; return; }
        self.v = self.recentes.clone();
        self.partes = if self.v.is_empty() { vec![] } else { vec![(tr("Usados há pouco").into(), self.v.len())] };
        for (t, p) in TODOS.iter() { self.partes.push((tr(*t).to_string(), p.len())); self.v.extend(p.iter().map(|u| u.o)); }
    }
    /// Onde comeca cada parte, e a altura de tudo.
    fn altos(&self) -> (Vec<f32>, f32) { let mut y = 0.0; let v = self.partes.iter().map(|p| { let a = y; y += TITULO + p.1.div_ceil(COLUNAS) as f32 * PECA; a }).collect(); (v, y) }
    /// A parte e o lugar dentro dela.
    fn em(&self, i: usize) -> (usize, usize) { let mut n = i; for (p, x) in self.partes.iter().enumerate() { if n < x.1 { return (p, n); } n -= x.1; } (0, 0) }
    fn andar(&mut self, k: VIRTUAL_KEY) {
        if self.v.is_empty() { return; }
        let (p, n) = self.em(self.qual); let (col, base) = (n % COLUNAS, self.qual - n);
        let ultimo = self.v.len() - 1;
        self.qual = match k {
            VK_LEFT => self.qual.saturating_sub(1), VK_RIGHT => (self.qual + 1).min(ultimo),
            // De uma parte para a outra na mesma coluna, ou no fim da linha mais curta.
            VK_DOWN => if n / COLUNAS + 1 < self.partes[p].1.div_ceil(COLUNAS) { base + (n + COLUNAS).min(self.partes[p].1 - 1) } else if let Some(x) = self.partes.get(p + 1) { base + self.partes[p].1 + col.min(x.1 - 1) } else { self.qual },
            _ => if n >= COLUNAS { self.qual - COLUNAS } else if p > 0 { let q = self.partes[p - 1].1; let linha = (q - 1) / COLUNAS * COLUNAS; base - q + (linha + col).min(q - 1) } else { self.qual },
        };
        let (p, n) = self.em(self.qual); let y = self.altos().0[p] + TITULO + (n / COLUNAS) as f32 * PECA; let h = ALTO - TOPO - PE;
        self.rola = self.rola.min(y - TITULO).max(y + PECA - h).max(0.0);
    }
    fn usar(&mut self, i: usize) {
        let Some(o) = self.v.get(i).copied() else { return };
        self.saiu = true;
        guardar(o);
        let antes = self.antes;
        peca::adiar(move || { fechar(); colar::voltar_e(antes, move || { tecla::escrever(o); }); });
    }
    fn aba(&self) -> Option<usize> {
        if !self.campo.vazio() { return None; }
        let (a, tem) = (self.altos().0, !self.recentes.is_empty());
        let p = a.iter().rposition(|y| *y <= self.rola + 6.0).unwrap_or(0);
        Some(if tem { p } else { p + 1 })
    }
}
impl Peca for Emojis {
    fn pintar(&mut self, d: &Tela, _: f32, _: f32) {
        let t = ajustes::tema();
        let c = area(HALO, HALO, LARGO, ALTO);
        super::fundo(d, c, 16.0);
        let mut b = vec![];
        let q = area(c.x + MARGEM, c.y + 13.0, c.w - MARGEM * 2.0, 32.0);
        d.cheio(q, 9.0, t.sobre); d.contorno(q, 9.0, t.destaque, 1.5);
        d.simbolo("\u{E721}", area(q.x + 7.0, q.y, 22.0, q.h), 12.0, t.fraco);
        if self.campo.vazio() { d.texto(tr("Buscar emoji ou símbolo"), area(q.x + 35.0, q.y, q.w - 42.0, q.h), 13.0, false, Lado::Esq, t.fraco); }
        self.campo.pintar(d, &t, area(q.x + 34.0, q.y, q.w - 44.0, q.h), 13.0, true, self.aceso, false);
        b.push((q, A::Campo, ""));
        let dentro = area(c.x + MARGEM, c.y + TOPO, c.w - MARGEM * 2.0, c.h - TOPO - PE);
        let (altos, total) = self.altos();
        self.resta = (total - dentro.h).max(0.0); self.rola = self.rola.clamp(0.0, self.resta);
        let em = self.b.sobre;
        let mut nela = vec![];
        // Os nomes de cada um so existem em portugues: nas outras linguas, sem dica.
        let em_portugues = tr("Usados há pouco") == "Usados há pouco";
        d.cortar(dentro, || { let mut i = 0; for ((titulo, n), y0) in self.partes.iter().zip(&altos) {
            let y = dentro.y + y0 - self.rola;
            if y + TITULO > dentro.y && y < dentro.y + dentro.h { d.texto(titulo, area(dentro.x + 4.0, y + 4.0, dentro.w, TITULO - 6.0), 11.5, true, Lado::Esq, t.fraco); }
            for k in 0..*n {
                let q = area(dentro.x + (k % COLUNAS) as f32 * PECA, y + TITULO + (k / COLUNAS) as f32 * PECA, PECA, PECA);
                if q.y + q.h > dentro.y && q.y < dentro.y + dentro.h {
                    let f = q.folga(-2.0);
                    if em == Some(A::Um(i)) { d.cheio(f, 9.0, t.aberto); }
                    if self.qual == i { d.contorno(f, 9.0, t.destaque, 1.8); }
                    d.emoji(self.v[i], q, 22.0, t.texto);
                    nela.push((q, A::Um(i), if em_portugues { nome(self.v[i]) } else { "" }));
                }
                i += 1;
            }
        } });
        for (q, a, s) in nela { let (de, ate) = (q.y.max(dentro.y), (q.y + q.h).min(dentro.y + dentro.h)); if ate > de { b.push((area(q.x, de, q.w, ate - de), a, s)); } }
        if self.v.is_empty() { d.texto(tr("Nada com esse nome"), area(dentro.x, dentro.y, dentro.w, 90.0), 13.0, false, Lado::Meio, t.fraco); }
        // As partes, para ir direto.
        let y = c.y + c.h - PE;
        d.linha(c.x + 1.0, y, c.w - 2.0, t.sobre);
        let aba = self.aba();
        for (i, s) in ABAS.iter().enumerate() {
            let vale = i > 0 || !self.recentes.is_empty();
            let q = area(c.x + MARGEM + i as f32 * PECA, y + 5.0, PECA, PE - 10.0);
            if aba == Some(i) && vale { d.cheio(q.folga(-2.0), 8.0, t.aberto); } else if em == Some(A::Aba(i)) { d.cheio(q.folga(-2.0), 8.0, t.sobre); }
            d.emoji(s, q, 16.0, if vale { t.texto } else { t.trilho });
            if vale { b.push((q, A::Aba(i), if i == 0 { tr("Usados há pouco") } else { tr(TODOS[i - 1].0) })); }
        }
        self.b.v = b;
    }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Tempo(1) => self.aceso = !self.aceso,
            E::Move(x, _) if self.campo.puxar(x) => {}
            E::Move(x, y) => if !self.b.mover(x, y) { return true; },
            E::Saiu => if !self.b.sair() { return true; },
            E::Desce(x, y, dupla) => match self.b.descer(x, y) { Some(A::Campo) => self.campo.apertar(x, dupla, teclas().1), None if !area(HALO, HALO, LARGO, ALTO).tem(x, y) => peca::adiar(fechar), _ => {} },
            E::Sobe(x, y) => { self.campo.soltar(); match self.b.subir(x, y) {
                Some(A::Um(i)) => self.usar(i),
                Some(A::Aba(i)) => { if !self.campo.vazio() { self.campo.por(""); self.montar(); } let p = if self.recentes.is_empty() { i - 1 } else { i }; let y = self.altos().0[p]; self.rola = y; self.qual = self.partes[..p].iter().map(|p| p.1).sum(); }
                _ => {}
            } }
            E::Roda(n, x, y) => { self.rola = (self.rola - n * 70.0).clamp(0.0, self.resta); self.b.mover(x, y); }
            E::Tecla(VK_ESCAPE) => if self.campo.vazio() { peca::adiar(fechar); } else { self.campo.por(""); self.montar(); },
            E::Tecla(VK_RETURN) => self.usar(self.qual),
            E::Tecla(k @ (VK_UP | VK_DOWN)) => self.andar(k),
            // Com texto na busca, as de lado andam nele.
            E::Tecla(k @ (VK_LEFT | VK_RIGHT)) if self.campo.vazio() => self.andar(k),
            E::Tecla(k) => { let (c, s, _) = teclas(); self.aceso = true; if self.campo.tecla(k, c, s) == Fez::Mudou { self.montar(); } }
            E::Letra(c) => { self.aceso = true; if self.campo.letra(c) == Fez::Mudou { self.montar(); } }
            E::Foco(false) => if !self.saiu { peca::adiar(fechar); },
            E::Tema => {}
            _ => return false,
        }
        j.redesenhar();
        true
    }
    fn dica(&self) -> Option<(String, Area)> { self.b.dica() }
}
pub fn fotos(destino: &str, k: f32, tom: &str) -> windows::core::Result<()> {
    let atras = if tom == "claro" { 0xFF9AA5B1 } else { 0xFF10202E };
    for (n, busca) in [("emojis", ""), ("emojis-busca", "cora"), ("emojis-simbolos", "\0")] {
        let mut e = Emojis::nova(0, vec!["😂", "👍", "❤️", "🦀"]);
        e.b.sobre = Some(A::Um(7));
        if busca == "\0" { e.rola = e.altos().0[6]; } else { e.campo.por(busca); e.montar(); }
        peca::foto(&format!("{destino}\\{n}-{tom}.bmp"), &mut e, LARGO + HALO * 2.0, ALTO + HALO * 2.0, k, atras)?;
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn a_lista_esta_inteira() {
        assert!(TODOS.len() == ABAS.len() - 1 && TODOS.iter().all(|p| p.1.len() > 20));
        let mut v: Vec<&str> = TODOS.iter().flat_map(|p| &p.1).map(|u| u.o).collect();
        for u in TODOS.iter().flat_map(|p| &p.1) { assert!(!u.o.is_ascii() && !u.nome.is_empty() && simples(u.nome) == u.nome, "{} {}", u.o, u.nome); }
        let n = v.len(); v.sort(); v.dedup();
        assert_eq!(n, v.len());
    }
    #[test] fn busca_em_portugues() {
        assert_eq!(procurar("coração verm"), ["❤️"]);
        assert!(procurar("RINDO").contains(&"😂") && procurar("cafe")[0] == "☕" && procurar("🦀") == ["🦀"] && procurar("xyzw").is_empty());
    }
    #[test] fn as_setas_nao_saem_da_lista() {
        let mut e = Emojis::nova(0, vec!["😂", "👍", "🦀"]);
        e.qual = 2; e.andar(VK_DOWN); assert_eq!(e.em(e.qual), (1, 2));
        e.andar(VK_UP); assert_eq!(e.qual, 2);
        e.qual = 7 + 3; e.andar(VK_UP); assert_eq!(e.qual, 2);
        for k in [VK_DOWN, VK_RIGHT, VK_UP, VK_LEFT] { for _ in 0..600 { e.andar(k); assert!(e.qual < e.v.len()); } }
        assert_eq!(e.qual, 0);
        e.campo.por("xyzw"); e.montar(); e.andar(VK_DOWN); e.usar(0);
    }
}
