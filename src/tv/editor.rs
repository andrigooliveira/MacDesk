//! A janela de cenarios: a lista ao lado, o desenho das telas e os ajustes de cada um. Mudou, valeu.
use crate::ajustes::{de_largo, largo};
use crate::tv::ajustes::{self, MAXIMO};
use crate::tv::janela::*;
use crate::tv::menu::{self, Icone, item};
use crate::tv::som;
use crate::tela::*;
use crate::tv::telas::{self, TESTE};
use crate::tv::widget::{self, MODELOS, PARTES, Visual};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

const LARG: f32 = 900.0;
const ALT: f32 = 690.0;
/// As paginas que nao sao de um cenario; a de ajustes e a 0.
pub const WIDGET: u32 = u32::MAX;
const LATERAL: f32 = 208.0;
const FAIXA: f32 = 52.0;
const LINHA: f32 = 38.0;
const DIR: f32 = LARG - 20.0;
const VERMELHO: Tinta = tinta(0xFFE0352B);
/// O campo do nome, ja dentro da caixa desenhada.
const CAMPO: Area = area(DIR - 15.0 - 230.0, FAIXA + 246.0 + 2.0 + 6.0, 230.0, 26.0);
/// O trilho de quem se arrasta: tamanho e fundo.
const TRILHO: Area = area(DIR - 15.0 - 262.0, 0.0, 210.0, 24.0);
/// Texto posto por nos no campo, e nao digitado.
static MUDO: AtomicBool = AtomicBool::new(false);

// Icones das linhas, na grade de 24 do MacBar.
pub const LAPIS: &str = "O|M4,20L5.2,14.8L15.4,4.6L19.4,8.6L9.2,18.8Z;R|M16.4,3.6L17.8,2.2L21.8,6.2L20.4,7.6Z";
const ESTRELA: &str = "Y|M12,2.5L14.9,8.6L21.5,9.4L16.6,14L17.9,20.6L12,17.3L6.1,20.6L7.4,14L2.5,9.4L9.1,8.6Z";
pub const COR: &str = "K|M12,2A10,10 0 0 1 22,12H12Z;B|M22,12A10,10 0 0 1 12,22V12Z;G|M12,22A10,10 0 0 1 2,12H12Z;Y|M2,12A10,10 0 0 1 12,2V12Z";
const JANELA: &str = "S|M4.5,3H19.5A2.5,2.5 0 0 1 22,5.5V18.5A2.5,2.5 0 0 1 19.5,21H4.5A2.5,2.5 0 0 1 2,18.5V5.5A2.5,2.5 0 0 1 4.5,3Z;D|M4.5,3H19.5A2.5,2.5 0 0 1 22,5.5V8.5H2V5.5A2.5,2.5 0 0 1 4.5,3Z";
const SOM: &str = "B|M3,9H7L13,4V20L7,15H3Z;S~2.2|M16,8.8A4.5,4.5 0 0 1 16,15.2;S~2.2|M18.6,6A8.4,8.4 0 0 1 18.6,18";
const TECLAS: &str = "M|M4.5,5H19.5A2.5,2.5 0 0 1 22,7.5V16.5A2.5,2.5 0 0 1 19.5,19H4.5A2.5,2.5 0 0 1 2,16.5V7.5A2.5,2.5 0 0 1 4.5,5Z;W|M5,8H7.4V10.2H5ZM9,8H11.4V10.2H9ZM13,8H15.4V10.2H13ZM17,8H19.4V10.2H17Z;S|M7.5,14.2H16.5V16.4H7.5Z";
const CAMADAS: &str = "D|M12,11.5L22,16.5L12,21.5L2,16.5Z;B|M12,7L22,12L12,17L2,12Z;S|M12,2.5L22,7.5L12,12.5L2,7.5Z";
const REGUA: &str = "Y|M4,7H20A2,2 0 0 1 22,9V15A2,2 0 0 1 20,17H4A2,2 0 0 1 2,15V9A2,2 0 0 1 4,7Z;M~1.5|M6.5,7.8V11.5M10.2,7.8V10.2M13.8,7.8V11.5M17.5,7.8V10.2";
const GRADE: &str = "B|M3,3H11V11H3Z;G|M13,3H21V11H13Z;O|M3,13H11V21H3Z;K|M13,13H21V21H13Z";
const OLHO: &str = "S|M12,5C17,5 20.8,8.6 22.5,12C20.8,15.4 17,19 12,19C7,19 3.2,15.4 1.5,12C3.2,8.6 7,5 12,5Z;D|M12,8.2A3.8,3.8 0 1 1 11.99,8.2Z";
const MEIO: &str = "M|M12,2A10,10 0 1 1 11.99,2Z;W|M12,4A8,8 0 0 1 12,20Z";
const GOTA: &str = "B|M12,2C16,7 19,10.5 19,14.5A7,7 0 0 1 5,14.5C5,10.5 8,7 12,2Z";
const CANTO: &str = "K~2.6|M4,20V11A7,7 0 0 1 11,4H20;S|M8,20V12.5A4.5,4.5 0 0 1 12.5,8H20V20Z";
const CADEADO: &str = "M~2.3|M7.5,11V7.5A4.5,4.5 0 0 1 16.5,7.5V11;Y|M6.5,10H17.5A2.5,2.5 0 0 1 20,12.5V19.5A2.5,2.5 0 0 1 17.5,22H6.5A2.5,2.5 0 0 1 4,19.5V12.5A2.5,2.5 0 0 1 6.5,10Z;M~1.8|M12,14.5V17.5";
pub const ENERGIA: &str = "R~2.9|M7.2,5.6A8.3,8.3 0 1 0 16.8,5.6;O~2.9|M12,2.8V11";
pub const SAIR: &str = "R|M12,2A10,10 0 1 1 11.99,2Z;W~2.3|M8.4,8.4L15.6,15.6M15.6,8.4L8.4,15.6";
const ALVO: &str = "R|M12,2A7.5,7.5 0 0 1 19.5,9.5C19.5,14.5 14.5,19 12,22C9.5,19 4.5,14.5 4.5,9.5A7.5,7.5 0 0 1 12,2Z;W|M12,6.5A3,3 0 1 1 11.99,6.5Z";
const PINCEL: &str = "O|M20.8,2.6C22,3.6 21.8,4.9 21,5.9L13,15L9.4,11.4L18.3,3.1C19.2,2.3 20.1,2 20.8,2.6Z;B|M8.4,12.2L12,15.8C12,19.6 8.6,22 2.2,21.3C4.3,19.8 3.7,18 4.2,15.8C4.8,13.4 6.6,12.1 8.4,12.2Z";
const BORDA: &str = "S|M6,6H18V18H6Z;K~2.6|M6.5,3H17.5A3.5,3.5 0 0 1 21,6.5V17.5A3.5,3.5 0 0 1 17.5,21H6.5A3.5,3.5 0 0 1 3,17.5V6.5A3.5,3.5 0 0 1 6.5,3Z";
const ESPACO: &str = "B|M3.5,6H7.5V18H3.5A1.5,1.5 0 0 1 2,16.5V7.5A1.5,1.5 0 0 1 3.5,6Z M16.5,6H20.5A1.5,1.5 0 0 1 22,7.5V16.5A1.5,1.5 0 0 1 20.5,18H16.5Z;O~2|M9.4,12H14.6M10.8,10L9,12L10.8,14M13.2,10L15,12L13.2,14";
const SOBRE: &str = "B|M12,2A10,10 0 1 1 11.99,2Z;W|M12,6A1.5,1.5 0 1 1 11.99,6Z;W~2.4|M12,11.5V17";

