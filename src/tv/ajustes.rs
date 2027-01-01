//! O que o MacTV lembra: as escolhas da pessoa e como as telas estavam em cada modo.
pub use crate::ajustes::tema_claro;
use crate::tv::telas::{self, Registro, Tela};
use crate::tv::widget::Visual;
use std::path::PathBuf;
/// O modulo abre com o programa.
pub fn abre_junto() -> bool { crate::casa::com_windows("tv") }
pub fn abrir_junto(ligar: bool) -> bool { crate::casa::ligar_com_windows("tv", ligar); abre_junto() == ligar }

pub const MAXIMO: usize = 8;
/// Um conjunto de telas ligadas, com o que mais muda junto.
impl Cenario {
    /// Se a pessoa escolheu as mesmas coisas; o arranjo aprendido fica de fora.
    pub fn igual(&self, c: &Cenario) -> bool { (self.id, &self.nome, self.icone, self.cor, &self.telas, &self.principal) == (c.id, &c.nome, c.icone, c.cor, &c.telas, &c.principal) && (&self.som, self.tecla, self.oculto, self.aprovado) == (&c.som, c.tecla, c.oculto, c.aprovado) }
}
#[derive(Clone, Default)]
pub struct Cenario {
    pub id: u32, pub nome: String, pub icone: usize, pub cor: usize,
    /// Caminhos dos monitores ligados.
    pub telas: Vec<String>,
    /// Vazio deixa a do arranjo.
    pub principal: String,
    /// Vazio nao mexe; "tela:NOME" acompanha a tela; o resto e o numero de uma saida.
    pub som: String,
    /// 0 nenhum; n vale Ctrl+Alt+Fn.
    pub tecla: u32,
    /// A pessoa ja viu funcionar: a troca nao pergunta mais.
    pub aprovado: bool,
    /// Canto do widget, contado da ponta da area de trabalho.
    pub lugar: Option<(i32, i32)>,
    pub arranjo: Vec<Registro>,
    /// Fora do widget; segue no menu e nos atalhos.
    pub oculto: bool,
}

