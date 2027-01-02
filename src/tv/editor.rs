//! Os Ajustes do MacTV, na janela de `central.rs`: os cenarios, o widget e o resto. Mudou, valeu.
//! A pagina trabalha numa copia, e cada mudanca vai para a linha do MacTV, que a guarda e a poe na tela.
use crate::idioma::{tr, trf};
use crate::central::{self, App, LADO, Secao, TOPO};
use crate::files::campo::{Campo, Fez};
use crate::snap::peca::{E, Jan, Peca, Zona, adiar, modal, teclas};
use crate::tela::*;
use crate::tv::ajustes::{self, Ajustes, MAXIMO};
use crate::tv::janela::*;
use crate::tv::menu::{self, Icone, item};
use crate::tv::som;
use crate::tv::telas;
use crate::tv::widget::{self, MODELOS, PARTES, Visual};
use std::sync::Mutex;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

/// As paginas que nao sao de um cenario; a de ajustes e a 0.
pub const WIDGET: u32 = u32::MAX;
const LINHA: f32 = central::LINHA;
/// Onde as linhas comecam e terminam, e onde termina o que esta dentro delas.
const X: f32 = LADO + 24.0; const DIR: f32 = central::LARGO - 25.0; const PONTA: f32 = DIR - 12.0;
const VERMELHO: Tinta = tinta(0xFFE0352B);
/// O campo do nome, ja dentro da caixa desenhada.
const CAMPO: Area = area(PONTA - 230.0, TOPO + 240.0 + 2.0 + 6.0, 230.0, 26.0);
/// O trilho de quem se arrasta: tamanho e fundo.
const TRILHO: Area = area(PONTA - 262.0, 0.0, 210.0, 24.0);

// Icones dos menus, na grade de 24 do MacBar.
pub const LAPIS: &str = "O|M4,20L5.2,14.8L15.4,4.6L19.4,8.6L9.2,18.8Z;R|M16.4,3.6L17.8,2.2L21.8,6.2L20.4,7.6Z";
pub const COR: &str = "K|M12,2A10,10 0 0 1 22,12H12Z;B|M22,12A10,10 0 0 1 12,22V12Z;G|M12,22A10,10 0 0 1 2,12H12Z;Y|M2,12A10,10 0 0 1 12,2V12Z";
const JANELA: &str = "S|M4.5,3H19.5A2.5,2.5 0 0 1 22,5.5V18.5A2.5,2.5 0 0 1 19.5,21H4.5A2.5,2.5 0 0 1 2,18.5V5.5A2.5,2.5 0 0 1 4.5,3Z;D|M4.5,3H19.5A2.5,2.5 0 0 1 22,5.5V8.5H2V5.5A2.5,2.5 0 0 1 4.5,3Z";
const SOM: &str = "B|M3,9H7L13,4V20L7,15H3Z;S~2.2|M16,8.8A4.5,4.5 0 0 1 16,15.2;S~2.2|M18.6,6A8.4,8.4 0 0 1 18.6,18";
const TECLAS: &str = "M|M4.5,5H19.5A2.5,2.5 0 0 1 22,7.5V16.5A2.5,2.5 0 0 1 19.5,19H4.5A2.5,2.5 0 0 1 2,16.5V7.5A2.5,2.5 0 0 1 4.5,5Z;W|M5,8H7.4V10.2H5ZM9,8H11.4V10.2H9ZM13,8H15.4V10.2H13ZM17,8H19.4V10.2H17Z;S|M7.5,14.2H16.5V16.4H7.5Z";
const MEIO: &str = "M|M12,2A10,10 0 1 1 11.99,2Z;W|M12,4A8,8 0 0 1 12,20Z";
pub const ENERGIA: &str = "R~2.9|M7.2,5.6A8.3,8.3 0 1 0 16.8,5.6;O~2.9|M12,2.8V11";
pub const SAIR: &str = "R|M12,2A10,10 0 1 1 11.99,2Z;W~2.3|M8.4,8.4L15.6,15.6M15.6,8.4L8.4,15.6";