#[derive(Clone, PartialEq, Debug)]
enum Ed { Pagina(u32), Novo, Usar, Tela(String), Icone(usize), Cor(usize), Principal, Som, Tecla, Subir, Descer, Excluir, Junto, Oculto, Minimizar, Fechar,
    Modelo(u32), Deslizar(usize), Vertical(bool), Colunas(u32), Parte(usize), TemaW(u32), Destaque(u32), FundoCor(u32), BordaCor(u32), Aba(bool), Sempre(bool), Ancora(u32), Travar, Padrao }
#[derive(Default)]
pub struct Editor {
    pub h: isize, campo: isize, fonte: isize, pincel: isize,
    /// 0 e a pagina de ajustes.
    pagina: u32,
    alvos: Vec<(Area, Ed)>, sobre: Option<Ed>, segue: bool, arrasto: Option<usize>,
    /// Excluir pede um segundo clique.
    apagar: bool,
    /// A aba aberta na pagina do widget.
    visual: bool, aviso: Option<String>, junto: bool,
}

/// Desenha e anota onde se pode clicar. Diz se o mouse esta em cima.
fn alvo(e: &mut Estado, a: Area, o_que: Ed) -> bool { let em = e.ed.sobre.as_ref() == Some(&o_que); e.ed.alvos.push((a, o_que)); em }
fn campo_cor(claro: bool) -> u32 { if claro { 0xFFFFFFFF } else { 0xFF3A3A3D } }
fn capsula(e: &mut Estado, l: &Tela, t: &Tema, direita: f32, meio: f32, nome: &str, c: Ed) -> f32 {
    let w = (l.medida(nome, 12.0, false).ceil() + 24.0).min(300.0);
    let r = area(direita - w, meio - 11.5, w, 23.0);
    let s = alvo(e, r, c);
    l.cheio(r, 11.0, if s { t.trilho } else { t.aberto });
    l.texto(nome, area(r.x + 8.0, r.y, r.w - 16.0, r.h), 12.0, false, Lado::Meio, t.texto);
    r.x - 8.0
}
fn interruptor(e: &mut Estado, l: &Tela, t: &Tema, meio: f32, on: bool, o: Ed) {
    let k = area(DIR - 15.0 - 38.0, meio - 11.0, 38.0, 22.0);
    alvo(e, k, o);
    l.cheio(k, 11.0, if on { t.destaque } else { t.trilho });
    l.bola(k.x + if on { 27.0 } else { 11.0 }, k.y + 11.0, 9.0, BRANCO);
}
/// Opcoes lado a lado, a escolhida em azul. Com `varias`, cada uma liga e desliga sozinha.
fn segmento(e: &mut Estado, l: &Tela, t: &Tema, meio: f32, itens: Vec<(&str, Ed, bool)>, varias: bool) { segmento_em(e, l, t, DIR - 15.0, meio, itens, varias) }
fn segmento_em(e: &mut Estado, l: &Tela, t: &Tema, direita: f32, meio: f32, itens: Vec<(&str, Ed, bool)>, varias: bool) {
    let vao = if varias { 5.0 } else { 0.0 };
    let larguras: Vec<f32> = itens.iter().map(|i| l.medida(i.0, 12.0, false).ceil() + 24.0).collect();
    let total = larguras.iter().sum::<f32>() + vao * (itens.len() - 1) as f32;
    let mut x = direita - total;
    if !varias { l.cheio(area(x - 2.0, meio - 13.5, total + 4.0, 27.0), 8.0, t.sobre); }
    for ((nome, o, on), w) in itens.into_iter().zip(larguras) {
        let r = area(x, meio - 11.5, w, 23.0);
        let em = alvo(e, r, o);
        if on { l.cheio(r, 6.0, t.destaque); } else if em { l.cheio(r, 6.0, t.aberto); } else if varias { l.cheio(r, 6.0, t.sobre); }
        l.texto(nome, r, 12.0, false, Lado::Meio, if on { BRANCO } else { t.texto });
        x += w + vao;
    }
}
/// Um cartao de linhas. Devolve o meio de cada uma.
fn grupo(l: &Tela, t: &Tema, y: f32, linhas: &[(&str, &str)]) -> Vec<f32> {
    let (x, w) = (LATERAL + 20.0, DIR - LATERAL - 20.0);
    l.cartao(area(x, y, w, linhas.len() as f32 * (LINHA + 1.0) + 3.0), t);
    linhas.iter().enumerate().map(|(i, (icone, nome))| {
        let ly = y + 2.0 + i as f32 * (LINHA + 1.0);
        if i > 0 { l.linha(x + 47.0, ly - 1.0, w - 62.0, t.sobre); }
        l.colorido(icone, area(x + 15.0, ly + 9.0, 20.0, 20.0));
        l.texto(nome, area(x + 47.0, ly, 250.0, LINHA), 13.0, false, Lado::Esq, t.texto);
        ly + LINHA / 2.0
    }).collect()
}
fn nome_do_som(e: &Estado, s: &str) -> String {
    if s.is_empty() { return "Não mexer".into(); }
    if let Some(t) = s.strip_prefix("tela:") { return format!("Sair por {t}"); }
    som::saidas().into_iter().find(|x| x.0 == s).map_or_else(|| { let _ = e; "Saída desligada agora".into() }, |x| x.1)
}

