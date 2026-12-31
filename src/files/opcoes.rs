//! Os Ajustes do MacFiles: as secoes de um lado e as linhas de cada uma do outro. Tudo vale na hora.
use super::acoes::{self, JUNTAS};
use super::campo::{Campo, Fez};
use super::lista::Modo;
use super::pasta::Por;
use super::{CASA, ajustes, icones::*, janela};
use crate::json::J;
use crate::snap::peca::*;
use crate::snap::tomada::{self, alt, larg};
use crate::tela::*;
use std::cell::Cell;
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

const LADO: f32 = 204.0; const LINHA: f32 = 38.0; const LARGO: f32 = 796.0; const ALTO: f32 = 620.0;
const ABAS: [(&str, &str); 6] = [("Geral", AJUSTE), ("Visualização", VISTAS), ("Barra lateral", BARRA), ("No lugar do Explorer", JANELA), ("Atalhos", TECLADO), ("Sobre", INFO)];
const CORES: [(&str, &str); 7] = [("#0A84FF", "Azul"), ("#BF5AF2", "Roxo"), ("#FF375F", "Rosa"), ("#FF453A", "Vermelho"), ("#FF9F0A", "Laranja"), ("#30D158", "Verde"), ("#8E8E93", "Grafite")];
const MODOS: [(&str, Modo); 5] = [("Ícones", Modo::Icones), ("Detalhes", Modo::Detalhes), ("Compacta", Modo::Compacta), ("Lado a lado", Modo::Lado), ("Conteúdo", Modo::Conteudo)];
const ORDENS: [(&str, Por); 4] = [("Nome", Por::Nome), ("Data", Por::Data), ("Tipo", Por::Tipo), ("Tamanho", Por::Tamanho)];
const TEMAS: [(&str, &str); 3] = [("Automático", "Auto"), ("Claro", "Light"), ("Escuro", "Dark")];
#[derive(Clone, Copy, PartialEq, Debug)]
enum Que { Tema, Modo, Ordem, Sentido, Junta }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Ac { Aba(usize), Inicio, Chave(&'static str), Secao(&'static str), Escolha(Que, usize), Cor(usize), Tamanho, Soltar(usize), Pasta, Encerrar, Pastas, Programas, Fechar, Min }
enum C { Chave(bool, Ac), Escolha(Que, Vec<&'static str>, usize), Trilho, Cores, Texto(&'static str), Botao(&'static str, Ac), Programas, Nada }
enum Parte { Titulo(&'static str), Nota(&'static str), Grupo(Vec<(&'static str, String, C)>) }

fn pagina(aba: usize, inicio: bool) -> Vec<Parte> {
    use Parte::*;
    let s = |t: &str| t.to_string();
    let chave = |i, t: &str, c: &'static str| (i, t.to_string(), C::Chave(ajustes::sim(c), Ac::Chave(c)));
    let secao = |i, c: &'static str| (i, c.to_string(), C::Chave(!ajustes::recolhida(c), Ac::Secao(c)));
    let tecla = |i, t: &str, k: &'static str| (i, t.to_string(), C::Texto(k));
    match aba {
        0 => vec![
            Grupo(vec![(FORCA, s("Iniciar com o Windows"), C::Chave(inicio, Ac::Inicio))]), Nota("Fica pronto em segundo plano, para as pastas abrirem na hora."),
            Titulo("Aparência"), Grupo(vec![(CONTRASTE, s("Tema"), C::Escolha(Que::Tema, TEMAS.map(|t| t.0).to_vec(), TEMAS.iter().position(|t| t.1 == ajustes::txt("Theme")).unwrap_or(0))), (PALETA, s("Cor de destaque"), C::Cores)]),
            Grupo(vec![(FECHAR, s("Encerrar o MacFiles"), C::Botao("Encerrar", Ac::Encerrar))]),
        ],
        1 => {
            let (m, o, j) = (ajustes::modo(), ajustes::ordem(), ajustes::txt("Group"));
            vec![
                Grupo(vec![(VISTAS, s("Mostrar como"), C::Escolha(Que::Modo, MODOS.map(|m| m.0).to_vec(), MODOS.iter().position(|x| x.1 == m).unwrap_or(0))), (TAMANHO, s("Tamanho dos ícones"), C::Trilho)]), Nota("Em qualquer pasta, Ctrl e a roda do mouse mudam o tamanho. Abaixo do menor ícone, vira detalhes."),
                Titulo("Ordem"), Grupo(vec![(ORDEM, s("Ordenar por"), C::Escolha(Que::Ordem, ORDENS.map(|o| o.0).to_vec(), ORDENS.iter().position(|x| x.1 == o).unwrap_or(0))), (SENTIDO, s("Sentido"), C::Escolha(Que::Sentido, vec!["Crescente", "Decrescente"], ajustes::sim("Descending") as usize)), (CAMADAS, s("Agrupar por"), C::Escolha(Que::Junta, JUNTAS.map(|j| j.1).to_vec(), JUNTAS.iter().position(|x| x.0 == ajustes::junta(&j)).unwrap_or(0)))]),
                Nota("Para agrupar só uma pasta, use o botão de ordem no alto da janela dela."),
                Grupo(vec![chave(TOCAR, "Animar os arquivos ao mover", "Animate"), chave(OLHO, "Mostrar arquivos ocultos", "ShowHidden")]),
            ]
        }
        2 => {
            let v = ajustes::fixados().unwrap_or_default();
            let f = if v.is_empty() { vec![(FIXAR, s("Nenhuma: use o botão direito em uma pasta para fixar"), C::Nada)] } else { v.iter().enumerate().map(|(n, c)| (PASTA, super::guia::titulo(c), C::Botao("Desafixar", Ac::Soltar(n)))).collect() };
            vec![Grupo(vec![secao(INICIO, "Favoritos"), secao(FOTO, "Galeria"), secao(FIXAR, "Fixados"), secao(NUVEM, "Nuvem"), secao(DISCO, "Locais"), chave(RELOGIO, "Recentes", "Recents")]), Nota("Uma seção desligada fica recolhida: clique no nome dela para abrir. Recentes some por completo."), Titulo("Pastas fixadas"), Grupo(f)]
        }
        3 => vec![
            Grupo(vec![(PASTA, s("Abrir pastas e discos no MacFiles"), C::Chave(super::ligacao::ligada(), Ac::Pastas)), chave(JANELA, "Trocar as janelas do Explorer", "Explorer"), chave(DOCUMENTO, "Trocar as janelas de Abrir e Salvar", "Dialogs")]),
            Nota("A primeira muda o registro do seu usuário e volta ao que era quando você desliga. A segunda cuida do Win+E e dos programas que chamam o Explorer. Lixeira e Painel de Controle continuam nele."),
            Titulo("Programas que ficam com a janela do Windows"), Grupo(vec![(CADEADO, s("Nomes, separados por vírgula"), C::Programas)]), Nota("Exemplo: photoshop, winword."),
        ],
        4 => vec![
            Titulo("Guias"), Grupo(vec![tecla(GUIA_NOVA, "Nova guia", "Ctrl+T"), tecla(FECHAR, "Fechar guia", "Ctrl+W"), tecla(DESFAZER, "Reabrir a última fechada", "Ctrl+Shift+T"), tecla(JANELA, "Nova janela", "Ctrl+N")]),
            Titulo("Ver"), Grupo(vec![tecla(OLHO, "Espiar o arquivo", "Espaço"), tecla(TAMANHO, "Mudar o tamanho, até virar detalhes", "Ctrl+roda do mouse"), tecla(VISTAS, "Trocar a visualização", "Ctrl+1 a Ctrl+5"), tecla(BUSCA, "Buscar", "Ctrl+F"), tecla(TEXTO, "Digitar um caminho", "Ctrl+L"), tecla(AJUSTE, "Ajustes", "Ctrl+,")]),
            Titulo("Arquivos"), Grupo(vec![tecla(PASTA, "Nova pasta", "Ctrl+Shift+N"), tecla(LAPIS, "Renomear", "F2"), tecla(CAMADAS, "Duplicar", "Ctrl+D"), tecla(COPIAR, "Copiar caminho", "Ctrl+Shift+C"), tecla(LIXO, "Mover para a Lixeira", "Del"), tecla(INFO, "Propriedades", "Alt+Enter")]),
        ],
        _ => vec![Grupo(vec![(INFO, s("Versão"), C::Texto(env!("CARGO_PKG_VERSION"))), (PASTA, s("Pasta dos ajustes"), C::Botao("Abrir", Ac::Pasta))])],
    }
}

struct Opcoes { aba: usize, rolou: f32, sobra: f32, bot: Botoes<Ac>, puxa: Option<Area>, inicio: bool, nomes: Campo, escreve: bool }
thread_local! { static ABERTA: Cell<isize> = const { Cell::new(0) }; }
pub fn aberta() -> bool { Jan(ABERTA.get()).viva() }
/// Uma janela so: pedir de novo traz a que esta aberta.
pub fn abrir() {
    let j = Jan(ABERTA.get());
    if j.viva() { return janela::trazer(j); }
    let m = tomada::sob_o_mouse();
    let (l, a) = ((LARGO * m.k) as i32, ((ALTO * m.k) as i32).min(alt(m.livre)));
    let (x, y) = (m.livre.left + (larg(m.livre) - l) / 2, m.livre.top + (alt(m.livre) - a) / 2);
    if let Ok(j) = crate::snap::peca::abrir(Molde { titulo: "Ajustes do MacFiles".into(), onde: RECT { left: x, top: y, right: x + l, bottom: y + a }, comum: true, fixa: true, modo: crate::snap::peca::Modo::Placa, leve: true, oculta: false, casa: CASA, ..Default::default() }, Opcoes::nova(0)) { ABERTA.set(j.0); j.mostrar(true); }
}
impl Opcoes {
    fn nova(aba: usize) -> Opcoes { Opcoes { aba, rolou: 0.0, sobra: 0.0, bot: Botoes::default(), puxa: None, inicio: crate::casa::ligado("files"), nomes: { let mut c = Campo::default(); c.por(&ajustes::lista("KeepDialogs").join(", ")); c }, escreve: false } }
    fn guardar_nomes(&mut self) { if std::mem::take(&mut self.escreve) { ajustes::por_lista("KeepDialogs", &separar(&self.nomes.texto())); } }
    fn puxar(&self, x: f32) { if let Some(a) = self.puxa { let px = 48.0 + parte_em(a, x) * 172.0; ajustes::mudar("IconSize", J::Num(px.round() as f64)); adiar(move || janela::em_todas(|n| n.zoom(px, false))); } }
    fn fazer(&mut self, j: Jan, a: Ac) {
        let encher = || adiar(|| janela::em_todas(|n| n.encher_lado()));
        match a {
            Ac::Aba(n) => (self.aba, self.rolou) = (n, 0.0),
            Ac::Inicio => { self.inicio = !self.inicio; crate::casa::ligar("files", self.inicio); }
            Ac::Chave(c) => { ajustes::por(c, J::Sim(!ajustes::sim(c))); match c { "ShowHidden" => adiar(acoes::reler_tudo), "Recents" => encher(), "Explorer" => super::explorer::acertar(), _ => {} } }
            Ac::Secao(c) => { ajustes::recolher(c, !ajustes::recolhida(c)); adiar(|| janela::em_todas(|n| n.andar())); }
            Ac::Cor(n) => { ajustes::por("Accent", J::Txt(CORES[n].0.into())); adiar(janela::redesenhar_todas); }
            Ac::Escolha(q, n) => match q {
                Que::Tema => { ajustes::por("Theme", J::Txt(TEMAS[n].1.into())); adiar(|| { vestir(); janela::redesenhar_todas(); }); }
                Que::Modo => { let m = MODOS[n].1; ajustes::por_modo(m); adiar(move || janela::em_todas(|w| w.por_modo(m))); }
                Que::Ordem => { ajustes::por_ordem(ORDENS[n].1, ajustes::sim("Descending")); adiar(acoes::reordenar); }
                Que::Sentido => { ajustes::por_ordem(ajustes::ordem(), n == 1); adiar(acoes::reordenar); }
                Que::Junta => { ajustes::por("Group", J::Txt(["None", "Name", "Date", "Kind", "Size"][n].into())); adiar(acoes::reordenar); }
            },
            Ac::Soltar(n) => if let Some(c) = ajustes::fixados().unwrap_or_default().get(n).cloned() { adiar(move || acoes::fazer(Jan(0), acoes::Acao::Fixar(vec![c]))); },
            Ac::Pasta => { let c = ajustes::pasta().display().to_string(); adiar(move || janela::mostrar(&c, None)); }
            Ac::Encerrar => adiar(super::encerrar),
            Ac::Fechar => j.fechar(),
            Ac::Min => adiar(move || unsafe { let _ = ShowWindow(j.h(), SW_MINIMIZE); }),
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
            C::Escolha(q, n, qual) => { let em = if let Some(Ac::Escolha(k, i)) = s { (k == q).then_some(i) } else { None }; for (i, a) in segmentos(d, t, dir, meio, &n, Some(qual), em).into_iter().enumerate() { v.push((a, Ac::Escolha(q, i), "")); } }
            C::Trilho => { let x = ajustes::num("IconSize") as f32; d.texto(&format!("{x:.0} px"), area(dir - 52.0, meio - 14.0, 52.0, 28.0), 12.0, false, Lado::Dir, t.fraco); let q = area(dir - 244.0, meio - 12.0, 186.0, 24.0); trilho(d, t, q, (x - 48.0) / 172.0); v.push((q, Ac::Tamanho, "")); }
            C::Cores => { let a = ajustes::txt("Accent"); for (n, (c, nome)) in CORES.iter().enumerate() { let q = area(dir - (CORES.len() - n) as f32 * 30.0, meio - 12.0, 24.0, 24.0); if *c == a { elipse(d, q, None, Some((t.destaque, 2.0))); } elipse(d, q.folga(-4.0), Some(tinta(crate::snap::ajustes::cor(c))), Some((t.trilho, 1.0))); v.push((q, Ac::Cor(n), nome)); } }
            C::Texto(n) => d.texto(n, area(dir - 240.0, meio - 14.0, 240.0, 28.0), 13.0, false, Lado::Dir, t.fraco),
            C::Botao(n, a) => { let l = d.medida(n, 12.5, false).ceil() + 26.0; let q = area(dir - l, meio - 14.0, l, 28.0); d.cheio(q, 8.0, if s == Some(a) { t.aberto } else { t.sobre }); d.texto(n, q, 12.5, false, Lado::Meio, t.texto); v.push((q, a, "")); }
        }
    }
}
fn separar(t: &str) -> Vec<String> { t.split(',').map(|n| n.trim()).map(|n| n.strip_suffix(".exe").unwrap_or(n).to_string()).filter(|n| !n.is_empty()).collect() }
/// A borda e o menu do Windows seguem o tema escolhido.
fn vestir() { for j in janela::todas().into_iter().chain([Jan(ABERTA.get())]) { if j.viva() { unsafe { let _ = SendMessageW(j.h(), WM_SETTINGCHANGE, None, None); } } } }
impl Peca for Opcoes {
    fn pintar(&mut self, d: &Tela, w: f32, h: f32) {
        let t = ajustes::tema();
        let mut v = vec![];
        d.cheio(area(0.0, 0.0, w, h), 0.0, t.fundo);
        let (x, dir, topo) = (LADO + 24.0, w - 22.0, 58.0);
        let mut y = topo - self.rolou;
        d.cortar(area(LADO, topo - 4.0, w - LADO, h - topo + 4.0), || for p in pagina(self.aba, self.inicio) {
            match p {
                Parte::Titulo(s) => { d.texto(s, area(x + 15.0, y, 400.0, 18.0), 12.0, true, Lado::Esq, t.fraco); y += 24.0; }
                Parte::Nota(s) => { y -= 8.0; for l in crate::snap::opcoes::linhas(d, s, dir - x - 30.0, 12.0) { d.texto(&l, area(x + 15.0, y, dir - x - 26.0, 16.0), 12.0, false, Lado::Esq, t.fraco); y += 16.0; } y += 16.0; }
                Parte::Grupo(g) => {
                    let a = area(x, y, dir - x, g.len() as f32 * LINHA + 4.0);
                    d.cartao(a, &t);
                    for (n, (i, s, c)) in g.into_iter().enumerate() {
                        let ly = a.y + 2.0 + n as f32 * LINHA;
                        if n > 0 { d.linha(a.x + 46.0, ly, a.w - 60.0, t.sobre); }
                        d.colorido(i, area(a.x + 14.0, ly + 9.0, 20.0, 20.0));
                        d.texto(&s, area(a.x + 46.0, ly, a.w - 60.0, LINHA), 13.0, false, Lado::Esq, t.texto);
                        self.controle(d, &t, c, a.x + a.w - 14.0, ly + LINHA / 2.0, &mut v);
                    }
                    y += a.h + 16.0;
                }
            }
        });
        self.sobra = (y + self.rolou - h + 6.0).max(0.0);
        self.rolou = self.rolou.min(self.sobra);
        // O que rolou para fora nao recebe o clique.
        v.retain(|b| b.0.y + b.0.h > topo - 4.0);
        if self.sobra > 0.0 { let m = h - topo; let l = m * m / (m + self.sobra); d.cheio(area(w - 8.0, topo + (m - l) * self.rolou / self.sobra, 5.0, l), 2.5, t.trilho); }
        d.texto(ABAS[self.aba].0, area(x + 2.0, 12.0, 300.0, 34.0), 21.0, true, Lado::Esq, t.texto);
        d.cheio(area(0.0, 0.0, LADO, h), 0.0, t.lado);
        d.cheio(area(LADO - 1.0, 0.0, 1.0, h), 0.0, t.sobre);
        d.texto("MacFiles", area(18.0, 10.0, 140.0, 30.0), 13.0, true, Lado::Esq, t.fraco);
        for (n, (s, i)) in ABAS.into_iter().enumerate() {
            let q = area(8.0, 46.0 + n as f32 * 38.0, LADO - 17.0, 36.0);
            if n == self.aba { d.cheio(q, 9.0, t.aberto); } else if self.bot.sobre == Some(Ac::Aba(n)) { d.cheio(q, 9.0, t.cartao); }
            d.colorido(i, area(q.x + 10.0, q.y + 8.0, 20.0, 20.0));
            d.texto(s, area(q.x + 40.0, q.y, 140.0, 36.0), 13.0, false, Lado::Esq, t.texto);
            v.push((q, Ac::Aba(n), ""));
        }
        for (n, (s, a, nome)) in [("\u{E921}", Ac::Min, "Minimizar"), ("\u{E8BB}", Ac::Fechar, "Fechar")].into_iter().enumerate() {
            let q = area(w - 92.0 + n as f32 * 46.0, 0.0, 46.0, 32.0);
            let em = self.bot.sobre == Some(a);
            if em { d.cheio(q, 0.0, if a == Ac::Fechar { tinta(0xFFC42B1C) } else { t.sobre }); }
            d.simbolo(s, q, 10.0, if em && a == Ac::Fechar { tinta(0xFFFFFFFF) } else { t.texto });
            v.push((q, a, nome));
        }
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
            E::Sobe(x, y) => { self.nomes.soltar(); if self.puxa.take().is_some() { ajustes::guardar(); } else if let Some(a) = self.bot.subir(x, y) { self.fazer(j, a); } }
            E::Roda(n, x, y) => { self.rolou = (self.rolou - n * 60.0).clamp(0.0, self.sobra); self.bot.mover(x, y); }
            E::Tecla(k) if self.escreve => { let (c, s, _) = teclas(); if matches!(self.nomes.tecla(k, c, s), Fez::Enter | Fez::Esc) { self.guardar_nomes(); } }
            E::Letra(c) if self.escreve => { self.nomes.letra(c); }
            E::Foco(false) => self.guardar_nomes(),
            E::Tecla(VK_ESCAPE) => j.fechar(),
            E::Foco(true) => self.inicio = crate::casa::ligado("files"),
            E::Medida | E::Tema => {}
            E::Cru(WM_DESTROY, ..) => { self.guardar_nomes(); ajustes::guardar(); adiar(|| { ABERTA.set(0); super::fechou(); }); }
            _ => return false,
        }
        j.redesenhar();
        true
    }
    fn zona(&self, x: f32, y: f32) -> Zona { if self.puxa.is_none() && y < 44.0 && self.bot.em(x, y).is_none() { Zona::Titulo } else { Zona::Dentro } }
    fn cursor(&self) -> PCWSTR { if self.bot.sobre.is_some() { IDC_HAND } else { IDC_ARROW } }
    fn dica(&self) -> Option<(String, Area)> { self.bot.dica() }
}
pub fn fotos(destino: &str, tom: &str, k: f32) -> windows::core::Result<()> { for n in 0..ABAS.len() { foto(&format!("{destino}\\ajustes-{n}-{tom}.bmp"), &mut Opcoes::nova(n), LARGO, ALTO, k, 0xFF000000)?; } Ok(()) }
