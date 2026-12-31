//! Onde cada icone fica: contas puras, sem janela. As colunas contam da direita, como no Mac.
use crate::ajustes::Guardado;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Lugar { pub mon: usize, pub col: i32, pub lin: i32 }
pub struct Malha { pub id: String, pub cols: i32, pub lins: i32, pub principal: bool }
impl Malha { fn cabe(&self, col: i32, lin: i32) -> bool { col >= 0 && lin >= 0 && col < self.cols && lin < self.lins } }

/// Todas as casas, na ordem em que se enchem: monitor principal, da direita para a esquerda, de cima para baixo.
pub fn casas(malhas: &[Malha]) -> impl Iterator<Item = Lugar> + '_ {
    let mut ordem: Vec<usize> = (0..malhas.len()).collect();
    ordem.sort_by_key(|i| !malhas[*i].principal);
    ordem.into_iter().flat_map(move |mon| (0..malhas[mon].cols).flat_map(move |col| (0..malhas[mon].lins).map(move |lin| Lugar { mon, col, lin })))
}

/// O lugar de cada chave. Quem nunca teve lugar ganha um e passa a te-lo; quem mora em um monitor desligado
/// fica de visita no principal, e o lugar dele continua guardado.
pub fn arrumar(chaves: &[&str], guardados: &mut HashMap<String, Guardado>, malhas: &[Malha], tomada: &dyn Fn(Lugar) -> bool, pouso: Option<Lugar>) -> Vec<Lugar> {
    let mut usadas = HashSet::new();
    let mut r: Vec<Option<Lugar>> = chaves.iter().map(|k| {
        let g = guardados.get(*k)?;
        let mon = malhas.iter().position(|m| m.id == g.monitor && m.cabe(g.col, g.lin))?;
        let l = Lugar { mon, col: g.col, lin: g.lin };
        usadas.insert(l).then_some(l)
    }).collect();
    for (k, r) in chaves.iter().zip(&mut r).filter(|(_, r)| r.is_none()) {
        let novo = !guardados.contains_key(*k);
        let livre = |l: Lugar| !usadas.contains(&l);
        let casa = pouso.filter(|_| novo).and_then(|p| perto(p, malhas, &livre))
            .or_else(|| casas(malhas).find(|l| livre(*l) && !tomada(*l)))
            .or_else(|| casas(malhas).find(|l| livre(*l)));
        // Tudo cheio: um por cima do outro, no canto, ate abrir lugar.
        let l = casa.unwrap_or(Lugar { mon: malhas.iter().position(|m| m.principal).unwrap_or(0), col: 0, lin: 0 });
        usadas.insert(l);
        if novo && casa.is_some() { if let Some(m) = malhas.get(l.mon) { guardados.insert(k.to_string(), Guardado { monitor: m.id.clone(), col: l.col, lin: l.lin }); } }
        *r = Some(l);
    }
    r.into_iter().flatten().collect()
}

/// A casa livre mais perto desta, no mesmo monitor.
pub fn perto(p: Lugar, malhas: &[Malha], livre: &dyn Fn(Lugar) -> bool) -> Option<Lugar> {
    let m = malhas.get(p.mon)?;
    (0..m.cols).flat_map(|col| (0..m.lins).map(move |lin| Lugar { mon: p.mon, col, lin })).filter(|l| livre(*l)).min_by_key(|l| { let (c, n) = (l.col - p.col, l.lin - p.lin); (c * c + n * n, c.abs(), l.col, l.lin) })
}

/// Os escolhidos vao juntos: o que foi pego cai na casa `para` e os outros guardam a distancia dele.
pub fn levar(de: &[Lugar], pego: usize, para: Lugar, parados: &HashSet<Lugar>, malhas: &[Malha]) -> Vec<Lugar> {
    let (mut usadas, base) = (parados.clone(), de[pego]);
    let mut r = de.to_vec();
    let mut ordem: Vec<usize> = (0..de.len()).collect();
    ordem.sort_by_key(|i| *i != pego);
    for i in ordem {
        // Em outro monitor a distancia nao diz nada: ficam todos em volta.
        let quero = if de[i].mon == base.mon { Lugar { mon: para.mon, col: para.col + de[i].col - base.col, lin: para.lin + de[i].lin - base.lin } } else { para };
        if let Some(l) = perto(quero, malhas, &|l| !usadas.contains(&l)) { usadas.insert(l); r[i] = l; }
    }
    r
}

#[cfg(test)]
mod testes {
    use super::*;
    fn m(id: &str, cols: i32, lins: i32, principal: bool) -> Malha { Malha { id: id.into(), cols, lins, principal } }
    fn l(mon: usize, col: i32, lin: i32) -> Lugar { Lugar { mon, col, lin } }
    #[test] fn enche_pela_direita_e_lembra() {
        let mut g = HashMap::new();
        let ms = [m("b", 2, 2, false), m("a", 2, 2, true)];
        assert_eq!(arrumar(&["x", "y", "z"], &mut g, &ms, &|_| false, None), [l(1, 0, 0), l(1, 0, 1), l(1, 1, 0)]);
        // Um sai: os outros nao andam.
        assert_eq!(arrumar(&["x", "z"], &mut g, &ms, &|_| false, None), [l(1, 0, 0), l(1, 1, 0)]);
    }
    #[test] fn monitor_desligado_so_empresta() {
        let mut g = HashMap::from([("x".to_string(), Guardado { monitor: "tv".into(), col: 1, lin: 1 })]);
        assert_eq!(arrumar(&["x"], &mut g, &[m("a", 3, 3, true)], &|_| false, None), [l(0, 0, 0)]);
        assert_eq!(g["x"].monitor, "tv");
        assert_eq!(arrumar(&["x"], &mut g, &[m("a", 3, 3, true), m("tv", 3, 3, false)], &|_| false, None), [l(1, 1, 1)]);
    }
    #[test] fn desvia_do_widget_e_pousa_onde_soltou() {
        let mut g = HashMap::new();
        let ms = [m("a", 3, 3, true)];
        assert_eq!(arrumar(&["x"], &mut g, &ms, &|l| l.col == 0, None), [l(0, 1, 0)]);
        assert_eq!(arrumar(&["x", "n"], &mut g, &ms, &|_| false, Some(l(0, 1, 0)))[1], l(0, 1, 1));
        // Cheio demais: ninguem some.
        assert_eq!(arrumar(&["1", "2", "3"], &mut HashMap::new(), &[m("a", 1, 1, true)], &|_| false, None).len(), 3);
    }
    #[test] fn leva_o_grupo_junto() {
        let ms = [m("a", 5, 5, true), m("b", 2, 2, false)];
        assert_eq!(levar(&[l(0, 0, 0), l(0, 1, 0)], 0, l(0, 2, 2), &HashSet::new(), &ms), [l(0, 2, 2), l(0, 3, 2)]);
        // Casa tomada por quem ficou: a vizinha.
        let r = levar(&[l(0, 0, 0)], 0, l(0, 2, 2), &HashSet::from([l(0, 2, 2)]), &ms);
        assert_eq!((r[0].col - 2).abs() + (r[0].lin - 2).abs(), 1);
        let r = levar(&[l(0, 4, 4), l(0, 0, 0)], 0, l(1, 0, 0), &HashSet::new(), &ms);
        assert!(r.iter().all(|x| x.mon == 1) && r[0] != r[1]);
    }
}
