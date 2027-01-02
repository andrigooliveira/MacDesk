//! Os Ajustes do MacFiles, na janela de `central.rs`. Tudo vale na hora; o que mexe nas janelas vai para a linha delas.
use crate::idioma::tr;
use super::acoes::{self, JUNTAS};
use super::campo::{Campo, Fez};
use super::lista::Modo;
use super::pasta::Por;
use super::{ajustes, icones::*, janela};
use crate::central::{self, App, LINHA, Secao, TOPO};
use crate::json::J;
use crate::snap::peca::*;
use crate::tela::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

const ABAS: [(&str, &str); 6] = [("Geral", AJUSTE), ("Visualização", VISTAS), ("Barra lateral", BARRA), ("No lugar do Explorer", JANELA), ("Atalhos", TECLADO), ("Sobre", INFO)];
const CORES: [(&str, &str); 7] = [("#0A84FF", "Azul"), ("#BF5AF2", "Roxo"), ("#FF375F", "Rosa"), ("#FF453A", "Vermelho"), ("#FF9F0A", "Laranja"), ("#30D158", "Verde"), ("#8E8E93", "Grafite")];
const MODOS: [(&str, Modo); 5] = [("Ícones", Modo::Icones), ("Detalhes", Modo::Detalhes), ("Compacta", Modo::Compacta), ("Lado a lado", Modo::Lado), ("Conteúdo", Modo::Conteudo)];
const ORDENS: [(&str, Por); 4] = [("Nome", Por::Nome), ("Data", Por::Data), ("Tipo", Por::Tipo), ("Tamanho", Por::Tamanho)];
const TEMAS: [(&str, &str); 3] = [("Automático", "Auto"), ("Claro", "Light"), ("Escuro", "Dark")];
#[derive(Clone, Copy, PartialEq, Debug)]
enum Que { Tema, Modo, Ordem, Sentido, Junta }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Ac { Inicio, Chave(&'static str), Secao(&'static str), Escolha(Que, usize), Cor(usize), Tamanho, Soltar(usize), Pasta, Encerrar, Pastas, Programas }
enum C { Chave(bool, Ac), Escolha(Que, Vec<&'static str>, usize), Trilho, Cores, Texto(&'static str), Botao(&'static str, Ac), Programas, Nada }
enum Parte { Titulo(&'static str), Nota(&'static str), Grupo(Vec<(String, C)>) }

fn pagina(aba: usize, inicio: bool) -> Vec<Parte> {
    use Parte::*;
    let s = |t: &'static str| tr(t).to_string();
    let chave = |t: &'static str, c: &'static str| (tr(t).to_string(), C::Chave(ajustes::sim(c), Ac::Chave(c)));
    let secao = |c: &'static str| (tr(c).to_string(), C::Chave(!ajustes::recolhida(c), Ac::Secao(c)));
    let tecla = |t: &'static str, k: &'static str| (tr(t).to_string(), C::Texto(k));
    match aba {
        0 => vec![
            Grupo(vec![(s("Iniciar com o Windows"), C::Chave(inicio, Ac::Inicio))]),
            Titulo("Aparência"), Grupo(vec![(s("Tema"), C::Escolha(Que::Tema, TEMAS.map(|t| t.0).to_vec(), TEMAS.iter().position(|t| t.1 == ajustes::txt("Theme")).unwrap_or(0))), (s("Cor de destaque"), C::Cores)]),
            Grupo(vec![(s("Encerrar o MacFiles"), C::Botao("Encerrar", Ac::Encerrar))]),
        ],
        1 => {
            let (m, o, j) = (ajustes::modo(), ajustes::ordem(), ajustes::txt("Group"));
            vec![
                Grupo(vec![(s("Mostrar como"), C::Escolha(Que::Modo, MODOS.map(|m| m.0).to_vec(), MODOS.iter().position(|x| x.1 == m).unwrap_or(0))), (s("Tamanho dos ícones"), C::Trilho)]),
                Titulo("Ordem"), Grupo(vec![(s("Ordenar por"), C::Escolha(Que::Ordem, ORDENS.map(|o| o.0).to_vec(), ORDENS.iter().position(|x| x.1 == o).unwrap_or(0))), (s("Sentido"), C::Escolha(Que::Sentido, vec!["Crescente", "Decrescente"], ajustes::sim("Descending") as usize)), (s("Agrupar por"), C::Escolha(Que::Junta, JUNTAS.map(|j| j.1).to_vec(), JUNTAS.iter().position(|x| x.0 == ajustes::junta(&j)).unwrap_or(0)))]),
                Grupo(vec![chave("Animar os arquivos ao mover", "Animate"), chave("Mostrar arquivos ocultos", "ShowHidden")]),
            ]
        }
        2 => {
            let v = ajustes::fixados().unwrap_or_default();
            let f = if v.is_empty() { vec![(s("Nenhuma pasta fixada"), C::Nada)] } else { v.iter().enumerate().map(|(n, c)| (super::guia::titulo(c), C::Botao("Desafixar", Ac::Soltar(n)))).collect() };
            vec![Grupo(vec![secao("Favoritos"), secao("Galeria"), secao("Fixados"), secao("Nuvem"), secao("Locais"), chave("Recentes", "Recents")]), Titulo("Pastas fixadas"), Grupo(f)]
        }
        3 => vec![
            Grupo(vec![(s("Abrir pastas e discos no MacFiles"), C::Chave(super::ligacao::ligada(), Ac::Pastas)), chave("Trocar as janelas do Explorer", "Explorer"), chave("Trocar as janelas de Abrir e Salvar", "Dialogs")]),
            Nota("Abrir pastas e discos muda o registro do seu usuário, e volta ao que era ao desligar."),
            Titulo("Programas que ficam com a janela do Windows"), Grupo(vec![(s("Nomes, separados por vírgula"), C::Programas)]),
        ],
        4 => vec![
            Titulo("Guias"), Grupo(vec![tecla("Nova guia", "Ctrl+T"), tecla("Fechar guia", "Ctrl+W"), tecla("Reabrir a última fechada", "Ctrl+Shift+T"), tecla("Nova janela", "Ctrl+N")]),
            Titulo("Ver"), Grupo(vec![tecla("Espiar o arquivo", "Espaço"), tecla("Mudar o tamanho, até virar detalhes", "Ctrl+roda do mouse"), tecla("Trocar a visualização", "Ctrl+1 a Ctrl+5"), tecla("Buscar", "Ctrl+F"), tecla("Digitar um caminho", "Ctrl+L"), tecla("Ajustes", "Ctrl+,")]),
            Titulo("Arquivos"), Grupo(vec![tecla("Nova pasta", "Ctrl+Shift+N"), tecla("Renomear", "F2"), tecla("Duplicar", "Ctrl+D"), tecla("Copiar caminho", "Ctrl+Shift+C"), tecla("Mover para a Lixeira", "Del"), tecla("Propriedades", "Alt+Enter")]),
        ],
        _ => vec![Grupo(vec![(s("Versão"), C::Texto(env!("CARGO_PKG_VERSION"))), (s("Pasta dos ajustes"), C::Botao("Abrir", Ac::Pasta))])],
    }
}

struct Opcoes { aba: usize, rolou: f32, sobra: f32, bot: Botoes<Ac>, puxa: Option<Area>, inicio: bool, nomes: Campo, escreve: bool }
/// Na linha das janelas do MacFiles; com ele fechado, aqui mesmo. A pagina se refaz no fim.
fn la(f: impl FnOnce() + Send + 'static) { let g = move || { f(); central::mudou(App::Files); }; if super::aberto() { super::entregar(Box::new(g)); } else { adiar(g); } }
pub fn abrir() { central::abrir(App::Files, None); }
pub fn nova() -> impl central::Pagina { if !super::aberto() { ajustes::abrir(); } Opcoes::nova() }
impl central::Pagina for Opcoes {
    fn secoes(&self) -> Vec<Secao> { ABAS.iter().map(|a| central::secao(tr(a.0), a.1)).collect() }
    fn aba(&self) -> usize { self.aba }
    fn rolar_para(&mut self, y: f32) { self.rolou = y.clamp(0.0, self.sobra); }
    fn ir(&mut self, _: Jan, n: usize) { self.guardar_nomes(); (self.aba, self.rolou) = (n, 0.0); }
}
impl Opcoes {
    fn nova() -> Opcoes { Opcoes { aba: 0, rolou: 0.0, sobra: 0.0, bot: Botoes::default(), puxa: None, inicio: crate::casa::com_windows("files"), nomes: { let mut c = Campo::default(); c.por(&ajustes::lista("KeepDialogs").join(", ")); c }, escreve: false } }
    fn guardar_nomes(&mut self) { if std::mem::take(&mut self.escreve) { ajustes::por_lista("KeepDialogs", &separar(&self.nomes.texto())); } }
    fn puxar(&self, x: f32) { if let Some(a) = self.puxa { let px = 48.0 + parte_em(a, x) * 172.0; ajustes::mudar("IconSize", J::Num(px.round() as f64)); la(move || janela::em_todas(|n| n.zoom(px, false))); } }
    fn fazer(&mut self, a: Ac) {
        let encher = || la(|| janela::em_todas(|n| n.encher_lado()));
        match a {
            Ac::Inicio => { self.inicio = !self.inicio; crate::casa::ligar_com_windows("files", self.inicio); }
            Ac::Chave(c) => { ajustes::por(c, J::Sim(!ajustes::sim(c))); match c { "ShowHidden" => la(acoes::reler_tudo), "Recents" => encher(), "Explorer" => la(super::explorer::acertar), _ => {} } }
            Ac::Secao(c) => { ajustes::recolher(c, !ajustes::recolhida(c)); la(|| janela::em_todas(|n| n.andar())); }
            Ac::Cor(n) => { ajustes::por("Accent", J::Txt(CORES[n].0.into())); la(janela::redesenhar_todas); }
            Ac::Escolha(q, n) => match q {
                Que::Tema => { ajustes::por("Theme", J::Txt(TEMAS[n].1.into())); la(|| { vestir(); janela::redesenhar_todas(); }); }
                Que::Modo => { let m = MODOS[n].1; ajustes::por_modo(m); la(move || janela::em_todas(|w| w.por_modo(m))); }
                Que::Ordem => { ajustes::por_ordem(ORDENS[n].1, ajustes::sim("Descending")); la(acoes::reordenar); }
                Que::Sentido => { ajustes::por_ordem(ajustes::ordem(), n == 1); la(acoes::reordenar); }
                Que::Junta => { ajustes::por("Group", J::Txt(["None", "Name", "Date", "Kind", "Size"][n].into())); la(acoes::reordenar); }
            },
            Ac::Soltar(n) => if let Some(c) = ajustes::fixados().unwrap_or_default().get(n).cloned() { la(move || acoes::fazer(Jan(0), acoes::Acao::Fixar(vec![c]))); },
            Ac::Pasta => crate::casa::pedir_pasta(&ajustes::pasta().display().to_string()),
            Ac::Encerrar => super::fechar(),
            Ac::Pastas => super::ligacao::ligar(!super::ligacao::ligada()),
            Ac::Tamanho | Ac::Programas => {}
        }
    }
    fn controle(&mut self, d: &Tela, t: &Tema, c: C, dir: f32, meio: f32, v: &mut Vec<(Area, Ac, &'static str)>) {
        let s = self.bot.sobre;
        match c {
            C::Nada => {}
            C::Programas => { let q = area(dir - 260.0, meio - 14.0, 260.0, 28.0); d.cheio(q, 8.0, t.sobre); if self.escreve { d.contorno(q, 8.0, t.destaque, 1.5); } let e = self.escreve; self.nomes.pintar(d, t, area(q.x + 9.0, q.y, q.w - 18.0, q.h), 12.5, e, true, false); v.push((q, Ac::Programas, "")); }
            C::Chave(sim, a) => { let q = area(dir - 38.0, meio - 11.0, 38.0, 22.0); chave(d, t, q, sim); v.push((q.folga(4.0), a, "")); }
            C::Escolha(q, n, qual) => { let n: Vec<&str> = n.into_iter().map(tr).collect(); let em = if let Some(Ac::Escolha(k, i)) = s { (k == q).then_some(i) } else { None }; for (i, a) in segmentos(d, t, dir, meio, &n, Some(qual), em).into_iter().enumerate() { v.push((a, Ac::Escolha(q, i), "")); } }
            C::Trilho => { let x = ajustes::num("IconSize") as f32; d.texto(&format!("{x:.0} px"), area(dir - 52.0, meio - 14.0, 52.0, 28.0), 12.0, false, Lado::Dir, t.fraco); let q = area(dir - 244.0, meio - 12.0, 186.0, 24.0); trilho(d, t, q, (x - 48.0) / 172.0); v.push((q, Ac::Tamanho, "")); }
            C::Cores => { let a = ajustes::txt("Accent"); for (n, (c, nome)) in CORES.iter().enumerate() { let q = area(dir - (CORES.len() - n) as f32 * 30.0, meio - 12.0, 24.0, 24.0); if *c == a { elipse(d, q, None, Some((t.destaque, 2.0))); } elipse(d, q.folga(-4.0), Some(tinta(crate::snap::ajustes::cor(c))), Some((t.trilho, 1.0))); v.push((q, Ac::Cor(n), tr(nome))); } }
            C::Texto(n) => d.texto(tr(n), area(dir - 240.0, meio - 14.0, 240.0, 28.0), 13.0, false, Lado::Dir, t.fraco),
            C::Botao(n, a) => { let n = tr(n); let l = d.medida(n, 12.5, false).ceil() + 26.0; let q = area(dir - l, meio - 14.0, l, 28.0); d.cheio(q, 8.0, if s == Some(a) { t.aberto } else { t.sobre }); d.texto(n, q, 12.5, false, Lado::Meio, t.texto); v.push((q, a, "")); }
        }
    }
}
fn separar(t: &str) -> Vec<String> { t.split(',').map(|n| n.trim()).map(|n| n.strip_suffix(".exe").unwrap_or(n).to_string()).filter(|n| !n.is_empty()).collect() }
/// A borda e o menu do Windows seguem o tema escolhido.
fn vestir() { for j in janela::todas() { if j.viva() { unsafe { let _ = SendMessageW(j.h(), WM_SETTINGCHANGE, None, None); } } } }
impl Peca for Opcoes {
    fn pintar(&mut self, d: &Tela, w: f32, h: f32) {
        let t = central::tema();
        let mut v = vec![];
        let (x, dir) = central::margens(w);
        let mut y = TOPO - self.rolou;
        d.cortar(area(x - 4.0, TOPO, dir - x + 8.0, h - TOPO), || for p in pagina(self.aba, self.inicio) { match p {
            Parte::Titulo(s) => central::titulo(d, &t, tr(s), x, &mut y),
            Parte::Nota(s) => central::nota(d, &t, tr(s), x, dir, &mut y),
            Parte::Grupo(g) => {
                let a = area(x, y, dir - x, g.len() as f32 * LINHA + 4.0);
                central::cartao(d, &t, a);
                for (n, (s, c)) in g.into_iter().enumerate() { let (dir, meio) = central::linha(d, &t, a, n, &s); self.controle(d, &t, c, dir, meio, &mut v); }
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
            E::Move(x, _) if self.nomes.puxar(x) => {}
            E::Move(x, y) => if self.puxa.is_some() { self.puxar(x); } else if !self.bot.mover(x, y) { return true; },
            E::Saiu => if !self.bot.sair() { return true; },
            E::Desce(x, y, dupla) => match self.bot.descer(x, y) {
                Some(Ac::Programas) => { self.escreve = true; self.nomes.apertar(x, dupla, teclas().1); }
                b => { self.guardar_nomes(); if b == Some(Ac::Tamanho) { self.puxa = self.bot.onde(Ac::Tamanho); self.bot.preso = None; self.puxar(x); } }
            },
            E::Sobe(x, y) => { self.nomes.soltar(); if self.puxa.take().is_some() { ajustes::guardar(); } else if let Some(a) = self.bot.subir(x, y) { self.fazer(a); } }
            E::Roda(n, x, y) => { self.rolou = (self.rolou - n * 60.0).clamp(0.0, self.sobra); self.bot.mover(x, y); }
            E::Tecla(k) if self.escreve => { let (c, s, _) = teclas(); if matches!(self.nomes.tecla(k, c, s), Fez::Enter | Fez::Esc) { self.guardar_nomes(); } }
            E::Letra(c) if self.escreve => { self.nomes.letra(c); }
            E::Foco(false) => self.guardar_nomes(),
            E::Tecla(VK_ESCAPE) => j.fechar(),
            E::Foco(true) => self.inicio = crate::casa::com_windows("files"),
            E::Medida | E::Tema | E::Tempo(central::MUDOU) => {}
            E::Cru(WM_DESTROY, ..) => { self.guardar_nomes(); ajustes::guardar(); }
            _ => return false,
        }
        j.redesenhar();
        true
    }
    fn zona(&self, x: f32, y: f32) -> Zona { central::no_topo(y, self.bot.em(x, y).is_none()) }
    fn cursor(&self) -> PCWSTR { if self.bot.sobre.is_some() { IDC_HAND } else { IDC_ARROW } }
    fn dica(&self) -> Option<(String, Area)> { self.bot.dica() }
}