#[derive(Clone, PartialEq, Debug)]
enum Ed { Usar, Tela(String), Icone(usize), Cor(usize), Principal, Som, Tecla, Subir, Descer, Excluir, Junto, Oculto, Nome,
    Modelo(u32), Deslizar(usize), Vertical(bool), Colunas(u32), Parte(usize), TemaW(u32), Destaque(u32), FundoCor(u32), BordaCor(u32), Aba(bool), Sempre(bool), Ancora(u32), Travar, Padrao }
#[derive(Default)]
pub struct Editor {
    /// 0 e a pagina de ajustes.
    pagina: u32,
    alvos: Vec<(Area, Ed)>, sobre: Option<Ed>, arrasto: Option<usize>, campo: Campo, escreve: bool,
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
    let k = area(PONTA - 38.0, meio - 11.0, 38.0, 22.0);
    alvo(e, k, o);
    l.cheio(k, 11.0, if on { t.destaque } else { t.trilho });
    l.bola(k.x + if on { 27.0 } else { 11.0 }, k.y + 11.0, 9.0, BRANCO);
}
/// Opcoes lado a lado, a escolhida em azul. Com `varias`, cada uma liga e desliga sozinha.
fn segmento(e: &mut Estado, l: &Tela, t: &Tema, meio: f32, itens: Vec<(&str, Ed, bool)>, varias: bool) { segmento_em(e, l, t, PONTA, meio, itens, varias) }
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
fn grupo(l: &Tela, t: &Tema, y: f32, linhas: &[&str]) -> Vec<f32> {
    let a = area(X, y, DIR - X, linhas.len() as f32 * LINHA + 4.0);
    central::cartao(l, t, a);
    linhas.iter().enumerate().map(|(i, nome)| central::linha(l, t, a, i, nome).1).collect()
}
fn nome_do_som(s: &str) -> String {
    if s.is_empty() { return tr("Não mexer").into(); }
    if let Some(t) = s.strip_prefix("tela:") { return trf("Sair por {0}", &[t]); }
    som::saidas().into_iter().find(|x| x.0 == s).map_or_else(|| tr("Saída desligada agora").into(), |x| x.1)
}