#[derive(Clone, Default)]
pub struct Ajustes {
    pub cenarios: Vec<Cenario>,
    pub visual: Visual,
    /// O cenario em uso e o de antes, para o Ctrl+Alt+T.
    pub atual: u32, pub anterior: u32,
    /// O que as telas ligadas formam neste momento; 0 quando nenhum. O MacBar le daqui.
    pub agora: u32,
    /// O som de antes de um cenario mudar.
    pub som_antes: String,
    /// Nome de cada monitor ja visto.
    pub nomes: Vec<(String, String)>,
    /// O MacBar de hoje so conversa com um MacTV.exe: enquanto o antigo existir, ele serve de recado para este.
    pub antigo: String,
}
impl Ajustes {
    pub fn cenario(&self, id: u32) -> Option<&Cenario> { self.cenarios.iter().find(|c| c.id == id) }
    pub fn cenario_mut(&mut self, id: u32) -> Option<&mut Cenario> { self.cenarios.iter_mut().find(|c| c.id == id) }
    pub fn id_novo(&self) -> u32 { self.cenarios.iter().map(|c| c.id).max().unwrap_or(0) + 1 }
    pub fn nome_da(&self, caminho: &str) -> String { self.nomes.iter().find(|n| n.0 == caminho).map_or("Monitor".into(), |n| n.1.clone()) }
    pub fn anotar(&mut self, telas: &[Tela]) { for t in telas { if !self.nomes.iter().any(|n| n.0 == t.caminho) { self.nomes.push((t.caminho.clone(), t.nome.clone())); } } }
    /// O cenario com exatamente as telas ligadas agora. Empate: o ultimo escolhido.
    pub fn achar_atual(&self, telas: &[Tela]) -> Option<&Cenario> {
        let igual = |c: &&Cenario| !c.telas.is_empty() && telas.iter().all(|t| t.ativa == c.telas.contains(&t.caminho)) && telas.iter().any(|t| t.ativa);
        let inteiro = |c: &&Cenario| c.telas.iter().all(|p| telas.iter().any(|t| t.caminho == *p));
        let v: Vec<&Cenario> = self.cenarios.iter().filter(igual).collect();
        v.iter().find(|c| c.id == self.atual).or(v.iter().find(|c| inteiro(c))).or(v.first()).copied()
    }
    pub fn texto(&self) -> String {
        let app = if !self.antigo.is_empty() { self.antigo.clone() } else { std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default() };
        // O programa e o de agora vao para o MacBar.
        let mut s = format!("programa={app}\natual={}\nanterior={}\nagora={}\nsom_antes={}\nwidget={}\n", self.atual, self.anterior, self.agora, self.som_antes, self.visual.texto());
        for (c, n) in &self.nomes { s += &format!("nome={c}|{n}\n"); }
        for c in &self.cenarios {
            s += &format!("cenario={}\nid={}\nicone={}\ncor={}\nprincipal={}\nsom={}\ntecla={}\naprovado={}\n", c.nome, c.id, c.icone, c.cor, c.principal, c.som, c.tecla, c.aprovado as u8);
            if let Some((x, y)) = c.lugar { s += &format!("lugar={x},{y}\n"); }
            if c.oculto { s += "oculto=1\n"; }
            for t in &c.telas { s += &format!("tela={t}\n"); }
            for r in &c.arranjo { s += &format!("arranjo={}\n", r.texto()); }
        }
        s
    }
    /// Linha que nao se entende fica no valor padrao.
    pub fn ler(t: &str) -> Ajustes {
        let mut a = Ajustes::default();
        for (k, v) in t.lines().filter_map(|l| l.split_once('=')) {
            let n = || v.parse::<u32>().unwrap_or(0);
            if k == "cenario" { let id = a.id_novo(); a.cenarios.push(Cenario { id, nome: v.into(), ..Default::default() }); continue; }
            match k { "programa" => if v.to_lowercase().ends_with(r"\mactv.exe") && std::path::Path::new(v).exists() { a.antigo = v.into(); }, "atual" => a.atual = n(), "anterior" => a.anterior = n(), "agora" => a.agora = n(), "som_antes" => a.som_antes = v.into(), "widget" => a.visual = Visual::ler(v).unwrap_or_default(), "nome" => if let Some((c, n)) = v.split_once('|') { a.nomes.push((c.into(), n.into())); }, _ => {} }
            let repetido = k == "id" && a.cenario(n()).is_some();
            let Some(c) = a.cenarios.last_mut() else { continue };
            match k {
                "id" if n() > 0 && !repetido => c.id = n(),
                "icone" => c.icone = n() as usize % crate::tv::janela::ICONES.len(),
                "cor" => c.cor = n() as usize % crate::tv::janela::CORES.len(),
                "principal" => c.principal = v.into(),
                "som" => c.som = v.into(),
                "tecla" if n() <= 8 => c.tecla = n(),
                "oculto" => c.oculto = v == "1",
                "aprovado" => c.aprovado = v == "1",
                "lugar" => c.lugar = par(v),
                "tela" => c.telas.push(v.into()),
                "arranjo" => c.arranjo.extend(Registro::ler(v)),
                _ => {}
            }
        }
        a.cenarios.truncate(MAXIMO);
        a
    }
    /// Os tres modos da 0.1 viram cenarios, com tudo o que ja tinham aprendido.
    fn da_antiga(t: &str) -> Ajustes {
        let mut a = Ajustes::default();
        for (i, (nome, icone, cor)) in [("Mesa", 0, 0), ("TV", 1, 1), ("Tudo", 2, 2)].into_iter().enumerate() {
            let campo = |k: &str| t.lines().filter_map(|l| l.strip_prefix(&format!("{k}.{nome}="))).collect::<Vec<_>>();
            let arranjo: Vec<Registro> = campo("arranjo").into_iter().filter_map(Registro::ler).collect();
            if arranjo.is_empty() { continue; }
            a.cenarios.push(Cenario { id: i as u32 + 1, nome: nome.into(), icone, cor, telas: arranjo.iter().map(|r| r.caminho.clone()).collect(), arranjo, aprovado: campo("aprovado") == ["1"], lugar: campo("lugar").first().and_then(|v| par(v)), ..Default::default() });
        }
        a.som_antes = t.lines().find_map(|l| l.strip_prefix("som_antes=")).unwrap_or_default().into();
        a
    }
    /// Completa o que faltar com as telas de agora.
    fn estrear(&mut self, com_som: bool) {
        let telas = telas::telas().unwrap_or_default();
        self.anotar(&telas);
        let tv = telas::tv(&telas).cloned();
        let todas: Vec<String> = telas.iter().map(|t| t.caminho.clone()).collect();
        let so = |f: &dyn Fn(&String) -> bool| todas.iter().filter(|c| f(c)).cloned().collect::<Vec<_>>();
        let padrao = match &tv { Some(v) => vec![("Mesa", 0, so(&|c| *c != v.caminho)), ("TV", 1, vec![v.caminho.clone()]), ("Tudo", 2, todas.clone())], None => vec![("Mesa", 0, todas.clone())] };
        for (i, (nome, icone, telas)) in padrao.into_iter().enumerate() { if !telas.is_empty() && !self.cenarios.iter().any(|c| c.nome == nome) { self.cenarios.push(Cenario { id: i as u32 + 1, nome: nome.into(), icone, cor: icone, telas, ..Default::default() }); } }
        self.cenarios.sort_by_key(|c| c.id);
        if let Some(v) = tv { if com_som {
            if let Some(c) = self.cenarios.iter_mut().find(|c| c.telas == [v.caminho.clone()]) { c.som = format!("tela:{}", v.nome); }
        } }
        self.atual = self.achar_atual(&telas).map_or(0, |c| c.id);
        self.anterior = [2, 1].into_iter().find(|i| *i != self.atual).unwrap_or(0);
    }
    fn pasta() -> PathBuf { if telas::TESTE.load(std::sync::atomic::Ordering::SeqCst) { std::env::temp_dir().join("MacTV-teste") } else { PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("MacTV") } }
    pub fn abrir() -> Ajustes {
        if let Ok(t) = std::fs::read_to_string(Self::pasta().join("cenarios.txt")) { let a = Ajustes::ler(&t); if !a.cenarios.is_empty() { return a; } }
        let t = std::fs::read_to_string(Self::pasta().join("ajustes.txt")).unwrap_or_default();
        let mut a = Ajustes::da_antiga(&t);
        a.estrear(!t.lines().any(|l| l == "som=0"));
        a
    }
    /// Escreve ao lado e troca: uma queda no meio nao perde os cenarios.
    pub fn guardar(&self) {
        let p = Self::pasta();
        let _ = std::fs::create_dir_all(&p);
        if std::fs::write(p.join("cenarios.novo"), self.texto()).is_ok() { let _ = std::fs::rename(p.join("cenarios.novo"), p.join("cenarios.txt")); }
    }
}
fn par(v: &str) -> Option<(i32, i32)> { v.split_once(',').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))) }

