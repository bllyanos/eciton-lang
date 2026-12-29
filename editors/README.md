# Editors

`terium lsp` shows mistakes while you type, types and comments on hover and from which module they are, what a call takes,
definitions, completion, and the outline of a file, and formats it. It finds every use of a name, and
gives it another one in the whole project. That is only done if everything still means the same afterwards. It adds missing imports too: as a code action, or
together with what was completed. It works with every editor that knows the
Language Server Protocol. `terium` has to be on the `PATH`:

```sh
cargo build --release
ln -s "$PWD/target/release/terium" ~/.local/bin/terium
```

**Neovim** (0.11 or later, LazyVim):

```sh
ln -s "$PWD/editors/nvim/terium.lua" ~/.config/nvim/lua/plugins/terium.lua
```

**VS Code** (needs npm once):

```sh
(cd editors/vscode && npm install)
ln -s "$PWD/editors/vscode" ~/.vscode/extensions/bllyanos.terium-0.0.1
```

Files are formatted when they are saved: LazyVim and VS Code ask the language server for it.
Plain Neovim needs one line more:

```lua
vim.api.nvim_create_autocmd("BufWritePre", { pattern = "*.terium", callback = function() vim.lsp.buf.format() end })
```

Others run `terium lsp` for files that end in `.terium`.