fn desenhar(e: &mut Estado, l: &Tela) {
    e.ed.alvos.clear();
    let (t, p, x, n) = (central::tema(), e.ed.pagina, X, e.aj.cenarios.len());
    let c = e.aj.cenario(p).cloned();
    central::nome_da_pagina(l, &t, c.as_ref().map_or(if p == WIDGET { tr("Widget") } else { tr("Ajustes") }, |c| &c.nome));
    if p == WIDGET { return pagina_widget(e, l, &t); }
    let Some(c) = c else {
        let m = grupo(l, &t, TOPO, &[tr("Iniciar com o Windows"), tr("Alternar entre os dois últimos cenários"), tr("Versão")]);
        let junto = e.ed.junto;
        interruptor(e, l, &t, m[0], junto, Ed::Junto);
        for (n, s) in [(1, "Ctrl+Alt+T"), (2, env!("CARGO_PKG_VERSION"))] { l.texto(s, area(PONTA - 200.0, m[n] - 19.0, 200.0, LINHA), 13.0, false, Lado::Dir, t.fraco); }
        if let Some(a) = &e.ed.aviso { l.texto(a, area(x + 2.0, TOPO + 124.0, 600.0, 20.0), 12.0, false, Lado::Esq, t.alerta); }
        return;
    };

    // Usar agora
    let uso = e.agora == Some(c.id) && c.aprovado;
    let r = area(DIR - 30.0 - 110.0, 20.0, 110.0, 30.0);
    if uso { l.cheio(r, 15.0, t.cartao); l.texto(tr("Em uso"), r, 12.5, false, Lado::Meio, t.fraco); }
    else { let em = alvo(e, r, Ed::Usar); l.cheio(r, 15.0, Tinta { a: if em { 0.85 } else { 1.0 }, ..t.destaque }); l.texto(tr("Usar agora"), r, 12.5, true, Lado::Meio, BRANCO); }

    // As telas: as conectadas e as que o cenario conhece, mesmo desligadas da tomada.
    let quadro = area(x, TOPO, DIR - x, 230.0);
    central::cartao(l, &t, quadro);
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
        let sub = if !tem { tr("não responde").into() } else if !on { tr("apagada").into() } else { format!("{}×{}", a.2, a.3) };
        l.texto(&sub, area(m.x + 2.0, topo + partes.len() as f32 * 16.0, m.w - 4.0, 16.0), menor, false, Lado::Meio, fraca);
    }
    let (dica, cor) = match &e.ed.aviso { Some(a) => (a.clone(), t.alerta), None => (String::new(), t.fraco) };
    l.texto(&dica, area(quadro.x + 15.0, quadro.y + quadro.h - 30.0, quadro.w - 30.0, 20.0), 12.0, false, Lado::Meio, cor);

    let dir = PONTA;
    let m = grupo(&l, &t, TOPO + 240.0, &[tr("Nome"), tr("Ícone"), tr("Cor")]);
    l.cheio(CAMPO, 7.0, tinta(campo_cor(e.claro)));
    alvo(e, CAMPO, Ed::Nome);
    let escreve = e.ed.escreve;
    if escreve { l.contorno(CAMPO, 7.0, t.destaque, 1.5); } else { l.contorno(CAMPO, 7.0, t.borda, 1.0); }
    e.ed.campo.pintar(l, &t, area(CAMPO.x + 9.0, CAMPO.y, CAMPO.w - 18.0, CAMPO.h), 13.0, escreve, true, false);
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
    let m = grupo(&l, &t, TOPO + 368.0, &[tr("Tela principal"), tr("Som"), tr("Atalho§teclas"), tr("Mostrar no widget"), tr("Posição no widget")]);
    interruptor(e, &l, &t, m[3], !c.oculto, Ed::Oculto);
    let nome = principal.map_or(tr("Nenhuma").into(), |p| e.aj.nome_da(&p));
    capsula(e, &l, &t, dir, m[0], &format!("{nome}  ⌄"), Ed::Principal);
    let s = nome_do_som(&c.som);
    capsula(e, &l, &t, dir, m[1], &format!("{s}  ⌄"), Ed::Som);
    capsula(e, &l, &t, dir, m[2], &if c.tecla == 0 { format!("{}  ⌄", tr("Nenhum")) } else { format!("Ctrl+Alt+F{}  ⌄", c.tecla) }, Ed::Tecla);
    let fim = capsula(e, &l, &t, dir, m[4], tr("Depois§ordem"), Ed::Descer);
    capsula(e, &l, &t, fim, m[4], tr("Antes"), Ed::Subir);
    if n > 1 {
        let nome = if e.ed.apagar { tr("Clique de novo para excluir") } else { tr("Excluir cenário") };
        let r = area(x, TOPO + 574.0, l.medida(nome, 12.5, false).ceil() + 32.0, 30.0);
        let em = alvo(e, r, Ed::Excluir);
        l.cheio(r, 15.0, if e.ed.apagar { VERMELHO } else if em { t.aberto } else { t.sobre });
        l.texto(nome, r, 12.5, false, Lado::Meio, if e.ed.apagar { BRANCO } else if e.claro { VERMELHO } else { tinta(0xFFFF6B62) });
    }
}

