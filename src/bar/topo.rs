//! A barra do topo: o menu do Windows, o programa em uso, a ilha com a musica, os icones da bandeja, o estado do computador e o relogio.
//! As medidas valem para o tamanho normal; a fileira inteira acompanha o ajuste de tamanho.
use crate::idioma::{tr, trf};
use super::bandeja::{self, Aviso, Estante, Sinal};
use super::estado::{self, Estado, Musica, Rede, Toque};
use super::icones::{self, Icone};
use super::painel::{self, Qual};
use super::estado::{Cor, Nota};
use super::microfone::Quem;
use super::{CASA, ajustes, desenhos, encaixe, faixa, programas, timer, vidro};
use crate::files::alheias::{self, classe};
use crate::janela::Fazer;
use crate::json::J;
use crate::menu::{Item, item, limpar, risco};
use crate::snap::peca::{self, E, Jan, Molde, Peca, menu};
use crate::snap::tomada::{Monitor, alt, mouse};
use crate::tela::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

/// O que ha na barra. O sinal e a posicao dele na lista da bandeja.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Q { Janelas, App, Editar, Ir, Janela, Recolhe, Sinal(usize), Bateria, Som, Dentes, Rede, Busca, Central, Relogio, /** Ha versao nova. */ Versao, Ilha, Toca(Toque), Pausa, Cancela }

// ---- Medidas ----

#[derive(Clone, Copy, Debug)]
struct Medidas { alto: f32, tam: f32, espaco: f32, pontas: f32 }
impl Medidas {
    fn ler() -> Medidas { let n = ajustes::num; Medidas { alto: n("BarHeight"), tam: n("BarScale").min(n("BarHeight") / 24.0), espaco: n("BarSpacing"), pontas: n("BarEnds") } }
}
const FIGURA: f32 = 16.0; const SETA: f32 = 10.0;
const ILHA_ICONE: f32 = 34.0; const ILHA_BOTOES: f32 = 88.0; const ILHA_BARRAS: f32 = 33.0; const LETRA: f32 = 7.0; const VAO: f32 = 12.0;
/// A bandeja termina em `fim` e cresce para a esquerda: os que recolhem, a seta e os que ficam. Da esquerda para a direita, com o centro e a largura.
fn celulas(fim: f32, espaco: f32, antes: &[usize], depois: &[usize]) -> Vec<(Option<usize>, f32, f32)> {
    let mut x = fim;
    let mut v: Vec<_> = antes.iter().map(|i| Some(*i)).chain([None]).chain(depois.iter().map(|i| Some(*i))).rev().map(|c| { let w = if c.is_some() { FIGURA + espaco * 1.4 } else { SETA + espaco * 2.0 }; x -= w; (c, x + w / 2.0, w) }).collect();
    v.reverse();
    v
}
/// Para que lado o icone arrastado passa: verdadeiro e para a direita.
fn passa(v: &[(Option<usize>, f32, f32)], quem: usize, centro: f32) -> Option<(Option<usize>, bool)> {
    let i = v.iter().position(|c| c.0 == Some(quem))?;
    if let Some(d) = v.get(i + 1).filter(|d| centro > d.1) { return Some((d.0, true)); }
    i.checked_sub(1).map(|e| v[e]).filter(|e| centro < e.1).map(|e| (e.0, false))
}
/// A largura do nome da musica, com `livre` para a ilha inteira. Nada se nem os botoes cabem.
fn cabe(livre: f32, letras: f32) -> Option<f32> { let r = livre - ILHA_ICONE - ILHA_BOTOES; (r >= 0.0).then(|| (letras * LETRA).min(r)) }

// ---- O relogio ----

const DIAS: [&str; 7] = ["dom", "seg", "ter", "qua", "qui", "sex", "sáb"];
const MESES: [&str; 12] = ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"];
fn relogio(t: &SYSTEMTIME, data: &str, segundos: bool, doze: bool) -> String {
    let d = match data { "None" => String::new(), "Short" => trf("{1}/{0}", &[&format!("{:02}", t.wMonth), &format!("{:02}", t.wDay)]) + "  ", _ => trf("{0} {1} de {2}", &[tr(DIAS[t.wDayOfWeek as usize % 7]), &t.wDay.to_string(), tr(MESES[(t.wMonth as usize).clamp(1, 12) - 1])]) + "  " };
    let s = if segundos { format!(":{:02}", t.wSecond) } else { String::new() };
    if doze { format!("{d}{}:{:02}{s} {}", (t.wHour + 11) % 12 + 1, t.wMinute, if t.wHour < 12 { "AM" } else { "PM" }) } else { format!("{d}{:02}:{:02}{s}", t.wHour, t.wMinute) }
}
fn hora() -> String { relogio(&unsafe { GetLocalTime() }, &ajustes::txt("BarDate"), ajustes::sim("ShowSeconds"), ajustes::sim("Clock12")) }

// ---- O desenho ----

/// Tudo o que o desenho consulta, sem nenhuma janela por perto: serve tambem para as fotos.
struct Cena { m: Medidas, e: Estado, nome: String, hora: String, sinais: Vec<Sinal>, estante: Estante, fonte: Option<Arc<Icone>>, /** Os botoes da ilha: 0 guardados, 1 a vista. */ abre: f32, barras: [f32; 4], /** Onde estao as barrinhas, quando da para mexer so nelas. */ so_barras: Option<Area>,
    aberto: Option<Q>, /** O icone sendo arrastado e onde esta o centro dele. */ leva: Option<(usize, f32)>, /** Quanto cada icone ainda esta fora do lugar. */ fora: HashMap<String, f32>,
    /** O lugar de cada coisa, na medida da fileira. */ v: Vec<(Area, Q)>, fim_bandeja: f32, /** O lado esquerdo e a faixa de menus do programa. */ junta: bool,
    aviso: Option<Nota>, mic: Option<Quem>, /** Qual rosto a ilha mostra, e quanto dele ja surgiu. */ rosto: Rosto, surge: f32 }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Rosto { Nenhum, Musica, Parada, Aviso }
