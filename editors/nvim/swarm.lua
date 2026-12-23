-- swarm for Neovim 0.11 or later. With LazyVim, copy or link this file into
-- ~/.config/nvim/lua/plugins/; without it, into ~/.config/nvim/plugin/.
-- `swarm` has to be on the PATH.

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
    vim.cmd([[
      syntax keyword swarmKeyword alias and as break call cast child continue defer do else elsif end extern fn for if impl import in
      syntax keyword swarmKeyword limit link loop match monitor newtype next not or protocol pub receive registry return self server spawn
      syntax keyword swarmKeyword state stop struct supervisor test trait type under when while with within
      syntax keyword swarmConstant None true false infinity
      syntax match swarmType "\<\u\w*\>"
      syntax match swarmNumber "\<\d[0-9_]*\(\.\d\+\)\?\>"
      syntax match swarmFunction "\<\l\w*\ze("
      syntax match swarmComment "#.*$"
      syntax region swarmPart matchgroup=Special start="#{" end="}" contained contains=TOP
      syntax region swarmString start=+"+ skip=+\\.+ end=+"+ contains=swarmPart
      syntax region swarmString start=+"""+ skip=+\\.+ end=+"""+ contains=swarmPart
      highlight default link swarmKeyword Keyword
      highlight default link swarmConstant Constant
      highlight default link swarmType Type
      highlight default link swarmNumber Number
      highlight default link swarmFunction Function
      highlight default link swarmComment Comment
      highlight default link swarmString String
    ]])
  end,
})

return {}