fn desenhar(e: &mut Estado) {
    e.ed.alvos.clear();
    let (l, t) = (e.tela.clone(), e.tema);
    l.cheio(area(0.0, 0.0, LATERAL, ALT), 0.0, t.lado);
    l.texto("MacTV", area(20.0, 0.0, 150.0, FAIXA), 13.0, true, Lado::Esq, t.fraco);
    let item = |e: &mut Estado, y: f32, nome: &str, o: Ed, aceso: bool, azulejo: Option<((u32, u32), &str)>| {
        let r = area(10.0, y, LATERAL - 20.0, 34.0);
        let em = alvo(e, r, o);
        if aceso { l.cheio(r, 8.0, t.aberto); } else if em { l.cheio(r, 8.0, t.sobre); }
        let a = area(r.x + 9.0, y + 7.0, 20.0, 20.0);
        match azulejo { Some((c, s)) => l.azulejo(a, c, s), None => l.simbolo("\u{E710}", a, 13.0, t.fraco) }
        l.texto(nome, area(r.x + 39.0, y, r.w - 44.0, 34.0), 13.0, aceso, Lado::Esq, if azulejo.is_some() { t.texto } else { t.fraco });
    };
    for (i, c) in e.aj.cenarios.clone().iter().enumerate() { let p = e.ed.pagina; item(e, FAIXA + i as f32 * 36.0, &c.nome, Ed::Pagina(c.id), p == c.id, Some((CORES[c.cor], ICONES[c.icone]))); }
    let n = e.aj.cenarios.len();
    if n < MAXIMO { item(e, FAIXA + n as f32 * 36.0, "Novo cenário", Ed::Novo, false, None); }
    let p = e.ed.pagina;
    item(e, ALT - 82.0, "Widget", Ed::Pagina(WIDGET), p == WIDGET, Some((LOGO, "\u{E771}")));
    item(e, ALT - 46.0, "Ajustes", Ed::Pagina(0), p == 0, Some((CORES[6], "\u{E713}")));

    let x = LATERAL + 20.0;
    let c = e.aj.cenario(p).cloned();
    l.texto(c.as_ref().map_or(if p == WIDGET { "Widget" } else { "Ajustes" }, |c| &c.nome), area(x, 0.0, 340.0, FAIXA), 20.0, true, Lado::Esq, t.texto);
    for (i, (o, s)) in [(Ed::Minimizar, "\u{E921}"), (Ed::Fechar, "\u{E8BB}")].into_iter().enumerate() {
        let r = area(LARG - 92.0 + i as f32 * 46.0, 0.0, 46.0, 32.0);
        let fechar = o == Ed::Fechar;
        let em = alvo(e, r, o);
        if em { l.cheio(r, 0.0, if fechar { tinta(0xFFC42B1C) } else { t.sobre }); }
        l.simbolo(s, r, 10.0, if em && fechar { BRANCO } else { t.texto });
    }
    if p == WIDGET { return pagina_widget(e, &l, &t); }
    let Some(c) = c else {
        let m = grupo(&l, &t, FAIXA + 2.0, &[(ENERGIA, "Iniciar com o Windows"), (TECLAS, "Alternar entre os dois últimos cenários"), (SOBRE, concat!("Versão ", env!("CARGO_PKG_VERSION")))]);
        let junto = e.ed.junto;
        interruptor(e, &l, &t, m[0], junto, Ed::Junto);
        l.texto("Ctrl+Alt+T", area(DIR - 215.0, m[1] - 19.0, 200.0, LINHA), 12.0, false, Lado::Dir, t.fraco);
        if let Some(a) = &e.ed.aviso { l.texto(a, area(x + 15.0, FAIXA + 132.0, 600.0, 20.0), 12.0, false, Lado::Esq, t.alerta); }
        return;
    };

    // Usar agora
    let uso = e.agora == Some(c.id) && c.aprovado;
    let r = area(LARG - 92.0 - 14.0 - 110.0, 11.0, 110.0, 30.0);
    if uso { l.cheio(r, 15.0, t.cartao); l.texto("Em uso", r, 12.5, false, Lado::Meio, t.fraco); }
    else { let em = alvo(e, r, Ed::Usar); l.cheio(r, 15.0, Tinta { a: if em { 0.85 } else { 1.0 }, ..t.destaque }); l.texto("Usar agora", r, 12.5, true, Lado::Meio, BRANCO); }

    // As telas: as conectadas e as que o cenario conhece, mesmo desligadas da tomada.
    let quadro = area(x, FAIXA + 2.0, DIR - x, 230.0);
    l.cartao(quadro, &t);
    let mut todas: Vec<String> = e.telas.iter().map(|t| t.caminho.clone()).collect();
    for p in &c.telas { if !todas.contains(p) { todas.push(p.clone()); } }
    let caixas = telas::mapa(&c, &todas, &e.aj);
    // A principal e a marcada; sem marca, a que o arranjo aplicado poria em 0,0.
    let ligadas = telas::mapa(&c, &c.telas, &e.aj);
    let principal = c.telas.iter().zip(&ligadas).find(|(_, a)| a.0 == 0 && a.1 == 0).map(|(p, _)| p.clone());
    for ((m, p), a) in miniatura(&caixas, area(quadro.x + 20.0, quadro.y + 16.0, quadro.w - 40.0, quadro.h - 52.0)).into_iter().zip(&todas).zip(&caixas) {
        let em = alvo(e, m, Ed::Tela(p.clone()));
        let on = c.telas.contains(p);
        if on { l.ladrilho(m, 7.0, CORES[c.cor]); } else { l.cheio(m, 7.0, t.sobre); l.contorno(m, 7.0, t.trilho, 1.5); }
        if em { l.cheio(m, 7.0, tinta(0x22FFFFFF)); }
        // A barra branca marca a principal, como nos ajustes de tela do Mac.
        if on && principal.as_ref() == Some(p) { l.cheio(area(m.x + 4.0, m.y + 4.0, m.w - 8.0, 5.0), 2.5, tinta(0xE6FFFFFF)); }
        let (cor, fraca) = if on { (BRANCO, tinta(0xCCFFFFFF)) } else { (t.fraco, t.fraco) };
        // Em tela estreita, uma palavra por linha.
        let nome = e.aj.nome_da(p);
        let (tam, menor) = if m.w < 90.0 { (11.0, 10.0) } else { (12.5, 11.0) };
        let partes: Vec<&str> = if l.medida(&nome, tam, true) > m.w - 8.0 { nome.split(' ').take(3).collect() } else { vec![&nome] };
        let topo = m.y + m.h / 2.0 - (partes.len() as f32 * 16.0 + 16.0) / 2.0;
        for (i, p) in partes.iter().enumerate() { l.texto(p, area(m.x + 3.0, topo + i as f32 * 16.0, m.w - 6.0, 16.0), tam, true, Lado::Meio, cor); }
        let tem = e.telas.iter().any(|t| t.caminho == *p);
        let sub = if !tem { "não responde".into() } else if !on { "apagada".into() } else { format!("{}×{}", a.2, a.3) };
        l.texto(&sub, area(m.x + 2.0, topo + partes.len() as f32 * 16.0, m.w - 4.0, 16.0), menor, false, Lado::Meio, fraca);
    }
    let (dica, cor) = match &e.ed.aviso { Some(a) => (a.clone(), t.alerta), None => ("Clique em uma tela para acender ou apagar neste cenário".into(), t.fraco) };
    l.texto(&dica, area(quadro.x + 15.0, quadro.y + quadro.h - 30.0, quadro.w - 30.0, 20.0), 12.0, false, Lado::Meio, cor);

    let dir = DIR - 15.0;
    let m = grupo(&l, &t, FAIXA + 246.0, &[(LAPIS, "Nome"), (ESTRELA, "Ícone"), (COR, "Cor")]);
    l.cheio(CAMPO, 7.0, tinta(campo_cor(e.claro)));
    l.contorno(CAMPO, 7.0, t.borda, 1.0);
    l.texto(&c.nome, area(CAMPO.x + 9.0, CAMPO.y, CAMPO.w - 18.0, CAMPO.h), 13.0, false, Lado::Esq, t.texto);
    for i in 0..ICONES.len() {
        let r = area(dir - (ICONES.len() - i) as f32 * 34.0 + 4.0, m[1] - 14.0, 30.0, 28.0);
        let em = alvo(e, r, Ed::Icone(i));
        if c.icone == i { l.cheio(r, 7.0, t.destaque); } else if em { l.cheio(r, 7.0, t.sobre); }
        l.simbolo(ICONES[i], r, 15.0, if c.icone == i { BRANCO } else { t.texto });
    }
    for i in 0..CORES.len() {
        let r = area(dir - (CORES.len() - i) as f32 * 30.0 + 6.0, m[2] - 12.0, 24.0, 24.0);
        let em = alvo(e, r, Ed::Cor(i));
        if c.cor == i || em { l.contorno(area(r.x - 1.0, r.y - 1.0, 26.0, 26.0), 13.0, if c.cor == i { t.destaque } else { t.trilho }, 2.0); }
        l.ladrilho(area(r.x + 4.0, r.y + 4.0, 16.0, 16.0), 8.0, CORES[i]);
    }
    let m = grupo(&l, &t, FAIXA + 382.0, &[(JANELA, "Tela principal"), (SOM, "Som"), (TECLAS, "Atalho"), (OLHO, "Mostrar no widget"), (CAMADAS, "Posição no widget")]);
    interruptor(e, &l, &t, m[3], !c.oculto, Ed::Oculto);
    let nome = principal.map_or("Nenhuma".into(), |p| e.aj.nome_da(&p));
    capsula(e, &l, &t, dir, m[0], &format!("{nome}  ⌄"), Ed::Principal);
    let s = nome_do_som(e, &c.som);
    capsula(e, &l, &t, dir, m[1], &format!("{s}  ⌄"), Ed::Som);
    capsula(e, &l, &t, dir, m[2], &if c.tecla == 0 { "Nenhum  ⌄".to_string() } else { format!("Ctrl+Alt+F{}  ⌄", c.tecla) }, Ed::Tecla);
    let fim = capsula(e, &l, &t, dir, m[4], "Depois", Ed::Descer);
    capsula(e, &l, &t, fim, m[4], "Antes", Ed::Subir);
    if n > 1 {
        let nome = if e.ed.apagar { "Clique de novo para excluir" } else { "Excluir cenário" };
        let r = area(x, ALT - 47.0, l.medida(nome, 12.5, false).ceil() + 32.0, 30.0);
        let em = alvo(e, r, Ed::Excluir);
        l.cheio(r, 15.0, if e.ed.apagar { VERMELHO } else if em { t.aberto } else { t.cartao });
        l.texto(nome, r, 12.5, false, Lado::Meio, if e.ed.apagar { BRANCO } else if e.claro { VERMELHO } else { tinta(0xFFFF6B62) });
    }
}