impl Cena {
    fn nova() -> Cena {
        let estante = Estante { ordem: ajustes::lista("TrayOrder"), ficam: ajustes::lista("TrayKept") };
        Cena { m: Medidas::ler(), e: Estado::default(), nome: "MacFiles".into(), hora: hora(), sinais: vec![], estante, fonte: None, abre: 0.0, barras: [3.0; 4], so_barras: None, aberto: None, leva: None, fora: HashMap::new(), v: vec![], fim_bandeja: 0.0, junta: false, aviso: None, mic: None, rosto: Rosto::Nenhum, surge: 1.0 }
    }
    fn onde(&self, q: Q) -> Option<Area> { self.v.iter().find(|x| x.1 == q).map(|x| x.0) }
    fn em(&self, x: f32, y: f32) -> Option<Q> { self.v.iter().rev().find(|c| c.0.tem(x, y)).map(|c| c.1) }
    /// Os que aparecem antes da seta e depois dela. Recolhida, abre para receber o icone arrastado.
    fn fileiras(&self) -> (Vec<usize>, Vec<usize>) { if !ajustes::sim("ShowTray") { return (vec![], vec![]); } let (a, b) = self.estante.arrumar(&self.sinais); (if ajustes::sim("TrayExpanded") || self.leva.is_some() { a } else { vec![] }, b) }
    fn pintar(&mut self, d: &Tela, largura: f32) {
        let (t, m, claro) = (ajustes::tema(), self.m, ajustes::claro());
        let fundo = ajustes::cor("BarColor").unwrap_or(if claro { 0xFFF6F6F6 } else { 0xFF1E1E20 });
        // Com 0 o clique atravessaria a barra.
        // Junta e escura, ela fica sem fundo: so os icones sobre a faixa do programa, e o vazio deixa o clique passar.
        let nua = self.junta && !claro;
        if !nua && !vidro::fundo(d, area(0.0, 0.0, largura, m.alto), 0.0, vidro::Papel::Barra) { d.cheio(area(0.0, 0.0, largura, m.alto), 0.0, ajustes::com_forca(fundo, ajustes::num("BarOpacity").max(1.0 / 255.0))); }
        if ajustes::sim("BarLine") && !self.junta { d.linha(0.0, m.alto - 1.0, largura, t.borda); }
        let cor = ajustes::cor("BarInk").filter(|_| !self.junta);
        let tinta_ = cor.map_or(t.texto, tinta);
        let fraca = cor.map_or(tinta(if claro { 0x901D1D1F } else { 0xA0FFFFFF }), |c| ajustes::com_forca(c, 0.6));
        let botao = match cor { Some(c) if (c >> 16 & 255) * 3 + (c >> 8 & 255) * 6 + (c & 255) > 1280 => tinta(0xFF000000), Some(_) => tinta(0xFFFFFFFF), None => tinta(if claro { 0xFFF6F6F6 } else { 0xFF1E1E20 }) };
        let (w, h, p) = (largura / m.tam, m.alto / m.tam, m.espaco);
        d.em(0.0, 0.0, m.tam, || self.fileira(d, w, h, p, (tinta_, fraca, botao), claro));
    }
    fn fileira(&mut self, d: &Tela, w: f32, h: f32, p: f32, (texto, fraca, botao): (Tinta, Tinta, Tinta), claro: bool) {
        let sim = ajustes::sim;
        let realce = tinta(if claro { 0x22000000 } else { 0x38FFFFFF });
        let meio = h / 2.0;
        let aberto = self.aberto;
        let mut lugares: Vec<(Area, Q)> = vec![];
        // Poe um botao e devolve onde comeca o que vai dentro dele.
        let mut caixa = |x: f32, largura: f32, q: Q| { let a = area(x, 0.0, largura + p * 2.0, h); if aberto == Some(q) { d.cheio(area(x, 3.0, a.w, h - 6.0), 7.0, realce); } lugares.push((a, q)); x + p };
        let mut sinais: Vec<(Area, Q)> = vec![];
        let glifo = |s: &str, x: f32, larg: f32, tam: f32, c: Tinta| d.simbolo(s, area(x, 0.0, larg, h), tam, c);

        // Da esquerda para a direita.
        let mut x = self.m.pontas / self.m.tam;
        if sim("BarSystem") && !self.junta {
            let i = caixa(x, 13.0, Q::Janelas); let l = 13.0 / 15.0;
            for (a, b) in [(0.0, 0.0), (8.0, 0.0), (0.0, 8.0), (8.0, 8.0)] { d.cheio(area(i + a * l, meio - 6.5 + b * l, 7.0 * l, 7.0 * l), 0.0, texto); }
            x += 13.0 + p * 2.0;
        }
        if sim("BarAppName") && !self.junta { let l = d.medida(&self.nome, 13.0, true).ceil().min(260.0); let i = caixa(x, l, Q::App); d.texto(&self.nome, area(i, 0.0, l + 1.0, h), 13.0, true, Lado::Esq, texto); x += l + p * 2.0; }
        for (liga, nome, q) in [("BarEditMenu", tr("Editar"), Q::Editar), ("BarGoMenu", tr("Ir"), Q::Ir), ("BarWindowMenu", tr("Janela"), Q::Janela)] {
            if sim(liga) && !self.junta { let l = d.medida(nome, 13.0, false).ceil(); let i = caixa(x, l, q); d.texto(nome, area(i, 0.0, l + 1.0, h), 13.0, false, Lado::Esq, texto); x += l + p * 2.0; }
        }
        let esquerda = x;

        // Da direita para a esquerda.
        let mut x = w - self.m.pontas / self.m.tam;
        // Numeros nao podem fazer a barra andar a cada segundo: a largura e a do texto com zeros.
        let zeros: String = self.hora.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect();
        let l = d.medida(&zeros, 13.0, false).ceil();
        x -= l + p * 2.0; let i = caixa(x, l, Q::Relogio); d.texto(&self.hora, area(i, 0.0, l + 1.0, h), 13.0, false, Lado::Dir, texto);
        if sim("ShowControlCenter") {
            x -= 16.0 + p * 2.0; let (i, y) = (caixa(x, 16.0, Q::Central), meio - 7.0);
            d.contorno(area(i + 0.6, y + 0.6, 14.8, 4.8), 2.4, texto, 1.2); d.bola(i + 13.0, y + 3.0, 3.0, texto);
            d.cheio(area(i, y + 8.0, 16.0, 6.0), 3.0, texto); d.bola(i + 3.0, y + 11.0, 2.0, botao);
        }
        if sim("ShowSearch") { x -= 15.0 + p * 2.0; let i = caixa(x, 15.0, Q::Busca); glifo("\u{E721}", i, 15.0, 15.0, texto); }
        if sim("BarNetwork") {
            x -= 15.0 + p * 2.0; let i = caixa(x, 15.0, Q::Rede);
            let (s, c) = match self.e.rede { Rede::Cabo => ("\u{E839}", texto), Rede::Nada => ("\u{E701}", Tinta { a: texto.a * 0.35, ..texto }), Rede::SemFio(1) => ("\u{E872}", texto), Rede::SemFio(2) => ("\u{E873}", texto), Rede::SemFio(3) => ("\u{E874}", texto), _ => ("\u{E701}", texto) };
            glifo(s, i, 15.0, 15.0, c);
        }
        if sim("ShowBluetooth") { x -= 14.0 + p * 2.0; let i = caixa(x, 14.0, Q::Dentes); glifo("\u{E702}", i, 14.0, 14.0, texto); }
        if let Some((v, mudo)) = self.e.som.filter(|_| sim("BarVolume")) {
            x -= 17.0 + p * 2.0; let i = caixa(x, 17.0, Q::Som);
            glifo(do_som(v, mudo), i, 17.0, 15.0, texto);
        }
        if let Some((q, tomada)) = self.e.bateria.filter(|_| sim("BarBattery")) {
            let n = format!("{q}%"); let tn = d.medida(&n, 12.0, false).ceil(); let raio = if tomada { 13.0 } else { 0.0 };
            let l = tn + 5.0 + raio + 24.0 + 2.5;
            x -= l + p * 2.0; let mut i = caixa(x, l, Q::Bateria);
            d.texto(&n, area(i, 0.0, tn + 1.0, h), 12.0, false, Lado::Esq, texto); i += tn + 5.0;
            if tomada { glifo("\u{E945}", i, 10.0, 10.0, texto); i += raio; }
            d.contorno(area(i + 0.5, meio - 5.5, 23.0, 11.0), 3.0, fraca, 1.0);
            d.cheio(area(i + 2.5, meio - 3.5, 19.0 * q as f32 / 100.0, 7.0), 2.0, if q <= 20 && !tomada { tinta(0xFFFF4500) } else { texto });
            d.cheio(area(i + 25.0, meio - 2.0, 1.5, 4.0), 0.5, fraca);
        }
        if let Some(s) = crate::atualizar::na_barra() {
            let l = d.medida(s, 12.0, true).ceil() + 16.0;
            x -= l + p * 2.0; let i = caixa(x, l, Q::Versao);
            d.cheio(area(i, meio - 9.0, l, 18.0), 9.0, tinta(0xFF0A84FF)); d.texto(s, area(i, 0.0, l, h), 12.0, true, Lado::Meio, tinta(0xFFFFFFFF));
        }
        if sim("ShowTray") {
            self.fim_bandeja = x;
            let (a, b) = self.fileiras();
            for (q, centro, l) in celulas(x, p, &a, &b) {
                x = x.min(centro - l / 2.0);
                let Some(n) = q else { let i = caixa(centro - l / 2.0, SETA, Q::Recolhe); glifo(if sim("TrayExpanded") { "\u{E76C}" } else { "\u{E76B}" }, i, SETA, 10.0, texto); continue };
                sinais.push((area(centro - l / 2.0, 0.0, l, h), Q::Sinal(n)));
                let s = &self.sinais[n];
                // O lugar do arrastado fica vazio.
                if self.leva.is_some_and(|l| l.0 == n) { continue; }
                let c = centro + self.fora.get(&s.chave).copied().unwrap_or(0.0);
                if let Some(f) = &s.figura { icones::por(d, f, area(c - 8.0, meio - 8.0, FIGURA, FIGURA), 1.0); }
            }
        }
        lugares.extend(sinais);
        self.v = lugares;
        self.ilha(d, w, h, esquerda + VAO, x - VAO, claro);
        if let Some((n, c)) = self.leva { if let Some(f) = self.sinais.get(n).and_then(|s| s.figura.as_ref()) { icones::por(d, f, area(c - 9.0, meio - 9.0, 18.0, 18.0), 1.0); } }
    }
    /// Um aviso cobre o resto por instantes; sem musica, o timer ou o microfone fica no lugar dela.
    fn qual(&self) -> Rosto { if self.aviso.is_some() { Rosto::Aviso } else if self.e.musica.is_some() && ajustes::sim("BarMedia") { Rosto::Musica } else if timer::agora().is_some() || self.mic.is_some() { Rosto::Parada } else { Rosto::Nenhum } }
    /// Sempre no meio da tela. Quando falta espaco, o nome perde letras; sem lugar nem para os botoes, ela some.
    fn ilha(&mut self, d: &Tela, w: f32, h: f32, de: f32, ate: f32, claro: bool) {
        let rosto = self.qual();
        self.so_barras = None;
        if rosto == Rosto::Nenhum { return; }
        let centro = w / 2.0;
        let Some(nome) = cabe(2.0 * (centro - de).min(ate - centro), ajustes::num("MediaChars")) else { return };
        let nome = if ajustes::sim("ShowMediaTitle") { nome } else { 0.0 };
        let (l, a) = (ILHA_ICONE + nome + ILHA_BOTOES, (h - 4.0).max(20.0));
        let c = area(centro - l / 2.0, (h - a) / 2.0, l, a);
        // Fundo proprio: nao usa a cor escolhida para a barra.
        d.cheio(c, a / 2.0, da_ilha(claro));
        self.v.push((c, Q::Ilha));
        d.cortar(c, || match rosto { Rosto::Musica => self.musica(d, c, h, nome, claro), Rosto::Parada => self.parada(d, c, h, claro), _ => if let Some(n) = &self.aviso { rosto_de(d, c, h, self.surge, claro, (n.simbolo, None, cor(n.cor, claro)), &n.texto, (&n.lado, 1.0), n.nivel); } });
    }
    fn musica(&mut self, d: &Tela, c: Area, h: f32, nome: f32, claro: bool) {
        let Some(m) = self.e.musica.clone() else { return };
        let (l, a, f) = (c.w, c.h, self.surge);
        let texto = cor(Cor::Texto, claro);
        let texto = Tinta { a: texto.a * f, ..texto };
        let i = (a - 6.0).min(18.0);
        let onde = area(c.x + 7.0 + (18.0 - i) / 2.0, h / 2.0 - i / 2.0, i, i);
        match &self.fonte { Some(q) => icones::por(d, q, onde, f), None => d.simbolo("\u{E8D6}", onde, 13.0, texto) }
        let conta = timer::agora();
        let tempo = conta.map(|c| (timer::escrito(c.falta()), c.pausado()));
        // Em algarismos iguais, para nada andar a cada segundo.
        let lt = tempo.as_ref().map_or(0.0, |t| d.medida(&t.0.chars().map(|c| if c == ':' { c } else { '0' }).collect::<String>(), 11.5, true).ceil() + 7.0);
        let extra = lt + if self.mic.is_some() { 13.0 } else { 0.0 };
        // Em repouso o nome usa o lugar dos botoes.
        let abre = if nome < 30.0 { 1.0 } else { self.abre };
        let canto = ILHA_BARRAS + extra + (ILHA_BOTOES - ILHA_BARRAS - extra) * abre;
        if nome >= 30.0 { d.texto(&m.titulo, area(c.x + 32.0, 0.0, l - 32.0 - canto, h), 12.0, true, Lado::Esq, texto); }
        let forca = |f: f32| Tinta { a: texto.a * f, ..texto };
        if abre == 0.0 && f >= 1.0 { self.so_barras = Some(area(c.x + l - 26.0, h / 2.0 - 6.0, 16.0, 12.0)); }
        if abre < 1.0 {
            self.barrinhas(d, c.x + l - 25.0, h, forca(1.0 - abre));
            let q = cor(Cor::Laranja, claro); let q = |f: f32| Tinta { a: texto.a * (1.0 - abre) * f, ..q };
            if let Some((t, p)) = &tempo { d.texto(t, area(c.x + l - 25.0 - lt, 0.0, lt - 6.0, h), 11.5, true, Lado::Dir, q(if *p { 0.5 } else { 1.0 })); }
            if self.mic.is_some() { d.bola(c.x + l - 25.0 - lt - 10.0, h / 2.0, 3.0, q(1.0)); }
        }
        if abre > 0.0 { for (n, (s, q)) in [("\u{E892}", Toque::Volta), (if m.toca { "\u{E769}" } else { "\u{E768}" }, Toque::Pausa), ("\u{E893}", Toque::Avanca)].into_iter().enumerate() {
            let b = area(c.x + l - 86.0 + n as f32 * 28.0, c.y, 28.0, a);
            d.simbolo(s, b, 12.0, forca(abre));
            if abre >= 0.5 { self.v.push((b, Q::Toca(q))); }
        } }
    }
    fn barrinhas(&self, d: &Tela, x: f32, h: f32, t: Tinta) { for (n, b) in self.barras.iter().enumerate() { d.cheio(area(x + n as f32 * 4.0, h / 2.0 - b / 2.0, 2.0, *b), 1.0, t); } }
    /// Dez vezes por segundo com musica: so as barrinhas, por cima do fundo liso da ilha.
    fn mexer_barras(&self, d: &Tela) {
        let (Some(a), claro) = (self.so_barras, ajustes::claro()) else { return };
        d.em(0.0, 0.0, self.m.tam, || { d.cheio(a.folga(2.0), 0.0, da_ilha(claro)); self.barrinhas(d, a.x + 1.0, self.m.alto / self.m.tam, cor(Cor::Texto, claro)); });
    }
    /// O timer ou, sem ele, quem usa o microfone.
    fn parada(&mut self, d: &Tela, c: Area, h: f32, claro: bool) {
        let laranja = cor(Cor::Laranja, claro);
        let Some(t) = timer::agora() else {
            if let Some(m) = &self.mic { rosto_de(d, c, h, self.surge, claro, ("\u{E720}", m.icone.as_deref(), laranja), &m.nome, ("\u{E720}", 1.0), None); }
            return;
        };
        // Na ilha estreita so cabe o tempo.
        let lado = if c.w < 160.0 { "" } else if t.pausado() { tr("Pausado") } else { t.nome() };
        rosto_de(d, c, h, self.surge, claro, ("\u{E916}", None, laranja), &timer::escrito(t.falta()), (lado, 1.0 - self.abre), None);
        if self.abre > 0.0 { let x = cor(Cor::Texto, claro); for (n, (s, q)) in [(if t.pausado() { "\u{E768}" } else { "\u{E769}" }, Q::Pausa), ("\u{E711}", Q::Cancela)].into_iter().enumerate() {
            let b = area(c.x + c.w - 58.0 + n as f32 * 26.0, c.y, 26.0, c.h);
            d.simbolo(s, b, 12.0 - n as f32, Tinta { a: x.a * self.abre, ..x });
            if self.abre >= 0.5 { self.v.push((b, q)); }
        } }
    }
}
fn da_ilha(claro: bool) -> Tinta { tinta(if claro { 0xFFE1E1E6 } else { 0xFF000000 }) }
fn cor(c: Cor, claro: bool) -> Tinta { let (a, b) = match c { Cor::Texto => (0xFFFFFFFF, 0xFF1D1D1F), Cor::Laranja => (0xFFFF9F0A, 0xFFA84800), Cor::Vermelho => (0xFFFF453A, 0xFFC9000F), Cor::Verde => (0xFF30D158, 0xFF1D7A36) }; tinta(if claro { b } else { a }) }
/// Icone a esquerda, texto ou um nivel no meio e algo a direita: um texto apagado ou, quando e um simbolo, na cor do icone.
fn rosto_de(d: &Tela, c: Area, h: f32, f: f32, claro: bool, (simbolo, figura, tom): (&str, Option<&Icone>, Tinta), texto: &str, (lado, fl): (&str, f32), nivel: Option<f32>) {
    let com = |t: Tinta, f: f32| Tinta { a: t.a * f, ..t };
    let i = (c.h - 6.0).min(18.0);
    match figura { Some(q) => icones::por(d, q, area(c.x + 18.0 - i / 2.0, h / 2.0 - i / 2.0, i, i), f), None => d.simbolo(simbolo, area(c.x + 9.0, 0.0, 18.0, h), 13.0, com(tom, f)) }
    let e_simbolo = lado.chars().next().is_some_and(|c| c >= '\u{E000}' && c <= '\u{F8FF}');
    let fim = c.x + c.w - 13.0;
    let l = if lado.is_empty() { 0.0 } else if e_simbolo { 14.0 } else { d.medida(lado, 11.5, false).ceil() + 1.0 };
    if e_simbolo { d.simbolo(lado, area(fim - l, 0.0, l, h), 11.5, com(tom, f * fl)); } else if l > 0.0 { d.texto(lado, area(fim - l, 0.0, l, h), 11.5, false, Lado::Dir, com(tinta(if claro { 0xA61D1D1F } else { 0x99FFFFFF }), f * fl)); }
    let x = c.x + 34.0;
    let r = area(x, h / 2.0 - 2.0, (fim - l - if l > 0.0 { 8.0 } else { 0.0 } - x).max(0.0), 4.0);
    match nivel {
        Some(n) => { d.cheio(r, 2.0, com(tinta(if claro { 0x331D1D1F } else { 0x4DFFFFFF }), f)); if n > 0.0 { d.cheio(Area { w: r.w * n.min(1.0), ..r }, 2.0, com(cor(Cor::Texto, claro), f)); } }
        None => d.texto(texto, area(x, 0.0, r.w, h), 12.0, true, Lado::Esq, com(cor(Cor::Texto, claro), f)),
    }
}
const LONGO: u32 = 8000;
fn tocar() { use windows::Win32::Media::Audio::*; let c = crate::ajustes::largo(&format!("{}\\Media\\Windows Notify Calendar.wav", std::env::var("WINDIR").unwrap_or("C:\\Windows".into()))); unsafe { let _ = PlaySoundW(windows::core::PCWSTR(c.as_ptr()), None, SND_FILENAME | SND_ASYNC); } }
pub fn do_som(v: f32, mudo: bool) -> &'static str { if mudo { "\u{E74F}" } else if v <= 0.005 { "\u{E992}" } else if v < 0.34 { "\u{E993}" } else if v < 0.67 { "\u{E994}" } else { "\u{E995}" } }

