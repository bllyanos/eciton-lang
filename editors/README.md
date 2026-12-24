# Editors

`swarm lsp` shows mistakes while you type, types and comments on hover, what a call takes,
definitions, completion, and the outline of a file. It adds missing imports too: as a code action, or
together with what was completed. It works with every editor that knows the
Language Server Protocol. `swarm` has to be on the `PATH`:

```sh
cargo build --release
ln -s "$PWD/target/release/swarm" ~/.local/bin/swarm
```

**Neovim** (0.11 or later, LazyVim):

```sh
ln -s "$PWD/editors/nvim/swarm.lua" ~/.config/nvim/lua/plugins/swarm.lua
```

**VS Code** (needs npm once):

```sh
(cd editors/vscode && npm install)
ln -s "$PWD/editors/vscode" ~/.vscode/extensions/bllyanos.swarm-0.0.1
```

Others run `swarm lsp` for files that end in `.swr`.
