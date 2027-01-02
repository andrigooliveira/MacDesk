//! Os modelos de widget: onde fica cada peca e como ela e desenhada. Serve a janela do widget e as previas da personalizacao.
use crate::idioma::{tr, trf};
use crate::tv::ajustes::{Cenario, MAXIMO};
use crate::tv::janela::{Acao, BRANCO, CORES, Estado, ICONES, LOGO, PRAZO, miniatura};
use crate::tela::*;
use crate::tv::telas;

pub const PAINEL: u32 = 0; pub const GRADE: u32 = 1; pub const LISTA: u32 = 2; pub const LINHA: u32 = 3; pub const DOCK: u32 = 4; pub const SEGMENTOS: u32 = 5; pub const BOTAO: u32 = 6;
pub const MODELOS: [&str; 7] = ["Painel", "Grade", "Lista", "Linha", "Dock", "Segmentos", "Botão"];
pub const TITULO: usize = 0; pub const NOMES: usize = 1; pub const DETALHES: usize = 2; pub const DESENHO: usize = 3; pub const BOTOES: usize = 4;
pub const PARTES: [&str; 5] = ["Título", "Nomes", "Detalhes", "Telas", "Botões"];

/// Tudo o que se escolhe no widget.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Visual {
    pub modelo: u32,
    /// Em porcento.
    pub tamanho: u32, pub fundo: u32,
    pub vertical: bool, pub colunas: u32, pub mostra: [bool; 5],
    /// 0 segue o Windows, 1 claro, 2 escuro.
    pub tema: u32,
    /// 0 azul, 1 a cor do cenario, dali em diante as CORES.
    pub destaque: u32,
    /// De 0 a 100: do reto ao mais redondo.
    pub cantos: u32, pub sempre: bool, pub travado: bool,
    /// 0 fica onde foi solto; de 1 a 9, uma posicao pronta da tela principal, por fileira.
    pub ancora: u32,
    /// Espessura em meios pontos; 0 tira.
    pub borda: u32,
    /// 0 a do tema, 1 a do cenario em uso, dali em diante as CORES.
    pub borda_cor: u32, pub fundo_cor: u32,
    /// Fundo dos botoes, de 0 a 100; 50 e o normal.
    pub botoes: u32,
    /// Espaco entre as pecas, em porcento.
    pub folga: u32,
}
impl Default for Visual { fn default() -> Self { Visual { modelo: LINHA, tamanho: 100, fundo: 100, vertical: false, colunas: 2, mostra: [false, true, false, false, false], tema: 0, destaque: 0, cantos: 50, sempre: false, travado: false, ancora: 0, borda: 2, borda_cor: 0, fundo_cor: 0, botoes: 50, folga: 100 } } }
impl Visual {
    /// Outro modelo, com as partes que combinam com ele. Cores, tamanho e lugar ficam.
    pub fn com_modelo(self, modelo: u32) -> Visual {
        let (mostra, colunas) = match modelo { PAINEL => ([true; 5], 2), GRADE => ([false, true, false, false, false], 3), LISTA => ([true, true, true, false, true], 1), DOCK => ([false; 5], 1), _ => ([false, true, false, false, false], 1) };
        Visual { modelo, mostra, colunas, vertical: false, ..self }
    }
    pub fn tem_colunas(&self) -> bool { [PAINEL, GRADE].contains(&self.modelo) }
    pub fn tem_direcao(&self) -> bool { [LINHA, DOCK, SEGMENTOS].contains(&self.modelo) }
    /// Que partes fazem sentido neste modelo.
    pub fn usa(&self, parte: usize) -> bool { match parte { TITULO | BOTOES => true, NOMES => [GRADE, LINHA, DOCK, BOTAO].contains(&self.modelo), DETALHES => [PAINEL, LISTA, LINHA, BOTAO].contains(&self.modelo), _ => [PAINEL, LISTA].contains(&self.modelo) } }
    fn ve(&self, parte: usize) -> bool { self.usa(parte) && self.mostra[parte] || parte == NOMES && !self.usa(NOMES) }
    pub fn texto(&self) -> String {
        let m = self.mostra.iter().enumerate().map(|(i, m)| (*m as u32) << i).sum::<u32>();
        [self.modelo, self.tamanho, self.fundo, self.vertical as u32, self.colunas, m, self.tema, self.destaque, self.cantos, self.sempre as u32, self.travado as u32, self.ancora, self.borda, self.borda_cor, self.fundo_cor, self.botoes, self.folga].map(|n| n.to_string()).join(",")
    }
    pub fn ler(t: &str) -> Option<Visual> {
        let v: Vec<u32> = t.split(',').map(|n| n.trim().parse()).collect::<Result<_, _>>().ok()?;
        let [modelo, tamanho, fundo, vertical, colunas, m, tema, destaque, cantos, sempre, travado, ref resto @ ..] = v[..] else { return None };
        let mais = |i: usize, padrao: u32| resto.get(i).copied().unwrap_or(padrao);
        // Ate a 0.3 os cantos eram tres opcoes, e sem fundo nao havia borda.
        let cantos = if resto.is_empty() { [10, 50, 100][cantos.min(2) as usize] } else { cantos.min(100) };
        let cores = CORES.len() as u32 + 1;
        Some(Visual { modelo: modelo.min(BOTAO), tamanho: tamanho.clamp(60, 180), fundo: fundo.min(100), vertical: vertical == 1, colunas: colunas.clamp(1, 4), mostra: std::array::from_fn(|i| m >> i & 1 == 1), tema: tema.min(2), destaque: destaque.min(CORES.len() as u32 + 1), cantos, sempre: sempre == 1, travado: travado == 1, ancora: mais(0, 0).min(9), borda: mais(1, if fundo == 0 { 0 } else { 2 }).min(8), borda_cor: mais(2, 0).min(cores), fundo_cor: mais(3, 0).min(cores), botoes: mais(4, 50).min(100), folga: mais(5, 100).clamp(50, 200) })
    }
    pub fn cor(&self, c: usize) -> Tinta { match self.destaque { 0 => tinta(0xFF0A84FF), 1 => tinta(CORES[c].1), n => tinta(CORES[n as usize - 2].1) } }
    fn raio(&self, a: Area) -> f32 { let m = a.w.min(a.h) / 2.0; (self.cantos as f32 * 0.22).min(m) }
    /// Fundo e borda: a do tema, a do cenario em uso ou uma fixa.
    fn tom(n: u32, tema: Tinta, uso: Option<usize>) -> Tinta { match n { 0 => tema, 1 => uso.map_or(tema, |c| tinta(CORES[c].1)), n => tinta(CORES[n as usize - 2].1) } }
    /// O modelo usa cartoes ou trilho atras dos botoes.
    pub fn tem_botoes(&self) -> bool { [PAINEL, GRADE, LINHA, SEGMENTOS].contains(&self.modelo) }
}

