" Colours for swarm. Neovim finds this file by its name.

if exists("b:current_syntax") | finish | endif

syntax keyword swarmKeyword alias and annotation as break call cast child continue defer delegate do else elsif end extern fn for if impl import in
syntax keyword swarmKeyword limit link loop match monitor newtype next not on or protocol pub receive registry reply return self server spawn
syntax keyword swarmKeyword state stop struct supervisor test trait type under when while with within
syntax match swarmKeyword "^\s*on\s.*\zs\<from\ze\s\+\l"
syntax keyword swarmConstant None true false infinity
syntax match swarmType "\<\u\w*\>"
syntax match swarmAnnotation "@\(\l\w*\.\)\?\u\w*"
syntax match swarmNumber "\<\d[0-9_]*\(\.\d\+\)\?\>"
syntax match swarmFunction "\<\l\w*\ze("
syntax match swarmComment "#.*$"
syntax region swarmPart matchgroup=Special start="#{" end="}" contained contains=TOP
syntax region swarmString start=+\<b"+ skip=+\\.+ end=+"+
syntax region swarmString start=+\<r"+ end=+"+
syntax region swarmString start=+"+ skip=+\\.+ end=+"+ contains=swarmPart
syntax region swarmString start=+"""+ skip=+\\.+ end=+"""+ contains=swarmPart
syntax region swarmString start=+\<r"""+ end=+"""+
highlight default link swarmKeyword Keyword
highlight default link swarmConstant Constant
highlight default link swarmType Type
highlight default link swarmAnnotation PreProc
highlight default link swarmNumber Number
highlight default link swarmFunction Function
highlight default link swarmComment Comment
highlight default link swarmString String

let b:current_syntax = "swarm"
