" Colours for amerta. Neovim finds this file by its name.

if exists("b:current_syntax") | finish | endif

syntax keyword amertaKeyword alias and annotation as break call cast child continue defer delegate do else elsif end extern fn for if impl import in
syntax keyword amertaKeyword limit link loop match monitor newtype next not on or protocol pub receive registry reply return self spawn
syntax keyword amertaKeyword state stop struct supervisor test trait type under when while with within across unless
syntax match amertaKeyword "^\s*on\s.*\zs\<from\ze\s\+\l"
syntax keyword amertaConstant None true false infinity
syntax match amertaType "\<\u\w*\>"
syntax match amertaAnnotation "@\(\l\w*\.\)\?\u\w*"
syntax match amertaNumber "\<\d[0-9_]*\(\.\d\+\)\?\>"
syntax match amertaFunction "\<\l\w*\ze("
syntax match amertaComment "#.*$"
syntax region amertaPart matchgroup=Special start="#{" end="}" contained contains=TOP
syntax region amertaString start=+\<b"+ skip=+\\.+ end=+"+
syntax region amertaString start=+\<r"+ end=+"+
syntax region amertaString start=+"+ skip=+\\.+ end=+"+ contains=amertaPart
syntax region amertaString start=+"""+ skip=+\\.+ end=+"""+ contains=amertaPart
syntax region amertaString start=+\<r"""+ end=+"""+
syntax match amertaTag "</\?\a[A-Za-z0-9:-]*" contained
syntax match amertaAttribute "\s\@<=[A-Za-z@:][A-Za-z0-9:.-]*\ze=" contained
syntax region amertaHtmlComment start="<!--" end="-->" contained contains=amertaPart
syntax region amertaString matchgroup=amertaString start=+\<html"+ skip=+\\.+ end=+"+ contains=amertaPart,amertaTag,amertaAttribute,amertaHtmlComment
syntax region amertaString matchgroup=amertaString start=+\<html"""+ skip=+\\.+ end=+"""+ contains=amertaPart,amertaTag,amertaAttribute,amertaHtmlComment
highlight default link amertaKeyword Keyword
highlight default link amertaTag Statement
highlight default link amertaAttribute Type
highlight default link amertaHtmlComment Comment
highlight default link amertaConstant Constant
highlight default link amertaType Type
highlight default link amertaAnnotation PreProc
highlight default link amertaNumber Number
highlight default link amertaFunction Function
highlight default link amertaComment Comment
highlight default link amertaString String

let b:current_syntax = "amerta"
