# Publicar uma versão

1. Suba a versão em `Cargo.toml`, rode `cargo test` e `cargo build --release`.
2. Copie `target/release/MacDesk.exe` como `MacDesk-Instalador.exe`: é o mesmo programa, e o nome faz dele o instalador.
3. `sha256sum` do arquivo e `node notas/assinar.mjs <versao> <sha256>`. A chave `atualizacoes.pem` fica só neste PC, fora do git, e não pode ser recriada: os programas instalados só aceitam a dela.
4. `versao.json` com `versao`, `notas`, `sha256` e `assinatura`.
5. `gh release create v<versao> MacDesk-Instalador.exe versao.json`. O marcador tem de ser `v` e a versão.