// ---- A janela ----

const SEGUNDO: usize = 1; const CHEIA: usize = 2; const TOPO: usize = 3; const QUADRO: usize = 4; const LER: usize = 5; const BATIDA: usize = 6; const RECADO: usize = 7; const PAIRA: usize = 8; const CONTA: usize = 9; const NOTA: usize = 10;
struct Topo { c: Cena, mon: Monitor, mouse: (f32, f32), /** A janela do programa em uso; 0 na area de trabalho. */ ativa: isize, chave: String, /** Os do menu Ir: as pastas da pessoa, as fixadas e as recentes. */ lugares: Vec<Vec<Lugar>>, nomes: HashMap<String, String>,
    /** 0 recolhida, 1 inteira. */ revela: f32, quer: bool, tocou: Option<Instant>, saiu: Option<Instant>, /** A janela da frente e o lugar dela, e ha quantas olhadas nada muda. */ frente: (isize, RECT), olhadas: u32, cheia: bool, reservada: Option<Instant>, avisos: u32, refeita: u32, quando: Instant, mexendo: bool, menu: bool,
    /** Com o botao apertado sobre um icone da bandeja: qual, onde apertou, a distancia ao centro e o clique. */ preso: Option<(String, f32, f32, u32)>, arrasta: bool, sobre_ilha: bool, batida: usize, nivel: f32, medidor: Option<IAudioMeterInformation>, tique: u32,
    /** Desde quando o mouse esta parado na ilha, e desde quando saiu dela e do painel. */ sobre_desde: Option<Instant>, fora_desde: Option<Instant>, /** Fechado por um clique: so volta a abrir depois que o mouse sair. */ dispensada: bool, espiando: bool, /** Recolhida, a barra desce para avisar que o tempo acabou. */ chama: Option<Instant>,
    /** O programa com faixa de menus em uso, e se a barra soltou o lugar por ele. */ app: isize, solta: bool, faixa: Option<RECT>, recusou: bool, refeitos: u32, espera: Option<Instant>, coberta: Option<Instant>, borrada: Option<(bool, bool)> }
type Recado = Box<dyn FnOnce(&mut Topo, Jan)>;
thread_local! { static JANELA: Cell<isize> = const { Cell::new(0) }; static GANCHO: Cell<isize> = const { Cell::new(0) }; static RECADOS: RefCell<Vec<Recado>> = const { RefCell::new(vec![]) }; }
/// De fora da barra: chega nela com o estado livre.
fn com(f: impl FnOnce(&mut Topo, Jan) + 'static) { let j = Jan(JANELA.get()); if j.viva() { RECADOS.with_borrow_mut(|r| r.push(Box::new(f))); j.avisar(RECADO); } }
/// No ensaio nao mexe no lugar das janelas nem na bandeja de quem esta usando o computador.
pub fn de_verdade() -> bool { !crate::ajustes::TESTE.load(std::sync::atomic::Ordering::SeqCst) || std::env::var_os("MACDESK_BARRA").is_some() }

pub fn abrir() -> Option<Jan> {
    let mon = super::dock::principal()?;
    let c = Cena::nova();
    let onde = lugar(&mon, c.m.alto);
    let (avisos, refeita) = unsafe { (RegisterWindowMessageW(w!("MacDesk.BarraDoTopo")), RegisterWindowMessageW(w!("TaskbarCreated"))) };
    let t = Topo { c, mon, mouse: (0.0, 0.0), ativa: 0, chave: programas::explorer(), lugares: vec![], nomes: HashMap::new(), revela: 1.0, quer: true, tocou: None, saiu: None, frente: (0, RECT::default()), olhadas: 0, cheia: false, reservada: None, avisos, refeita, quando: Instant::now(), mexendo: false, menu: false, preso: None, arrasta: false, sobre_ilha: false, batida: 0, nivel: 0.0, medidor: None, tique: 0, sobre_desde: None, fora_desde: None, dispensada: false, espiando: false, chama: None, app: 0, solta: false, faixa: None, recusou: false, refeitos: 0, espera: None, coberta: None, borrada: None };
    let j = peca::abrir(Molde { titulo: "MacBar".into(), onde, k: mon.k, oculta: false, casa: CASA, ..Default::default() }, t).ok()?;
    JANELA.set(j.0);
    GANCHO.set(unsafe { SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(visto), 0, 0, WINEVENT_OUTOFCONTEXT).0 as isize });
    j.tempo(SEGUNDO, 1000); j.tempo(CHEIA, 300);
    com(|t, j| t.ajustar(j));
    j.avisar(LER);
    j.mostrar(false);
    estado::ligar();
    Some(j)
}
pub fn refazer_lugar() { com(|t, j| { t.reservada = None; t.situar(j); }); }
pub fn pedir_lugar(o_que: u32, d: &mut APPBARDATA) {
    if crate::sozinho::so() && !crate::sozinho::ha_explorer() { return crate::sozinho::lugar(o_que, d); }
    bandeja::de_lado(|| unsafe { SHAppBarMessage(o_que, d); }); }
fn lugar(m: &Monitor, alto: f32) -> RECT { RECT { bottom: m.area.top + (alto * m.k).round() as i32, ..m.area } }
unsafe extern "system" fn visto(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) { let j = Jan(JANELA.get()); if j.viva() { j.tempo(LER, 30); } }
/// Os ajustes mudaram.
pub fn redesenhar() { com(|_, j| j.redesenhar()); }
pub fn acertar() { com(|t, j| t.ajustar(j)); }
pub fn chegou(e: Estado) { com(move |t, j| { let troca = t.c.e.musica.as_ref().map(|m| &m.fonte) != e.musica.as_ref().map(|m| &m.fonte); t.c.e = e; if troca { t.buscar_fonte(); } t.bater(j); t.rosto(j); }); }
pub fn chegou_mic(m: Option<Quem>) { MIC.set(m.clone()); com(move |t, j| { t.c.mic = m; t.rosto(j); }); painel::redesenhar(); }
thread_local! { static MIC: RefCell<Option<Quem>> = const { RefCell::new(None) }; }
pub fn mic() -> Option<Quem> { MIC.with_borrow(|m| m.clone()) }
/// O timer comecou, parou ou mudou.
pub fn contar() { com(|t, j| t.contar(j)); painel::redesenhar(); }
/// `pedido`: a pessoa pediu este aviso, entao vale mesmo com os outros desligados.
pub fn avisar(n: Nota, pedido: bool) { com(move |t, j| t.avisar(n, pedido, j)); }
pub fn chegou_som(s: Option<(f32, bool)>) { com(move |t, j| { t.c.e.som = s; j.redesenhar(); }); }
pub fn chegou_musica(m: Option<Musica>) { com(move |t, j| { t.c.e.musica = m; t.bater(j); t.rosto(j); }); }
pub fn chegou_sinal(a: Aviso) { com(move |t, j| { let levado = t.c.leva.map(|l| t.c.sinais[l.0].chave.clone()); if bandeja::aplicar(&mut t.c.sinais, a, bandeja::dono) { t.reaver(levado); j.redesenhar(); } }); }
/// A central de acoes ou os avisos, por um atalho.
pub fn cair(avisos: bool) { com(move |t, j| if avisos { t.painel(Qual::Avisos, Q::Relogio, true, j) } else { t.painel(Qual::Central, Q::Central, true, j) }); }
/// Um balao na bandeja, sem o Explorer para mostra-lo.
pub fn balao(b: bandeja::Balao) { com(move |t, _| { let s = b.dono(&t.c.sinais).cloned(); peca::adiar(move || { let n = bandeja::dono(b.janela); let nome = alheias::programa_inteiro(b.janela).map_or(n, |e| programas::nome(&programas::normal(&e))); super::banner::balao(s, nome, b.titulo, b.texto, b.tipo); }); }); }
pub fn fechou_painel() { com(|t, j| { t.c.aberto = None; t.espiando = false; j.redesenhar(); }); }
/// Bloquear, repouso, reiniciar, desligar e finalizar a sessao, nesta ordem.
pub fn energia(n: usize) { com(move |t, _| t.fazer([Op::Bloquear, Op::Dormir, Op::Desligar("Reiniciar o computador agora?", "/r /t 0"), Op::Desligar("Desligar o computador agora?", "/s /t 0"), Op::Desligar("Finalizar a sessão agora?", "/l")][n])); }
pub fn dispensar() { com(|t, _| t.dispensada = true); }
/// So a quem nao disse o formato do clique; muitos nunca dizem.
pub fn perguntar_aos_incertos() { com(|t, _| for s in t.c.sinais.iter().filter(|s| s.versao == 0) { bandeja::pedir_a(s.janela); }); }

