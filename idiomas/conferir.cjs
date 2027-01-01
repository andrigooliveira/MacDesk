// Confere as tabelas sem compilar: node idiomas/conferir.cjs [tabela] [arquivos .rs ou pastas...]
const f = require('fs'), p = require('path'), raiz = p.join(__dirname, '..');
const [tab, ...alvos] = process.argv.slice(2);
const marcas = t => [...t.matchAll(/\{\d\}/g)].map(m => m[0]).sort().join();
const todas = new Map(); let erros = 0; const erro = t => { erros++; console.log(t); };
for (const a of f.readdirSync(__dirname).filter(a => a.endsWith('.txt'))) f.readFileSync(p.join(__dirname, a), 'utf8').split(/\r?\n/).forEach((l, i) => {
  if (!l || l[0] === '#') return;
  const c = l.split(' | ').map(x => x.trim()), onde = `${a}:${i + 1}`, minha = !tab || a === tab + '.txt';
  if (minha && (c.length !== 7 || c.some(x => !x))) erro(`${onde} tem ${c.length} colunas ou uma vazia: ${l.slice(0, 80)}`);
  if (minha && c.some(x => marcas(x) !== marcas(c[0]))) erro(`${onde} perdeu uma marca {n}: ${c[0]}`);
  if (minha && todas.get(c[0]) === a) erro(`${onde} repetida: ${c[0]}`);
  todas.set(c[0], a);
});
const ler = a => f.statSync(a).isDirectory() ? f.readdirSync(a).flatMap(x => ler(p.join(a, x))) : a.endsWith('.rs') ? [a] : [];
for (const a of (alvos.length ? alvos.map(x => p.resolve(x)) : [p.join(raiz, 'src')]).flatMap(ler)) {
  const t = f.readFileSync(a, 'utf8');
  for (const m of t.matchAll(/\btrf?\(\s*"((?:[^"\\]|\\.)*)"/g)) { const s = m[1].replace(/\\"/g, '"').replace(/\\\\/g, '\\'); if (!todas.has(s)) erro(`${p.relative(raiz, a)}: sem tradução: ${s}`); }
}
console.log(erros ? `${erros} problemas` : 'tudo certo'); process.exit(erros ? 1 : 0);
