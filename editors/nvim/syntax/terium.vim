" Colours for terium. Neovim finds this file by its name.

if exists("b:current_syntax") | finish | endif

syntax keyword teriumKeyword alias and annotation as break call cast child continue defer delegate do else elsif end extern fn for if impl import in
syntax keyword teriumKeyword limit link loop match monitor newtype next not on or protocol pub receive registry reply return self spawn
syntax keyword teriumKeyword state stop struct supervisor test trait type under when while with within across unless
syntax match teriumKeyword "^\s*on\s.*\zs\<from\ze\s\+\l"
syntax keyword teriumConstant None true false infinity
syntax match teriumType "\<\u\w*\>"
syntax match teriumAnnotation "@\(\l\w*\.\)\?\u\w*"
syntax match teriumNumber "\<\d[0-9_]*\(\.\d\+\)\?\>"
syntax match teriumFunction "\<\l\w*\ze("
syntax match teriumComment "#.*$"
syntax region teriumPart matchgroup=Special start="#{" end="}" contained contains=TOP
syntax region teriumString start=+\<b"+ skip=+\\.+ end=+"+
syntax region teriumString start=+\<r"+ end=+"+
syntax region teriumString start=+"+ skip=+\\.+ end=+"+ contains=teriumPart
syntax region teriumString start=+"""+ skip=+\\.+ end=+"""+ contains=teriumPart
syntax region teriumString start=+\<r"""+ end=+"""+
syntax match teriumTag "</\?\a[A-Za-z0-9:-]*" contained
syntax match teriumAttribute "\s\@<=[A-Za-z@:][A-Za-z0-9:.-]*\ze=" contained
syntax region teriumHtmlComment start="<!--" end="-->" contained contains=teriumPart
syntax region teriumString matchgroup=teriumString start=+\<html"+ skip=+\\.+ end=+"+ contains=teriumPart,teriumTag,teriumAttribute,teriumHtmlComment
syntax region teriumString matchgroup=teriumString start=+\<html"""+ skip=+\\.+ end=+"""+ contains=teriumPart,teriumTag,teriumAttribute,teriumHtmlComment
highlight default link teriumKeyword Keyword
highlight default link teriumTag Statement
highlight default link teriumAttribute Type
highlight default link teriumHtmlComment Comment
highlight default link teriumConstant Constant
highlight default link teriumType Type
highlight default link teriumAnnotation PreProc
highlight default link teriumNumber Number
highlight default link teriumFunction Function
highlight default link teriumComment Comment
highlight default link teriumString String

let b:current_syntax = "terium"
