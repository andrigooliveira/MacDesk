// node notas/assinar.mjs <versao> <sha256 em hexa>: imprime a assinatura. A chave, atualizacoes.pem, nunca vai para o git nem e recriada.
import fs from 'fs';import crypto from 'crypto';
const [v,h]=process.argv.slice(2);
console.log(crypto.sign('sha256',Buffer.from(`MacDesk|${v}|${h}`),{key:fs.readFileSync(new URL('../atualizacoes.pem',import.meta.url)),dsaEncoding:'ieee-p1363'}).toString('hex'));