#[cfg(test)]
mod testes {
    use super::*;
    use crate::tv::telas::testes::{reg, tela};
    #[test] fn vao_e_voltam() {
        let c = Cenario { id: 4, nome: "Jogo = noite".into(), icone: 3, cor: 2, telas: vec!["a".into(), "b".into()], principal: "b".into(), som: "tela:TV".into(), tecla: 5, aprovado: true, lugar: Some((-5, 7)), arranjo: vec![reg("a", 0, 1920)], oculto: true };
        let a = Ajustes { cenarios: vec![c, Cenario { id: 9, nome: "B".into(), ..Default::default() }], atual: 4, anterior: 9, agora: 9, som_antes: "{0}.{a}".into(), antigo: String::new(), nomes: vec![("a".into(), "ROG".into())], visual: Visual { modelo: 2, ..Default::default() } };
        assert_eq!(Ajustes::ler(&a.texto()).texto(), a.texto());
        let l = Ajustes::ler("lixo\ntela=x\ncenario=A\nid=1\ncenario=B\nid=1\nicone=999\narranjo=zz");
        assert_eq!(l.cenarios.iter().map(|c| c.id).collect::<Vec<_>>(), [1, 2]);
    }
    #[test] fn traz_a_versao_antiga() {
        let r = reg("p", 0, 1920).texto();
        let a = Ajustes::da_antiga(&format!("tv=\nsom=1\nsom_antes=fone\naprovado.TV=1\nlugar.TV=3,4\narranjo.TV={r}\naprovado.Tudo=0"));
        assert_eq!((a.cenarios.len(), a.cenarios[0].nome.as_str(), a.cenarios[0].aprovado, a.cenarios[0].lugar, a.som_antes.as_str()), (1, "TV", true, Some((3, 4)), "fone"));
        assert_eq!(a.cenarios[0].telas, ["p"]);
    }
    #[test] fn acha_o_cenario_de_agora() {
        let c = |id, t: &[&str]| Cenario { id, telas: t.iter().map(|t| t.to_string()).collect(), ..Default::default() };
        let mut a = Ajustes { cenarios: vec![c(1, &["a", "b", "tv"]), c(2, &["a", "b"]), c(3, &["a", "b"])], ..Default::default() };
        let t = [tela("a", true), tela("b", true)];
        assert_eq!(a.achar_atual(&t).unwrap().id, 2, "sem a TV, Tudo nao rouba o lugar da Mesa");
        a.atual = 3; assert_eq!(a.achar_atual(&t).unwrap().id, 3);
        assert!(a.achar_atual(&[tela("a", true), tela("b", false)]).is_none());
    }
}