/// Os modelos com os cenarios da pessoa dentro, e o que se pode mudar no escolhido.
fn pagina_widget(e: &mut Estado, l: &Tela, t: &Tema) {
    let v = e.aj.visual;
    let r = area(LARG - 92.0 - 14.0 - 126.0, 11.0, 126.0, 30.0);
    let em = alvo(e, r, Ed::Padrao);
    l.cheio(r, 15.0, if em { t.aberto } else { t.cartao });
    l.contorno(r, 15.0, t.borda, 1.0);
    l.texto("Restaurar padrão", r, 12.5, false, Lado::Meio, t.texto);
    let x = LATERAL + 20.0;
    const W: f32 = (DIR - LATERAL - 20.0 - 30.0) / 4.0;
    for (i, nome) in MODELOS.iter().enumerate() {
        let i = i as u32;
        // A segunda fileira tem tres: fica centrada.
        let r = area(x + (i % 4) as f32 * (W + 10.0) + if i > 3 { (W + 10.0) / 2.0 } else { 0.0 }, FAIXA + 2.0 + (i / 4) as f32 * 112.0, W, 104.0);
        let em = alvo(e, r, Ed::Modelo(i));
        let on = v.modelo == i;
        l.cheio(r, 12.0, if em { t.sobre } else { t.cartao });
        l.contorno(r, 12.0, if on { t.destaque } else { t.borda }, if on { 2.0 } else { 1.0 });
        let m = Visual { fundo: 100, ..if on { v } else { v.com_modelo(i) } };
        let p = widget::planta(l, e, &m, true);
        let k = ((W - 18.0) / p.w).min(64.0 / p.h).min(0.8);
        l.em(r.x + (W - p.w * k) / 2.0, r.y + 9.0 + (64.0 - p.h * k) / 2.0, k, || widget::desenhar(l, e, &m, &p, true));
        l.texto(nome, area(r.x, r.y + 79.0, W, 20.0), 12.5, on, Lado::Meio, if on { t.destaque } else { t.texto });
    }
    // Duas abas, no alto: o que muda de lugar e o que muda de cara.
    let visual = e.ed.visual;
    segmento_em(e, l, t, r.x - 14.0, FAIXA / 2.0, vec![("Layout", Ed::Aba(false), !visual), ("Visual", Ed::Aba(true), visual)], false);
    let y = FAIXA + 234.0;
    if visual {
        let mut linhas = vec![(MEIO, "Tema"), (COR, "Cor do escolhido"), (GOTA, "Fundo"), (PINCEL, "Cor do fundo"), (CANTO, "Cantos"), (BORDA, "Borda"), (PINCEL, "Cor da borda")];
        if v.tem_botoes() { linhas.push((CAMADAS, "Fundo dos botões")); }
        let m = grupo(l, t, y, &linhas);
        segmento(e, l, t, m[0], ["Do Windows", "Claro", "Escuro"].into_iter().zip(0..).map(|(n, i)| (n, Ed::TemaW(i), v.tema == i)).collect(), false);
        paleta(e, l, t, m[1], v.destaque, true, Ed::Destaque);
        trilho(e, l, t, m[2], FUNDO, v.fundo, if v.fundo == 0 { "Sem".into() } else { format!("{}%", v.fundo) });
        paleta(e, l, t, m[3], v.fundo_cor, false, Ed::FundoCor);
        trilho(e, l, t, m[4], CANTOS, v.cantos, if v.cantos == 0 { "Retos".into() } else { format!("{}%", v.cantos) });
        trilho(e, l, t, m[5], ESPESSURA, v.borda, if v.borda == 0 { "Sem".into() } else { format!("{} px", v.borda as f32 / 2.0).replace('.', ",") });
        paleta(e, l, t, m[6], v.borda_cor, false, Ed::BordaCor);
        if v.tem_botoes() { trilho(e, l, t, m[7], FUNDO_BOTOES, v.botoes, if v.botoes == 0 { "Sem".into() } else { format!("{}%", v.botoes) }); }
        return;
    }
    let mut linhas = vec![(REGUA, "Tamanho"), (ESPACO, "Espaçamento"), (OLHO, "Mostrar"), (JANELA, "Onde fica"), (ALVO, "Posição"), (CADEADO, "Travar no lugar")];
    if v.tem_colunas() || v.tem_direcao() { linhas.push((GRADE, if v.tem_colunas() { "Colunas" } else { "Direção" })); }
    let m = grupo(l, t, y, &linhas);
    trilho(e, l, t, m[0], TAMANHO, v.tamanho, format!("{}%", v.tamanho));
    trilho(e, l, t, m[1], FOLGA, v.folga, format!("{}%", v.folga));
    segmento(e, l, t, m[2], (0..PARTES.len()).filter(|i| v.usa(*i)).map(|i| (PARTES[i], Ed::Parte(i), v.mostra[i])).collect(), true);
    segmento(e, l, t, m[3], vec![("Na área de trabalho", Ed::Sempre(false), !v.sempre), ("Sempre à frente", Ed::Sempre(true), v.sempre)], false);
    for i in 1..=9u32 {
        let r = area(DIR - 15.0 - (10 - i) as f32 * 32.0 + 2.0, m[4] - 12.0, 30.0, 24.0);
        let (em, on) = (alvo(e, r, Ed::Ancora(i)), v.ancora == i);
        if on { l.cheio(r, 6.0, t.destaque); } else if em { l.cheio(r, 6.0, t.aberto); }
        // Uma tela em miniatura, com o widget no lugar.
        let tela = area(r.x + 4.0, r.y + 4.5, 22.0, 15.0);
        l.contorno(tela, 3.0, if on { BRANCO } else { t.fraco }, 1.2);
        let (c, f) = (((i - 1) % 3) as f32, ((i - 1) / 3) as f32);
        l.cheio(area(tela.x + 3.0 + c * 5.0, tela.y + 3.0 + f * 3.0, 6.0, 3.0), 1.0, if on { BRANCO } else { t.texto });
    }
    if v.ancora == 0 { l.texto("Onde você soltou", area(DIR - 15.0 - 9.0 * 32.0 - 128.0, m[4] - 10.0, 118.0, 20.0), 12.0, false, Lado::Dir, t.fraco); }
    interruptor(e, l, t, m[5], v.travado, Ed::Travar);
    if v.tem_colunas() { segmento(e, l, t, m[6], ["1", "2", "3", "4"].into_iter().zip(1..).map(|(n, i)| (n, Ed::Colunas(i), v.colunas == i)).collect(), false); }
    else if v.tem_direcao() { segmento(e, l, t, m[6], vec![("Deitado", Ed::Vertical(false), !v.vertical), ("Em pé", Ed::Vertical(true), v.vertical)], false); }
}
/// O que se arrasta: menor, maior e de quanto em quanto.
const FAIXAS: [(u32, u32, u32); 6] = [(60, 180, 5), (0, 100, 5), (0, 100, 5), (0, 8, 1), (0, 100, 5), (50, 200, 10)];
const TAMANHO: usize = 0; const FUNDO: usize = 1; const CANTOS: usize = 2; const ESPESSURA: usize = 3; const FUNDO_BOTOES: usize = 4; const FOLGA: usize = 5;
fn trilho(e: &mut Estado, l: &Tela, t: &Tema, meio: f32, n: usize, valor: u32, texto: String) {
    let (de, ate, _) = FAIXAS[n];
    let x = TRILHO.w * (valor - de) as f32 / (ate - de) as f32;
    let r = Area { y: meio - 12.0, ..TRILHO };
    let em = alvo(e, area(r.x - 9.0, r.y, r.w + 18.0, r.h), Ed::Deslizar(n));
    l.cheio(area(r.x, meio - 2.0, r.w, 4.0), 2.0, t.trilho);
    l.cheio(area(r.x, meio - 2.0, x, 4.0), 2.0, t.destaque);
    l.bola(r.x + x, meio + 1.0, 9.0, tinta(0x30000000));
    l.bola(r.x + x, meio, if em || e.ed.arrasto == Some(n) { 9.0 } else { 8.0 }, BRANCO);
    l.texto(&texto, area(DIR - 15.0 - 44.0, meio - 10.0, 44.0, 20.0), 12.0, false, Lado::Dir, t.fraco);
}
/// Bolinhas de cor: a primeira e o azul ou a do tema, a segunda a do cenario em uso, e as fixas.
fn paleta(e: &mut Estado, l: &Tela, t: &Tema, meio: f32, escolhida: u32, azul: bool, o: fn(u32) -> Ed) {
    let n = CORES.len() + 2;
    for i in 0..n {
        let r = area(DIR - 15.0 - (n - i) as f32 * 30.0 + 6.0, meio - 12.0, 24.0, 24.0);
        let (em, on) = (alvo(e, r, o(i as u32)), escolhida == i as u32);
        if on || em { l.contorno(area(r.x - 1.0, r.y - 1.0, 26.0, 26.0), 13.0, if on { t.destaque } else { t.trilho }, 2.0); }
        let b = area(r.x + 4.0, r.y + 4.0, 16.0, 16.0);
        match i { 0 if azul => l.cheio(b, 8.0, t.destaque), 0 => l.colorido(MEIO, area(b.x - 1.5, b.y - 1.5, 19.0, 19.0)), 1 => l.colorido(COR, b), i => l.cheio(b, 8.0, tinta(CORES[i - 2].1)) }
    }
}
unsafe fn deslizar(e: &mut Estado, n: usize, x: f32) {
    let (de, ate, passo) = FAIXAS[n];
    let f = ((x - TRILHO.x) / TRILHO.w).clamp(0.0, 1.0);
    let valor = de + ((ate - de) as f32 * f / passo as f32).round() as u32 * passo;
    let antes = e.aj.visual;
    let v = &mut e.aj.visual;
    *[&mut v.tamanho, &mut v.fundo, &mut v.cantos, &mut v.borda, &mut v.botoes, &mut v.folga][n] = valor;
    if e.aj.visual != antes { unsafe { colocar(e); } e.redesenhar(); }
}