/// Os modelos com os cenarios da pessoa dentro, e o que se pode mudar no escolhido.
fn pagina_widget(e: &mut Estado, l: &Tela, t: &Tema) {
    let v = e.aj.visual;
    let r = area(DIR - 30.0 - 126.0, 20.0, 126.0, 30.0);
    let em = alvo(e, r, Ed::Padrao);
    l.cheio(r, 15.0, if em { t.aberto } else { t.sobre });
    l.texto(tr("Restaurar padrão"), r, 12.5, false, Lado::Meio, t.texto);
    let x = X;
    const W: f32 = (DIR - X - 30.0) / 4.0;
    for (i, nome) in MODELOS.iter().enumerate() {
        let i = i as u32;
        // A segunda fileira tem tres: fica centrada.
        let r = area(x + (i % 4) as f32 * (W + 10.0) + if i > 3 { (W + 10.0) / 2.0 } else { 0.0 }, TOPO + (i / 4) as f32 * 112.0, W, 104.0);
        let em = alvo(e, r, Ed::Modelo(i));
        let on = v.modelo == i;
        l.cheio(r, 12.0, if em { t.sobre } else { t.cartao });
        if on { l.contorno(r, 12.0, t.destaque, 2.0); }
        let m = Visual { fundo: 100, ..if on { v } else { v.com_modelo(i) } };
        let p = widget::planta(l, e, &m, true);
        let k = ((W - 18.0) / p.w).min(64.0 / p.h).min(0.8);
        l.em(r.x + (W - p.w * k) / 2.0, r.y + 9.0 + (64.0 - p.h * k) / 2.0, k, || widget::desenhar(l, e, &m, &p, true));
        l.texto(tr(*nome), area(r.x, r.y + 79.0, W, 20.0), 12.5, on, Lado::Meio, if on { t.destaque } else { t.texto });
    }
    // Duas abas, no alto: o que muda de lugar e o que muda de cara.
    let visual = e.ed.visual;
    segmento_em(e, l, t, r.x - 14.0, 35.0, vec![(tr("Layout"), Ed::Aba(false), !visual), (tr("Visual"), Ed::Aba(true), visual)], false);
    let y = TOPO + 230.0;
    if visual {
        let mut linhas = vec![tr("Tema"), tr("Cor do escolhido"), tr("Fundo"), tr("Cor do fundo"), tr("Cantos"), tr("Borda"), tr("Cor da borda")];
        if v.tem_botoes() { linhas.push(tr("Fundo dos botões")); }
        let m = grupo(l, t, y, &linhas);
        segmento(e, l, t, m[0], [tr("Do Windows"), tr("Claro"), tr("Escuro")].into_iter().zip(0..).map(|(n, i)| (n, Ed::TemaW(i), v.tema == i)).collect(), false);
        paleta(e, l, t, m[1], v.destaque, true, Ed::Destaque);
        trilho(e, l, t, m[2], FUNDO, v.fundo, if v.fundo == 0 { tr("Sem").into() } else { format!("{}%", v.fundo) });
        paleta(e, l, t, m[3], v.fundo_cor, false, Ed::FundoCor);
        trilho(e, l, t, m[4], CANTOS, v.cantos, if v.cantos == 0 { tr("Retos").into() } else { format!("{}%", v.cantos) });
        trilho(e, l, t, m[5], ESPESSURA, v.borda, if v.borda == 0 { tr("Sem").into() } else { format!("{} px", crate::task::comum::num(v.borda as f64 / 2.0, v.borda as usize % 2)) });
        paleta(e, l, t, m[6], v.borda_cor, false, Ed::BordaCor);
        if v.tem_botoes() { trilho(e, l, t, m[7], FUNDO_BOTOES, v.botoes, if v.botoes == 0 { tr("Sem").into() } else { format!("{}%", v.botoes) }); }
        return;
    }
    let mut linhas = vec![tr("Tamanho"), tr("Espaçamento"), tr("Mostrar"), tr("Onde fica"), tr("Posição"), tr("Travar no lugar")];
    if v.tem_colunas() || v.tem_direcao() { linhas.push(if v.tem_colunas() { tr("Colunas") } else { tr("Direção") }); }
    let m = grupo(l, t, y, &linhas);
    trilho(e, l, t, m[0], TAMANHO, v.tamanho, format!("{}%", v.tamanho));
    trilho(e, l, t, m[1], FOLGA, v.folga, format!("{}%", v.folga));
    segmento(e, l, t, m[2], (0..PARTES.len()).filter(|i| v.usa(*i)).map(|i| (tr(PARTES[i]), Ed::Parte(i), v.mostra[i])).collect(), true);
    segmento(e, l, t, m[3], vec![(tr("Na área de trabalho"), Ed::Sempre(false), !v.sempre), (tr("Sempre à frente"), Ed::Sempre(true), v.sempre)], false);
    for i in 1..=9u32 {
        let r = area(PONTA - (10 - i) as f32 * 32.0 + 2.0, m[4] - 12.0, 30.0, 24.0);
        let (em, on) = (alvo(e, r, Ed::Ancora(i)), v.ancora == i);
        if on { l.cheio(r, 6.0, t.destaque); } else if em { l.cheio(r, 6.0, t.aberto); }
        // Uma tela em miniatura, com o widget no lugar.
        let tela = area(r.x + 4.0, r.y + 4.5, 22.0, 15.0);
        l.contorno(tela, 3.0, if on { BRANCO } else { t.fraco }, 1.2);
        let (c, f) = (((i - 1) % 3) as f32, ((i - 1) / 3) as f32);
        l.cheio(area(tela.x + 3.0 + c * 5.0, tela.y + 3.0 + f * 3.0, 6.0, 3.0), 1.0, if on { BRANCO } else { t.texto });
    }
    if v.ancora == 0 { l.texto(tr("Onde você soltou"), area(PONTA - 9.0 * 32.0 - 128.0, m[4] - 10.0, 118.0, 20.0), 12.0, false, Lado::Dir, t.fraco); }
    interruptor(e, l, t, m[5], v.travado, Ed::Travar);
    if v.tem_colunas() { segmento(e, l, t, m[6], ["1", "2", "3", "4"].into_iter().zip(1..).map(|(n, i)| (n, Ed::Colunas(i), v.colunas == i)).collect(), false); }
    else if v.tem_direcao() { segmento(e, l, t, m[6], vec![(tr("Deitado"), Ed::Vertical(false), !v.vertical), (tr("Em pé"), Ed::Vertical(true), v.vertical)], false); }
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
    l.texto(&texto, area(PONTA - 44.0, meio - 10.0, 44.0, 20.0), 12.0, false, Lado::Dir, t.fraco);
}
/// Bolinhas de cor: a primeira e o azul ou a do tema, a segunda a do cenario em uso, e as fixas.
fn paleta(e: &mut Estado, l: &Tela, t: &Tema, meio: f32, escolhida: u32, azul: bool, o: fn(u32) -> Ed) {
    let n = CORES.len() + 2;
    for i in 0..n {
        let r = area(PONTA - (n - i) as f32 * 30.0 + 6.0, meio - 12.0, 24.0, 24.0);
        let (em, on) = (alvo(e, r, o(i as u32)), escolhida == i as u32);
        if on || em { l.contorno(area(r.x - 1.0, r.y - 1.0, 26.0, 26.0), 13.0, if on { t.destaque } else { t.trilho }, 2.0); }
        let b = area(r.x + 4.0, r.y + 4.0, 16.0, 16.0);
        match i { 0 if azul => l.cheio(b, 8.0, t.destaque), 0 => l.colorido(MEIO, area(b.x - 1.5, b.y - 1.5, 19.0, 19.0)), 1 => l.colorido(COR, b), i => l.cheio(b, 8.0, tinta(CORES[i - 2].1)) }
    }
}
fn deslizar(e: &mut Estado, n: usize, x: f32) {
    let (de, ate, passo) = FAIXAS[n];
    let f = ((x - TRILHO.x) / TRILHO.w).clamp(0.0, 1.0);
    let valor = de + ((ate - de) as f32 * f / passo as f32).round() as u32 * passo;
    let antes = e.aj.visual;
    let v = &mut e.aj.visual;
    *[&mut v.tamanho, &mut v.fundo, &mut v.cantos, &mut v.borda, &mut v.botoes, &mut v.folga][n] = valor;
    if e.aj.visual != antes { levar(e, 0); }
}