/// De qual programa vem a musica. O Windows da o identificador dele, ou so o nome do arquivo.
pub fn achar_fonte(f: &str) -> Option<String> {
    if f.is_empty() { return None; }
    if !f.to_lowercase().ends_with(".exe") {
        // Navegador com mais de um perfil: "Chrome.UserData.Profile1".
        for c in [Some(f), f.split_once('.').map(|p| p.0)].into_iter().flatten() { if crate::casco::nome_de(&format!("shell:AppsFolder\\{c}")).is_some() { return Some(c.into()); } }
    }
    let nome = f.rsplit('\\').next()?.trim_end_matches(".exe").to_lowercase();
    alheias::de_cima().into_iter().filter_map(alheias::programa_inteiro).find(|e| crate::obra::nome(e).to_lowercase().trim_end_matches(".exe") == nome).map(|e| programas::normal(&e))
}
/// Traz a janela de quem toca: com varias, a que tem o nome da musica, como a guia certa de um navegador. Sem nenhuma, abre o programa.
pub fn abrir_fonte(fonte: String, titulo: String) {
    crate::casco::em_outra_linha(move || {
        let Some(c) = achar_fonte(&fonte) else { return };
        let mut v: Vec<isize> = programas::abertas().into_iter().filter(|n| programas::chave(*n).eq_ignore_ascii_case(&c)).collect();
        v.sort_by_key(|n| (!programas::titulo(*n).to_lowercase().contains(&titulo.to_lowercase()), programas::minimizada(*n)));
        super::entregar(Box::new(move || match v.first() { Some(n) => programas::trazer(*n), None => programas::abrir(&c) }));
    });
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Op { Nada, Abrir(&'static str), Tarefas, Ajustes, DoWindows, /** Abre ou encerra o Explorer. */ Explorer(bool), Dormir, Desligar(&'static str, &'static str), Bloquear, Sair, Nova, Ocultar, Encerrar, Minimizar, Zoom, Fechar, Trazer(isize),
    /** As linhas seguintes, tantas, ficam dentro desta. */ Grupo(usize), Tecla(Edita), Historico, Emojis, Ditado, /** Dos lugares do menu Ir. */ Lugar(usize), Pasta(&'static str), Parte(i32, i32), Solta, OutraTela, /** Leva a janela para esta area. */ Area(usize), NaFrente(bool), Missao, Versao }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Edita { Desfazer, Refazer, Recortar, Copiar, Colar, Tudo }
impl Edita {
    /// Num terminal, Ctrl+C interrompe o que esta rodando: la valem as teclas antigas, e so para copiar e colar.
    fn teclas(self, terminal: bool) -> Option<(VIRTUAL_KEY, VIRTUAL_KEY)> {
        Some(match (self, terminal) {
            (Edita::Copiar, true) => (VK_CONTROL, VK_INSERT), (Edita::Colar, true) => (VK_SHIFT, VK_INSERT), (_, true) => return None,
            (Edita::Desfazer, _) => (VK_CONTROL, VK_Z), (Edita::Refazer, _) => (VK_CONTROL, VK_Y), (Edita::Recortar, _) => (VK_CONTROL, VK_X),
            (Edita::Copiar, _) => (VK_CONTROL, VK_C), (Edita::Colar, _) => (VK_CONTROL, VK_V), (Edita::Tudo, _) => (VK_CONTROL, VK_A),
        })
    }
}
fn terminal(n: isize) -> bool { n != 0 && ["ConsoleWindowClass", "CASCADIA_HOSTING_WINDOW_CLASS", "mintty", "PuTTY"].contains(&classe(n).as_str()) }
/// Um lugar do menu Ir: o desenho, o nome e a pasta.
type Lugar = (&'static str, String, String);
/// As conhecidas, as fixadas no MacFiles e as ultimas abertas. Um disco lento nao prende a barra: passado o prazo, valem as da vez anterior.
fn lugares() -> Vec<Vec<Lugar>> {
    static ULTIMOS: std::sync::Mutex<Vec<Vec<Lugar>>> = std::sync::Mutex::new(vec![]);
    let (manda, r) = std::sync::mpsc::channel();
    crate::casco::em_outra_linha(move || {
        use crate::files::{ajustes, lugares as l};
        let d = |v: Vec<l::Lugar>| -> Vec<Lugar> { v.into_iter().map(|l| (l.icone, l.nome, l.caminho)).collect() };
        let casa = d(l::topo().into_iter().chain(l::galeria()).collect());
        let fixas = d(ajustes::fixados().unwrap_or_default().iter().filter(|c| std::path::Path::new(c).is_dir()).take(8).map(|c| l::da_pasta(c)).collect());
        let v = vec![casa, fixas, d(l::pastas_recentes())];
        *ULTIMOS.lock().unwrap() = v.clone();
        let _ = manda.send(v);
    });
    r.recv_timeout(std::time::Duration::from_millis(250)).unwrap_or_else(|_| ULTIMOS.lock().unwrap().clone())
}
type Linha = (&'static str, String, &'static str, bool, Op);

impl Topo {
    fn w(&self) -> f32 { (self.mon.area.right - self.mon.area.left) as f32 / self.mon.k }
    fn ajustar(&mut self, j: Jan) {
        self.c.m = Medidas::ler();
        self.situar(j);
        if de_verdade() { if ajustes::sim("ShowTray") { bandeja::ligar(); } else { bandeja::desligar(); self.c.sinais.clear(); } }
        if ajustes::sim("HideBar") { j.tempo(TOPO, 40); } else { j.parar(TOPO); self.revelar(true, j); }
        self.c.hora = hora();
        j.redesenhar();
    }
    /// Tira o lugar dela das janelas maximizadas. A que se recolhe nao ocupa nada.
    fn situar(&mut self, j: Jan) {
        if let Some(m) = super::dock::principal() { self.mon = m; }
        j.escala(self.mon.k);
        let mut r = lugar(&self.mon, self.c.m.alto);
        let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: j.h(), uCallbackMessage: self.avisos, uEdge: ABE_TOP, rc: r, ..Default::default() };
        if let Some(f) = self.faixa { let k = self.mon.k; r = RECT { left: f.right + (12.0 * k) as i32, right: r.right - (140.0 * k) as i32, bottom: f.bottom, ..r }; self.c.m.alto = alt(r) as f32 / k; self.c.m.tam = ajustes::num("BarScale").min(self.c.m.alto / 24.0); } else { self.c.m = Medidas::ler(); }
        let quer = de_verdade() && !ajustes::sim("HideBar") && !self.solta;
        if quer {
            if self.reservada.is_none() { pedir_lugar(ABM_NEW, &mut d); }
            pedir_lugar(ABM_QUERYPOS, &mut d);
            d.rc.bottom = d.rc.top + alt(r);
            pedir_lugar(ABM_SETPOS, &mut d);
            r = d.rc;
            self.reservada = Some(Instant::now());
        } else if self.reservada.take().is_some() { pedir_lugar(ABM_REMOVE, &mut d); }
        if r != j.lugar() { j.por(r); }
    }
    fn ler_ativa(&mut self, j: Jan) {
        let n = unsafe { GetForegroundWindow().0 as isize };
        let c = classe(n);
        // Um menu ou painel nosso nao troca o programa em uso.
        if ["Progman", "WorkerW", "MacDesk.Area"].contains(&c.as_str()) { (self.ativa, self.chave) = (0, programas::explorer()); } else if programas::e_programa(n) { (self.ativa, self.chave) = (n, programas::chave_guardada(n)); } else { return; }
        let c = self.chave.clone();
        let nome = self.nomes.entry(c.clone()).or_insert_with(|| programas::nome(&c)).clone();
        self.c.nome = if self.ativa == 0 { tr("Área de Trabalho").into() } else { nome };
        j.redesenhar();
    }
    fn janelas(&self) -> Vec<isize> { programas::abertas().into_iter().filter(|n| programas::chave_guardada(*n).eq_ignore_ascii_case(&self.chave)).collect() }
    fn buscar_fonte(&mut self) {
        self.c.fonte = None;
        let Some(f) = self.c.e.musica.as_ref().map(|m| m.fonte.clone()) else { return };
        let px = (18.0 * self.c.m.tam * self.mon.k * 2.0) as u32;
        crate::casco::em_outra_linha(move || { let i = achar_fonte(&f).and_then(|c| icones::ler(&c, &programas::nome(&c), px.max(32))); super::entregar(Box::new(move || com(move |t, j| if t.c.e.musica.as_ref().is_some_and(|m| m.fonte == f) { t.c.fonte = i; j.redesenhar(); }))); });
    }
    /// O icone levado pela mao pode ter mudado de posicao na lista, ou o programa dele fechou.
    fn reaver(&mut self, levado: Option<String>) { let Some(c) = levado else { return }; match self.c.sinais.iter().position(|s| s.chave == c) { Some(n) => if let Some(l) = &mut self.c.leva { l.0 = n; }, None => { self.c.leva = None; self.preso = None; self.arrasta = false; } } }

    // ---- Movimento ----

    /// A ilha pode ter trocado de rosto: o novo surge aos poucos.
    fn rosto(&mut self, j: Jan) { let r = self.c.qual(); if r != self.c.rosto { self.c.rosto = r; self.c.surge = 0.0; self.andar(j); } j.redesenhar(); }
    fn avisar(&mut self, n: Nota, pedido: bool, j: Jan) {
        // Um painel aberto ja mostra.
        if !pedido && (!ajustes::sim("IslandNotices") || !self.vista() || !self.quer || painel::aberto().is_some() && !self.espiando) { return; }
        j.tempo(NOTA, n.ms); self.c.aviso = Some(n); self.rosto(j);
    }
    fn contar(&mut self, j: Jan) {
        if let Some(t) = timer::acabou() {
            tocar();
            if ajustes::sim("HideBar") && !self.cheia { self.chama = Some(Instant::now()); self.revelar(true, j); }
            self.avisar(Nota { simbolo: "\u{E916}", texto: t.into(), lado: String::new(), nivel: None, cor: Cor::Laranja, ms: LONGO }, true, j);
        }
        match timer::espera() { Some(n) => j.tempo(CONTA, n), None => j.parar(CONTA) }
        painel::redesenhar();
        self.rosto(j);
    }
    fn vista(&self) -> bool { !self.cheia && self.revela > 0.0 }
    fn andar(&mut self, j: Jan) { if !self.mexendo { self.mexendo = true; self.quando = Instant::now(); j.tempo(QUADRO, 10); } }
    fn quadro(&mut self, j: Jan) {
        let dt = self.quando.elapsed().as_secs_f32().min(0.1);
        self.quando = Instant::now();
        let ir = |v: f32, a: f32, passo: f32| if v < a { (v + passo).min(a) } else { (v - passo).max(a) };
        self.c.surge = ir(self.c.surge, 1.0, dt / 0.14);
        let (fim, abre) = (self.quer as u8 as f32, self.sobre_ilha as u8 as f32);
        self.revela = ir(self.revela, fim, dt / 0.18);
        self.borrar(j);
        self.c.abre = ir(self.c.abre, abre, dt / 0.16);
        self.c.fora.retain(|_, v| { *v *= (-dt / 0.05).exp(); v.abs() > 0.3 });
        if self.revela == fim && self.c.abre == abre && self.c.surge == 1.0 && self.c.fora.is_empty() { self.mexendo = false; j.parar(QUADRO); }
        j.redesenhar();
    }
    fn revelar(&mut self, sim: bool, j: Jan) { self.tocou = None; self.saiu = None; if self.quer != sim { self.quer = sim; self.andar(j); } }
    /// Um toque de passagem no topo nao chama a barra; arrastar uma janela para la, tambem nao.
    fn vigiar(&mut self, j: Jan) {
        let (c, m) = (mouse(), self.mon.area);
        let dentro = c.x >= m.left && c.x < m.right && c.y >= m.top;
        if self.quer {
            if dentro && c.y < j.lugar().bottom + 4 || self.menu || self.preso.is_some() || painel::aberto().is_some() || self.chama.is_some_and(|q| q.elapsed().as_millis() < LONGO as u128) { self.saiu = None; } else if self.saiu.get_or_insert_with(Instant::now).elapsed().as_millis() >= 450 { self.revelar(false, j); }
        } else if self.cheia || !dentro || c.y > m.top + 1 || unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } < 0 { self.tocou = None; } else if self.tocou.get_or_insert_with(Instant::now).elapsed().as_millis() >= 150 { self.revelar(true, j); }
    }
    /// O desfoque do Windows cobre a janela inteira: so com a barra inteira a vista.
    fn borrar(&mut self, j: Jan) {
        let q = (ajustes::sim("BarBlur") && !vidro::ligado(vidro::Papel::Barra) && !(self.c.junta && !ajustes::claro()) && self.revela >= 1.0, ajustes::claro());
        if self.borrada.unwrap_or_default() != q { vidro::borrar(j, q.0); }
        self.borrada = Some(q);
    }
    /// Junta ou separa a barra da faixa de menus do programa em uso. Verdadeiro se o lugar reservado mudou.
    fn ver_faixa(&mut self, j: Jan) -> bool {
        let app = if de_verdade() && ajustes::sim("MergeAppMenus") { faixa::em_uso(self.mon.area) } else { 0 };
        if app != self.app { (self.app, self.recusou, self.refeitos, self.espera, self.coberta) = (app, false, 0, None, None); }
        let mut junta = app != 0 && !self.recusou;
        let f = if junta && self.reservada.is_none() { faixa::no_topo(app, self.mon.area) } else { None };
        // Maximizado e com o espaco solto, mas nao subiu: volta ao normal enquanto ele estiver em uso.
        if !junta || self.reservada.is_some() || f.is_some() || !faixa::esta_maximizada(app) { self.espera = None; } else if self.espera.get_or_insert_with(Instant::now).elapsed().as_secs() >= 3 { self.recusou = true; junta = false; }
        if f.is_none() || !faixa::coberta(app) { self.coberta = None; } else if self.coberta.get_or_insert_with(Instant::now).elapsed().as_millis() > 500 && self.refeitos < 2 && faixa::refazer(app) { self.refeitos += 1; self.coberta = None; }
        let (muda, solta) = (f != self.faixa, junta != self.solta);
        (self.faixa, self.c.junta, self.solta) = (f, f.is_some(), junta);
        if muda || solta { self.situar(j); j.redesenhar(); }
        solta
    }
    fn ver_cheia(&mut self, j: Jan) {
        // Olhar todas as janelas custa: com a mesma na frente e no mesmo lugar, basta de vez em quando.
        let n = unsafe { GetForegroundWindow().0 as isize };
        let frente = (n, programas::quadro(n));
        self.olhadas = if frente == self.frente { self.olhadas + 1 } else { 0 };
        self.frente = frente;
        if self.app == 0 && self.olhadas % 4 != 0 { return; }
        // As janelas ainda estao se ajustando: decide na proxima vez.
        if self.ver_faixa(j) { return; }
        self.borrar(j);
        // Ao reservar o lugar, as janelas levam um instante para se acertar.
        if self.reservada.is_some_and(|q| q.elapsed().as_millis() < 1000) { return; }
        let cheia = ajustes::sim("HideInFullscreen") && self.faixa.is_none() && programas::tela_cheia(self.mon.area, &programas::abertas());
        if cheia == self.cheia { return; }
        self.cheia = cheia;
        if cheia { peca::adiar(painel::fechar); }
        unsafe { let _ = ShowWindow(j.h(), if cheia { SW_HIDE } else { SW_SHOWNOACTIVATE }); if !cheia { let _ = SetWindowPos(j.h(), Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE); } }
        self.bater(j);
    }
    /// O painel que cai deste item. O mesmo clique abre e fecha.
    fn painel(&mut self, qual: Qual, q: Q, foco: bool, j: Jan) {
        if painel::aberto() == Some(q) { return peca::adiar(painel::fechar); }
        let Some(a) = self.c.onde(q) else { return };
        let (r, base, m, meio) = (self.na_tela(a, j), j.lugar().bottom, self.mon, q == Q::Ilha);
        self.espiando = !foco; self.fora_desde = None;
        peca::adiar(move || { painel::abrir(qual, q, m, if meio { (r.left + r.right) / 2 } else { r.right }, base, meio, foco); com(move |t, j| { t.c.aberto = painel::aberto(); t.espiando = !foco && t.c.aberto.is_some(); j.redesenhar(); }); });
    }
    /// O da musica abre com o mouse parado na ilha e fecha quando ele sai dos dois. Passar por cima a caminho de outro item nao abre nada.
    fn pairar(&mut self, j: Jan) {
        let c = mouse();
        let na = self.vista() && self.c.onde(Q::Ilha).is_some_and(|a| crate::snap::tomada::tem(self.na_tela(a, j), c.x, c.y));
        if self.espiando && painel::aberto() == Some(Q::Ilha) {
            self.sobre_desde = None;
            if na || painel::segura(c, j.lugar().bottom) { self.fora_desde = None; } else if self.fora_desde.get_or_insert_with(Instant::now).elapsed().as_millis() >= 300 { self.fora_desde = None; peca::adiar(painel::fechar); }
            return;
        }
        if !na { j.parar(PAIRA); (self.sobre_desde, self.fora_desde, self.dispensada) = (None, None, false); return; }
        if self.dispensada || self.menu || self.preso.is_some() || painel::aberto().is_some() || unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } < 0 { self.sobre_desde = None; } else if self.sobre_desde.get_or_insert_with(Instant::now).elapsed().as_millis() >= 250 { self.sobre_desde = None; self.painel(Qual::Musica, Q::Ilha, false, j); }
    }
    /// So ha movimento com musica tocando e a barra a vista.
    fn bater(&mut self, j: Jan) {
        let toca = self.c.e.musica.as_ref().is_some_and(|m| m.toca);
        if !self.vista() || !ajustes::sim("BarMedia") || !toca && self.nivel < 0.02 { j.parar(BATIDA); self.medidor = None; self.nivel = 0.0; self.c.barras = [3.0; 4]; return; }
        j.tempo(BATIDA, 100);
    }
    fn batida(&mut self, j: Jan) {
        const PASSOS: [f32; 8] = [0.35, 0.8, 0.5, 1.0, 0.6, 0.9, 0.4, 0.7];
        if self.medidor.is_none() { self.medidor = unsafe { CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL).and_then(|e| e.GetDefaultAudioEndpoint(eRender, eMultimedia)).and_then(|d| d.Activate(CLSCTX_ALL, None)).ok() }; }
        let toca = self.c.e.musica.as_ref().is_some_and(|m| m.toca);
        let ouve = if !toca { 0.0 } else { self.medidor.as_ref().map_or(0.6, |m| unsafe { m.GetPeakValue() }.map_or(0.0, f32::sqrt)) };
        self.nivel += (ouve - self.nivel) * if ouve > self.nivel { 0.6 } else { 0.2 };
        self.batida += 1;
        let antes = self.c.barras;
        for (i, b) in self.c.barras.iter_mut().enumerate() { *b = (3.0 + 8.0 * PASSOS[(self.batida / 2 + i * 3) % 8] * self.nivel).round(); }
        if self.c.barras != antes { match self.c.so_barras.filter(|_| self.revela >= 1.0) { Some(a) => j.redesenhar_so(self.pedaco(a)), None => j.redesenhar() } }
        if !toca { self.bater(j); }
    }
    /// Em pontos de tela da janela, arredondado para fora.
    fn pedaco(&self, a: Area) -> RECT { let k = self.c.m.tam * self.mon.k; RECT { left: (a.x * k).floor() as i32, top: (a.y * k).floor() as i32, right: ((a.x + a.w) * k).ceil() as i32, bottom: ((a.y + a.h) * k).ceil() as i32 } }
    fn segundo(&mut self, j: Jan) {
        self.tique += 1;
        let h = hora();
        if h != self.c.hora { self.c.hora = h; j.redesenhar(); }
        if super::dock::principal().is_some_and(|m| m.area != self.mon.area || m.k != self.mon.k) { self.situar(j); }
        // A saida de som pode ter trocado: o medidor recomeca de vez em quando.
        if self.tique % 5 == 0 { self.medidor = None; let l = self.c.leva.map(|l| self.c.sinais[l.0].chave.clone()); if bandeja::podar(&mut self.c.sinais) { self.reaver(l); j.redesenhar(); } }
    }

    // ---- A bandeja ----

    /// Onde um lugar da barra esta na tela.
    fn na_tela(&self, a: Area, j: Jan) -> RECT { let (r, k) = (j.lugar(), self.c.m.tam * self.mon.k); RECT { left: r.left + (a.x * k) as i32, top: r.top + (a.y * k) as i32, right: r.left + ((a.x + a.w) * k) as i32, bottom: r.top + ((a.y + a.h) * k) as i32 } }
    fn clicar(&self, n: usize, recados: &[u32], j: Jan) { if let (Some(s), Some(a)) = (self.c.sinais.get(n), self.c.onde(Q::Sinal(n))) { bandeja::clicar(s, self.na_tela(a, j), recados); } }
    fn puxar(&mut self, j: Jan) {
        let x = self.mouse.0;
        let Some((quem, de, pegada, _)) = self.preso.clone() else { return };
        let Some(n) = self.c.sinais.iter().position(|s| s.chave == quem) else { self.preso = None; self.arrasta = false; self.c.leva = None; return };
        if !self.arrasta { if (x - de).abs() < 4.0 { return; } self.arrasta = true; }
        let centro = (x - pegada).clamp(0.0, self.w() / self.c.m.tam);
        self.c.leva = Some((n, centro));
        let ver = |c: &Cena| { let (a, b) = c.fileiras(); celulas(c.fim_bandeja, c.m.espaco, &a, &b) };
        let antes = ver(&self.c);
        for _ in 0..=self.c.sinais.len() {
            let Some((vizinho, depois)) = passa(&ver(&self.c), n, centro) else { break };
            let s = &self.c.sinais;
            self.c.estante.lembrar(s);
            match vizinho { Some(v) => { let v = s[v].chave.clone(); self.c.estante.por(&quem, &v, depois); } None => self.c.estante.atravessar(&quem, depois) }
        }
        // Cada vizinho parte de onde estava.
        for (q, c, _) in ver(&self.c) { let Some(i) = q.filter(|i| *i != n) else { continue }; if let Some(a) = antes.iter().find(|a| a.0 == q).filter(|a| a.1 != c) { *self.c.fora.entry(self.c.sinais[i].chave.clone()).or_insert(0.0) += a.1 - c; } }
        self.andar(j);
        j.redesenhar();
    }
    fn soltar(&mut self, j: Jan) {
        let Some((quem, _, _, toque)) = self.preso.take() else { return };
        let levado = self.c.leva.take();
        if std::mem::take(&mut self.arrasta) {
            // A ordem guardada so tem os que ficam que ainda estao nela.
            let e = &self.c.estante;
            let l = |v: Vec<&String>| J::Lista(v.into_iter().map(|c| J::Txt(c.clone())).collect());
            ajustes::por("TrayOrder", l(e.ordem.iter().collect()));
            ajustes::por("TrayKept", l(e.ordem.iter().filter(|c| e.ficam.contains(c)).collect()));
            let (a, b) = self.c.fileiras();
            if let (Some((n, x)), v) = (levado, celulas(self.c.fim_bandeja, self.c.m.espaco, &a, &b)) { if let Some(c) = v.iter().find(|c| c.0 == Some(n)) { self.c.fora.insert(quem, x - c.1); } }
            self.andar(j);
        } else if let Some(n) = self.c.sinais.iter().position(|s| s.chave == quem) { let v4 = self.c.sinais[n].versao >= 4; self.clicar(n, &[toque, 0x202, 0x400][..if v4 { 3 } else { 2 }], j); }
        j.redesenhar();
    }

    // ---- Os menus ----

    fn linhas(&self, q: Q) -> Vec<Linha> {
        let l = |d, t: &str, o| (d, t.to_string(), "", true, o);
        let nada = || ("", String::new(), "", true, Op::Nada);
        let ha = crate::sozinho::ha_explorer();
        let explorer = ("folder", if ha { tr("Encerrar Explorer") } else { tr("Abrir Explorer") }.to_string(), if ha { tr("Ativo") } else { tr("Fechado") }, true, Op::Explorer(!ha));
        // Sem o Explorer nao ha barra do Windows.
        let do_windows = if ha { ("dock", if super::original::escondida() { tr("Mostrar Barra do Windows") } else { tr("Esconder Barra do Windows") }.to_string(), "Ctrl+Alt+B", true, Op::DoWindows) } else { nada() };
        match q {
            Q::Janelas => vec![l("info", tr("Sobre Este PC"), Op::Abrir("ms-settings:about")), l("restart", tr("Atualização do MacDesk…"), Op::Versao), nada(), l("gear", tr("Configurações do Sistema…"), Op::Abrir("ms-settings:")), l("sliders", tr("Ajustes do MacBar…"), Op::Ajustes), l("store", tr("Loja de Aplicativos…"), Op::Abrir("ms-windows-store:")), nada(),
                l("tasks", tr("Forçar Encerrar…"), Op::Tarefas), nada(), l("moon", tr("Repouso"), Op::Dormir), l("restart", tr("Reiniciar…"), Op::Desligar("Reiniciar o computador agora?", "/r /t 0")), l("power", tr("Desligar…"), Op::Desligar("Desligar o computador agora?", "/s /t 0")), nada(),
                ("lock", tr("Bloquear Tela").into(), "Win+L", true, Op::Bloquear), l("signout", tr("Finalizar Sessão…"), Op::Desligar("Finalizar a sessão agora?", "/l")), nada(), explorer, do_windows, nada(), l("close", tr("Sair do MacBar"), Op::Sair)],
            Q::App => { /* Na area de trabalho, o menu segue sendo o de quem abre as pastas. */ let (n, ha) = (self.nomes.get(&self.chave).unwrap_or(&self.c.nome), !self.janelas().is_empty()); vec![l("newwindow", &if self.ativa == 0 { trf("Nova Janela do {0}", &[n.as_str()]) } else { tr("Nova Janela").into() }, Op::Nova), nada(), ("hide", trf("Ocultar {0}", &[n.as_str()]), "", ha, Op::Ocultar), nada(), ("close", trf("Encerrar {0}", &[n.as_str()]), "", ha, Op::Encerrar)] }
            Q::Editar => {
                let t = terminal(self.ativa);
                // A area de trabalho so nao sabe refazer.
                let e = |d, n: &str, p, o: Edita| (d, n.to_string(), p, o.teclas(t).is_some() && (self.ativa != 0 || o != Edita::Refazer), Op::Tecla(o));
                use crate::{files::icones as f, snap::icones as s};
                vec![e(f::DESFAZER, tr("Desfazer"), "Ctrl+Z", Edita::Desfazer), e(s::REFAZER, tr("Refazer"), "Ctrl+Y", Edita::Refazer), nada(),
                    e(f::RECORTAR, tr("Recortar"), "Ctrl+X", Edita::Recortar), e(f::COPIAR, tr("Copiar"), if t { "Ctrl+Ins" } else { "Ctrl+C" }, Edita::Copiar), e(f::DOCUMENTO, tr("Colar"), if t { "Shift+Ins" } else { "Ctrl+V" }, Edita::Colar), e(f::TEXTO, tr("Selecionar Tudo"), "Ctrl+A", Edita::Tudo), nada(),
                    ("clock", tr("Histórico da Área de Transferência").into(), "Win+V", true, Op::Historico), ("keyboard", tr("Emojis e Símbolos").into(), "Win+.", true, Op::Emojis), ("mic", tr("Ditado").into(), "Win+H", true, Op::Ditado)]
            }
            Q::Ir => {
                let (mut r, mut n) = (vec![], 0);
                for (i, g) in self.lugares.iter().enumerate() {
                    if i == 2 { r.push((crate::files::icones::COMPUTADOR, tr("Este Computador").to_string(), "", true, Op::Pasta(crate::files::pasta::COMPUTADOR))); r.push(l("trash", tr("Lixeira"), Op::Pasta(""))); r.push(nada()); if !g.is_empty() { r.push(l("clock", tr("Pastas Recentes"), Op::Grupo(g.len()))); } }
                    for (d, nome, _) in g { r.push((*d, nome.clone(), "", true, Op::Lugar(n))); n += 1; }
                    r.push(nada());
                }
                r
            }
            Q::Janela => {
                let (v, n, ha) = (self.janelas(), self.ativa, self.ativa != 0);
                let estilo = if ha { unsafe { GetWindowLongPtrW(alheias::h(n), GWL_STYLE) as u32 } } else { 0 };
                let (estica, tem) = (estilo & WS_THICKFRAME.0 != 0, |e: u32| unsafe { GetWindowLongPtrW(alheias::h(n), GWL_EXSTYLE) as u32 & e != 0 });
                let parte = |d, t: &str, c, f| (d, t.to_string(), "", estica, Op::Parte(c, f));
                let mut r = vec![("minimize", tr("Minimizar").to_string(), "", ha, Op::Minimizar), ("zoom", tr("Zoom").into(), "", ha, Op::Zoom), ("close", tr("Fechar").into(), "", ha, Op::Fechar), nada()];
                r.push(("size", tr("Mover e Redimensionar").into(), "", ha, Op::Grupo(10)));
                r.extend([parte("align", tr("Metade Esquerda"), -1, 0), parte("align", tr("Metade Direita"), 1, 0), nada(), parte("corners", tr("Canto Superior Esquerdo"), -1, -1), parte("corners", tr("Canto Superior Direito"), 1, -1), parte("corners", tr("Canto Inferior Esquerdo"), -1, 1), parte("corners", tr("Canto Inferior Direito"), 1, 1), nada(), ("window", tr("Voltar ao Tamanho Anterior").into(), "", ha, Op::Solta), nada()]);
                if crate::snap::tomada::monitores().len() > 1 { r.push(("fullscreen", tr("Mover para Outra Tela").into(), "Win+Shift+→", ha, Op::OutraTela)); }
                // As areas do Windows sao do Explorer: so as nossas aceitam.
                if let Some((qual, quantas, cabe)) = super::areas::situacao() {
                    let mut g: Vec<Linha> = (0..quantas).filter(|a| *a != qual).map(|a| l("desktop", &trf("Área {0}", &[&(a + 1).to_string()]), Op::Area(a))).collect();
                    if cabe { if !g.is_empty() { g.push(nada()); } g.push(l("newwindow", tr("Nova Área"), Op::Area(quantas))); }
                    r.push(("desktop", tr("Mover para Outra Área").into(), "", ha, Op::Grupo(g.len()))); r.extend(g);
                }
                let fixa = ha && tem(WS_EX_TOPMOST.0);
                r.extend([("pin", tr("Manter na Frente").into(), "", ha, Op::NaFrente(!fixa)), nada(), ("mission", "Mission Control".into(), "Win+Tab", true, Op::Missao), nada()]);
                r.extend(v.into_iter().map(|n| ("window", programas::titulo(n), "", true, Op::Trazer(n))));
                r
            }
            Q::Bateria => { let Some((p, tomada)) = self.c.e.bateria else { return vec![] }; vec![("battery", trf(if tomada { "{0}%, na tomada" } else { "{0}%, na bateria" }, &[&p.to_string()]), "", false, Op::Nada), nada(), l("gear", tr("Ajustes de Bateria…"), Op::Abrir("ms-settings:powersleep"))] }
            // O botao direito em qualquer lugar.
            _ => vec![l("tasks", "MacTask", Op::Tarefas), l("gear", tr("Configurações do Sistema…"), Op::Abrir("ms-settings:")), nada(), explorer, do_windows, nada(), l("sliders", tr("Ajustes do MacBar…"), Op::Ajustes)],
        }
    }
    fn menu(&mut self, q: Option<Q>, j: Jan) {
        if q == Some(Q::Ir) { self.lugares = lugares(); }
        let v = self.linhas(q.unwrap_or(Q::Relogio));
        if v.is_empty() || self.menu { return; }
        peca::adiar(painel::fechar);
        self.menu = true; self.c.aberto = q;
        let ativa = if q == Some(Q::Janela) { self.ativa } else { -1 };
        let onde = q.and_then(|q| self.c.onde(q)).map(|a| { let r = self.na_tela(a, j); POINT { x: r.left, y: j.lugar().bottom + 2 } });
        j.redesenhar();
        peca::adiar(move || {
            let ops: Vec<Op> = v.iter().map(|o| o.4).collect();
            let mut itens: Vec<Item> = vec![];
            let mut v = v.into_iter().enumerate().map(|(i, (d, t, p, vale, o))| (o, if t.is_empty() { risco() } else { Item { ponta: p.into(), luz: if let Op::Explorer(abre) = o { Some(!abre) } else { None }, inativo: !vale, ..item(if d.contains('|') { d } else { desenhos::de(d) }, t, o == Op::NaFrente(false) || o == Op::Trazer(ativa), Fazer::Escolha(i)) } }));
            while let Some((o, mut i)) = v.next() {
                if let Op::Grupo(n) = o { let f = limpar(v.by_ref().take(n).map(|x| x.1).collect()); i.acao = Fazer::Nada; if !i.inativo { i.filhos = Some(std::rc::Rc::new(move || f.clone())); } }
                itens.push(i);
            }
            let itens = limpar(itens);
            if let Some(p) = onde { crate::menu::abrir_em(p); }
            let r = menu(itens);
            com(move |t, j| { t.menu = false; t.c.aberto = None; j.redesenhar(); if let Some(i) = r { t.fazer(ops[i]); } });
        });
    }
    fn fazer(&mut self, o: Op) {
        let n = self.ativa;
        match o {
            Op::Nada => {}
            Op::Abrir(e) => crate::casco::abrir(e),
            Op::Tarefas => crate::casa::pedir_task(),
            Op::DoWindows => super::original::alternar(),
            Op::Explorer(true) => super::original::mudar_explorer(true),
            Op::Explorer(false) => peca::adiar(|| if !crate::sozinho::copiando() || peca::modal(|| unsafe { crate::menu::confirmar(desenhos::de("folder"), tr("O Explorer está copiando arquivos"), tr("Encerrar"), tr("Cancelar"), 30) }) { super::original::mudar_explorer(false); }),
            Op::Ajustes => super::opcoes::abrir(),
            // No ensaio, o computador segue ligado.
            Op::Dormir | Op::Desligar(..) | Op::Bloquear if !de_verdade() => {}
            Op::Dormir => crate::casco::em_outra_linha(|| unsafe { windows::Win32::System::Power::SetSuspendState(false, false, false); }),
            Op::Bloquear => { #[link(name = "user32")] unsafe extern "system" { fn LockWorkStation() -> i32; } unsafe { LockWorkStation(); } }
            Op::Desligar(pergunta, args) => peca::adiar(move || { let faz = ["Reiniciar", "Desligar", "Finalizar"].into_iter().find(|f| pergunta.starts_with(f)).unwrap_or("Sim"); if peca::modal(|| unsafe { crate::menu::confirmar(desenhos::de("power"), tr(pergunta), tr(faz), tr("Cancelar"), 30) }) { crate::task::acoes::executar("shutdown.exe", args, false); } }),
            // Sem a nossa barra, a do Windows precisa estar la.
            Op::Sair => { if crate::sozinho::so() { super::original::mudar_explorer(true); } super::fechar(); }
            Op::Nova => { let c = self.chave.clone(); peca::adiar(move || programas::abrir(&c)); }
            Op::Ocultar => for n in self.janelas() { programas::minimizar(n); },
            Op::Encerrar => for n in self.janelas() { programas::encerrar(n); },
            Op::Minimizar => programas::minimizar(n),
            Op::Zoom => unsafe { let _ = ShowWindowAsync(alheias::h(n), if IsZoomed(alheias::h(n)).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); },
            Op::Fechar => programas::encerrar(n),
            Op::Trazer(n) => peca::adiar(move || programas::trazer(n)),
            Op::Grupo(_) => {}
            Op::Tecla(e) => if let Some((a, b)) = e.teclas(terminal(n)) { self.de_volta(move || { super::tecla::mandar(&[(a, false), (b, false), (b, true), (a, true)]); }); },
            Op::Historico => self.de_volta(|| { super::entregar(Box::new(super::colar::alternar)); }),
            Op::Emojis => self.de_volta(|| { super::entregar(Box::new(super::emojis::alternar)); }),
            Op::Ditado => self.de_volta(|| { super::entregar(Box::new(super::ditado::alternar)); }),
            Op::Lugar(i) => if let Some(l) = self.lugares.iter().flatten().nth(i) { crate::casa::pedir_pasta(&l.2); },
            Op::Pasta("") => crate::casco::abrir("shell:RecycleBinFolder"),
            Op::Pasta(c) => crate::casa::pedir_pasta(c),
            Op::Parte(c, f) => { programas::trazer(n); encaixe::pedir_em(n, encaixe::Pedido::Parte(c, f)); }
            Op::Solta => { programas::trazer(n); encaixe::pedir_em(n, encaixe::Pedido::Solta); }
            Op::OutraTela => { programas::trazer(n); encaixe::pedir_em(n, encaixe::Pedido::Tela(1)); }
            Op::Area(a) => super::areas::mandar(n, a),
            Op::NaFrente(sim) => unsafe { let _ = SetWindowPos(alheias::h(n), Some(if sim { HWND_TOPMOST } else { HWND_NOTOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS); },
            Op::Missao => peca::adiar(super::missao::alternar),
            Op::Versao => crate::central::abrir(crate::central::App::Desk, Some(2)),
        }
    }
    /// O menu tirou o teclado da janela em uso: so faz depois de devolver.
    fn de_volta(&self, f: impl FnOnce() + Send + 'static) {
        let n = if self.ativa != 0 { self.ativa } else { unsafe { FindWindowW(w!("MacDesk.Area"), None).map_or(0, |h| h.0 as isize) } };
        super::colar::voltar_e(n, f);
    }
    fn apertar(&mut self, q: Q, duas: bool, j: Jan) {
        match q {
            Q::Janelas | Q::App | Q::Editar | Q::Ir | Q::Janela | Q::Bateria => self.menu(Some(q), j),
            Q::Recolhe => { ajustes::por("TrayExpanded", J::Sim(!ajustes::sim("TrayExpanded"))); j.redesenhar(); }
            Q::Sinal(n) => { let (Some(s), Some(a)) = (self.c.sinais.get(n), self.c.onde(q)) else { return }; let x = self.mouse.0; self.preso = Some((s.chave.clone(), x, x - a.x - a.w / 2.0, if duas { 0x203 } else { 0x201 })); }
            Q::Toca(t) => { if let (Toque::Pausa, Some(m)) = (t, &mut self.c.e.musica) { m.toca = !m.toca; } self.bater(j); j.redesenhar(); estado::tocar(t); }
            // O nome abre o programa. Sem o painel ao passar o mouse, o clique e o unico jeito de ver o painel.
            Q::Pausa => peca::adiar(timer::pausar),
            Q::Cancela => peca::adiar(timer::cancelar),
            Q::Ilha => if ajustes::sim("MediaHover") && self.c.rosto != Rosto::Parada { if let Some(m) = &self.c.e.musica { self.dispensada = true; peca::adiar(painel::fechar); abrir_fonte(m.fonte.clone(), m.titulo.clone()); } } else { self.painel(Qual::Musica, q, true, j); },
            Q::Rede => self.painel(Qual::Rede, q, true, j),
            Q::Dentes => self.painel(Qual::Dentes, q, true, j),
            Q::Som => self.painel(Qual::Som, q, true, j),
            Q::Central => self.painel(Qual::Central, q, true, j),
            Q::Relogio => self.painel(Qual::Avisos, q, true, j),
            Q::Busca => peca::adiar(|| super::iniciar::clicar(false)),
            Q::Versao => crate::atualizar::perguntar(),
        }
    }
}
impl Peca for Topo {
    fn pintar(&mut self, d: &Tela, w: f32, _: f32) { let y = -(1.0 - self.revela) * self.c.m.alto; if self.revela > 0.0 { d.em(0.0, y, 1.0, || self.c.pintar(d, w)); } }
    fn pintar_so(&mut self, d: &Tela, _: f32, _: f32) { self.c.mexer_barras(d); }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        let tam = self.c.m.tam;
        match e {
            E::Move(x, y) => { self.mouse = (x / tam, y / tam); self.puxar(j); let s = self.preso.is_none() && matches!(self.c.em(x / tam, y / tam), Some(Q::Ilha | Q::Toca(_) | Q::Pausa | Q::Cancela)); if s != self.sobre_ilha { self.sobre_ilha = s; self.andar(j); if s && ajustes::sim("MediaHover") { j.tempo(PAIRA, 50); } } }
            E::Saiu => if std::mem::take(&mut self.sobre_ilha) { self.andar(j); },
            E::Desce(x, y, duas) => { self.mouse = (x / tam, y / tam); if let Some(q) = self.c.em(x / tam, y / tam) { self.apertar(q, duas, j); } }
            E::Sobe(..) => self.soltar(j),
            E::Direito(x, y) => match self.c.em(x / tam, y / tam) { Some(Q::Sinal(n)) => { let v3 = self.c.sinais[n].versao >= 3; self.clicar(n, if v3 { &[0x204, 0x205, 0x7B] } else { &[0x204, 0x205] }, j); } _ => self.menu(None, j) },
            E::Meio(x, y) => if let Some(Q::Sinal(n)) = self.c.em(x / tam, y / tam) { self.clicar(n, &[0x207, 0x208], j); },
            E::Roda(n, x, y) => if self.c.em(x / tam, y / tam) == Some(Q::Som) { estado::mexer_no_som(n * 0.02); },
            E::Tempo(SEGUNDO) => self.segundo(j),
            E::Tempo(CHEIA) => self.ver_cheia(j),
            E::Tempo(TOPO) => self.vigiar(j),
            E::Tempo(PAIRA) => self.pairar(j),
            E::Tempo(QUADRO) => self.quadro(j),
            E::Tempo(BATIDA) => self.batida(j),
            E::Tempo(CONTA) => self.contar(j),
            E::Tempo(NOTA) => { j.parar(NOTA); self.c.aviso = None; self.rosto(j); }
            E::Tempo(LER) => { j.parar(LER); self.ler_ativa(j); }
            E::Tempo(RECADO) => for f in RECADOS.take() { f(self, j); },
            E::Tema => j.redesenhar(),
            // Outra barra mudou de lugar.
            E::Cru(m, w, _) if m == self.avisos => if w as u32 == ABN_POSCHANGED && self.reservada.is_some_and(|q| q.elapsed().as_millis() > 500) { self.situar(j); },
            // O Explorer recomecou e esqueceu do lugar reservado. O nosso proprio aviso nao conta.
            E::Cru(m, w, _) if m == self.refeita => if w != bandeja::NOSSO { self.reservada = None; self.situar(j); },
            E::Cru(WM_DESTROY, ..) => {
                unsafe { let _ = UnhookWinEvent(HWINEVENTHOOK(GANCHO.take() as *mut _)); if self.reservada.take().is_some() { pedir_lugar(ABM_REMOVE, &mut APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: j.h(), ..Default::default() }); } }
                bandeja::desligar(); estado::desligar(); JANELA.set(0);
            }
            _ => return false,
        }
        true
    }
    fn dica(&self) -> Option<(String, Area)> {
        if self.menu || self.preso.is_some() || self.c.aberto.is_some() { return None; }
        let q = self.c.em(self.mouse.0, self.mouse.1)?;
        let t = match q {
            Q::Sinal(n) => self.c.sinais.get(n)?.dica.lines().next()?.to_string(),
            Q::Som => { let (v, mudo) = self.c.e.som?; if mudo { tr("Sem som").into() } else { trf("Volume: {0}%", &[&(v * 100.0).round().to_string()]) } }
            Q::Rede => match self.c.e.rede { Rede::Nada => tr("Sem conexão"), Rede::Cabo => tr("Rede com fio"), Rede::SemFio(_) => "Wi-Fi" }.into(),
            Q::Ilha if ajustes::sim("MediaHover") || self.c.rosto != Rosto::Musica => return None,
            Q::Pausa => tr("Pausar ou continuar o timer").into(), Q::Cancela => tr("Cancelar o timer").into(),
            Q::Ilha => { let m = self.c.e.musica.as_ref()?; if m.artista.is_empty() { m.titulo.clone() } else { format!("{} · {}", m.titulo, m.artista) } }
            Q::Dentes => "Bluetooth".into(), Q::Busca => tr("Buscar").into(), Q::Central => tr("Central de ações").into(),
            Q::Recolhe => if ajustes::sim("TrayExpanded") { tr("Recolher a bandeja") } else { tr("Mostrar a bandeja") }.into(),
            _ => return None,
        };
        let (a, k) = (self.c.onde(q)?, self.c.m.tam);
        (!t.trim().is_empty()).then(|| (t, area(a.x * k, a.y * k, a.w * k, a.h * k)))
    }
}

/// Com dados inventados e os ajustes da pessoa, sem ler nem anunciar nada.
pub fn fotos(destino: &str, k: f32, tom: &str) -> windows::core::Result<()> {
    struct F(Cena);
    impl Peca for F { fn pintar(&mut self, d: &Tela, w: f32, _: f32) { self.0.pintar(d, w); } }
    let mut c = Cena::nova();
    for (i, n) in ["mactask.exe", "macsnap.exe", "steam.exe", "discord.exe", "onedrive.exe"].iter().enumerate() {
        let (px, cor) = (32u32, [[0xFFu8, 0x84, 0x0A], [0x58, 0xD1, 0x30], [0x0A, 0x9F, 0xFF], [0xF2, 0x65, 0x58], [0xC8, 0x64, 0xC8]][i]);
        let pontos = (0..px * px).flat_map(|p| { let (x, y) = ((p % px) as f32 - 15.5, (p / px) as f32 - 15.5); if x * x + y * y < 230.0 { [cor[0], cor[1], cor[2], 255] } else { [0; 4] } }).collect();
        c.sinais.push(Sinal { janela: i as isize + 1, id: 1, marca: 0, chave: n.to_string(), chama: 0, versao: 4, some: false, figura: Some(icones::pronto(px, pontos)), dica: n.to_string() });
    }
    c.nome = "MacFiles".into();
    c.hora = relogio(&SYSTEMTIME { wDay: 31, wMonth: 12, wDayOfWeek: 4, wHour: 21, wMinute: 7, ..Default::default() }, "Full", false, false);
    c.e = Estado { rede: Rede::Cabo, bateria: None, som: Some((0.6, false)), musica: Some(Musica { titulo: "Uma música de nome bem comprido".into(), artista: "Alguém".into(), toca: true, fonte: String::new() }) };
    c.barras = [6.0, 11.0, 8.0, 4.0];
    let (w, fundo) = (1280.0, if tom == "claro" { 0xFFBCD3E8 } else { 0xFF27405A });
    let mut p = F(c);
    let tirar = |p: &mut F, nome: &str| { let alto = p.0.m.alto; peca::foto(&format!("{destino}\\topo-{nome}-{tom}.bmp"), p, w, alto, k, fundo) };
    tirar(&mut p, "parada")?;
    let m = p.0.e.musica.clone();
    let quem = Quem { chave: "x".into(), nome: "MacFiles".into(), icone: icones::ler(&programas::explorer(), "MacFiles", 64) };
    timer::de_mentira(true); p.0.mic = Some(quem.clone());
    tirar(&mut p, "timer-musica")?;
    p.0.e.musica = None; p.0.mic = None; tirar(&mut p, "timer")?;
    p.0.abre = 1.0; tirar(&mut p, "timer-mouse")?;
    timer::de_mentira(false); p.0.abre = 0.0; p.0.mic = Some(quem); tirar(&mut p, "microfone")?;
    p.0.mic = None;
    p.0.aviso = Some(Nota { simbolo: do_som(0.6, false), texto: String::new(), lado: "60%".into(), nivel: Some(0.6), cor: Cor::Texto, ms: 0 }); tirar(&mut p, "aviso-som")?;
    p.0.aviso = Some(Nota { simbolo: "\u{E851}", texto: "Bateria fraca".into(), lado: "19%".into(), nivel: None, cor: Cor::Vermelho, ms: 0 }); tirar(&mut p, "aviso-bateria")?;
    p.0.aviso = None; p.0.e.musica = m;
    p.0.abre = 1.0; p.0.aberto = Some(Q::App);
    p.0.e = Estado { rede: Rede::SemFio(2), bateria: Some((63, true)), som: Some((0.2, false)), ..p.0.e.clone() };
    p.0.leva = Some((2, 860.0));
    tirar(&mut p, "cheia")?;
    for (n, v) in [("BarHeight", J::Num(40.0)), ("BarScale", J::Num(1.4)), ("BarOpacity", J::Num(0.8)), ("BarLine", J::Sim(true)), ("BarInk", J::Txt("#0A84FF".into())), ("TrayExpanded", J::Sim(false))] { ajustes::mudar(n, v); }
    p.0.m = Medidas::ler(); p.0.leva = None; p.0.abre = 0.0; p.0.aberto = None;
    p.0.e = Estado { rede: Rede::Nada, bateria: Some((14, false)), som: Some((0.0, true)), ..p.0.e.clone() };
    tirar(&mut p, "outra")?;
    ajustes::abrir();
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::snap::tomada::tem;
    #[test] fn no_terminal_ctrl_c_nao_vai() {
        assert_eq!(Edita::Copiar.teclas(true), Some((VK_CONTROL, VK_INSERT)));
        assert_eq!(Edita::Colar.teclas(true), Some((VK_SHIFT, VK_INSERT)));
        for e in [Edita::Desfazer, Edita::Refazer, Edita::Recortar, Edita::Tudo] { assert_eq!(e.teclas(true), None); assert!(e.teclas(false).is_some()); }
    }
    #[test] fn relogio_em_portugues() {
        let t = SYSTEMTIME { wDay: 3, wMonth: 12, wDayOfWeek: 4, wHour: 0, wMinute: 5, wSecond: 9, ..Default::default() };
        assert_eq!(relogio(&t, "Full", false, false), "qui 3 de dez  00:05");
        assert_eq!(relogio(&t, "Short", true, true), "03/12  12:05:09 AM");
        assert_eq!(relogio(&SYSTEMTIME { wHour: 13, ..t }, "None", false, true), "1:05 PM");
    }
    #[test] fn a_bandeja_cresce_para_a_esquerda() {
        let v = celulas(500.0, 10.0, &[4, 2], &[7]);
        assert_eq!(v.iter().map(|c| c.0).collect::<Vec<_>>(), [Some(4), Some(2), None, Some(7)]);
        assert_eq!((v[3].1 + v[3].2 / 2.0, v[2].2), (500.0, 30.0));
        // Passa por um vizinho de cada vez, e a seta e um deles.
        assert_eq!(passa(&v, 4, v[1].1 + 1.0), Some((Some(2), true)));
        assert_eq!(passa(&v, 2, v[2].1 + 1.0), Some((None, true)));
        assert_eq!(passa(&v, 7, v[2].1 - 1.0), Some((None, false)));
        assert_eq!(passa(&v, 2, v[1].1), None);
        assert_eq!(passa(&v, 9, 0.0), None);
    }
    #[test] fn a_ilha_encolhe_e_some() { assert_eq!((cabe(1000.0, 15.0), cabe(172.0, 15.0), cabe(100.0, 15.0)), (Some(105.0), Some(50.0), None)); }
    #[test] fn o_lugar_na_tela() {
        let m = Monitor { h: 0, area: RECT { left: 0, top: 0, right: 1920, bottom: 1080 }, livre: RECT::default(), k: 1.25 };
        let r = lugar(&m, 28.0);
        assert!((r.top, r.bottom, r.right) == (0, 35, 1920) && tem(r, 5, 34) && !tem(r, 5, 35));
    }
}