fn janela(e: &Estado) -> HWND { HWND(e.ed.h as *mut _) }
/// Pela largura de verdade: em tela baixa a janela abre menor que o normal.
fn escala(h: HWND) -> f32 { let mut r = RECT::default(); unsafe { let _ = GetClientRect(h, &mut r); } if r.right > 0 { r.right as f32 / LARG } else { 1.0 } }
fn dentro(e: &Estado, l: LPARAM) -> (f32, f32) { let k = escala(janela(e)); (l.0 as i16 as f32 / k, (l.0 >> 16) as i16 as f32 / k) }
fn achar(e: &Estado, x: f32, y: f32) -> Option<Ed> { e.ed.alvos.iter().rev().find(|a| a.0.tem(x, y)).map(|a| a.1.clone()) }

/// Poe o campo no lugar, com a letra e o nome da pagina.
unsafe fn campo(e: &mut Estado) {
    unsafe {
        if e.ed.h == 0 { return; }
        let (k, f) = (escala(janela(e)), HWND(e.ed.campo as *mut _));
        let nova = CreateFontW(-(13.0 * k) as i32, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI Variable Text"));
        SendMessageW(f, WM_SETFONT, Some(WPARAM(nova.0 as usize)), Some(LPARAM(1)));
        let velha = std::mem::replace(&mut e.ed.fonte, nova.0 as isize);
        if velha != 0 { let _ = DeleteObject(HGDIOBJ(velha as *mut _)); }
        let c = e.claro;
        let q = campo_cor(c);
        let velho = std::mem::replace(&mut e.ed.pincel, CreateSolidBrush(COLORREF((q & 0xFF) << 16 | q & 0xFF00 | q >> 16 & 0xFF)).0 as isize);
        if velho != 0 { let _ = DeleteObject(HGDIOBJ(velho as *mut _)); }
        let _ = SetWindowPos(f, None, ((CAMPO.x + 8.0) * k) as i32, ((CAMPO.y + 4.0) * k) as i32, ((CAMPO.w - 16.0) * k) as i32, (18.0 * k) as i32, SWP_NOZORDER | SWP_NOACTIVATE);
        let nome = e.aj.cenario(e.ed.pagina).map(|c| c.nome.clone());
        MUDO.store(true, SeqCst);
        let _ = SetWindowTextW(f, PCWSTR(largo(nome.as_deref().unwrap_or("")).as_ptr()));
        MUDO.store(false, SeqCst);
        let _ = ShowWindow(f, if nome.is_some() { SW_SHOWNA } else { SW_HIDE });
        let _ = InvalidateRect(Some(f), None, true);
    }
}
unsafe fn ir_para(e: &mut Estado, p: u32) { e.ed.pagina = p; e.ed.apagar = false; e.ed.aviso = None; e.ed.junto = ajustes::abre_junto(); unsafe { campo(e); } e.redesenhar(); }

/// `qual` vazio abre no cenario em uso.
pub fn abrir(qual: Option<u32>) {
    unsafe {
        let Some(e) = da() else { return };
        e.reler();
        let p = qual.or(e.agora).or(e.aj.cenarios.first().map(|c| c.id)).unwrap_or(0);
        if e.ed.h == 0 {
            let Ok(eu) = GetModuleHandleW(None) else { return };
            let classe = if TESTE.load(SeqCst) { w!("MacTV.Cenarios.Teste") } else { w!("MacTV.Cenarios") };
            let icone = LoadIconW(Some(eu.into()), PCWSTR(3 as *const u16)).unwrap_or_default();
            // Na segunda vez a classe ja existe, e tudo bem.
            RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(mensagens), hInstance: eu.into(), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), hIcon: icone, hIconSm: icone, lpszClassName: classe, ..Default::default() });
            let m = MonitorFromWindow(e.hwnd(), MONITOR_DEFAULTTOPRIMARY);
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(m, &mut i);
            let (mut dx, mut dy) = (96, 96);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            let t = i.rcWork;
            let k = (dx as f32 / 96.0).min((t.bottom - t.top) as f32 / ALT);
            let (w, a) = ((LARG * k) as i32, (ALT * k) as i32);
            let Ok(h) = CreateWindowExW(WS_EX_APPWINDOW, classe, w!("MacTV"), WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN, t.left + (t.right - t.left - w) / 2, (t.top + (t.bottom - t.top - a) / 2).max(t.top), w, a, None, None, Some(eu.into()), None) else { return };
            let Ok(f) = CreateWindowExW(WINDOW_EX_STYLE(0), w!("EDIT"), None, WS_CHILD | WINDOW_STYLE(ES_AUTOHSCROLL as u32), 0, 0, 10, 10, Some(h), None, Some(eu.into()), None) else { let _ = DestroyWindow(h); return };
            SendMessageW(f, EM_SETLIMITTEXT, Some(WPARAM(24)), None);
            let Some(e) = da() else { return };
            (e.ed.h, e.ed.campo) = (h.0 as isize, f.0 as isize);
            vestir(h);
            let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND as *const _ as *const _, 4);
            let _ = DwmExtendFrameIntoClientArea(h, &MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 1, cyBottomHeight: 0 });
            let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED);
        }
        let Some(e) = da() else { return };
        ir_para(e, p);
        let h = janela(e);
        let _ = ShowWindow(h, if IsIconic(h).as_bool() { SW_RESTORE } else { SW_SHOW });
        let _ = SetForegroundWindow(h);
    }
}
/// Enter e Esc no campo do nome so saem dele.
pub fn tecla(m: &MSG) -> bool {
    unsafe {
        let Some(e) = da() else { return false };
        if e.ed.h == 0 || m.message != WM_KEYDOWN || m.hwnd.0 as isize != e.ed.campo || ![VK_RETURN.0, VK_ESCAPE.0].contains(&(m.wParam.0 as u16)) { return false; }
        let _ = SetFocus(Some(janela(e)));
        true
    }
}