fn achar(e: &Estado, x: f32, y: f32) -> Option<Ed> { e.ed.alvos.iter().rev().find(|a| a.0.tem(x, y)).map(|a| a.1.clone()) }
/// Vazio abre onde estava; senao, neste cenario ou em `WIDGET`.
pub fn abrir(qual: Option<u32>) { central::abrir(App::Tv, qual); }
/// O que a linha do MacTV tem a dizer.
static RECADO: Mutex<Option<String>> = Mutex::new(None);
pub fn avisar(t: String) { *RECADO.lock().unwrap() = Some(t); central::mudou(App::Tv); }
/// O item escolhido num menu, e de qual.
static ESCOLHA: Mutex<Option<(Ed, usize)>> = Mutex::new(None);
const ESCOLHEU: usize = 2;
/// Manda a copia para o MacTV. Com ele fechado, so guarda.
fn levar(e: &mut Estado, olhar: u32) { if aberto() { receber(e.aj.cenarios.clone(), e.aj.visual, olhar); } else { acertar_ids(&mut e.aj, None); e.aj.guardar(); } }
fn ir_para(e: &mut Estado, p: u32) { e.ed.pagina = p; e.ed.apagar = false; e.ed.aviso = None; e.ed.escreve = false; e.ed.junto = ajustes::abre_junto(); let n = e.aj.cenario(p).map_or(String::new(), |c| c.nome.clone()); e.ed.campo.por(&n); }
fn escolher(j: Jan, o: Ed, itens: Vec<menu::Item>) { adiar(move || if let Some(i) = modal(|| unsafe { menu::escolher(itens) }) { *ESCOLHA.lock().unwrap() = Some((o, i)); j.avisar(ESCOLHEU); }); }
/// As saidas de som que um cenario pode pedir.
fn sons(e: &Estado, c: &ajustes::Cenario) -> Vec<(String, String)> {
    let nomes: Vec<String> = c.telas.iter().map(|t| e.aj.nome_da(t)).collect();
    let mut v = vec![(String::new(), tr("Não mexer").to_string())];
    v.extend(nomes.iter().map(|n| (format!("tela:{n}"), trf("Sair por {0}", &[n]))));
    // As das telas ja estao acima: assim valem mesmo com a tela apagada agora.
    v.extend(som::saidas().into_iter().filter(|s| !nomes.iter().any(|n| s.1.contains(n.as_str()))));
    v
}

