# Backpacks Lite

Reimplementação limpa em Rust, no espírito do Sophisticated Backpacks (`26.3-3.26.23`), para o [Horizon](https://github.com/rdbtCVS/horizon) (commit `f1bb66f353cf67f2aa4665293fc75c8d91186fc7`).

## Estrutura

- `crates/backpacks-lite-core`: regras puras (`#![forbid(unsafe_code)]`), sem dependência do jogo — 6 tiers de mochila (`Leather` 27, `Copper` 36, `Iron` 54, `Gold` 81, `Diamond` 108, `Netherite` 120 slots), slots de upgrade, multiplicadores de pilha (`2x/4x/8x/16x`), filtros, compactação 2x2/3x3, void e alimentação automática.
- `mod/`: camada WASM (`backpacks_lite`) para o Horizon, com registro dos 6 blocos de mochila, 11 itens de upgrade, block entity `backpacks_lite:backpack` e comandos `/bp info|tier|put|take|upgrade`.
- `crates/hmod-load`: validador offline do `.hmod` e checagem de duplicação de `BlockPart`.

## Testes

```bash
cargo test --workspace
cargo clippy --all-targets -- -D warnings
```