unsafe fn fazer(h: HWND, o: Ed) {
    unsafe {
        let Some(e) = da() else { return };
        let p = e.ed.pagina;
        if o != Ed::Excluir { e.ed.apagar = false; }
        e.ed.aviso = None;
        match o {
            Ed::Fechar => { let _ = DestroyWindow(h); return; }
            Ed::Minimizar => { let _ = ShowWindow(h, SW_MINIMIZE); return; }
            Ed::Pagina(i) => return ir_para(e, i),
            Ed::Novo => { if let Some(i) = e.novo_cenario() { ir_para(e, i); let f = HWND(e.ed.campo as *mut _); let _ = SetFocus(Some(f)); SendMessageW(f, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1))); } return; }
            Ed::Usar => return e.ir(p),
            Ed::Junto => { let ligar = !e.ed.junto; if !ajustes::abrir_junto(ligar) { e.ed.aviso = Some("O Windows não deixou mudar isso.".into()); } e.ed.junto = ajustes::abre_junto(); return e.redesenhar(); }
            Ed::Deslizar(_) => return,
            Ed::Aba(x) => { e.ed.visual = x; return e.redesenhar(); }
            Ed::Modelo(_) | Ed::Vertical(_) | Ed::Colunas(_) | Ed::Parte(_) | Ed::TemaW(_) | Ed::Destaque(_) | Ed::FundoCor(_) | Ed::BordaCor(_) | Ed::Sempre(_) | Ed::Ancora(_) | Ed::Travar | Ed::Padrao => {
                let v = &mut e.aj.visual;
                match o {
                    Ed::Modelo(m) if m != v.modelo => *v = v.com_modelo(m),
                    Ed::Vertical(x) => v.vertical = x,
                    Ed::Colunas(n) => v.colunas = n,
                    Ed::Parte(i) => v.mostra[i] = !v.mostra[i],
                    Ed::TemaW(n) => v.tema = n,
                    Ed::Destaque(n) => v.destaque = n,
                    Ed::FundoCor(n) => v.fundo_cor = n,
                    // Escolher uma cor sem ter borda ja a poe.
                    Ed::BordaCor(n) => { v.borda_cor = n; if v.borda == 0 { v.borda = 2; } }
                    Ed::Sempre(x) => v.sempre = x,
                    // Clicar na escolhida solta: volta para onde estava.
                    Ed::Ancora(n) => v.ancora = if v.ancora == n { 0 } else { n },
                    Ed::Travar => v.travado = !v.travado,
                    // O modelo escolhido fica; o resto volta ao que ele traz.
                    Ed::Padrao => *v = Visual { ancora: v.ancora, ..Visual::default() }.com_modelo(v.modelo),
                    _ => {}
                }
            }
            // Durante uma troca o cenario nao muda por baixo dela.
            _ if e.ocupado.is_some() || e.pergunta.is_some() => { e.ed.aviso = Some("Responda primeiro se as telas ficaram certas.".into()); return e.redesenhar(); }
            Ed::Excluir if !e.ed.apagar => { e.ed.apagar = true; return e.redesenhar(); }
            Ed::Excluir => {
                e.aj.cenarios.retain(|c| c.id != p);
                e.reler();
                let i = e.agora.or(e.aj.cenarios.first().map(|c| c.id)).unwrap_or(0);
                if e.aj.atual == p { e.aj.atual = i; }
                // O Ctrl+Alt+T precisa de um outro para onde ir.
                if [p, e.aj.atual].contains(&e.aj.anterior) { e.aj.anterior = e.aj.cenarios.iter().map(|c| c.id).find(|c| *c != e.aj.atual).unwrap_or(0); }
                ir_para(e, i);
            }
            Ed::Subir | Ed::Descer => {
                let v = &mut e.aj.cenarios;
                if let Some(i) = v.iter().position(|c| c.id == p) { let j = if o == Ed::Subir { i.saturating_sub(1) } else { (i + 1).min(v.len() - 1) }; v.swap(i, j); }
            }
            Ed::Oculto => if let Some(c) = e.aj.cenario_mut(p) { c.oculto = !c.oculto; },
            Ed::Icone(i) => if let Some(c) = e.aj.cenario_mut(p) { c.icone = i; },
            Ed::Cor(i) => if let Some(c) = e.aj.cenario_mut(p) { c.cor = i; },
            Ed::Tela(t) => if let Some(c) = e.aj.cenario_mut(p) {
                if c.telas == [t.clone()] { e.ed.aviso = Some("Ao menos uma tela precisa ficar acesa.".into()); return e.redesenhar(); }
                if c.telas.contains(&t) { c.telas.retain(|x| *x != t); if c.principal == t { c.principal.clear(); } } else { c.telas.push(t); }
                c.aprovado = false;
                e.reler();
            },
            Ed::Principal => {
                let Some(c) = e.aj.cenario(p) else { return };
                let (telas, mapa) = (c.telas.clone(), telas::mapa(c, &c.telas, &e.aj));
                let itens: Vec<_> = telas.iter().zip(mapa).map(|(t, a)| item(Icone::Desenho(JANELA), e.aj.nome_da(t), a.0 == 0 && a.1 == 0)).collect();
                let marcado = itens.iter().position(|i| i.marcado);
                let Some(i) = menu::escolher(itens) else { return };
                if marcado == Some(i) { return; }
                let Some(c) = da().and_then(|e| e.aj.cenario_mut(p)) else { return };
                c.principal = telas[i].clone();
                c.aprovado = false;
            }
            Ed::Som => {
                let Some(c) = e.aj.cenario(p) else { return };
                let atual = c.som.clone();
                let nomes: Vec<String> = c.telas.iter().map(|t| e.aj.nome_da(t)).collect();
                let saidas = som::saidas();
                let mut v = vec![(String::new(), "Não mexer".to_string())];
                v.extend(nomes.iter().map(|n| (format!("tela:{n}"), format!("Sair por {n}"))));
                // As das telas ja estao acima: assim valem mesmo com a tela apagada agora.
                v.extend(saidas.into_iter().filter(|s| !nomes.iter().any(|n| s.1.contains(n.as_str()))));
                let itens: Vec<_> = v.iter().map(|x| item(Icone::Desenho(SOM), x.1.clone(), x.0 == atual)).collect();
                let Some(i) = menu::escolher(itens) else { return };
                if let Some(c) = da().and_then(|e| e.aj.cenario_mut(p)) { c.som = v[i].0.clone(); }
            }
            Ed::Tecla => {
                let atual = e.aj.cenario(p).map_or(0, |c| c.tecla);
                let itens: Vec<_> = (0..=8).map(|n| item(Icone::Desenho(TECLAS), if n == 0 { "Nenhum".to_string() } else { match e.aj.cenarios.iter().find(|c| c.tecla == n && c.id != p) { Some(c) => format!("Ctrl+Alt+F{n} (hoje é de {})", c.nome), None => format!("Ctrl+Alt+F{n}") } }, n == atual)).collect();
                let Some(i) = menu::escolher(itens) else { return };
                let Some(e) = da() else { return };
                for c in &mut e.aj.cenarios { if c.id == p { c.tecla = i as u32; } else if i > 0 && c.tecla == i as u32 { c.tecla = 0; } }
                if !e.atalhos(p) { if let Some(c) = e.aj.cenario_mut(p) { c.tecla = 0; } e.ed.aviso = Some(format!("Ctrl+Alt+F{i} já é de outro programa.")); }
            }
        }
        let Some(e) = da() else { return };
        e.aj.guardar();
        e.atalhos(0);
        colocar(e);
        e.redesenhar();
    }
}

