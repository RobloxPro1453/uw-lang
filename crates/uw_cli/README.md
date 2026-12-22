# uw_cli

The `uw` program: `new`, `check`, `play`, `test`, `build`, `add`, `words`, `explain`, `compare`, `balance`, the language
server (`lsp`) and the commands of the classic syntax. `uw --help --all` lists them.

`src/play.rs` and `src/play/` play a mod without the game, `src/readable.rs` reads a `uw new` project, `src/add.rs`
copies the pieces of `pieces/` into a mod. Tests that build whole mods are in `tests/pieces.rs`.