#[cfg(test)]
mod testes_do_pedaco {
    use super::*;
    use windows::Win32::Graphics::Gdi::*;
    /// Mexer so nas barrinhas deixa a barra igual a desenhar tudo de novo, em qualquer escala.
    #[test] fn so_as_barrinhas() {
        for k in [1.0f32, 1.25, 1.5] { unsafe {
            let mut c = Cena::nova();
            c.hora = "qui. 31 21:07".into();
            c.e.musica = Some(Musica { titulo: "Uma musica de nome comprido".into(), artista: String::new(), toca: true, fonte: String::new() });
            let d = Tela::nova(true).unwrap();
            let (w, h) = ((1280.0 * k) as i32, (c.m.alto * k) as i32);
            let dc = CreateCompatibleDC(None);
            let (bmp, p) = crate::tela::quadro(dc, w, h).unwrap();
            SelectObject(dc, bmp.into());
            let ler = || { let _ = GdiFlush(); std::slice::from_raw_parts(p, (w * h * 4) as usize).to_vec() };
            c.barras = [11.0, 4.0, 9.0, 6.0];
            d.pintar(dc, w, h, k, tinta(0), || c.pintar(&d, w as f32 / k)).unwrap();
            let velha = ler();
            c.barras = [3.0, 11.0, 5.0, 10.0];
            let a = c.so_barras.expect("sem lugar para as barrinhas");
            let e = c.m.tam * k;
            let r = RECT { left: (a.x * e).floor() as i32, top: (a.y * e).floor() as i32, right: ((a.x + a.w) * e).ceil() as i32, bottom: ((a.y + a.h) * e).ceil() as i32 };
            d.pintar_em(dc, &r, k, tinta(0), || c.mexer_barras(&d)).unwrap();
            let so = ler();
            d.pintar(dc, w, h, k, tinta(0), || c.pintar(&d, w as f32 / k)).unwrap();
            let toda = ler();
            assert!(velha != toda);
            let longe = so.iter().zip(&toda).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
            assert!(longe <= 2, "escala {k}: difere em {longe}");
            let _ = DeleteDC(dc); let _ = DeleteObject(bmp.into());
        } }
    }
}