unsafe extern "system" fn mensagens(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let padrao = || DefWindowProcW(h, m, w, l);
        // A janela toda e nossa: some a barra de titulo, ficam a sombra e os cantos.
        if m == WM_NCCALCSIZE && w.0 != 0 { return LRESULT(0); }
        let Some(e) = da() else { return padrao() };
        if e.ed.h != h.0 as isize { return padrao(); }
        match m {
            WM_PAINT => {
                let mut p = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut p);
                let mut r = RECT::default();
                let _ = GetClientRect(h, &mut r);
                let (l, fundo) = (e.tela.clone(), e.tema.fundo);
                if r.right > 0 { let _ = l.pintar(dc, r.right, r.bottom, r.right as f32 / LARG, fundo, || desenhar(e)); }
                let _ = EndPaint(h, &p);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_NCACTIVATE => return LRESULT(1),
            WM_NCHITTEST => {
                let mut p = POINT { x: l.0 as i16 as i32, y: (l.0 >> 16) as i16 as i32 };
                let _ = ScreenToClient(h, &mut p);
                let k = escala(h);
                let (x, y) = (p.x as f32 / k, p.y as f32 / k);
                return LRESULT(if y < FAIXA && achar(e, x, y).is_none() { HTCAPTION } else { HTCLIENT } as isize);
            }
            WM_NCLBUTTONDBLCLK => {}
            WM_MOUSEMOVE => {
                if !e.ed.segue { e.ed.segue = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }).is_ok(); }
                let (x, y) = dentro(e, l);
                if let Some(n) = e.ed.arrasto { deslizar(e, n, x); return LRESULT(0); }
                let s = achar(e, x, y);
                if s != e.ed.sobre { e.ed.sobre = s; let _ = InvalidateRect(Some(h), None, false); }
            }
            // WM_MOUSELEAVE
            0x02A3 => { e.ed.segue = false; e.ed.sobre = None; let _ = InvalidateRect(Some(h), None, false); }
            WM_LBUTTONDOWN => { let _ = SetFocus(Some(h)); let (x, y) = dentro(e, l); if let Some(Ed::Deslizar(n)) = achar(e, x, y) { e.ed.arrasto = Some(n); SetCapture(h); deslizar(e, n, x); } }
            WM_CAPTURECHANGED => { if e.ed.arrasto.take().is_some() { e.aj.guardar(); e.redesenhar(); } }
            WM_LBUTTONUP if e.ed.arrasto.is_some() => { let _ = ReleaseCapture(); }
            WM_LBUTTONUP => { let (x, y) = dentro(e, l); if let Some(o) = achar(e, x, y) { fazer(h, o); } }
            WM_KEYDOWN if w.0 as u16 == VK_ESCAPE.0 => { let _ = DestroyWindow(h); }
            WM_COMMAND if (w.0 >> 16) as u32 == EN_CHANGE && !MUDO.load(SeqCst) => {
                let mut b = [0u16; 64];
                GetWindowTextW(HWND(e.ed.campo as *mut _), &mut b);
                let nome = de_largo(&b).trim().to_string();
                let p = e.ed.pagina;
                // Vazio nao vale: fica o ultimo nome.
                if !nome.is_empty() { if let Some(c) = e.aj.cenario_mut(p) { c.nome = nome; } e.aj.guardar(); e.redesenhar(); }
            }
            WM_CTLCOLOREDIT => {
                let dc = HDC(w.0 as *mut _);
                let q = campo_cor(e.claro);
                SetTextColor(dc, COLORREF(if e.claro { 0x001F1D1D } else { 0x00FFFFFF }));
                SetBkColor(dc, COLORREF((q & 0xFF) << 16 | q & 0xFF00 | q >> 16 & 0xFF));
                return LRESULT(e.ed.pincel);
            }
            WM_DPICHANGED => { let r = *(l.0 as *const RECT); let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }; let _ = GetMonitorInfoW(MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST), &mut i); let k = ((w.0 & 0xFFFF) as f32 / 96.0).min((i.rcWork.bottom - i.rcWork.top) as f32 / ALT); let _ = SetWindowPos(h, None, r.left, r.top, (LARG * k) as i32, (ALT * k) as i32, SWP_NOZORDER | SWP_NOACTIVATE); campo(e); e.redesenhar(); }
            WM_SETTINGCHANGE => { vestir(h); campo(e); e.redesenhar(); }
            WM_DESTROY => {
                for o in [std::mem::take(&mut e.ed.fonte), std::mem::take(&mut e.ed.pincel)] { if o != 0 { let _ = DeleteObject(HGDIOBJ(o as *mut _)); } }
                e.ed = Editor::default();
            }
            _ => return padrao(),
        }
        LRESULT(0)
    }
}

pub fn foto_visual(e: &mut Estado, arquivo: &str) -> windows::core::Result<()> { e.ed.visual = true; let r = foto(e, arquivo, WIDGET); e.ed.visual = false; r }
pub fn foto(e: &mut Estado, arquivo: &str, pagina: u32) -> windows::core::Result<()> {
    e.ed.pagina = pagina;
    foto_bmp(arquivo, LARG as i32, ALT as i32, |dc, w, h| { let (l, f) = (e.tela.clone(), e.tema.fundo); let _ = l.pintar(dc, w, h, 1.0, f, || desenhar(e)); })
}