/// `veio`: o que se escolheu no menu desta linha; sem ele, o menu abre.
fn fazer(j: Jan, e: &mut Estado, o: Ed, veio: Option<usize>) {
        let mut olhar = 0;
        let p = e.ed.pagina;
        if o != Ed::Excluir { e.ed.apagar = false; }
        e.ed.aviso = None;
        match o {
            Ed::Nome | Ed::Deslizar(_) => return,
            Ed::Usar => return crate::casa::pedir_tv(Pedido::Ir(p)),
            Ed::Junto => { let ligar = !e.ed.junto; if !ajustes::abrir_junto(ligar) { e.ed.aviso = Some(tr("O Windows não deixou mudar isso.").into()); } e.ed.junto = ajustes::abre_junto(); return; }
            Ed::Aba(x) => { e.ed.visual = x; return; }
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
            _ if em_troca() => { e.ed.aviso = Some(tr("Responda primeiro se as telas ficaram certas.").into()); return; }
            Ed::Excluir if !e.ed.apagar => { e.ed.apagar = true; return; }
            Ed::Excluir => {
                e.aj.cenarios.retain(|c| c.id != p);
                e.reler();
                let i = e.agora.or(e.aj.cenarios.first().map(|c| c.id)).unwrap_or(0);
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
                if c.telas == [t.clone()] { e.ed.aviso = Some(tr("Ao menos uma tela precisa ficar acesa.").into()); return; }
                if c.telas.contains(&t) { c.telas.retain(|x| *x != t); if c.principal == t { c.principal.clear(); } } else { c.telas.push(t); }
                c.aprovado = false;
                e.reler();
            },
            Ed::Principal => {
                let Some(c) = e.aj.cenario(p) else { return };
                let (telas, mapa) = (c.telas.clone(), telas::mapa(c, &c.telas, &e.aj));
                let itens: Vec<_> = telas.iter().zip(mapa).map(|(t, a)| item(Icone::Desenho(JANELA), e.aj.nome_da(t), a.0 == 0 && a.1 == 0)).collect();
                let marcado = itens.iter().position(|i| i.marcado);
                let Some(i) = veio else { return escolher(j, o, itens) };
                if marcado == Some(i) || i >= telas.len() { return; }
                let Some(c) = e.aj.cenario_mut(p) else { return };
                c.principal = telas[i].clone();
                c.aprovado = false;
            }
            Ed::Som => {
                let Some(c) = e.aj.cenario(p) else { return };
                let (atual, v) = (c.som.clone(), sons(e, c));
                let Some(i) = veio else { return escolher(j, o, v.iter().map(|x| item(Icone::Desenho(SOM), x.1.clone(), x.0 == atual)).collect()) };
                if let (Some(c), Some(x)) = (e.aj.cenario_mut(p), v.get(i)) { c.som = x.0.clone(); }
            }
            Ed::Tecla => {
                let atual = e.aj.cenario(p).map_or(0, |c| c.tecla);
                let itens: Vec<_> = (0..=8).map(|n| item(Icone::Desenho(TECLAS), if n == 0 { tr("Nenhum").to_string() } else { match e.aj.cenarios.iter().find(|c| c.tecla == n && c.id != p) { Some(c) => trf("Ctrl+Alt+F{0} (hoje é de {1})", &[&n.to_string(), &c.nome]), None => format!("Ctrl+Alt+F{n}") } }, n == atual)).collect();
                let Some(i) = veio else { return escolher(j, o, itens) };
                for c in &mut e.aj.cenarios { if c.id == p { c.tecla = i as u32; } else if i > 0 && c.tecla == i as u32 { c.tecla = 0; } }
                olhar = p;
            }
        }
        levar(e, olhar);
}

