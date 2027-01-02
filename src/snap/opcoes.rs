//! Os Ajustes do MacSnap, na janela de `central.rs`. Os atalhos e as miniaturas sao da linha do MacSnap: o que mexe neles vai para la.
use super::ajustes::{self, guardar, mudar, num, por, sim, txt};
use super::atalhos::{self, Atalho};
use super::galeria;
use super::icones::*;
use super::paineis::{acertar_cartoes, amostra, perguntar};
use super::peca::*;
use crate::central::{self, App, LINHA, Secao, TOPO};
use crate::idioma::tr;
use crate::json::J;
use crate::tela::*;
use std::sync::Mutex;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

const ABAS: [(&str, &str); 6] = [("Geral", AJUSTE), ("Captura", AREA), ("Gravação", GRAVAR_TELA), ("Miniatura", FOTO), ("Painéis", CAMADAS), ("Atalhos", TECLADO)];
const CORES: [(&str, &str); 7] = [("#0A84FF", "Azul"), ("#BF5AF2", "Roxo"), ("#FF375F", "Rosa"), ("#FF453A", "Vermelho"), ("#FF9F0A", "Laranja"), ("#30D158", "Verde"), ("#8E8E93", "Grafite")];
#[derive(Clone, Copy, PartialEq, Debug)]
enum Ac { Chave(&'static str), Escolha(&'static str, usize), Trilho(&'static str), Cor(usize), Tecla(&'static str), Inicio, Pasta, Amostra, Fabrica, Recorte }
#[derive(Clone, Copy)]
enum V { T(&'static str), N(f64) }
impl V { fn j(self) -> J { match self { V::T(t) => J::Txt(t.into()), V::N(n) => J::Num(n) } } fn vale(self, c: &str) -> bool { match self { V::T(t) => txt(c) == t, V::N(n) => num(c) == n } } }
#[derive(Clone, Copy)]
enum C { Chave(&'static str), Inicio, Escolha(&'static str, &'static [(&'static str, V)]), Trilho(&'static str, f64, f64, f64, fn(f64) -> String), Botao(&'static str, Ac), Pasta, Cores, Tecla(&'static str), Recorte }
enum Parte { Titulo(&'static str), Nota(&'static str), Grupo(Vec<(&'static str, C)>), Botao(&'static str, Ac) }
use C::*;
use V::{N, T};
fn pct(v: f64) -> String { format!("{:.0}%", v * 100.0) }
fn px(v: f64) -> String { format!("{v:.0} px") }
fn liso(v: f64) -> String { format!("{v:.0}") }

fn pagina(aba: usize) -> Vec<Parte> {
    use Parte::*;
    match aba {
        0 => vec![Grupo(vec![("Iniciar com o Windows", Inicio)]), Titulo("Aparência"), Grupo(vec![("Tema", Escolha("Theme", &[("Automático", T("Auto")), ("Claro", T("Light")), ("Escuro", T("Dark"))])), ("Cor de destaque", Cores)])],
        1 => vec![
            Grupo(vec![("Salvar sozinho na pasta", Chave("AutoSave")), ("Guardar em", Pasta), ("Formato", Escolha("Format", &[("PNG", T("Png")), ("JPG", T("Jpg"))]))]), Nota("Sem salvar sozinho, as 30 últimas capturas ficam só nos recentes."),
            Titulo("Ao capturar"), Grupo(vec![("Copiar para colar em seguida", Chave("AutoCopy")), ("Tocar um som", Chave("Sound")), ("Temporizador", Escolha("Delay", &[("Nenhum", N(0.0)), ("3 s", N(3.0)), ("5 s", N(5.0)), ("10 s", N(10.0))]))]),
            Titulo("Na imagem"), Grupo(vec![("Sombra em volta das janelas", Chave("WindowShadow")), ("Mostrar o cursor", Chave("Cursor")), ("Lupa ao escolher a área", Chave("Magnifier"))]),
        ],
        2 => vec![
            Grupo(vec![("Formato", Escolha("Movie", &[("MP4", T("Mp4")), ("GIF", T("Gif"))])), ("Quadros por segundo", Escolha("Fps", &[("30", N(30.0)), ("60", N(60.0))])), ("Mostrar o cursor", Chave("RecordCursor"))]),
            Titulo("Som"), Grupo(vec![("Som do computador", Chave("RecordSound")), ("Microfone", Chave("RecordMic"))]), Nota("O GIF não tem som, vai a 15 quadros por segundo e tem até 1000 pixels de largura."),
        ],
        3 => vec![
            Grupo(vec![("Mostrar depois de capturar", Chave("ShowCard")), ("Canto da tela", Escolha("Corner", &[("↖", T("TopLeft")), ("↗", T("TopRight")), ("↙", T("BottomLeft")), ("↘", T("BottomRight"))])), ("Tempo na tela", Escolha("Seconds", &[("3 s", N(3.0)), ("5 s", N(5.0)), ("10 s", N(10.0)), ("20 s", N(20.0)), ("Até fechar", N(0.0))]))]),
            Titulo("Visual"), Grupo(vec![("Tamanho", Trilho("Scale", 0.7, 1.6, 0.05, pct)), ("Cantos", Trilho("Rounding", 0.0, 30.0, 1.0, px))]), Parte::Botao("Mostrar amostra", Ac::Amostra),
        ],
        4 => {
            let f = txt("Backdrop");
            let mut v = vec![("Fundo", Escolha("Backdrop", &[("Liso", T("Solid")), ("Vidro", T("Blur")), ("Liquid Glass", T("Liquid"))])), ("Contorno", Chave("Outline"))];
            if f != "Solid" {
                v.push(("Cor por cima", Trilho("GlassTint", 0.0, 0.9, 0.01, pct)));
                if f == "Liquid" { v.extend([("Desfoque", Trilho("GlassBlur", 0.0, 30.0, 1.0, px)), ("Refração", Trilho("GlassDepth", 0.0, 160.0, 5.0, liso)), ("Largura da borda", Trilho("GlassBezel", 4.0, 40.0, 1.0, px)), ("Separação de cores", Trilho("GlassDispersion", 0.0, 0.1, 0.01, pct))]); } else { v.push(("Desfoque", Trilho("Frost", 4.0, 60.0, 1.0, px))); }
                v.push(("Vidro de fábrica", C::Botao("Restaurar", Ac::Fabrica)));
            }
            vec![Grupo(v)]
        }
        _ => vec![
            Grupo(vec![("Tecla Print Screen", Escolha("KeyPrint", &[("Windows", T("Off")), ("Área", T("Area")), ("Barra", T("Bar")), ("Tela", T("Screen"))])), ("Win+Shift+S", Recorte)]),
            
            Grupo(vec![("Capturar uma área", Tecla("KeyArea")), ("Capturar uma janela", Tecla("KeyWindow")), ("Capturar a tela inteira", Tecla("KeyScreen")), ("Repetir a última área", Tecla("KeyRepeat")), ("Todas as opções", Tecla("KeyBar"))]),
            Grupo(vec![("Gravar a tela", Tecla("KeyRecord")), ("Capturar com rolagem", Tecla("KeyScroll")), ("Copiar o texto de uma área", Tecla("KeyText"))]),
        ],
    }
}
/// Um paragrafo inteiro, em quantas linhas precisar.
pub fn linhas(d: &Tela, t: &str, w: f32, tam: f32) -> Vec<String> {
    let mut v: Vec<String> = vec![String::new()];
    for p in t.split(' ') { let u = v.last_mut().unwrap(); let n = if u.is_empty() { p.to_string() } else { format!("{u} {p}") }; if u.is_empty() || d.medida(&n, tam, false) <= w { *u = n; } else { v.push(p.into()); } }
    v
}

struct Opcoes { aba: usize, rolou: f32, sobra: f32, bot: Botoes<Ac>, puxa: Option<(&'static str, Area)>, ouvindo: Option<&'static str>, recado: Option<(&'static str, String)>, recorte: bool, inicio: bool }
const PASTA_NOVA: usize = 2; const TROCOU: usize = 3;
/// O que o MacSnap respondeu sobre o atalho novo.
static RESPOSTA: Mutex<Option<(&'static str, Result<(), String>)>> = Mutex::new(None);
pub fn abrir(aba: usize) { central::abrir(App::Snap, Some(aba as u32)); }
pub fn nova() -> impl central::Pagina { if !super::app::aberto() { ajustes::abrir(); } Opcoes::nova() }
impl central::Pagina for Opcoes {
    fn secoes(&self) -> Vec<Secao> { ABAS.iter().map(|a| central::secao(tr(a.0), a.1)).collect() }
    fn aba(&self) -> usize { self.aba }
    fn rolar_para(&mut self, y: f32) { self.rolou = y.clamp(0.0, self.sobra); }
    fn ir(&mut self, _: Jan, n: usize) { self.parar_de_ouvir(); self.recado = None; (self.aba, self.rolou) = (n, 0.0); }
}
impl Opcoes {
    fn nova() -> Opcoes { Opcoes { aba: 0, rolou: 0.0, sobra: 0.0, bot: Botoes::default(), puxa: None, ouvindo: None, recado: None, recorte: atalhos::recorte_nosso(), inicio: crate::casa::com_windows("snap") } }
    fn mudou(&self, j: Jan, c: &'static str) {
        if matches!(c, "Corner" | "Scale" | "Rounding") { na_linha(|| { acertar_cartoes(); adiar(amostra); }); }
        if c.starts_with("Key") { na_linha(|| { atalhos::registrar(); central::mudou(App::Snap); }); }
        if c == "KeyPrint" {
            atalhos::tomar_print(txt(c) != "Off");
            na_linha(move || if atalhos::recusado(c) { central::entregar(Box::new(move || perguntar(j, ATENCAO, tr("Outro programa ainda está com a tecla PrtSc"), tr("Se for o Windows, saia da sua conta e entre de novo."), &["OK"], |_| {}))); });
        }
    }
    fn arrastar(&mut self, j: Jan, x: f32) {
        let Some((c, a)) = self.puxa else { return };
        let Some((de, ate, passo)) = pagina(self.aba).iter().find_map(|p| if let Parte::Grupo(g) = p { g.iter().find_map(|l| if let Trilho(k, a, b, s, _) = l.1 { (k == c).then_some((a, b, s)) } else { None }) } else { None }) else { return };
        let v = ((de + (ate - de) * parte_em(a, x) as f64) / passo).round() * passo;
        if (v - num(c)).abs() > passo / 10.0 { mudar(c, J::Num((v * 1000.0).round() / 1000.0)); self.mudou(j, c); }
    }
    fn parar_de_ouvir(&mut self) { if self.ouvindo.take().is_some() { na_linha(|| atalhos::pausar(false)); } }
    fn fazer(&mut self, j: Jan, a: Ac) {
        self.recado = None;
        match a {
            Ac::Chave(c) => { por(c, J::Sim(!sim(c))); self.mudou(j, c); }
            Ac::Escolha(c, n) => if let Some((_, v)) = escolhas(self.aba, c).and_then(|e| e.get(n)) { por(c, v.j()); self.mudou(j, c); },
            Ac::Cor(n) => por("Accent", J::Txt(CORES[n].0.into())),
            Ac::Tecla(c) => { self.ouvindo = Some(c); na_linha(|| atalhos::pausar(true)); }
            Ac::Inicio => { self.inicio = !self.inicio; crate::casa::ligar_com_windows("snap", self.inicio); }
            Ac::Pasta => adiar(move || if let Some(p) = modal(|| escolher_pasta(j)) { por("Folder", J::Txt(p)); j.avisar(PASTA_NOVA); }),
            Ac::Amostra => { na_linha(amostra); },
            Ac::Fabrica => { for (c, v) in [("GlassTint", 0.2), ("Frost", 24.0), ("GlassBlur", 6.0), ("GlassDepth", 90.0), ("GlassBezel", 16.0), ("GlassDispersion", 0.02)] { mudar(c, J::Num(v)); } guardar(); }
            Ac::Recorte => atalhos::escolher_recorte(),
            Ac::Trilho(_) => {}
        }
    }
    fn ouvir(&mut self, j: Jan, t: VIRTUAL_KEY) {
        let Some(c) = self.ouvindo else { return };
        // Ainda montando o atalho.
        if matches!(t, VK_CONTROL | VK_SHIFT | VK_MENU | VK_LWIN | VK_RWIN | VK_LCONTROL | VK_RCONTROL | VK_LSHIFT | VK_RSHIFT | VK_LMENU | VK_RMENU) || t.0 == 0 { return; }
        let (ctrl, shift, alt_) = teclas();
        let mods = alt_ as u32 | (ctrl as u32) << 1 | (shift as u32) << 2 | ((apertada(VK_LWIN) || apertada(VK_RWIN)) as u32) << 3;
        if mods == 0 && t == VK_ESCAPE { return self.parar_de_ouvir(); }
        let a = if mods == 0 && t == VK_BACK { Atalho::default() } else { Atalho { mods, tecla: t.0 as u32 } };
        // So a linha do MacSnap consegue provar o atalho; fechado, prova aqui.
        let f = move || { let r = atalhos::trocar(c, a); *RESPOSTA.lock().unwrap() = Some((c, r)); central::entregar(Box::new(move || j.avisar(TROCOU))); };
        if super::app::aberto() { na_linha(f); } else { adiar(f); }
    }
    fn controle(&self, d: &Tela, t: &Tema, c: C, dir: f32, meio: f32, livre: f32, v: &mut Vec<(Area, Ac, &'static str)>) {
        let s = self.bot.sobre;
        let botao = |v: &mut Vec<(Area, Ac, &'static str)>, n: &str, a: Ac, aviso: bool| { let l = d.medida(n, 12.5, false).ceil() + 26.0; let q = area(dir - l, meio - 14.0, l, 28.0); d.cheio(q, 8.0, if s == Some(a) { t.aberto } else { t.sobre }); d.texto(n, q, 12.5, false, Lado::Meio, if aviso { t.alerta } else { t.texto }); v.push((q, a, "")); l };
        match c {
            Chave(c) => { let q = area(dir - 38.0, meio - 11.0, 38.0, 22.0); chave(d, t, q, sim(c)); v.push((q.folga(4.0), Ac::Chave(c), "")); }
            C::Inicio => { let q = area(dir - 38.0, meio - 11.0, 38.0, 22.0); chave(d, t, q, self.inicio); v.push((q.folga(4.0), Ac::Inicio, "")); }
            Escolha(c, e) => { let n: Vec<&str> = e.iter().map(|e| tr(e.0)).collect(); let em = if let Some(Ac::Escolha(k, i)) = s { (k == c).then_some(i) } else { None }; for (i, a) in segmentos(d, t, dir, meio, &n, e.iter().position(|e| e.1.vale(c)), em).into_iter().enumerate() { v.push((a, Ac::Escolha(c, i), "")); } }
            Trilho(c, de, ate, _, f) => { let x = num(c); d.texto(&f(x), area(dir - 52.0, meio - 14.0, 52.0, 28.0), 12.0, false, Lado::Dir, t.fraco); let q = area(dir - 58.0 - 186.0, meio - 12.0, 186.0, 24.0); trilho(d, t, q, ((x - de) / (ate - de)).clamp(0.0, 1.0) as f32); v.push((q, Ac::Trilho(c), "")); }
            C::Botao(n, a) => { botao(v, tr(n), a, false); }
            C::Pasta => { let l = botao(v, tr("Trocar…"), Ac::Pasta, false); d.texto(&galeria::pasta(), area(dir - l - 12.0 - livre.min(360.0), meio - 14.0, livre.min(360.0), 28.0), 12.0, false, Lado::Dir, t.fraco); }
            Cores => { let a = txt("Accent"); for (n, (c, nome)) in CORES.iter().enumerate() { let q = area(dir - (CORES.len() - n) as f32 * 30.0, meio - 12.0, 24.0, 24.0); if *c == a { elipse(d, q, None, Some((t.destaque, 2.0))); } elipse(d, q.folga(-4.0), Some(tinta(ajustes::cor(c))), Some((t.trilho, 1.0))); v.push((q, Ac::Cor(n), tr(*nome))); } }
            Tecla(c) => { let recado = self.recado.as_ref().filter(|r| r.0 == c); let mau = atalhos::recusado(c); let n = if let Some(r) = recado { r.1.clone() } else if self.ouvindo == Some(c) { tr("Aperte o atalho…").into() } else { format!("{}{}", if mau { "⚠ " } else { "" }, atalhos::de(c).nome()) }; botao(v, &n, Ac::Tecla(c), mau || recado.is_some()); if mau { if let Some(u) = v.last_mut() { u.2 = tr("Outro programa já usa este atalho"); } } }
            C::Recorte => { botao(v, if self.recorte { "MacSnap ✓" } else { tr("Escolher…") }, Ac::Recorte, false); }
        }
    }
}
fn escolhas(aba: usize, c: &str) -> Option<&'static [(&'static str, V)]> { pagina(aba).into_iter().find_map(|p| if let Parte::Grupo(g) = p { g.into_iter().find_map(|l| if let Escolha(k, e) = l.1 { (k == c).then_some(e) } else { None }) } else { None }) }
fn escolher_pasta(j: Jan) -> Option<String> {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::{FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH};
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let _ = d.SetOptions(d.GetOptions().ok()? | FOS_PICKFOLDERS);
        let _ = d.SetTitle(&windows::core::HSTRING::from(tr("Onde guardar as capturas")));
        if let Ok(p) = crate::casco::item(&galeria::pasta()) { let _ = d.SetFolder(&p); }
        d.Show(Some(j.h())).ok()?;
        let n = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = n.to_string().ok();
        CoTaskMemFree(Some(n.0 as *const _));
        s
    }
}
impl Peca for Opcoes {
    fn pintar(&mut self, d: &Tela, w: f32, h: f32) {
        let t = central::tema();
        let mut v = vec![];
        let (x, dir) = central::margens(w);
        let mut y = TOPO - self.rolou;
        d.cortar(area(x - 4.0, TOPO, dir - x + 8.0, h - TOPO), || for p in pagina(self.aba) { match p {
            Parte::Titulo(s) => central::titulo(d, &t, tr(s), x, &mut y),
            Parte::Nota(s) => central::nota(d, &t, tr(s), x, dir, &mut y),
            Parte::Botao(s, a) => { let s = tr(s); let l = d.medida(s, 12.5, false).ceil() + 28.0; let q = area(x, y, l, 30.0); d.cheio(q, 8.0, if self.bot.sobre == Some(a) { t.aberto } else { t.sobre }); d.texto(s, q, 12.5, false, Lado::Meio, t.texto); v.push((q, a, "")); y += 44.0; }
            Parte::Grupo(g) => {
                let a = area(x, y, dir - x, g.len() as f32 * LINHA + 4.0);
                central::cartao(d, &t, a);
                for (n, (s, c)) in g.into_iter().enumerate() { let s = tr(s); let (dir, meio) = central::linha(d, &t, a, n, s); self.controle(d, &t, c, dir, meio, a.w - d.medida(s, 13.0, false).ceil() - 140.0, &mut v); }
                y += a.h + 14.0;
            }
        } });
        self.sobra = (y + self.rolou - h + 6.0).max(0.0);
        self.rolou = self.rolou.min(self.sobra);
        // O que rolou para fora nao recebe o clique.
        v.retain(|b| b.0.y + b.0.h > TOPO);
        central::rolagem(d, &t, w, h, self.rolou, self.sobra);
        central::nome_da_pagina(d, &t, tr(ABAS[self.aba].0));
        self.bot.v = v;
    }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Move(x, y) => if self.puxa.is_some() { self.arrastar(j, x); } else if !self.bot.mover(x, y) { return true; },
            E::Saiu => if !self.bot.sair() { return true; },
            E::Desce(x, y, _) => { if self.ouvindo.is_some() { self.parar_de_ouvir(); self.recado = None; } if let Some(Ac::Trilho(c)) = self.bot.descer(x, y) { self.puxa = self.bot.onde(Ac::Trilho(c)).map(|a| (c, a)); self.bot.preso = None; self.arrastar(j, x); } }
            E::Sobe(x, y) => if self.puxa.take().is_some() { guardar(); } else if let Some(a) = self.bot.subir(x, y) { self.fazer(j, a); },
            E::Roda(n, x, y) => { self.rolou = (self.rolou - n * 60.0).clamp(0.0, self.sobra); self.bot.mover(x, y); }
            E::Tecla(t) if self.ouvindo.is_some() => self.ouvir(j, t),
            E::Solta(VK_SNAPSHOT) if self.ouvindo.is_some() => self.ouvir(j, VK_SNAPSHOT),
            E::Tecla(VK_ESCAPE) => j.fechar(),
            // A escolha do Win+Shift+S e feita fora daqui: confere na volta.
            E::Foco(true) => { self.recorte = atalhos::recorte_nosso(); self.inicio = crate::casa::com_windows("snap"); }
            E::Foco(false) => self.parar_de_ouvir(),
            E::Tempo(TROCOU) => match RESPOSTA.lock().unwrap().take() { Some((_, Ok(()))) => { self.recado = None; self.parar_de_ouvir(); } Some((c, Err(e))) => self.recado = Some((c, e)), None => {} },
            E::Tempo(PASTA_NOVA | central::MUDOU) | E::Medida | E::Tema => {}
            E::Cru(WM_DESTROY, ..) => { self.parar_de_ouvir(); guardar(); }
            _ => return false,
        }
        j.redesenhar();
        true
    }
    fn zona(&self, x: f32, y: f32) -> Zona { central::no_topo(y, self.bot.em(x, y).is_none()) }
    fn cursor(&self) -> PCWSTR { if self.bot.sobre.is_some() { IDC_HAND } else { IDC_ARROW } }
    fn dica(&self) -> Option<(String, Area)> { self.bot.dica() }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn toda_escolha_tem_uma_valendo() {
        // Com os ajustes de fabrica, nenhuma fileira pode aparecer sem nada escolhido.
        for a in 0..ABAS.len() { for p in pagina(a) { if let Parte::Grupo(g) = p { for (nome, c) in g { if let Escolha(k, e) = c { if !["Seconds"].contains(&k) { assert!(e.iter().any(|e| e.1.vale(k)), "{nome}"); } } if let Trilho(k, de, ate, ..) = c { assert!((de..=ate).contains(&num(k)), "{nome}"); } } } } }
    }
}
