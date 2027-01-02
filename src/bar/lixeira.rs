//! A nossa Lixeira: o que foi apagado, de onde veio e quando. Le direto das pastas `$Recycle.Bin` de cada disco, sem o Explorer.
//! Cada item sao dois arquivos: `$R...` e ele mesmo, `$I...` diz o nome antigo. Restaurar e o mesmo desfazer do resto (obra.rs); apagar de vez sempre pergunta.
use crate::idioma::tr;
use super::icones::{self, Icone};
use super::nomes::simples;
use super::{CASA, ajustes, desenhos};
use crate::files::campo::{Campo, Fez};
use crate::janela::Fazer;
use crate::menu::{Item, item, risco};
use crate::obra::{Como, Feito, Obra, nome};
use crate::snap::peca::*;
use crate::snap::tomada::{self, alt, larg};
use crate::tela::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR};

// ---- O que ha nela ----

#[derive(Clone, PartialEq, Debug)]
pub struct Um { /** Onde esta agora, em `$R...`. */ pub aqui: String, /** Onde estava. */ pub de: String, pub quando: u64, pub bytes: u64, pub pasta: bool }
/// O tamanho, a hora e o caminho antigo de um `$I...`: o formato 1 e o de antes do Windows 10.
fn ficha(b: &[u8]) -> Option<(u64, u64, String)> {
    let n = |i: usize| b.get(i..i + 8).map(|v| u64::from_le_bytes(v.try_into().unwrap()));
    let letras = match n(0)? { 1 => b.get(24..)?, 2 => { let q = u32::from_le_bytes(b.get(24..28)?.try_into().unwrap()) as usize; b.get(28..28usize.checked_add(q.checked_mul(2)?)?)? } _ => return None };
    let v: Vec<u16> = letras.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    (!v.is_empty()).then(|| Some((n(8)?, n(16)?, String::from_utf16_lossy(&v))))?
}
/// A pasta da pessoa em cada disco fixo. So as que existem.
pub fn cestos() -> Vec<PathBuf> {
    let Some(sid) = super::iniciar::sid() else { return vec![] };
    let d = unsafe { GetLogicalDrives() };
    (0..26u8).filter(|i| d >> i & 1 == 1).map(|i| format!("{}:\\", (b'A' + i) as char)).filter(|r| unsafe { GetDriveTypeW(&HSTRING::from(r.as_str())) } == 3).map(|r| Path::new(&r).join("$Recycle.Bin").join(&sid)).filter(|p| p.is_dir()).collect()
}
fn par(aqui: &Path) -> Option<PathBuf> { Some(aqui.with_file_name(format!("$I{}", aqui.file_name()?.to_str()?.strip_prefix("$R")?))) }
/// Os mais novos primeiro.
pub fn ler() -> Vec<Um> {
    let mut v = vec![];
    for c in cestos() {
        for e in std::fs::read_dir(&c).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            let Some(resto) = n.strip_prefix("$I") else { continue };
            let aqui = c.join(format!("$R{resto}"));
            let (Ok(m), Some((bytes, quando, de))) = (std::fs::symlink_metadata(&aqui), std::fs::read(e.path()).ok().and_then(|b| ficha(&b))) else { continue };
            v.push(Um { aqui: aqui.display().to_string(), de, quando, bytes, pasta: m.is_dir() });
        }
    }
    v.sort_by_key(|u| std::cmp::Reverse(u.quando));
    v
}
/// Um so, e nunca nada de fora da Lixeira.
pub fn apagar_de_vez(aqui: &str) -> Result<(), String> {
    use std::os::windows::fs::FileTypeExt;
    let p = Path::new(aqui);
    let dela = p.parent().and_then(|p| p.parent()).and_then(|p| p.file_name()).is_some_and(|n| n.eq_ignore_ascii_case("$Recycle.Bin")) && !aqui.contains("..");
    let (true, Some(i)) = (dela, par(p)) else { return Err(tr("Não está na Lixeira").into()) };
    let t = |e: std::io::Error| match e.kind() { std::io::ErrorKind::NotFound => tr("Não está mais na Lixeira").to_string(), std::io::ErrorKind::PermissionDenied => tr("Sem permissão, ou aberto em outro programa").into(), _ => tr("O Windows não deixou apagar").into() };
    let m = std::fs::symlink_metadata(p).map_err(t)?;
    // De uma ligacao sai so ela, nunca o que esta do outro lado.
    if m.file_type().is_symlink_dir() { std::fs::remove_dir(p) } else if m.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) }.map_err(t)?;
    let _ = std::fs::remove_file(i);
    unsafe { use windows::Win32::UI::Shell::*; let c = crate::ajustes::largo(&p.parent().unwrap().display().to_string()); SHChangeNotify(SHCNE_UPDATEDIR, SHCNF_PATHW, Some(c.as_ptr() as *const _), None); }
    Ok(())
}
/// Muda quando algo entra ou sai.
fn marca() -> Vec<Option<std::time::SystemTime>> { cestos().iter().map(|c| std::fs::metadata(c).and_then(|m| m.modified()).ok()).collect() }