pub struct Planta { pub w: f32, pub h: f32, pub alvos: Vec<(Area, Acao)>, titulo: Option<Area>, recado: Option<Area>, trilho: Option<Area> }

fn detalhe(e: &Estado, c: &Cenario) -> (String, bool) {
    let faltam: Vec<String> = c.telas.iter().filter(|p| !e.telas.iter().any(|t| t.caminho == **p)).map(|p| e.aj.nome_da(p)).collect();
    if !faltam.is_empty() { return (trf("Falta {0}", &[&telas::em_lista(faltam.into_iter())]), true); }
    (match c.telas.len() { 1 => e.aj.nome_da(&c.telas[0]), n => trf("{0} telas", &[&n.to_string()]) }, false)
}

/// `previa` ignora perguntas e recados.
pub fn planta(d: &Tela, e: &Estado, v: &Visual, previa: bool) -> Planta {
    if !previa && e.pergunta.is_some() { return Planta { w: 340.0, h: 154.0, alvos: vec![(area(20.0, 100.0, 145.0, 36.0), Acao::Voltar), (area(175.0, 100.0, 145.0, 36.0), Acao::Ficar)], titulo: None, recado: None, trilho: None }; }
    let mut cs: Vec<&Cenario> = e.aj.cenarios.iter().filter(|c| !c.oculto).collect();
    // Todos escondidos deixaria um widget vazio.
    if cs.is_empty() { cs = e.aj.cenarios.iter().collect(); }
    if v.modelo == BOTAO { let a = e.ocupado.or(e.agora).and_then(|i| e.aj.cenario(i)).or(cs.first().copied()); cs = a.into_iter().collect(); }
    let (nomes, det) = (v.ve(NOMES), v.ve(DETALHES));
    // O nome manda na largura; o detalhe so ate certo ponto.
    let letras = |c: &Cenario, tam: f32| { let n = if nomes { d.medida(&c.nome, tam, true) } else { 0.0 }; (if det { n.max(d.medida(&detalhe(e, c).0, 11.0, false).min(150.0)) } else { n }).ceil() };
    let tem_texto = nomes || det;
    let tamanho = |c: &Cenario| -> (f32, f32) { match v.modelo {
        PAINEL => (171.0, if v.ve(DESENHO) { 124.0 } else { 50.0 }),
        GRADE => (84.0, if nomes { 78.0 } else { 58.0 }),
        LISTA => (240.0, if det { 44.0 } else { 38.0 }),
        LINHA => (if tem_texto { 8.0 + 24.0 + 8.0 + letras(c, 13.0) + 14.0 } else { 40.0 }, if det && nomes { 46.0 } else { 40.0 }),
        DOCK => (if nomes { letras(c, 11.0).clamp(52.0, 96.0) + 4.0 } else { 52.0 }, if nomes { 74.0 } else { 58.0 }),
        SEGMENTOS => (d.medida(&c.nome, 13.0, true).ceil() + 30.0, 30.0),
        _ => (10.0 + 28.0 + if tem_texto { 10.0 + letras(c, 14.0) } else { 0.0 } + 12.0 + 20.0 + 10.0, 46.0),
    } };
    let mut medidas: Vec<(f32, f32)> = cs.iter().map(|c| tamanho(c)).collect();
    let (margem, vao) = match v.modelo { PAINEL => (16.0, 10.0), DOCK => (8.0, 4.0), SEGMENTOS => (8.0, 0.0), LISTA => (10.0, 2.0), BOTAO => (6.0, 0.0), _ => (8.0, 6.0) };
    let f = v.folga as f32 / 100.0;
    let (margem, vao) = (margem * f, if v.modelo == SEGMENTOS { 0.0 } else { vao * f });
    let n = medidas.len().max(1);
    let colunas = match v.modelo { PAINEL | GRADE => (v.colunas as usize).min(n), LISTA | BOTAO => 1, _ if v.vertical => 1, _ => n };
    let titulo = v.ve(TITULO);
    let botoes: Vec<Acao> = if v.ve(BOTOES) { [(e.aj.cenarios.len() < MAXIMO).then_some(Acao::Novo), Some(Acao::Editar)].into_iter().flatten().collect() } else { vec![] };
    // Em pe, ou com titulo, a coluna unica ocupa a largura toda.
    if colunas == 1 {
        let largo = medidas.iter().map(|m| m.0).fold(0.0, f32::max).max(if titulo && ![DOCK].contains(&v.modelo) { 190.0 } else { 0.0 });
        for m in &mut medidas { m.0 = largo; }
    }
    let conteudo = medidas.chunks(colunas).map(|l| l.iter().map(|m| m.0).sum::<f32>() + vao * (l.len() - 1) as f32).fold(0.0, f32::max);
    let na_ponta = !titulo && !botoes.is_empty() && colunas == n && ![PAINEL, GRADE, LISTA].contains(&v.modelo) && !(v.vertical && v.tem_direcao());
    let da_ponta = if na_ponta { botoes.len() as f32 * 30.0 + 4.0 } else { 0.0 };
    let recado = !previa && e.recado.is_some();
    let largo = (conteudo + da_ponta).max(botoes.len() as f32 * 30.0).max(if titulo { 190.0 } else { 0.0 }).max(if recado { 290.0 } else { 0.0 });
    let mut p = Planta { w: largo + margem * 2.0, h: 0.0, alvos: vec![], titulo: None, recado: None, trilho: None };
    let mut y = margem;
    if titulo {
        p.titulo = Some(area(margem, y, largo - botoes.len() as f32 * 34.0, 32.0));
        for (i, b) in botoes.iter().enumerate() { p.alvos.push((area(margem + largo - (botoes.len() - i) as f32 * 34.0 + 6.0, y + 2.0, 28.0, 28.0), *b)); }
        y += 32.0 + if v.modelo == PAINEL { 12.0 } else { 8.0 };
    }
    let ox = margem + (largo - conteudo - da_ponta) / 2.0;
    let y0 = y;
    for (l, linha) in medidas.chunks(colunas).enumerate() {
        let mut x = ox;
        for (i, m) in linha.iter().enumerate() { p.alvos.push((area(x, y, m.0, m.1), if v.modelo == BOTAO { Acao::Alternar } else { Acao::Ir(cs[l * colunas + i].id) })); x += m.0 + vao; }
        if na_ponta { for (i, b) in botoes.iter().enumerate() { p.alvos.push((area(x - vao + 8.0 + i as f32 * 30.0, y + (linha[0].1 - 26.0) / 2.0, 26.0, 26.0), *b)); } }
        y += linha[0].1 + vao;
    }
    y -= vao;
    if v.modelo == SEGMENTOS { p.trilho = Some(area(ox, y0, conteudo, y - y0)); }
    if !titulo && !na_ponta && !botoes.is_empty() {
        y += 6.0;
        for (i, b) in botoes.iter().enumerate() { p.alvos.push((area(margem + (largo - botoes.len() as f32 * 30.0 + 4.0) / 2.0 + i as f32 * 30.0, y, 26.0, 26.0), *b)); }
        y += 26.0;
    }
    if recado { p.recado = Some(area(margem + 2.0, y + 4.0, largo - 4.0, 20.0)); y += 24.0; }
    p.h = y + margem;
    p
}

