//! O desenho da janela do MacView, e onde cada botao ficou.
use crate::idioma::{tr, trf};
use super::arquivos::{nome, video};
use super::icones as ic;
use super::janela::{Acao, Estado, Folha};
use super::video::relogio;
use crate::tela::*;
use std::mem::ManuallyDrop;
use windows::Win32::Graphics::Direct2D::*;
use windows::core::Interface;
use windows_numerics::Matrix3x2;

pub const TOPO: f32 = 54.0;
pub const FITA: f32 = 65.0;
pub const CELULA: f32 = 52.0;
pub const MOLDURA: f32 = 46.0;
enum Miolo<'a> { Icone(&'a str), Simbolo(&'a str, f32), Texto(&'a str) }

/// O que e desenhado dentro aparece com esta forca.
fn com_forca(d: &Tela, forca: f32, a: Area, f: impl FnOnce()) {
    if forca < 0.004 { return; }
    if forca > 0.996 { f(); return; }
    let p = D2D1_LAYER_PARAMETERS { contentBounds: a.d2d(), geometricMask: ManuallyDrop::new(None), maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, maskTransform: Matrix3x2::identity(), opacity: forca, opacityBrush: ManuallyDrop::new(None), layerOptions: D2D1_LAYER_OPTIONS_NONE };
    unsafe { d.rt.PushLayer(&p, None); f(); d.rt.PopLayer(); }
}
fn flutuante(d: &Tela, a: Area, raio: f32, t: &Tema) { d.sombra(a, raio); d.cheio(a, raio, t.menu); }
pub fn dica(q: Acao, e: &Estado) -> Option<String> {
    Some(tr(match q {
        Acao::Anterior => "Anterior  ←", Acao::Proxima => "Próximo  →", Acao::Menos => "Reduzir  -", Acao::Mais => "Ampliar  +", Acao::Zoom => "Ajustar à janela ou tamanho real", Acao::Caber => "Ajustar à janela  Ctrl+0",
        Acao::Esq => "Girar para a esquerda  Ctrl+,", Acao::Dir => "Girar para a direita  Ctrl+.", Acao::Cheia => if e.cheia { "Sair da tela inteira  Esc" } else { "Tela inteira  F11" },
        Acao::Copiar => "Copiar  Ctrl+C", Acao::Pasta => "Mostrar na pasta", Acao::Propriedades => "Propriedades  Alt+Enter", Acao::Apagar => "Excluir  Del", Acao::Opcoes => "Mais opções",
        Acao::Tocar => if e.tocando { "Pausar  Espaço" } else { "Reproduzir  Espaço" }, Acao::Mudo => if e.mudo { "Ativar o som  M" } else { "Tirar o som  M" },
        Acao::Fita(i) => return e.arquivos.get(i).map(|c| nome(c)),
        _ => return None,
    }).into())
}