// ---- A janela ----

const LARGO: f32 = 860.0; const ALTO: f32 = 600.0; const TOPO: f32 = 96.0; const PE: f32 = 50.0; const LINHA: f32 = 48.0; const LADO: f32 = 18.0;
#[derive(Clone, Copy, PartialEq, Debug)]
enum A { Campo, Linha(usize), Restaurar, Apagar, Esvaziar, Ordem(Por), Fechar, Min, Max }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Por { Nome, Quando, Tamanho }
struct Lixeira { v: Vec<Um>, vistos: Vec<usize>, sel: HashSet<String>, ancora: usize, lendo: bool, campo: Campo, foco: bool, aceso: bool, por: Por, sobe: bool, rola: f32, sobra: f32, b: Botoes<A>, figuras: HashMap<String, Option<Arc<Icone>>>, pede: Option<Sender<Um>>, px: u32, menu: bool }
type Recado = Box<dyn FnOnce(&mut Lixeira, Jan)>;
thread_local! { static ABERTA: Cell<isize> = const { Cell::new(0) }; static RECADOS: RefCell<Vec<Recado>> = const { RefCell::new(vec![]) }; }
const RECADO: usize = 1; const PISCA: usize = 2; const OLHA: usize = 3;
fn com(f: impl FnOnce(&mut Lixeira, Jan) + 'static) { let j = Jan(ABERTA.get()); if j.viva() { RECADOS.with_borrow_mut(|r| r.push(Box::new(f))); j.avisar(RECADO); } }
/// De qualquer linha. Falso se a barra nao esta de pe para mostrar.
pub fn pedir() -> bool { super::entregar(Box::new(abrir)) }
fn abrir() {
    let j = Jan(ABERTA.get());
    if j.viva() { unsafe { if IsIconic(j.h()).as_bool() { let _ = ShowWindow(j.h(), SW_RESTORE); } let _ = SetForegroundWindow(j.h()); } return; }
    let m = tomada::principal();
    let (l, a) = (((LARGO * m.k) as i32).min(larg(m.livre)), ((ALTO * m.k) as i32).min(alt(m.livre)));
    let (x, y) = tomada::no_meio(m.livre, l, a, 0);
    let px = (32.0 * m.k).ceil() as u32;
    let (manda, recebe) = mpsc::channel::<Um>();
    crate::casco::em_outra_linha(move || for u in recebe { let i = icones::de_arquivo(&u.aqui, &nome(&u.de), u.pasta, px); if !super::entregar(Box::new(move || com(move |t, j| { t.figuras.insert(u.aqui, i); j.redesenhar(); }))) { return; } });
    let t = Lixeira { pede: Some(manda), ..Lixeira::nova(px) };
    let Ok(j) = crate::snap::peca::abrir(Molde { titulo: tr("Lixeira").into(), onde: RECT { left: x, top: y, right: x + l, bottom: y + a }, k: m.k, comum: true, minimo: (620.0, 360.0), modo: Modo::Placa, leve: true, oculta: false, casa: CASA, ..Default::default() }, t) else { return };
    ABERTA.set(j.0);
    j.mostrar(true);
    j.tempo(OLHA, 1500);
    reler();
}
/// Uma leitura por vez; a que chega com tudo igual nao mexe em nada.
fn reler() { crate::casco::em_outra_linha(|| { let v = ler(); super::entregar(Box::new(move || com(move |t, j| { t.lendo = false; if t.v != v { t.por(v); } j.redesenhar(); }))); }); }
/// So le de novo se algo entrou ou saiu.
fn olhar() {
    static ANTES: std::sync::Mutex<Option<Vec<Option<std::time::SystemTime>>>> = std::sync::Mutex::new(None);
    std::thread::spawn(|| { let m = marca(); let mudou = { let mut a = ANTES.lock().unwrap(); let d = a.as_ref().is_some_and(|a| *a != m); *a = Some(m); d }; if mudou { reler(); } });
}
impl Lixeira {
    fn nova(px: u32) -> Lixeira { Lixeira { v: vec![], vistos: vec![], sel: HashSet::new(), ancora: 0, lendo: true, campo: Campo::default(), foco: false, aceso: true, por: Por::Quando, sobe: false, rola: 0.0, sobra: 0.0, b: Botoes::default(), figuras: HashMap::new(), pede: None, px, menu: false } }
    fn por(&mut self, v: Vec<Um>) {
        let ha: HashSet<&str> = v.iter().map(|u| u.aqui.as_str()).collect();
        self.sel.retain(|s| ha.contains(s.as_str())); self.figuras.retain(|s, _| ha.contains(s.as_str()));
        self.v = v; self.filtrar();
    }
    fn filtrar(&mut self) {
        let q = simples(self.campo.texto().trim());
        let mut v: Vec<usize> = (0..self.v.len()).filter(|i| q.is_empty() || simples(&self.v[*i].de).contains(&q)).collect();
        match self.por { Por::Nome => v.sort_by_cached_key(|i| simples(&nome(&self.v[*i].de))), Por::Quando => v.sort_by_key(|i| self.v[*i].quando), Por::Tamanho => v.sort_by_key(|i| self.v[*i].bytes) }
        if !self.sobe { v.reverse(); }
        // O que a busca escondeu nao pode ser restaurado nem apagado sem a pessoa ver.
        let ve: HashSet<&String> = v.iter().map(|i| &self.v[*i].aqui).collect();
        self.sel.retain(|s| ve.contains(s));
        self.vistos = v; self.ancora = self.ancora.min(self.vistos.len().saturating_sub(1));
    }
    fn escolhidos(&self) -> Vec<Um> { self.vistos.iter().map(|i| &self.v[*i]).filter(|u| self.sel.contains(&u.aqui)).cloned().collect() }
    fn marcar(&mut self, n: usize, ctrl: bool, shift: bool) {
        let Some(c) = self.vistos.get(n).map(|i| self.v[*i].aqui.clone()) else { return };
        if shift { if !ctrl { self.sel.clear(); } let (a, b) = (self.ancora.min(n), self.ancora.max(n)); self.sel.extend(self.vistos[a..=b].iter().map(|i| self.v[*i].aqui.clone())); return; }
        self.ancora = n;
        if ctrl { if !self.sel.remove(&c) { self.sel.insert(c); } } else { self.sel = HashSet::from([c]); }
    }
    fn figura(&mut self, u: &Um) -> Option<Arc<Icone>> {
        if let Some(i) = self.figuras.get(&u.aqui) { return i.clone(); }
        let i = match &self.pede { Some(m) => { let _ = m.send(u.clone()); None } None => icones::de_arquivo(&u.aqui, &nome(&u.de), u.pasta, self.px) };
        self.figuras.insert(u.aqui.clone(), i.clone());
        i
    }
    fn fazer(&mut self, j: Jan, a: A) {
        let v = self.escolhidos();
        match a {
            A::Restaurar if !v.is_empty() => comecar(Obra::Desfazer(Feito { como: Como::Lixeira, pares: v.into_iter().map(|u| (u.de, u.aqui)).collect() }), vec![]),
            A::Apagar if !v.is_empty() => { let (n, c) = v.into_iter().map(|u| (nome(&u.de), u.aqui)).unzip(); comecar(Obra::DeVez(n), c); }
            A::Esvaziar if !self.v.is_empty() => comecar(Obra::Esvaziar, vec![]),
            A::Ordem(p) => { self.sobe = if self.por == p { !self.sobe } else { p == Por::Nome }; self.por = p; self.filtrar(); self.rola = 0.0; }
            A::Fechar => j.fechar(),
            A::Min => adiar(move || unsafe { let _ = ShowWindow(j.h(), SW_MINIMIZE); }),
            A::Max => adiar(move || unsafe { let _ = ShowWindow(j.h(), if IsZoomed(j.h()).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); }),
            _ => {}
        }
    }
    fn opcoes(&mut self) {
        if std::mem::replace(&mut self.menu, true) { return; }
        let (n, tem) = (self.sel.len(), !self.v.is_empty());
        adiar(move || {
            let l = |d, t: &str, k| item(desenhos::de(d), t, false, Fazer::Escolha(k));
            let mut v = vec![];
            if n > 0 { v.extend([l("open", if n == 1 { tr("Restaurar") } else { tr("Restaurar os escolhidos") }, 0), Item { ponta: "Delete".into(), ..l("close", tr("Apagar de vez…"), 1) }, risco()]); }
            v.push(Item { inativo: !tem, ..l("trash", tr("Esvaziar a Lixeira…"), 2) });
            let r = menu(v);
            com(move |t, j| { t.menu = false; if let Some(k) = r { t.fazer(j, [A::Restaurar, A::Apagar, A::Esvaziar][k]); } });
        });
    }
    fn focar(&mut self, j: Jan, sim: bool) { self.foco = sim; self.aceso = true; if sim { j.tempo(PISCA, 530); } else { j.parar(PISCA); } }
}
/// Desenhada e perguntada pelo andamento, como em qualquer pasta.
fn comecar(o: Obra, c: Vec<String>) { adiar(move || unsafe { crate::andamento::comecar(o, c, false); }); }
impl Peca for Lixeira {
    fn pintar(&mut self, d: &Tela, w: f32, h: f32) {
        let t = ajustes::tema();
        let mut v = vec![];
        let em = self.b.sobre;
        if d.imagens.borrow().len() > 500 { d.imagens.borrow_mut().clear(); }
        d.cheio(area(0.0, 0.0, w, h), 0.0, t.fundo);
        d.texto(tr("Lixeira"), area(LADO, 8.0, 200.0, 30.0), 15.0, true, Lado::Esq, t.texto);
        // A busca e os botoes.
        let ocupam: f32 = [tr("Esvaziar…"), tr("Apagar de vez…"), tr("Restaurar")].iter().map(|n| d.medida(n, 13.0, false).ceil() + 36.0).sum();
        let q = area(LADO, 44.0, 230.0f32.min(w - 400.0).min(w - LADO * 2.0 - ocupam - 8.0), 30.0);
        d.cheio(q, 8.0, t.sobre);
        if self.foco { d.contorno(q, 8.0, t.destaque, 1.5); }
        d.simbolo("\u{E721}", area(q.x + 6.0, q.y, 22.0, q.h), 12.0, t.fraco);
        if self.campo.vazio() && !self.foco { d.texto(tr("Buscar na Lixeira"), area(q.x + 32.0, q.y, q.w - 40.0, q.h), 12.5, false, Lado::Esq, t.fraco); }
        self.campo.pintar(d, &t, area(q.x + 32.0, q.y, q.w - 42.0, q.h), 12.5, self.foco, self.aceso, false);
        v.push((q, A::Campo, ""));
        let mut dir = w - LADO;
        let ha = !self.sel.is_empty();
        for (n, a, vale) in [(tr("Esvaziar…"), A::Esvaziar, !self.v.is_empty()), (tr("Apagar de vez…"), A::Apagar, ha), (tr("Restaurar"), A::Restaurar, ha)] {
            let l = d.medida(n, 13.0, false).ceil() + 28.0; let q = area(dir - l, 45.0, l, 28.0);
            pilula(d, &t, q, n, (a == A::Restaurar && vale).then_some(t.destaque), em == Some(a), vale); if vale { v.push((q, a, "")); } dir -= l + 8.0;
        }
        // As colunas.
        let (x_tam, x_quando) = (w - LADO - 90.0, w - LADO - 90.0 - 140.0);
        let cab = [(tr("Nome"), Por::Nome, area(LADO + 52.0, TOPO - 20.0, x_quando - LADO - 64.0, 20.0), Lado::Esq), (tr("Apagado em"), Por::Quando, area(x_quando, TOPO - 20.0, 130.0, 20.0), Lado::Esq), (tr("Tamanho"), Por::Tamanho, area(x_tam, TOPO - 20.0, 80.0, 20.0), Lado::Dir)];
        for (n, p, q, l) in cab { let s = if self.por == p { format!("{n} {}", if self.sobe { "↑" } else { "↓" }) } else { n.into() }; d.texto(&s, q, 11.5, false, l, if em == Some(A::Ordem(p)) { t.texto } else { t.fraco }); v.push((q, A::Ordem(p), "")); }
        d.linha(0.0, TOPO, w, t.sobre);
        let fim = h - PE;
        let dentro = area(0.0, TOPO + 1.0, w, fim - TOPO - 1.0);
        self.sobra = (self.vistos.len() as f32 * LINHA + 12.0 - dentro.h).max(0.0); self.rola = self.rola.clamp(0.0, self.sobra);
        let de = (self.rola / LINHA) as usize; let ate = (de + (dentro.h / LINHA) as usize + 2).min(self.vistos.len());
        let mut nela = vec![];
        d.cortar(dentro, || for n in de..ate {
            let u = self.v[self.vistos[n]].clone();
            let q = area(LADO - 8.0, dentro.y + 6.0 + n as f32 * LINHA - self.rola, w - LADO * 2.0 + 16.0, LINHA - 2.0);
            if self.sel.contains(&u.aqui) { d.cheio(q, 9.0, Tinta { a: 0.28, ..t.destaque }); } else if em == Some(A::Linha(n)) { d.cheio(q, 9.0, t.cartao); }
            if let Some(f) = self.figura(&u) { icones::por(d, &f, area(q.x + 10.0, q.y + 7.0, 32.0, 32.0), 1.0); }
            let l = x_quando - LADO - 64.0;
            d.texto(&nome(&u.de), area(LADO + 52.0, q.y + 4.0, l, 20.0), 13.0, false, Lado::Esq, t.texto);
            d.texto(&Path::new(&u.de).parent().map_or(String::new(), |p| p.display().to_string()), area(LADO + 52.0, q.y + 23.0, l, 17.0), 11.0, false, Lado::Esq, t.fraco);
            d.texto(&crate::info::data_curta(u.quando).unwrap_or_default(), area(x_quando, q.y, 130.0, q.h), 12.0, false, Lado::Esq, t.fraco);
            d.texto(&crate::info::curto(u.bytes), area(x_tam, q.y, 80.0, q.h), 12.0, false, Lado::Dir, t.fraco);
            nela.push((q, A::Linha(n), ""));
        });
        for (q, a, s) in nela { let (de, ate) = (q.y.max(dentro.y), (q.y + q.h).min(fim)); if ate > de { v.push((area(q.x, de, q.w, ate - de), a, s)); } }
        if self.vistos.is_empty() {
            let s = if self.lendo { tr("Lendo a Lixeira…") } else if !self.campo.vazio() { tr("Nada com esse nome na Lixeira") } else { tr("A Lixeira está vazia") };
            d.texto(s, dentro, 14.0, false, Lado::Meio, t.fraco);
        }
        if self.sobra > 0.0 { let m = dentro.h; let l = (m * m / (m + self.sobra)).max(30.0); d.cheio(area(w - 8.0, dentro.y + (m - l) * self.rola / self.sobra, 5.0, l), 2.5, t.trilho); }
        // O pe.
        d.linha(0.0, fim, w, t.sobre);
        let v2 = self.escolhidos();
        let (conta, total) = if v2.is_empty() { (crate::info::quantos(self.v.len() as u64, tr("item"), tr("itens")), self.v.iter().map(|u| u.bytes).sum()) } else { (crate::info::quantos(v2.len() as u64, tr("escolhido"), tr("escolhidos")), v2.iter().map(|u| u.bytes).sum::<u64>()) };
        d.texto(&if self.v.is_empty() { String::new() } else { format!("{conta}, {}", crate::info::curto(total)) }, area(LADO, fim, w - LADO * 2.0, PE), 12.5, false, Lado::Esq, t.fraco);
        let cheia = crate::snap::peca::pintando().is_some_and(|j| unsafe { IsZoomed(j.h()).as_bool() });
        for (n, (s, a, nome)) in [("\u{E921}", A::Min, tr("Minimizar")), (if cheia { "\u{E923}" } else { "\u{E922}" }, A::Max, if cheia { tr("Restaurar tamanho") } else { tr("Maximizar") }), ("\u{E8BB}", A::Fechar, tr("Fechar"))].into_iter().enumerate() {
            let q = area(w - 138.0 + n as f32 * 46.0, 0.0, 46.0, 32.0); let em = em == Some(a);
            if em { d.cheio(q, 0.0, if a == A::Fechar { tinta(0xFFC42B1C) } else { t.sobre }); }
            d.simbolo(s, q, 10.0, if em && a == A::Fechar { tinta(0xFFFFFFFF) } else { t.texto }); v.push((q, a, nome));
        }
        self.b.v = v;
    }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Tempo(RECADO) => for f in RECADOS.take() { f(self, j); },
            E::Tempo(PISCA) => self.aceso = !self.aceso,
            E::Tempo(OLHA) => { if !unsafe { IsIconic(j.h()).as_bool() } { olhar(); } return true; }
            E::Move(x, _) if self.campo.puxar(x) => {}
            E::Move(x, y) => if !self.b.mover(x, y) { return true; },
            E::Saiu => if !self.b.sair() { return true; },
            E::Desce(x, y, dupla) => match self.b.descer(x, y) {
                Some(A::Campo) => { self.focar(j, true); self.campo.apertar(x, dupla, teclas().1); }
                Some(A::Linha(n)) => { self.focar(j, false); let (c, s, _) = teclas(); self.marcar(n, c, s); }
                None if y > TOPO => { self.focar(j, false); self.sel.clear(); }
                _ => self.focar(j, false),
            },
            E::Sobe(x, y) => { self.campo.soltar(); if let Some(a) = self.b.subir(x, y) { self.fazer(j, a); } }
            E::Direito(x, y) => { match self.b.em(x, y) { Some(A::Linha(n)) => if !self.vistos.get(n).is_some_and(|i| self.sel.contains(&self.v[*i].aqui)) { self.marcar(n, false, false); }, _ if y > TOPO => self.sel.clear(), _ => return true } self.opcoes(); }
            E::Roda(n, x, y) => { self.rola = (self.rola - n * 90.0).clamp(0.0, self.sobra); self.b.mover(x, y); }
            E::Tecla(VK_F) if teclas().0 => { self.focar(j, true); self.campo.todo(); }
            E::Tecla(k) if self.foco => {
                let (c, s, _) = teclas(); self.aceso = true;
                match self.campo.tecla(k, c, s) { Fez::Mudou => { self.filtrar(); self.rola = 0.0; } Fez::Esc => if self.campo.vazio() { self.focar(j, false); } else { self.campo.por(""); self.filtrar(); }, Fez::Enter => self.focar(j, false), _ => {} }
            }
            E::Letra(c) if self.foco => { self.aceso = true; if self.campo.letra(c) == Fez::Mudou { self.filtrar(); self.rola = 0.0; } }
            E::Tecla(VK_A) if teclas().0 => self.sel = self.vistos.iter().map(|i| self.v[*i].aqui.clone()).collect(),
            E::Tecla(k @ (VK_UP | VK_DOWN)) if !self.vistos.is_empty() => {
                let s = teclas().1;
                let n = if self.sel.is_empty() { 0 } else if k == VK_UP { self.ancora.saturating_sub(1) } else { (self.ancora + 1).min(self.vistos.len() - 1) };
                if s { let c = self.v[self.vistos[n]].aqui.clone(); self.sel.insert(c); self.ancora = n; } else { self.marcar(n, false, false); }
                let (y, m) = (n as f32 * LINHA, alt(j.lugar()) as f32 / j.k() - TOPO - PE);
                self.rola = self.rola.min(y).max(y + LINHA + 12.0 - m);
            }
            E::Tecla(VK_DELETE) => self.fazer(j, A::Apagar),
            E::Tecla(VK_F5) => reler(),
            E::Tecla(VK_ESCAPE) => if self.sel.is_empty() { j.fechar(); } else { self.sel.clear(); },
            E::Medida | E::Tema | E::Foco(_) => {}
            E::Cru(WM_DESTROY, ..) => { ABERTA.set(0); RECADOS.set(vec![]); self.pede = None; return true; }
            _ => return false,
        }
        j.redesenhar();
        true
    }
    fn zona(&self, x: f32, y: f32) -> Zona { if self.b.em(x, y) == Some(A::Max) { Zona::Maximizar } else if y < 40.0 && self.b.em(x, y).is_none() { Zona::Titulo } else { Zona::Dentro } }
    fn cursor(&self) -> PCWSTR { match self.b.sobre { Some(A::Campo) => IDC_IBEAM, Some(A::Linha(_)) | None => IDC_ARROW, Some(_) => IDC_HAND } }
    fn dica(&self) -> Option<(String, Area)> { self.b.dica() }
}
/// Com itens inventados: nada da pessoa aparece.
pub fn fotos(destino: &str, k: f32, tom: &str) -> windows::core::Result<()> {
    let sis = std::env::var("SystemRoot").unwrap_or_default();
    let u = |n: &str, aqui: &str, bytes, h: u64, pasta| Um { aqui: format!("{sis}\\{aqui}"), de: format!("C:\\Users\\voce\\{n}"), quando: 134_300_000_000_000_000 - h * 36_000_000_000, bytes, pasta };
    let mut t = Lixeira::nova((32.0 * k).ceil() as u32);
    t.lendo = false;
    t.por(vec![u("Desktop\\Relatório de dezembro.txt", "win.ini", 18_400, 1, false), u("Downloads\\Fotos da praia", "Fonts", 734_003_200, 20, true), u("Documents\\Um nome bem comprido que não cabe inteiro na coluna do nome desta janela.log", "system.ini", 912, 55, false), u("Desktop\\programa.exe", "notepad.exe", 352_256, 90, false)]);
    t.marcar(1, false, false);
    foto(&format!("{destino}\\lixeira-{tom}.bmp"), &mut t, LARGO, ALTO, k, 0xFF000000)?;
    let mut t = Lixeira { lendo: false, ..Lixeira::nova(32) };
    foto(&format!("{destino}\\lixeira-vazia-{tom}.bmp"), &mut t, LARGO, ALTO, k, 0xFF000000)
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn le_as_duas_fichas() {
        let nome: Vec<u8> = "C:\\a\\ção.txt\0".encode_utf16().flat_map(u16::to_le_bytes).collect();
        let cabeca = |v: u64| [v.to_le_bytes(), 77u64.to_le_bytes(), 99u64.to_le_bytes()].concat();
        let nova = [cabeca(2), 13u32.to_le_bytes().to_vec(), nome.clone()].concat();
        let velha = { let mut v = [cabeca(1), nome].concat(); v.resize(544, 0); v };
        for b in [&nova, &velha] { assert_eq!(ficha(b), Some((77, 99, "C:\\a\\ção.txt".into()))); }
        // Cortada, vazia ou de um formato que nao se conhece.
        assert!(ficha(&nova[..40]).is_none() && ficha(&[]).is_none() && ficha(&cabeca(3)).is_none());
        let louca = [cabeca(2), u32::MAX.to_le_bytes().to_vec()].concat();
        assert!(ficha(&louca).is_none());
    }
    #[test] fn nada_de_fora_e_apagado() {
        let p = std::env::temp_dir().join(format!("$Rmacdesk-{}.txt", std::process::id()));
        std::fs::write(&p, "x").unwrap();
        assert!(apagar_de_vez(&p.display().to_string()).is_err() && p.exists());
        assert!(apagar_de_vez(r"C:\$Recycle.Bin\S-1\..\$Rx").is_err() && apagar_de_vez(r"C:\$Recycle.Bin\S-1\$Ix").is_err());
        let _ = std::fs::remove_file(p);
    }
    #[test] fn escolher_e_filtrar() {
        let mut t = Lixeira::nova(32);
        t.por((0..5).map(|i| Um { aqui: format!("r{i}"), de: format!("C:\\x\\Ação {i}"), quando: i, bytes: 10 - i, pasta: false }).collect());
        assert_eq!(t.vistos, [4, 3, 2, 1, 0]);
        t.marcar(1, false, false); t.marcar(3, false, true);
        assert_eq!(t.escolhidos().iter().map(|u| u.quando).collect::<Vec<_>>(), [3, 2, 1]);
        t.marcar(2, true, false);
        assert_eq!(t.sel.len(), 2);
        // O que a busca esconde deixa de estar escolhido.
        t.campo.por("acao 3"); t.filtrar();
        assert_eq!((t.vistos.clone(), t.sel.len()), (vec![3], 1));
    }
    /// De verdade, so com arquivos daqui: vai para a Lixeira, aparece, volta, e o outro sai de vez.
    #[test] fn vai_e_volta() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let b = std::env::temp_dir().join(format!("MacDesk-lixeira-{}", std::process::id()));
        std::fs::create_dir_all(b.join("pasta")).unwrap(); std::fs::write(b.join("pasta/dentro.txt"), "dentro").unwrap(); std::fs::write(b.join("volta.txt"), "volta").unwrap();
        let c: Vec<String> = ["pasta", "volta.txt"].iter().map(|n| b.join(n).display().to_string()).collect();
        let mut nunca = |p: crate::obra::Pergunta| -> crate::obra::Dito { panic!("perguntou {p:?}") };
        crate::obra::executar(Obra::Lixeira, c.clone(), &Default::default(), &mut nunca);
        // O TEMP pode vir com o nome curto: vale o fim do caminho.
        let fim = |n: &str| format!("{}\\{n}", b.file_name().unwrap().to_str().unwrap());
        let achar = |n: &str| ler().into_iter().find(|u| u.de.ends_with(&fim(n)));
        let (p, v) = (achar("pasta").expect("pasta"), achar("volta.txt").expect("arquivo"));
        assert!(p.pasta && !v.pasta && v.bytes == 5 && !b.join("volta.txt").exists());
        crate::obra::executar(Obra::Desfazer(Feito { como: Como::Lixeira, pares: vec![(v.de.clone(), v.aqui.clone())] }), vec![], &Default::default(), &mut nunca);
        assert_eq!(std::fs::read_to_string(b.join("volta.txt")).unwrap(), "volta");
        assert!(achar("volta.txt").is_none());
        // Cancelar nao apaga; dizer que sim apaga so aquele.
        use crate::obra::Resposta;
        for (r, fica) in [(Resposta::Cancelar, true), (Resposta::Sim, false)] {
            let mut n = 0;
            crate::obra::executar(Obra::DeVez(vec!["pasta".into()]), vec![p.aqui.clone()], &Default::default(), &mut |_| { n += 1; (r, false) });
            assert!(n == 1 && achar("pasta").is_some() == fica && Path::new(&p.aqui).exists() == fica);
        }
        assert!(!par(Path::new(&p.aqui)).unwrap().exists());
        let _ = std::fs::remove_dir_all(b);
    }
}