pub fn desenhar(d: &Tela, e: &Estado, v: &Visual, p: &Planta, previa: bool) {
    let claro = match v.tema { 0 => e.claro, n => n == 1 };
    let t = &tema(claro);
    let todo = area(0.0, 0.0, p.w, p.h);
    let raio = (v.cantos as f32 * 0.28).min(p.h.min(p.w) / 2.0);
    let pergunta = !previa && e.pergunta.is_some();
    let fundo = if pergunta { 1.0 } else { v.fundo as f32 / 100.0 };
    // Ponto todo transparente deixa o clique passar: um fio de cor basta para arrastar.
    let uso = e.ocupado.or(e.agora).and_then(|i| e.aj.cenario(i)).map(|c| c.cor);
    // A cor entra misturada ao fundo do tema: o texto segue legivel.
    let chao = if pergunta || v.fundo_cor == 0 { t.fundo } else { let (c, k) = (Visual::tom(v.fundo_cor, t.fundo, uso), if claro { 0.35 } else { 0.45 }); let m = |a: f32, b: f32| a * k + b * (1.0 - k); Tinta { a: 1.0, r: m(c.r, t.fundo.r), g: m(c.g, t.fundo.g), b: m(c.b, t.fundo.b) } };
    d.cheio(todo, raio, Tinta { a: fundo.max(0.012), ..chao });
    let grossura = if pergunta { 1.0 } else { v.borda as f32 / 2.0 };
    if grossura > 0.0 { d.contorno(todo, (raio - grossura / 2.0).max(0.0), if pergunta { t.trilho } else { Visual::tom(v.borda_cor, Tinta { a: t.trilho.a * 0.7, ..t.trilho }, uso) }, grossura); }
    if let (true, Some(s)) = (pergunta, e.pergunta) {
        d.texto(tr("As telas ficaram certas?"), area(16.0, 14.0, p.w - 32.0, 26.0), 17.0, true, Lado::Meio, t.texto);
        d.texto(&trf("Sem resposta, volto como estava em {0} s", &[&s.to_string()]), area(16.0, 42.0, p.w - 32.0, 20.0), 13.0, false, Lado::Meio, t.fraco);
        d.cheio(area(20.0, 76.0, p.w - 40.0, 5.0), 2.5, t.trilho);
        d.cheio(area(20.0, 76.0, (p.w - 40.0) * s as f32 / PRAZO as f32, 5.0), 2.5, t.destaque);
        // A marca vazia separa esta chave do "Voltar" de navegar.
        let voltar = trf("Voltar{0}", &[""]);
        for (a, q) in &p.alvos {
            let ficar = *q == Acao::Ficar;
            d.cheio(*a, 18.0, if ficar { t.destaque } else { t.aberto });
            if e.sobre == Some(*q) { d.cheio(*a, 18.0, t.sobre); }
            d.texto(if ficar { tr("Ficar assim") } else { voltar.as_str() }, *a, 13.0, ficar, Lado::Meio, if ficar { BRANCO } else { t.texto });
        }
        return;
    }
    // Com o fundo sumindo, cada peca leva o seu, para nao se perder no papel de parede.
    let base = |a: Area, r: f32| if fundo < 0.6 { d.cheio(a, r, Tinta { a: 0.62 * (1.0 - fundo), ..chao }); };
    let peso = |c: Tinta| Tinta { a: (c.a * v.botoes as f32 / 50.0).min(1.0), ..c };
    if let Some(a) = p.titulo {
        base(area(a.x - 4.0, a.y - 3.0, a.w.min(230.0), 38.0), v.raio(a).max(10.0));
        d.azulejo(area(a.x, a.y + 2.0, 28.0, 28.0), LOGO, "\u{E7F4}");
        let x = area(a.x + 37.0, a.y, a.w - 40.0, 17.0);
        d.texto(tr("Telas"), x, 14.0, true, Lado::Esq, t.texto);
        let nome = |id: u32| e.aj.cenario(id).map_or("", |c| c.nome.as_str());
        let s = match (e.ocupado, e.agora) { (Some(0), _) => tr("Voltando…").into(), (Some(i), _) => trf("Trocando para {0}…", &[nome(i)]), (_, Some(i)) if e.atalho && p.w > 300.0 && e.aj.cenario(e.aj.anterior).is_some() && e.aj.anterior != i => trf("Ctrl+Alt+T vai para {0}", &[nome(e.aj.anterior)]), (_, Some(i)) => nome(i).into(), _ => tr("Arranjo sem cenário").into() };
        d.texto(&s, area(x.x, a.y + 16.0, x.w, 16.0), 11.5, false, Lado::Esq, t.fraco);
    }
    if let Some(a) = p.trilho { let r = v.raio(area(0.0, 0.0, 30.0, 30.0)); base(a, r); d.cheio(a, r, peso(t.sobre)); }
    if let (Some(a), Some(r)) = (p.recado, &e.recado) { d.texto(r, a, 11.5, false, Lado::Esq, t.alerta); }
    let (nomes, det) = (v.ve(NOMES), v.ve(DETALHES));
    for (a, q) in &p.alvos {
        let (a, em) = (*a, !previa && e.sobre == Some(*q));
        let c = match q {
            Acao::Ir(id) => e.aj.cenario(*id),
            Acao::Alternar => e.ocupado.or(e.agora).and_then(|i| e.aj.cenario(i)).or(e.aj.cenarios.iter().find(|c| !c.oculto)).or(e.aj.cenarios.first()),
            _ => { base(a, a.w / 2.0); d.cheio(a, a.w / 2.0, if em { t.trilho } else { t.aberto }); d.simbolo(if *q == Acao::Novo { "\u{E710}" } else { "\u{E713}" }, a, a.w * 0.46, t.texto); continue; }
        };
        let Some(c) = c else { continue };
        let aceso = *q == Acao::Alternar && e.agora.is_some() || e.ocupado.or(e.agora) == Some(c.id);
        let (forte, r) = (v.cor(c.cor), v.raio(a));
        let (sub, falta) = detalhe(e, c);
        // Aceso com a cor do proprio azulejo, ele sumiria: ganha um contorno branco.
        let azulejo = |a: Area, cheio: bool| { d.azulejo(a, CORES[c.cor], ICONES[c.icone]); if cheio && v.destaque != 0 { d.contorno(a, a.w * 0.27, tinta(0x90FFFFFF), 1.0); } };
        let cor = if aceso { BRANCO } else { t.texto };
        let fraca = if aceso { tinta(0xCCFFFFFF) } else if falta { t.alerta } else { t.fraco };
        let cartao = |r: f32| { if aceso { d.cheio(a, r, forte); } else { if v.botoes > 0 { base(a, r); } d.cheio(a, r, peso(t.cartao)); d.contorno(a, r, peso(t.borda), 1.0); } if em { d.cheio(a, r, t.sobre); } };
        // Nome e detalhe, um sobre o outro ou o que houver sozinho no meio.
        let letras = |x: Area, tam: f32| match (nomes, det) {
            (true, true) => { let m = x.y + x.h / 2.0; d.texto(&c.nome, area(x.x, m - 17.0, x.w, 18.0), tam, true, Lado::Esq, cor); d.texto(&sub, area(x.x, m, x.w, 16.0), 11.0, false, Lado::Esq, fraca); }
            (true, false) => d.texto(&c.nome, x, tam, true, Lado::Esq, cor),
            (false, true) => d.texto(&sub, x, 12.0, false, Lado::Esq, fraca),
            _ => {}
        };
        let telinhas = |a: Area, cor: Tinta, traco: f32| for (m, p) in miniatura(&telas::mapa(c, &c.telas, &e.aj), a).into_iter().zip(&c.telas) {
            let tem = e.telas.iter().any(|t| t.caminho == *p);
            let cor = Tinta { a: cor.a * if tem { 1.0 } else { 0.35 }, ..cor };
            d.cheio(m, 3.0, Tinta { a: cor.a * 0.18, ..cor });
            d.contorno(m, 3.0, cor, traco);
        };
        match v.modelo {
            PAINEL => {
                cartao(r);
                if v.ve(DESENHO) { telinhas(area(a.x + 14.0, a.y + 12.0, a.w - 28.0, 58.0), cor, 1.5); }
                azulejo(area(a.x + 12.0, a.y + a.h - 38.0, 26.0, 26.0), aceso);
                letras(area(a.x + 46.0, a.y + a.h - 44.0, a.w - 56.0, 38.0), 13.0);
            }
            GRADE => {
                cartao(r);
                azulejo(area(a.x + (a.w - 34.0) / 2.0, a.y + 12.0, 34.0, 34.0), aceso);
                if nomes { d.texto(&c.nome, area(a.x + 5.0, a.y + 52.0, a.w - 10.0, 18.0), 12.0, true, Lado::Meio, cor); }
            }
            LISTA => {
                if aceso { d.cheio(a, r, forte); } else { base(a, r); }
                if em { d.cheio(a, r, t.sobre); }
                azulejo(area(a.x + 8.0, a.y + (a.h - 26.0) / 2.0, 26.0, 26.0), aceso);
                let fim = if v.ve(DESENHO) { telinhas(area(a.x + a.w - 62.0, a.y + 6.0, 54.0, a.h - 12.0), cor, 1.0); 66.0 } else { 10.0 };
                letras(area(a.x + 43.0, a.y, a.w - 43.0 - fim, a.h), 13.0);
            }
            LINHA => {
                cartao(r);
                azulejo(area(a.x + 8.0, a.y + (a.h - 24.0) / 2.0, 24.0, 24.0), aceso);
                letras(area(a.x + 40.0, a.y, a.w - 44.0, a.h), 13.0);
            }
            DOCK => {
                // Como na dock: o icone cresce um pouco sob o mouse e um ponto marca o que esta aberto.
                base(a, r);
                let l = if em { 46.0 } else { 42.0 };
                azulejo(area(a.x + (a.w - l) / 2.0, a.y + 2.0 + (44.0 - l) / 2.0, l, l), false);
                if nomes { d.texto(&c.nome, area(a.x, a.y + 48.0, a.w, 16.0), 11.0, aceso, Lado::Meio, t.texto); }
                if aceso { d.bola(a.x + a.w / 2.0, a.y + a.h - 5.0, 2.5, if v.destaque == 0 { t.texto } else { forte }); }
            }
            SEGMENTOS => {
                if aceso { d.cheio(area(a.x + 2.0, a.y + 2.0, a.w - 4.0, a.h - 4.0), v.raio(a).max(2.0) - 1.0, forte); } else if em { d.cheio(area(a.x + 2.0, a.y + 2.0, a.w - 4.0, a.h - 4.0), v.raio(a).max(2.0) - 1.0, t.sobre); }
                d.texto(&c.nome, a, 13.0, aceso, Lado::Meio, cor);
            }
            _ => {
                cartao(r);
                azulejo(area(a.x + 10.0, a.y + 9.0, 28.0, 28.0), aceso);
                letras(area(a.x + 48.0, a.y, a.w - 48.0 - 38.0, a.h), 14.0);
                d.simbolo("\u{E8AB}", area(a.x + a.w - 34.0, a.y, 24.0, a.h), 13.0, fraca);
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::tv::ajustes::Ajustes;
    fn estado(n: u32) -> Estado {
        let mut e = Estado::novo(Ajustes::default()).unwrap();
        e.aj.cenarios = (1..=n).map(|i| Cenario { id: i, nome: format!("Cenário {i}"), telas: vec!["x".into()], ..Default::default() }).collect();
        e
    }
    #[test] fn visual_vai_e_volta() {
        for m in 0..7 { let v = Visual { tamanho: 135, fundo: 40, vertical: true, destaque: 8, sempre: true, cantos: 1, ancora: 7, borda: 5, borda_cor: 3, fundo_cor: 1, botoes: 0, folga: 70, ..Visual::default() }.com_modelo(m); assert_eq!(Visual::ler(&v.texto()), Some(v)); }
        assert_eq!(Visual::ler("1,2"), None);
        let v = Visual::ler("99,9999,900,0,0,31,9,99,9,0,0").unwrap();
        assert_eq!((v.modelo, v.tamanho, v.fundo, v.colunas, v.tema, v.cantos, v.borda, v.folga), (6, 180, 100, 1, 2, 100, 2, 100));
        v.cor(0);
    }
    /// Em toda combinacao: nada fora do widget e nada por cima do outro.
    #[test] fn tudo_cabe_sem_sobrepor() {
        for n in [1, 3, 8] {
            let mut e = estado(n);
            for m in 0..7 { for vertical in [false, true] { for colunas in 1..=4 { for mostra in 0..32u32 { for recado in [None, Some("aviso".to_string())] { for folga in [50, 100, 200] {
                e.recado = recado.clone();
                let v = Visual { vertical, colunas, mostra: std::array::from_fn(|i| mostra >> i & 1 == 1), folga, ..Visual::default().com_modelo(m) };
                let p = planta(&e.tela, &e, &v, false);
                let lado = |a: Area| (a.x, a.y, a.x + a.w, a.y + a.h);
                for (i, (a, q)) in p.alvos.iter().enumerate() {
                    let a = lado(*a);
                    assert!(a.0 >= 0.0 && a.1 >= 0.0 && a.2 <= p.w + 0.1 && a.3 <= p.h + 0.1, "{q:?} fora em {v:?} com {n}");
                    for (b, r) in &p.alvos[i + 1..] { let b = lado(*b); assert!(a.0 >= b.2 - 0.1 || b.0 >= a.2 - 0.1 || a.1 >= b.3 - 0.1 || b.1 >= a.3 - 0.1, "{q:?} sobre {r:?} em {v:?} com {n}"); }
                }
                let quantos = p.alvos.iter().filter(|a| matches!(a.1, Acao::Ir(_) | Acao::Alternar)).count();
                assert_eq!(quantos, if m == BOTAO { 1 } else { n as usize });
            } } } } } }
        }
    }
    #[test] fn escondidos_nao_aparecem() {
        let mut e = estado(3);
        e.aj.cenarios[1].oculto = true;
        let conta = |e: &Estado| planta(&e.tela, e, &Visual::default(), false).alvos.len();
        assert_eq!(conta(&e), 2);
        for c in &mut e.aj.cenarios { c.oculto = true; }
        assert_eq!(conta(&e), 3);
    }
}