/// A pagina do MacTV na janela dos Ajustes.
pub struct Cenarios { e: Estado }
pub fn nova() -> Cenarios { let mut e = Estado::novo(Ajustes::abrir()).expect("sem desenho"); e.reler(); let p = e.agora.or(e.aj.cenarios.first().map(|c| c.id)).unwrap_or(0); ir_para(&mut e, p); Cenarios { e } }
impl Cenarios {
    /// As paginas na ordem da coluna; vazio e o "Novo cenario".
    fn ordem(&self) -> Vec<Option<u32>> { let c = &self.e.aj.cenarios; c.iter().map(|c| Some(c.id)).chain((c.len() < MAXIMO).then_some(None)).chain([Some(WIDGET), Some(0)]).collect() }
    fn recarregar(&mut self) {
        if self.e.ed.arrasto.is_some() { return; }
        let nome = self.e.ed.escreve;
        self.e.aj = Ajustes::abrir();
        self.e.reler();
        let p = self.e.ed.pagina;
        if p != 0 && p != WIDGET && self.e.aj.cenario(p).is_none() { let i = self.e.aj.cenarios.first().map_or(0, |c| c.id); ir_para(&mut self.e, i); } else if !nome { let n = self.e.aj.cenario(p).map_or(String::new(), |c| c.nome.clone()); self.e.ed.campo.por(&n); }
    }
    fn digitou(&mut self, f: Fez) {
        if matches!(f, Fez::Enter | Fez::Esc) { self.e.ed.escreve = false; return; }
        if f != Fez::Mudou { return; }
        let t: String = self.e.ed.campo.texto().chars().take(24).collect();
        if t.len() < self.e.ed.campo.texto().len() { self.e.ed.campo.por(&t); }
        let (nome, p) = (t.trim().to_string(), self.e.ed.pagina);
        // Vazio nao vale: fica o ultimo nome.
        if !nome.is_empty() { if let Some(c) = self.e.aj.cenario_mut(p) { c.nome = nome; } levar(&mut self.e, 0); }
    }
}
impl central::Pagina for Cenarios {
    fn secoes(&self) -> Vec<Secao> {
        let c = &self.e.aj.cenarios;
        let azulejo = |nome: &str, s, cores| Secao { nome: nome.into(), icone: central::Icone::Azulejo(s, cores) };
        c.iter().map(|c| azulejo(&c.nome, ICONES[c.icone], CORES[c.cor])).chain((c.len() < MAXIMO).then(|| Secao { nome: tr("Novo cenário").into(), icone: central::Icone::Simbolo("\u{E710}") })).chain([azulejo(tr("Widget"), "\u{E771}", LOGO), azulejo(tr("Ajustes"), "\u{E713}", CORES[6])]).collect()
    }
    fn aba(&self) -> usize { let p = self.e.ed.pagina; self.ordem().iter().position(|x| *x == Some(p)).unwrap_or(0) }
    fn ir(&mut self, _: Jan, n: usize) {
        match self.ordem().get(n) {
            Some(Some(p)) => ir_para(&mut self.e, *p),
            Some(None) => if let Some(i) = self.e.novo_cenario() { levar(&mut self.e, 0); ir_para(&mut self.e, i); self.e.ed.escreve = true; self.e.ed.campo.todo(); },
            None => {}
        }
    }
    fn de_fora(&mut self, q: u32) -> usize { self.recarregar(); self.ordem().iter().position(|x| *x == Some(q)).unwrap_or(0) }
}
impl Peca for Cenarios {
    fn pintar(&mut self, d: &Tela, _: f32, _: f32) { self.e.claro = crate::ajustes::tema_claro(); self.e.tema = central::tema(); desenhar(&mut self.e, d); }
    fn evento(&mut self, j: Jan, o: E) -> bool {
        let e = &mut self.e;
        match o {
            E::Move(x, _) if e.ed.campo.puxar(x) => {}
            E::Move(x, y) => { if let Some(n) = e.ed.arrasto { deslizar(e, n, x); } else { let s = achar(e, x, y); if s == e.ed.sobre { return true; } e.ed.sobre = s; } }
            E::Saiu => if e.ed.sobre.take().is_none() { return true; },
            E::Desce(x, y, dupla) => match achar(e, x, y) {
                Some(Ed::Nome) => { e.ed.escreve = true; e.ed.campo.apertar(x, dupla, teclas().1); }
                o => { e.ed.escreve = false; if let Some(Ed::Deslizar(n)) = o { e.ed.arrasto = Some(n); deslizar(e, n, x); } }
            },
            E::Sobe(x, y) => { e.ed.campo.soltar(); if e.ed.arrasto.take().is_none() { if let Some(o) = achar(e, x, y) { fazer(j, e, o, None); } } }
            E::Tecla(k) if e.ed.escreve => { let (c, s, _) = teclas(); let f = e.ed.campo.tecla(k, c, s); self.digitou(f); }
            E::Letra(c) if e.ed.escreve => { let f = e.ed.campo.letra(c); self.digitou(f); }
            E::Tecla(VK_ESCAPE) => j.fechar(),
            E::Tempo(ESCOLHEU) => if let Some((o, i)) = ESCOLHA.lock().unwrap().take() { fazer(j, e, o, Some(i)); },
            E::Tempo(central::MUDOU) => { self.recarregar(); if let Some(t) = RECADO.lock().unwrap().take() { self.e.ed.aviso = Some(t); } }
            E::Foco(false) => e.ed.escreve = false,
            E::Foco(true) | E::Medida | E::Tema => {}
            _ => return false,
        }
        j.redesenhar();
        true
    }
    fn cursor(&self) -> PCWSTR { match self.e.ed.sobre { Some(Ed::Nome) => IDC_IBEAM, Some(_) => IDC_HAND, None => IDC_ARROW } }
    fn zona(&self, x: f32, y: f32) -> Zona { central::no_topo(y, achar(&self.e, x, y).is_none()) }
}
