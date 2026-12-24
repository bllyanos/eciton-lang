-- swarm for Neovim 0.11 or later. With LazyVim, link this file into
-- ~/.config/nvim/lua/plugins/; without it, into ~/.config/nvim/plugin/. A link and no
-- copy, as the colours are in `syntax/` next to it.
-- `swarm` has to be on the PATH.

local here = vim.uv.fs_realpath(debug.getinfo(1, "S").source:sub(2))
vim.opt.rtp:append(vim.fs.dirname(here))

vim.filetype.add({ extension = { swr = "swarm" } })

vim.lsp.config("swarm", {
  cmd = { "swarm", "lsp" },
  filetypes = { "swarm" },
  root_markers = { "swarm.toml", ".git" },
})
vim.lsp.enable("swarm")

vim.api.nvim_create_autocmd("FileType", {
  pattern = "swarm",
  callback = function()
    vim.bo.commentstring = "# %s"
    vim.bo.shiftwidth = 2
    vim.bo.expandtab = true
  end,
})

return {}
