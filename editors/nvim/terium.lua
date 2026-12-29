-- Tetramorium for Neovim 0.11 or later. With LazyVim, link this file into
-- ~/.config/nvim/lua/plugins/; without it, into ~/.config/nvim/plugin/. A link and no
-- copy, as the colours are in `syntax/` next to it.
-- `terium` has to be on the PATH.

local here = vim.uv.fs_realpath(debug.getinfo(1, "S").source:sub(2))
vim.opt.rtp:append(vim.fs.dirname(here))

vim.filetype.add({ extension = { terium = "terium" } })

vim.lsp.config("terium", {
  cmd = { "terium", "lsp" },
  filetypes = { "terium" },
  root_markers = { "terium.toml", ".git" },
})
vim.lsp.enable("terium")

vim.api.nvim_create_autocmd("FileType", {
  pattern = "terium",
  callback = function()
    vim.bo.commentstring = "# %s"
    vim.bo.shiftwidth = 2
    vim.bo.expandtab = true
  end,
})

return {}