impl Estado {
    /// Onde a foto aparece: entre as barras ou, em tela inteira, tudo.
    pub fn lugar(&self) -> Area { if self.cheia { area(0.0, 0.0, self.w, self.a) } else { area(0.0, TOPO, self.w, (self.a - TOPO - if self.tem_fita() { FITA } else { 0.0 }).max(1.0)) } }
    pub fn tem_fita(&self) -> bool { self.aj.fita && self.arquivos.len() > 1 }
    /// Quantos cabem na fita e qual e o primeiro.
    pub fn na_fita(&self) -> (usize, usize) {
        let n = self.arquivos.len();
        let cabem = (((self.w - 24.0) / CELULA) as usize).clamp(1, n.max(1)).min(n);
        (self.atual.unwrap_or(0).saturating_sub(cabem / 2).min(n - cabem), cabem)
    }
    fn botao(&mut self, d: &Tela, a: Area, q: Acao, vale: bool, m: Miolo) {
        let t = self.t;
        if vale { self.alvos.push((a, q)); if self.sobre == Some(q) { d.cheio(a, 9.0, t.sobre); } }
        com_forca(d, if vale { 1.0 } else { 0.35 }, a, || match m {
            Miolo::Icone(i) => d.colorido(i, area(a.x + (a.w - 20.0) / 2.0, a.y + (a.h - 20.0) / 2.0, 20.0, 20.0)),
            Miolo::Simbolo(s, tam) => d.simbolo(s, a, tam, t.texto),
            Miolo::Texto(s) => d.texto(s, a, 12.0, false, Lado::Meio, t.texto),
        });
    }
    /// Botao de texto, com fundo. Devolve a largura.
    fn capsula(&mut self, d: &Tela, x: f32, y: f32, w: f32, h: f32, texto: &str, q: Acao, forte: bool) {
        let a = area(x, y, w, h);
        d.cheio(a, h / 2.0, if forte { self.t.destaque } else { self.t.sobre });
        if self.sobre == Some(q) { d.cheio(a, h / 2.0, self.t.sobre); }
        d.texto(texto, a, if h < 28.0 { 12.0 } else { 13.0 }, forte, Lado::Meio, if forte { tinta(0xFFFFFFFF) } else { self.t.texto });
        self.alvos.push((a, q));
    }
    pub fn desenhar(&mut self, d: &Tela) {
        self.alvos.clear();
        let (t, l) = (self.t, self.lugar());
        if self.cheia { d.cheio(l, 0.0, tinta(0xFF000000)); }
        d.cortar(l, || self.quadro(d, l));
        let meio = l.x + l.w / 2.0;
        if self.atual.is_none() {
            let y = l.y + l.h / 2.0 - 90.0;
            d.colorido(ic::FOTO, area(meio - 38.0, y, 76.0, 76.0));
            d.texto(tr("Nada aberto ainda"), area(l.x, y + 90.0, l.w, 30.0), 21.0, true, Lado::Meio, t.texto);
            d.texto(tr("Arraste uma foto, um vídeo ou uma pasta para cá."), area(l.x, y + 121.0, l.w, 20.0), 13.0, false, Lado::Meio, t.fraco);
            let n = tr("Abrir arquivo"); let w = (d.medida(n, 13.0, true).ceil() + 32.0).max(124.0); self.capsula(d, meio - w / 2.0, y + 160.0, w, 31.0, n, Acao::Abrir, true);
        } else if let Some(e) = self.erro.clone() {
            let y = l.y + l.h / 2.0 - 62.0;
            let (texto, fraco) = if self.cheia { (tinta(0xFFFFFFFF), tinta(0xA0FFFFFF)) } else { (t.texto, t.fraco) };
            d.colorido(ic::ATENCAO, area(meio - 26.0, y, 52.0, 52.0));
            d.texto(tr("Não foi possível abrir este arquivo"), area(l.x, y + 64.0, l.w, 24.0), 16.0, true, Lado::Meio, texto);
            for (i, p) in d.quebrar(&e, 460.0, 13.0).iter().enumerate() { d.texto(p, area(l.x + 16.0, y + 91.0 + i as f32 * 18.0, l.w - 32.0, 18.0), 13.0, false, Lado::Meio, fraco); }
        }
        let f = self.controles.agora;
        let ativos = self.controles.alvo > 0.0;
        if f > 0.0 {
            let antes = self.alvos.len();
            com_forca(d, f, l, || {
                if self.arquivos.len() > 1 { for (x, q, s) in [(16.0, Acao::Anterior, "\u{E76B}"), (l.w - 60.0, Acao::Proxima, "\u{E76C}")] {
                    let a = area(x, l.y + (l.h - 44.0) / 2.0, 44.0, 44.0);
                    flutuante(d, a, 22.0, &t);
                    if self.sobre == Some(q) { d.cheio(a, 22.0, t.sobre); }
                    d.simbolo(s, a, 14.0, t.texto);
                    self.alvos.push((a, q));
                } }
                if self.filme.is_some() { self.tocador_em(d, l); }
            });
            if !ativos { self.alvos.truncate(antes); }
        }
        if self.pergunta && !self.cheia { self.pedir_padrao(d, l); }
        let f = self.torrada.0.agora;
        if f > 0.0 {
            let w = d.medida(&self.torrada.1, 13.0, true).ceil() + 32.0;
            let a = area(meio - w / 2.0, l.y + l.h - if self.filme.is_some() { 84.0 } else { 20.0 } - if self.cheia && self.tem_fita() { FITA } else { 0.0 } - 33.0, w, 33.0);
            com_forca(d, f, a, || { d.sombra(a, 16.5); d.cheio(a, 16.5, tinta(0xE01E1E20)); d.texto(&self.torrada.1.clone(), a, 13.0, true, Lado::Meio, tinta(0xFFFFFFFF)); });
        }
        let f = if self.cheia { self.barras.agora } else { 1.0 };
        let antes = self.alvos.len();
        com_forca(d, f, area(0.0, 0.0, self.w, self.a), || { self.topo(d); if self.tem_fita() { self.fita(d); } });
        if self.cheia && self.barras.alvo == 0.0 { self.alvos.truncate(antes); }
        if self.folha.is_some() { self.folha_em(d); }
        if let Some((a, s)) = self.dica.and_then(|q| Some((self.alvos.iter().rev().find(|x| x.1 == q)?.0, dica(q, self)?))) {
            let w = d.medida(&s, 12.0, false).ceil() + 20.0;
            let y = if a.y + a.h + 36.0 < self.a { a.y + a.h + 7.0 } else { a.y - 33.0 };
            let c = area((a.x + a.w / 2.0 - w / 2.0).clamp(6.0, (self.w - w - 6.0).max(6.0)), y, w, 26.0);
            flutuante(d, c, 8.0, &t);
            d.texto(&s, c, 12.0, false, Lado::Meio, t.texto);
        }
    }
    fn quadro(&self, d: &Tela, l: Area) {
        let v = &self.vista;
        let b = if let Some(f) = &self.filme { &f.imagem } else if let Some(r) = self.na_tela.as_ref().and_then(|c| self.retratos.get(c)) { &r.imagem } else { return };
        if self.erro.is_some() { return; }
        let (gw, gh) = v.girada();
        // Encostada nos pontos da tela, para nao borrar.
        let certo = |meio: f64, tam: f64| { let canto = (meio - tam * v.escala / 2.0) * v.k; meio + (canto.round() - canto) / v.k };
        let (cx, cy) = (certo((l.x + l.w / 2.0) as f64 + v.x, gw) as f32, certo((l.y + l.h / 2.0) as f64 + v.y, gh) as f32);
        let (w, h) = ((v.w / v.k) as f32, (v.h / v.k) as f32);
        unsafe {
            let mut antes = Matrix3x2::default();
            d.rt.GetTransform(&mut antes);
            let gira = match v.giro { 90 => Matrix3x2 { M11: 0.0, M12: 1.0, M21: -1.0, M22: 0.0, M31: 0.0, M32: 0.0 }, 180 => Matrix3x2::scale(-1.0, -1.0), 270 => Matrix3x2 { M11: 0.0, M12: -1.0, M21: 1.0, M22: 0.0, M31: 0.0, M32: 0.0 }, _ => Matrix3x2::identity() };
            let e = v.escala as f32;
            d.rt.SetTransform(&(Matrix3x2::translation(-w / 2.0, -h / 2.0) * gira * Matrix3x2::scale(e, e) * Matrix3x2::translation(cx, cy) * antes));
            let r = area(0.0, 0.0, w, h).d2d();
            // Bem de perto, os pontos aparecem como sao.
            let perto = v.escala >= 3.0;
            if let Ok(c) = d.rt.cast::<ID2D1DeviceContext>() { c.DrawBitmap(b, Some(&r), 1.0, if perto { D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR } else { D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC }, None, None); }
            else { d.rt.DrawBitmap(b, Some(&r), 1.0, if perto { D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR } else { D2D1_BITMAP_INTERPOLATION_MODE_LINEAR }, None); }
            d.rt.SetTransform(&antes);
        }
    }
    fn topo(&mut self, d: &Tela) {
        let (t, w) = (self.t, self.w);
        let barra = tinta(if self.claro { 0xFFF2F2F4 } else { 0xFF2A2A2C });
        d.cheio(area(0.0, 0.0, w, TOPO), 0.0, barra);
        d.linha(0.0, TOPO - 1.0, w, t.borda);
        self.alvos.push((area(0.0, 0.0, w, TOPO), Acao::Barra));
        let (tem, foto) = (self.atual.is_some(), self.na_tela.is_some() && self.erro.is_none());
        // Em janela estreita, estas ficam so no menu.
        let mut acoes = vec![];
        if w >= 860.0 { acoes.extend([(Acao::Copiar, foto, ic::COPIAR), (Acao::Pasta, tem, ic::PASTA), (Acao::Propriedades, tem, ic::INFO)]); }
        acoes.push((Acao::Apagar, tem, ic::LIXO));
        let mut x = w - MOLDURA * 3.0 - 6.0 - (acoes.len() + 1) as f32 * 38.0;
        let fim = x - 12.0;
        for (q, vale, i) in acoes { self.botao(d, area(x + 1.0, 11.0, 36.0, 32.0), q, vale, Miolo::Icone(i)); x += 38.0; }
        self.botao(d, area(x + 1.0, 11.0, 36.0, 32.0), Acao::Opcoes, true, Miolo::Simbolo("\u{E712}", 16.0));
        // As ferramentas ficam no meio enquanto cabem.
        let lw = 8.0 + 38.0 * 6.0 + 56.0 + 11.0 * 2.0;
        let mut x = ((w - lw) / 2.0).min(fim - lw);
        let nome_ate = x - 14.0;
        let c = area(x, 7.0, lw, 40.0);
        d.cheio(c, 12.0, t.cartao);
        d.contorno(c, 12.0, t.borda, 1.0);
        x += 4.0;
        let zoom = if foto { self.vista.nome() } else { "—".into() };
        let solta = foto && !self.vista.ajustada;
        for (q, vale, m, larg) in [(Acao::Menos, solta, Miolo::Icone(ic::MENOS), 36.0), (Acao::Zoom, foto, Miolo::Texto(&zoom), 54.0), (Acao::Mais, foto && self.vista.escala < super::vista::MAIOR - 1e-9, Miolo::Icone(ic::MAIS), 36.0), (Acao::Caber, solta, Miolo::Icone(ic::CABER), 36.0), (Acao::Esq, foto, Miolo::Icone(ic::ESQ), 36.0), (Acao::Dir, foto, Miolo::Icone(ic::DIR), 36.0), (Acao::Cheia, true, Miolo::Icone(ic::CHEIA), 36.0)] {
            if matches!(q, Acao::Esq | Acao::Cheia) { d.cheio(area(x + 5.0, 18.0, 1.0, 18.0), 0.0, t.trilho); x += 11.0; }
            self.botao(d, area(x + 1.0, 11.0, larg, 32.0), q, vale, m);
            x += larg + 2.0;
        }
        let titulo = self.atual.and_then(|i| self.arquivos.get(i)).map_or("MacView".into(), |c| nome(c));
        if self.info.is_empty() { d.texto(&titulo, area(16.0, 0.0, nome_ate - 16.0, TOPO - 1.0), 13.0, true, Lado::Esq, t.texto); }
        else { d.texto(&titulo, area(16.0, 9.0, nome_ate - 16.0, 19.0), 13.0, true, Lado::Esq, t.texto); d.texto(&self.info.clone(), area(16.0, 27.0, nome_ate - 16.0, 17.0), 11.5, false, Lado::Esq, t.fraco); }
        for (i, q, s) in [(3.0, Acao::Minimizar, "\u{E921}"), (2.0, Acao::Maximizar, if self.maxima || self.cheia { "\u{E923}" } else { "\u{E922}" }), (1.0, Acao::Fechar, "\u{E8BB}")] {
            let a = area(w - MOLDURA * i, 0.0, MOLDURA, 32.0);
            let em = self.sobre == Some(q);
            if em { d.cheio(a, 0.0, if q == Acao::Fechar { tinta(0xFFC42B1C) } else { t.sobre }); }
            d.simbolo(s, a, 10.0, if em && q == Acao::Fechar { tinta(0xFFFFFFFF) } else { t.texto });
            self.alvos.push((a, q));
        }
    }
    fn fita(&mut self, d: &Tela) {
        let (t, y) = (self.t, self.a - FITA);
        d.cheio(area(0.0, y, self.w, FITA), 0.0, tinta(if self.claro { 0xFFF2F2F4 } else { 0xFF2A2A2C }));
        d.linha(0.0, y, self.w, t.borda);
        self.alvos.push((area(0.0, y, self.w, FITA), Acao::Barra));
        let (primeiro, n) = self.na_fita();
        let x0 = (self.w - n as f32 * CELULA) / 2.0;
        for i in primeiro..primeiro + n {
            let c = &self.arquivos[i];
            let q = area(x0 + (i - primeiro) as f32 * CELULA + 4.0, y + 11.0, 44.0, 44.0);
            let vez = self.atual == Some(i);
            com_forca(d, if vez || self.sobre == Some(Acao::Fita(i)) { 1.0 } else { 0.72 }, q, || {
                d.cheio(q, 7.0, t.cartao);
                if let Some(Some(b)) = self.minis.get(c) { d.preencher(b, q, 7.0); } else { com_forca(d, 0.55, q, || d.colorido(if video(c) { ic::FILME } else { ic::FOTO }, area(q.x + 11.0, q.y + 11.0, 22.0, 22.0))); }
                if video(c) { let s = area(q.x + 5.0, q.y + 27.0, 13.0, 13.0); d.bola(s.x + 6.5, s.y + 6.5, 8.0, tinta(0x70000000)); d.simbolo("\u{F5B0}", s, 9.0, tinta(0xFFFFFFFF)); }
            });
            if vez { d.contorno(q.folga(4.0), 10.0, t.destaque, 2.5); }
            self.alvos.push((area(q.x - 4.0, y + 1.0, CELULA, FITA - 1.0), Acao::Fita(i)));
        }
    }
    fn trilho(&mut self, d: &Tela, a: Area, parte: f32, q: Acao) {
        let (t, y, p) = (self.t, a.y + a.h / 2.0, parte.clamp(0.0, 1.0));
        d.cheio(area(a.x, y - 2.0, a.w, 4.0), 2.0, t.trilho);
        d.cheio(area(a.x, y - 2.0, a.w * p, 4.0), 2.0, t.destaque);
        d.bola(a.x + a.w * p, y, 7.0, tinta(0x30000000));
        d.bola(a.x + a.w * p, y, 6.0, tinta(0xFFFFFFFF));
        self.alvos.push((area(a.x - 7.0, a.y, a.w + 14.0, a.h), q));
    }
    fn tocador_em(&mut self, d: &Tela, l: Area) {
        let t = self.t;
        let w = (l.w - 32.0).min(620.0);
        let c = area(l.x + (l.w - w) / 2.0, l.y + l.h - 46.0 - if self.cheia { 80.0 } else { 18.0 }, w, 46.0);
        flutuante(d, c, 23.0, &t);
        self.alvos.push((c, Acao::Tocador));
        self.botao(d, area(c.x + 8.0, c.y + 7.0, 36.0, 32.0), Acao::Tocar, true, Miolo::Simbolo(if self.tocando { "\u{E769}" } else { "\u{E768}" }, 16.0));
        let larg = if self.dura >= 3600.0 { 50.0 } else { 36.0 };
        d.texto(&relogio(self.onde), area(c.x + 46.0, c.y, larg, 45.0), 12.0, false, Lado::Dir, t.texto);
        let vol = area(c.x + c.w - 94.0, c.y + 8.0, 76.0, 30.0);
        self.trilho(d, vol, if self.mudo { 0.0 } else { self.aj.volume as f32 / 100.0 }, Acao::Volume);
        self.botao(d, area(vol.x - 46.0, c.y + 7.0, 36.0, 32.0), Acao::Mudo, true, Miolo::Simbolo(if self.mudo || self.aj.volume < 1 { "\u{E74F}" } else if self.aj.volume < 50 { "\u{E994}" } else { "\u{E995}" }, 16.0));
        let fim = vol.x - 52.0 - larg;
        d.texto(&relogio(self.dura), area(fim, c.y, larg, 45.0), 12.0, false, Lado::Esq, t.fraco);
        let x = c.x + 46.0 + larg + 14.0;
        self.trilho(d, area(x, c.y + 8.0, (fim - 14.0 - x).max(10.0), 30.0), if self.dura > 0.0 { (self.onde / self.dura) as f32 } else { 0.0 }, Acao::Tempo);
    }
    /// Onde o mouse cai no trilho, de 0 a 1.
    pub fn no_trilho(&self, q: Acao, x: f32) -> Option<f32> { self.alvos.iter().rev().find(|a| a.1 == q).map(|a| ((x - a.0.x - 7.0) / (a.0.w - 14.0)).clamp(0.0, 1.0)) }
    fn pedir_padrao(&mut self, d: &Tela, l: Area) {
        let (t, frase) = (self.t, tr("Abrir fotos sempre no MacView?"));
        let fw = d.medida(frase, 13.0, true).ceil();
        let (sim, nao) = (tr("Definir como padrão"), tr("Não perguntar de novo")); let (sw, nw) = (d.medida(sim, 12.0, true).ceil() + 24.0, d.medida(nao, 12.0, false).ceil() + 24.0); let w = 14.0 + 30.0 + fw + 16.0 + sw + 6.0 + nw + 6.0 + 28.0 + 8.0;
        let c = area(l.x + (l.w - w) / 2.0, l.y + 12.0, w, 44.0);
        flutuante(d, c, 14.0, &t);
        self.alvos.push((c, Acao::Barra));
        d.colorido(ic::FOTO, area(c.x + 14.0, c.y + 12.0, 20.0, 20.0));
        d.texto(frase, area(c.x + 44.0, c.y, fw + 2.0, 43.0), 13.0, true, Lado::Esq, t.texto);
        let x = c.x + 60.0 + fw;
        self.capsula(d, x, c.y + 10.0, sw, 24.0, sim, Acao::Padrao, true);
        self.capsula(d, x + sw + 6.0, c.y + 10.0, nw, 24.0, nao, Acao::NaoPergunte, false);
        self.botao(d, area(x + sw + nw + 12.0, c.y + 8.0, 28.0, 28.0), Acao::Dispensar, true, Miolo::Simbolo("\u{E711}", 11.0));
    }
    fn folha_em(&mut self, d: &Tela) {
        let t = self.t;
        let Some(f) = self.folha.clone() else { return };
        let tudo = area(0.0, 0.0, self.w, self.a);
        d.cheio(tudo, 0.0, tinta(0x73000000));
        self.alvos.push((tudo, Acao::Nao));
        let (icone, titulo, linhas, sim, nao) = match &f {
            Folha::Apagar(c) => (ic::LIXO, tr("Excluir arquivo?"), d.quebrar(&trf("“{0}” vai para a Lixeira.", &[&nome(c)]), 300.0, 13.0), tr("Excluir"), true),
            Folha::Atalhos => (ic::TECLADO, tr("Atalhos do teclado"), vec![], tr("Fechar"), false),
        };
        let teclas = if f == Folha::Atalhos { &ATALHOS[..] } else { &[] };
        let w = if teclas.is_empty() { 350.0 } else { 440.0 };
        let miolo = if teclas.is_empty() { 8.0 + linhas.len() as f32 * 18.0 } else { 14.0 + teclas.len() as f32 * 27.0 };
        let h = 22.0 + 46.0 + 12.0 + 22.0 + miolo + 18.0 + 32.0 + 20.0;
        let c = area((self.w - w) / 2.0, ((self.a - h) / 2.0).max(6.0), w, h);
        flutuante(d, c, 18.0, &t);
        self.alvos.push((c, Acao::Barra));
        d.colorido(icone, area(c.x + (w - 46.0) / 2.0, c.y + 22.0, 46.0, 46.0));
        d.texto(titulo, area(c.x, c.y + 80.0, w, 22.0), 16.0, true, Lado::Meio, t.texto);
        let mut y = c.y + 110.0;
        for l in &linhas { d.texto(l, area(c.x + 20.0, y, w - 40.0, 18.0), 13.0, false, Lado::Meio, t.fraco); y += 18.0; }
        if !teclas.is_empty() { y = c.y + 116.0; }
        for (k, o_que) in teclas {
            let mut x = c.x + 24.0;
            for k in k.split('|').map(tr) { let q = area(x, y + 2.0, d.medida(k, 12.0, false).ceil() + 16.0, 22.0); d.cheio(q, 6.0, t.sobre); d.contorno(q, 6.0, t.borda, 1.0); d.texto(k, q, 12.0, false, Lado::Meio, t.texto); x += q.w + 6.0; }
            d.texto(tr(o_que), area(c.x + 158.0, y, w - 178.0, 26.0), 13.0, false, Lado::Esq, t.texto);
            y += 27.0;
        }
        let (y, larg) = (c.y + c.h - 52.0, if nao { (w - 56.0) / 2.0 } else { w - 48.0 });
        if nao { self.capsula(d, c.x + 24.0, y, larg, 32.0, tr("Cancelar"), Acao::Nao, false); }
        self.capsula(d, c.x + w - 24.0 - larg, y, larg, 32.0, sim, Acao::Sim, true);
    }
}
pub const ATALHOS: [(&str, &str); 16] = [("←|→", "Arquivo anterior ou próximo"), ("Home|End", "Primeiro ou último arquivo"), ("Roda do mouse", "Zoom no ponto do cursor"), ("Duplo clique", "Tamanho real; no vídeo, tela inteira"), ("+|-", "Ampliar ou reduzir"), ("Ctrl+0|Ctrl+1", "Ajustar à janela ou tamanho real"), ("Ctrl+,|Ctrl+.", "Girar para a esquerda ou direita"), ("Espaço", "Reproduzir ou pausar o vídeo"), ("J|L", "Voltar ou avançar 5 segundos"), ("↑|↓|M", "Volume e mudo"), ("Del", "Excluir"), ("Ctrl+C", "Copiar"), ("Ctrl+O", "Abrir"), ("Alt+Enter", "Propriedades"), ("T", "Mostrar ou esconder as miniaturas"), ("F11|Esc", "Tela inteira")];
