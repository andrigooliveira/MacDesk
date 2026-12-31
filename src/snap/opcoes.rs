//! Os Ajustes do MacSnap: as secoes de um lado e as linhas de cada uma do outro.
use super::ajustes::{self, guardar, mudar, num, por, sim, txt};
use super::atalhos::{self, Atalho};
use super::galeria;
use super::icones::*;
use super::paineis::{acertar_cartoes, amostra, perguntar};
use super::peca::*;
use super::tomada::{self, alt, larg};
use crate::json::J;
use crate::tela::*;
use std::cell::Cell;
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

const LADO: f32 = 190.0; const LINHA: f32 = 38.0; const LARGO: f32 = 780.0; const ALTO: f32 = 660.0;
const ABAS: [(&str, &str); 6] = [("Geral", AJUSTE), ("Captura", AREA), ("Gravação", GRAVAR_TELA), ("Miniatura", FOTO), ("Painéis", CAMADAS), ("Atalhos", TECLADO)];
const CORES: [(&str, &str); 7] = [("#0A84FF", "Azul"), ("#BF5AF2", "Roxo"), ("#FF375F", "Rosa"), ("#FF453A", "Vermelho"), ("#FF9F0A", "Laranja"), ("#30D158", "Verde"), ("#8E8E93", "Grafite")];
#[derive(Clone, Copy, PartialEq, Debug)]
enum Ac { Aba(usize), Chave(&'static str), Escolha(&'static str, usize), Trilho(&'static str), Cor(usize), Tecla(&'static str), Inicio, Pasta, Amostra, Fabrica, Recorte, Fechar, Min }
#[derive(Clone, Copy)]
enum V { T(&'static str), N(f64) }
impl V { fn j(self) -> J { match self { V::T(t) => J::Txt(t.into()), V::N(n) => J::Num(n) } } fn vale(self, c: &str) -> bool { match self { V::T(t) => txt(c) == t, V::N(n) => num(c) == n } } }
#[derive(Clone, Copy)]
enum C { Chave(&'static str), Inicio, Escolha(&'static str, &'static [(&'static str, V)]), Trilho(&'static str, f64, f64, f64, fn(f64) -> String), Botao(&'static str, Ac), Pasta, Cores, Tecla(&'static str), Recorte }
enum Parte { Titulo(&'static str), Nota(&'static str), Grupo(Vec<(&'static str, &'static str, C)>), Botao(&'static str, Ac) }
use C::*;
use V::{N, T};
fn pct(v: f64) -> String { format!("{:.0}%", v * 100.0) }
fn px(v: f64) -> String { format!("{v:.0} px") }
fn liso(v: f64) -> String { format!("{v:.0}") }

fn pagina(aba: usize) -> Vec<Parte> {
    use Parte::*;
    match aba {
        0 => vec![Grupo(vec![(FORCA, "Iniciar com o Windows", Inicio)]), Titulo("Aparência"), Grupo(vec![(CONTRASTE, "Tema", Escolha("Theme", &[("Automático", T("Auto")), ("Claro", T("Light")), ("Escuro", T("Dark"))])), (PALETA, "Cor de destaque", Cores)])],
        1 => vec![
            Grupo(vec![(SACOLA, "Salvar sozinho na pasta", Chave("AutoSave")), (PASTA, "Guardar em", Pasta), (FOTO, "Formato", Escolha("Format", &[("PNG", T("Png")), ("JPG", T("Jpg"))]))]), Nota("Sem salvar sozinho, as 30 últimas capturas ficam só nos recentes."),
            Titulo("Ao capturar"), Grupo(vec![(COPIAR, "Copiar para colar em seguida", Chave("AutoCopy")), (SOM, "Tocar um som", Chave("Sound")), (TIMER, "Temporizador", Escolha("Delay", &[("Nenhum", N(0.0)), ("3 s", N(3.0)), ("5 s", N(5.0)), ("10 s", N(10.0))]))]),
            Titulo("Na imagem"), Grupo(vec![(JANELA, "Sombra em volta das janelas", Chave("WindowShadow")), (CURSOR, "Mostrar o cursor", Chave("Cursor")), (LUPA, "Lupa ao escolher a área", Chave("Magnifier"))]),
        ],
        2 => vec![
            Grupo(vec![(FILME, "Formato", Escolha("Movie", &[("MP4", T("Mp4")), ("GIF", T("Gif"))])), (RAPIDEZ, "Quadros por segundo", Escolha("Fps", &[("30", N(30.0)), ("60", N(60.0))])), (CURSOR, "Mostrar o cursor", Chave("RecordCursor"))]),
            Titulo("Som"), Grupo(vec![(SOM, "Som do computador", Chave("RecordSound")), (MICROFONE, "Microfone", Chave("RecordMic"))]), Nota("O GIF não tem som, vai a 15 quadros por segundo e tem até 1000 pixels de largura."),
        ],
        3 => vec![
            Grupo(vec![(OLHO, "Mostrar depois de capturar", Chave("ShowCard")), (CANTO, "Canto da tela", Escolha("Corner", &[("↖", T("TopLeft")), ("↗", T("TopRight")), ("↙", T("BottomLeft")), ("↘", T("BottomRight"))])), (RELOGIO, "Tempo na tela", Escolha("Seconds", &[("3 s", N(3.0)), ("5 s", N(5.0)), ("10 s", N(10.0)), ("20 s", N(20.0)), ("Até fechar", N(0.0))]))]),
            Titulo("Visual"), Grupo(vec![(TAMANHO, "Tamanho", Trilho("Scale", 0.7, 1.6, 0.05, pct)), (CANTOS, "Cantos", Trilho("Rounding", 0.0, 30.0, 1.0, px))]), Parte::Botao("Mostrar amostra", Ac::Amostra),
        ],
        4 => {
            let f = txt("Backdrop");
            let mut v = vec![(DOCA, "Fundo", Escolha("Backdrop", &[("Liso", T("Solid")), ("Vidro", T("Blur")), ("Liquid Glass", T("Liquid"))])), (CONTORNO, "Contorno", Chave("Outline"))];
            if f != "Solid" {
                v.push((PALETA, "Cor por cima", Trilho("GlassTint", 0.0, 0.9, 0.01, pct)));
                if f == "Liquid" { v.extend([(SOL, "Desfoque", Trilho("GlassBlur", 0.0, 30.0, 1.0, px)), (TAMANHO, "Refração", Trilho("GlassDepth", 0.0, 160.0, 5.0, liso)), (CONTORNO, "Largura da borda", Trilho("GlassBezel", 4.0, 40.0, 1.0, px)), (CONTRASTE, "Separação de cores", Trilho("GlassDispersion", 0.0, 0.1, 0.01, pct))]); } else { v.push((SOL, "Desfoque", Trilho("Frost", 4.0, 60.0, 1.0, px))); }
                v.push((REPETIR, "Vidro de fábrica", C::Botao("Restaurar", Ac::Fabrica)));
            }
            vec![Grupo(v), Nota("Vale para a tela inicial, os avisos e os controles de gravação.")]
        }
        _ => vec![
            Grupo(vec![(TECLADO, "Tecla Print Screen", Escolha("KeyPrint", &[("Windows", T("Off")), ("Área", T("Area")), ("Barra", T("Bar")), ("Tela", T("Screen"))])), (AREA, "Win+Shift+S", Recorte)]),
            Nota("Escolha o que a tecla captura; a Ferramenta de Captura do Windows deixa de usá-la. Se ela ainda abrir, saia da sua conta do Windows e entre de novo."), Nota("O Win+Shift+S abre a barra de captura. Clique em Escolher e, na tela do Windows, ponha o MacSnap em MS-SCREENCLIP. É uma vez só."),
            Grupo(vec![(AREA, "Capturar uma área", Tecla("KeyArea")), (FOTO_JANELA, "Capturar uma janela", Tecla("KeyWindow")), (TELA, "Capturar a tela inteira", Tecla("KeyScreen")), (REPETIR, "Repetir a última área", Tecla("KeyRepeat")), (BARRA, "Todas as opções", Tecla("KeyBar"))]),
            Grupo(vec![(GRAVAR_TELA, "Gravar a tela", Tecla("KeyRecord")), (ROLAR, "Capturar com rolagem", Tecla("KeyScroll")), (LER, "Copiar o texto de uma área", Tecla("KeyText"))]), Nota("Clique em um atalho e aperte o novo. Backspace deixa sem atalho."),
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
thread_local! { static ABERTA: Cell<isize> = const { Cell::new(0) }; static ABA: Cell<usize> = const { Cell::new(0) }; }
const IR: usize = 1; const PASTA_NOVA: usize = 2;
/// Uma janela so: pedir de novo traz a que esta aberta.
pub fn abrir(aba: usize) {
    ABA.set(aba);
    let j = Jan(ABERTA.get());
    if j.viva() { unsafe { if IsIconic(j.h()).as_bool() { let _ = ShowWindow(j.h(), SW_RESTORE); } } if aba > 0 { j.avisar(IR); } j.mostrar(true); return; }
    let m = tomada::sob_o_mouse();
    let (l, a) = ((LARGO * m.k) as i32, ((ALTO * m.k) as i32).min(alt(m.livre)));
    let (x, y) = (m.livre.left + (larg(m.livre) - l) / 2, m.livre.top + (alt(m.livre) - a) / 2);
    if let Ok(j) = super::peca::abrir(Molde { titulo: "Ajustes do MacSnap".into(), onde: RECT { left: x, top: y, right: x + l, bottom: y + a }, comum: true, fixa: true, modo: Modo::Placa, leve: true, oculta: false, ..Default::default() }, Opcoes::nova(aba)) { ABERTA.set(j.0); j.mostrar(true); }
}
impl Opcoes {
    fn nova(aba: usize) -> Opcoes { Opcoes { aba, rolou: 0.0, sobra: 0.0, bot: Botoes::default(), puxa: None, ouvindo: None, recado: None, recorte: atalhos::recorte_nosso(), inicio: crate::casa::ligado("snap") } }
    fn mudou(&self, j: Jan, c: &'static str) {
        if matches!(c, "Corner" | "Scale" | "Rounding") { acertar_cartoes(); adiar(amostra); }
        if c.starts_with("Key") { atalhos::registrar(); }
        if c == "KeyPrint" {
            atalhos::tomar_print(txt(c) != "Off");
            if atalhos::recusado(c) { adiar(move || perguntar(j, ATENCAO, "Outro programa ainda está com a tecla PrtSc", "Se for o Windows, saia da sua conta e entre de novo.", &["OK"], |_| {})); }
        }
    }
    fn arrastar(&mut self, j: Jan, x: f32) {
        let Some((c, a)) = self.puxa else { return };
        let Some((de, ate, passo)) = pagina(self.aba).iter().find_map(|p| if let Parte::Grupo(g) = p { g.iter().find_map(|l| if let Trilho(k, a, b, s, _) = l.2 { (k == c).then_some((a, b, s)) } else { None }) } else { None }) else { return };
        let v = ((de + (ate - de) * parte_em(a, x) as f64) / passo).round() * passo;
        if (v - num(c)).abs() > passo / 10.0 { mudar(c, J::Num((v * 1000.0).round() / 1000.0)); self.mudou(j, c); }
    }
    fn parar_de_ouvir(&mut self) { if self.ouvindo.take().is_some() { atalhos::pausar(false); } }
    fn fazer(&mut self, j: Jan, a: Ac) {
        self.recado = None;
        match a {
            Ac::Aba(n) => (self.aba, self.rolou) = (n, 0.0),
            Ac::Chave(c) => { por(c, J::Sim(!sim(c))); self.mudou(j, c); }
            Ac::Escolha(c, n) => if let Some((_, v)) = escolhas(self.aba, c).and_then(|e| e.get(n)) { por(c, v.j()); self.mudou(j, c); },
            Ac::Cor(n) => por("Accent", J::Txt(CORES[n].0.into())),
            Ac::Tecla(c) => { self.ouvindo = Some(c); atalhos::pausar(true); }
            Ac::Inicio => { self.inicio = !self.inicio; crate::casa::ligar("snap", self.inicio); }
            Ac::Pasta => adiar(move || if let Some(p) = modal(|| escolher_pasta(j)) { por("Folder", J::Txt(p)); j.avisar(PASTA_NOVA); }),
            Ac::Amostra => adiar(amostra),
            Ac::Fabrica => { for (c, v) in [("GlassTint", 0.2), ("Frost", 24.0), ("GlassBlur", 6.0), ("GlassDepth", 90.0), ("GlassBezel", 16.0), ("GlassDispersion", 0.02)] { mudar(c, J::Num(v)); } guardar(); }
            Ac::Recorte => atalhos::escolher_recorte(),
            Ac::Fechar => j.fechar(),
            Ac::Min => adiar(move || unsafe { let _ = ShowWindow(j.h(), SW_MINIMIZE); }),
            Ac::Trilho(_) => {}
        }
    }
    fn ouvir(&mut self, t: VIRTUAL_KEY) {
        let Some(c) = self.ouvindo else { return };
        // Ainda montando o atalho.
        if matches!(t, VK_CONTROL | VK_SHIFT | VK_MENU | VK_LWIN | VK_RWIN | VK_LCONTROL | VK_RCONTROL | VK_LSHIFT | VK_RSHIFT | VK_LMENU | VK_RMENU) || t.0 == 0 { return; }
        let (ctrl, shift, alt_) = teclas();
        let mods = alt_ as u32 | (ctrl as u32) << 1 | (shift as u32) << 2 | ((apertada(VK_LWIN) || apertada(VK_RWIN)) as u32) << 3;
        if mods == 0 && t == VK_ESCAPE { return self.parar_de_ouvir(); }
        let a = if mods == 0 && t == VK_BACK { Atalho::default() } else { Atalho { mods, tecla: t.0 as u32 } };
        match atalhos::trocar(c, a) { Ok(()) => { self.recado = None; self.parar_de_ouvir(); } Err(e) => self.recado = Some((c, e)) }
    }
    fn controle(&self, d: &Tela, t: &Tema, c: C, dir: f32, meio: f32, livre: f32, v: &mut Vec<(Area, Ac, &'static str)>) {
        let s = self.bot.sobre;
        let botao = |v: &mut Vec<(Area, Ac, &'static str)>, n: &str, a: Ac, aviso: bool| { let l = d.medida(n, 12.5, false).ceil() + 26.0; let q = area(dir - l, meio - 14.0, l, 28.0); d.cheio(q, 8.0, if s == Some(a) { t.aberto } else { t.sobre }); d.texto(n, q, 12.5, false, Lado::Meio, if aviso { t.alerta } else { t.texto }); v.push((q, a, "")); l };
        match c {
            Chave(c) => { let q = area(dir - 38.0, meio - 11.0, 38.0, 22.0); chave(d, t, q, sim(c)); v.push((q.folga(4.0), Ac::Chave(c), "")); }
            C::Inicio => { let q = area(dir - 38.0, meio - 11.0, 38.0, 22.0); chave(d, t, q, self.inicio); v.push((q.folga(4.0), Ac::Inicio, "")); }
            Escolha(c, e) => { let n: Vec<&str> = e.iter().map(|e| e.0).collect(); let em = if let Some(Ac::Escolha(k, i)) = s { (k == c).then_some(i) } else { None }; for (i, a) in segmentos(d, t, dir, meio, &n, e.iter().position(|e| e.1.vale(c)), em).into_iter().enumerate() { v.push((a, Ac::Escolha(c, i), "")); } }
            Trilho(c, de, ate, _, f) => { let x = num(c); d.texto(&f(x), area(dir - 52.0, meio - 14.0, 52.0, 28.0), 12.0, false, Lado::Dir, t.fraco); let q = area(dir - 58.0 - 186.0, meio - 12.0, 186.0, 24.0); trilho(d, t, q, ((x - de) / (ate - de)).clamp(0.0, 1.0) as f32); v.push((q, Ac::Trilho(c), "")); }
            C::Botao(n, a) => { botao(v, n, a, false); }
            C::Pasta => { let l = botao(v, "Trocar…", Ac::Pasta, false); d.texto(&galeria::pasta(), area(dir - l - 12.0 - livre.min(250.0), meio - 14.0, livre.min(250.0), 28.0), 12.0, false, Lado::Dir, t.fraco); }
            Cores => { let a = txt("Accent"); for (n, (c, nome)) in CORES.iter().enumerate() { let q = area(dir - (CORES.len() - n) as f32 * 30.0, meio - 12.0, 24.0, 24.0); if *c == a { elipse(d, q, None, Some((t.destaque, 2.0))); } elipse(d, q.folga(-4.0), Some(tinta(ajustes::cor(c))), Some((t.trilho, 1.0))); v.push((q, Ac::Cor(n), nome)); } }
            Tecla(c) => { let recado = self.recado.as_ref().filter(|r| r.0 == c); let mau = atalhos::recusado(c); let n = if let Some(r) = recado { r.1.clone() } else if self.ouvindo == Some(c) { "Aperte o atalho…".into() } else { format!("{}{}", if mau { "⚠ " } else { "" }, atalhos::de(c).nome()) }; botao(v, &n, Ac::Tecla(c), mau || recado.is_some()); if mau { if let Some(u) = v.last_mut() { u.2 = "Outro programa já usa este atalho"; } } }
            C::Recorte => { botao(v, if self.recorte { "MacSnap ✓" } else { "Escolher…" }, Ac::Recorte, false); }
        }
    }
}
fn escolhas(aba: usize, c: &str) -> Option<&'static [(&'static str, V)]> { pagina(aba).into_iter().find_map(|p| if let Parte::Grupo(g) = p { g.into_iter().find_map(|l| if let Escolha(k, e) = l.2 { (k == c).then_some(e) } else { None }) } else { None }) }
fn escolher_pasta(j: Jan) -> Option<String> {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::{FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH};
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let _ = d.SetOptions(d.GetOptions().ok()? | FOS_PICKFOLDERS);
        let _ = d.SetTitle(windows::core::w!("Onde guardar as capturas"));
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
        let t = ajustes::tema();
        let mut v = vec![];
        d.cheio(area(0.0, 0.0, w, h), 0.0, t.fundo);
        let (x, dir) = (LADO + 24.0, w - 22.0);
        let topo = 58.0;
        let mut y = topo - self.rolou;
        d.cortar(area(LADO, topo - 4.0, w - LADO, h - topo + 4.0), || {
            for p in pagina(self.aba) {
                match p {
                    Parte::Titulo(s) => { d.texto(s, area(x + 15.0, y, 400.0, 18.0), 12.0, true, Lado::Esq, t.fraco); y += 24.0; }
                    Parte::Nota(s) => { y -= 8.0; for l in linhas(d, s, dir - x - 30.0, 12.0) { d.texto(&l, area(x + 15.0, y, dir - x - 26.0, 16.0), 12.0, false, Lado::Esq, t.fraco); y += 16.0; } y += 16.0; }
                    Parte::Botao(s, a) => { let l = d.medida(s, 12.5, false).ceil() + 28.0; let q = area(x, y, l, 30.0); d.cheio(q, 8.0, if self.bot.sobre == Some(a) { t.aberto } else { t.sobre }); d.texto(s, q, 12.5, false, Lado::Meio, t.texto); v.push((q, a, "")); y += 46.0; }
                    Parte::Grupo(g) => {
                        let a = area(x, y, dir - x, g.len() as f32 * LINHA + 4.0);
                        d.cartao(a, &t);
                        for (n, (i, s, c)) in g.into_iter().enumerate() {
                            let ly = a.y + 2.0 + n as f32 * LINHA;
                            if n > 0 { d.linha(a.x + 46.0, ly, a.w - 60.0, t.sobre); }
                            d.colorido(i, area(a.x + 14.0, ly + 9.0, 20.0, 20.0));
                            let l = d.medida(s, 13.0, false).ceil() + 4.0;
                            d.texto(s, area(a.x + 46.0, ly, l, LINHA), 13.0, false, Lado::Esq, t.texto);
                            self.controle(d, &t, c, a.x + a.w - 14.0, ly + LINHA / 2.0, a.w - 46.0 - l - 120.0, &mut v);
                        }
                        y += a.h + 16.0;
                    }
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
        d.texto("MacSnap", area(18.0, 10.0, 140.0, 30.0), 13.0, true, Lado::Esq, t.fraco);
        for (n, (s, i)) in ABAS.into_iter().enumerate() {
            let q = area(8.0, 46.0 + n as f32 * 38.0, LADO - 17.0, 36.0);
            if n == self.aba { d.cheio(q, 9.0, t.aberto); } else if self.bot.sobre == Some(Ac::Aba(n)) { d.cheio(q, 9.0, t.cartao); }
            d.colorido(i, area(q.x + 10.0, q.y + 8.0, 20.0, 20.0));
            d.texto(s, area(q.x + 40.0, q.y, 120.0, 36.0), 13.0, false, Lado::Esq, t.texto);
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
            E::Move(x, y) => if self.puxa.is_some() { self.arrastar(j, x); } else if !self.bot.mover(x, y) { return true; },
            E::Saiu => if !self.bot.sair() { return true; },
            E::Desce(x, y, _) => { if self.ouvindo.is_some() { self.parar_de_ouvir(); self.recado = None; } if let Some(Ac::Trilho(c)) = self.bot.descer(x, y) { self.puxa = self.bot.onde(Ac::Trilho(c)).map(|a| (c, a)); self.bot.preso = None; self.arrastar(j, x); } }
            E::Sobe(x, y) => if self.puxa.take().is_some() { guardar(); } else if let Some(a) = self.bot.subir(x, y) { self.fazer(j, a); },
            E::Roda(n, x, y) => { self.rolou = (self.rolou - n * 60.0).clamp(0.0, self.sobra); self.bot.mover(x, y); }
            E::Tecla(t) if self.ouvindo.is_some() => self.ouvir(t),
            E::Solta(VK_SNAPSHOT) if self.ouvindo.is_some() => self.ouvir(VK_SNAPSHOT),
            E::Tecla(VK_ESCAPE) => j.fechar(),
            // A escolha do Win+Shift+S e feita fora daqui: confere na volta.
            E::Foco(true) => { self.recorte = atalhos::recorte_nosso(); self.inicio = crate::casa::ligado("snap"); }
            E::Foco(false) => self.parar_de_ouvir(),
            E::Tempo(IR) => (self.aba, self.rolou) = (ABA.get(), 0.0),
            E::Tempo(PASTA_NOVA) | E::Medida | E::Tema => {}
            E::Cru(WM_DESTROY, ..) => { self.parar_de_ouvir(); guardar(); }
            _ => return false,
        }
        j.redesenhar();
        true
    }
    fn zona(&self, x: f32, y: f32) -> Zona { if self.puxa.is_none() && y < 44.0 && self.bot.em(x, y).is_none() { Zona::Titulo } else { Zona::Dentro } }
    fn cursor(&self) -> PCWSTR { if self.bot.sobre.is_some() { IDC_HAND } else { IDC_ARROW } }
    fn dica(&self) -> Option<(String, Area)> { self.bot.dica() }
}
pub fn fotos(destino: &str, k: f32) -> windows::core::Result<()> { for (n, _) in ABAS.iter().enumerate() { foto(&format!("{destino}\\ajustes-{n}.bmp"), &mut Opcoes::nova(n), LARGO, ALTO, k, 0xFF000000)?; } Ok(()) }

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn toda_escolha_tem_uma_valendo() {
        // Com os ajustes de fabrica, nenhuma fileira pode aparecer sem nada escolhido.
        for a in 0..ABAS.len() { for p in pagina(a) { if let Parte::Grupo(g) = p { for (_, nome, c) in g { if let Escolha(k, e) = c { if !["Seconds"].contains(&k) { assert!(e.iter().any(|e| e.1.vale(k)), "{nome}"); } } if let Trilho(k, de, ate, ..) = c { assert!((de..=ate).contains(&num(k)), "{nome}"); } } } } }
    }
}
