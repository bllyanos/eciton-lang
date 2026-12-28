-- amerta for Neovim 0.11 or later. With LazyVim, link this file into
-- ~/.config/nvim/lua/plugins/; without it, into ~/.config/nvim/plugin/. A link and no
-- copy, as the colours are in `syntax/` next to it.
-- `amerta` has to be on the PATH.

local here = vim.uv.fs_realpath(debug.getinfo(1, "S").source:sub(2))
vim.opt.rtp:append(vim.fs.dirname(here))

vim.filetype.add({ extension = { amt = "amerta" } })

vim.lsp.config("amerta", {
  cmd = { "amerta", "lsp" },
  filetypes = { "amerta" },
  root_markers = { "amerta.toml", ".git" },
})
vim.lsp.enable("amerta")

vim.api.nvim_create_autocmd("FileType", {
  pattern = "amerta",
  callback = function()
    vim.bo.commentstring = "# %s"
    vim.bo.shiftwidth = 2
    vim.bo.expandtab = true
  end,
})

return {}
