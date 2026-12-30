" Colours for eciton. Neovim finds this file by its name.

if exists("b:current_syntax") | finish | endif

syntax keyword ecitonKeyword alias and annotation as break call cast child continue defer delegate do else elsif end extern fn for if impl import in
syntax keyword ecitonKeyword limit link loop match monitor newtype next not on or protocol pub receive registry reply return self spawn
syntax keyword ecitonKeyword state stop struct supervisor test trait type under when while with within across unless
syntax match ecitonKeyword "^\s*on\s.*\zs\<from\ze\s\+\l"
syntax keyword ecitonConstant None true false infinity
syntax match ecitonType "\<\u\w*\>"
syntax match ecitonAnnotation "@\(\l\w*\.\)\?\u\w*"
syntax match ecitonNumber "\<\d[0-9_]*\(\.\d\+\)\?\>"
syntax match ecitonFunction "\<\l\w*\ze("
syntax match ecitonComment "#.*$"
syntax region ecitonPart matchgroup=Special start="#{" end="}" contained contains=TOP
syntax region ecitonString start=+\<b"+ skip=+\\.+ end=+"+
syntax region ecitonString start=+\<r"+ end=+"+
syntax region ecitonString start=+"+ skip=+\\.+ end=+"+ contains=ecitonPart
syntax region ecitonString start=+"""+ skip=+\\.+ end=+"""+ contains=ecitonPart
syntax region ecitonString start=+\<r"""+ end=+"""+
syntax match ecitonTag "</\?\a[A-Za-z0-9:-]*" contained
syntax match ecitonAttribute "\s\@<=[A-Za-z@:][A-Za-z0-9:.-]*\ze=" contained
syntax region ecitonHtmlComment start="<!--" end="-->" contained contains=ecitonPart
syntax region ecitonString matchgroup=ecitonString start=+\<html"+ skip=+\\.+ end=+"+ contains=ecitonPart,ecitonTag,ecitonAttribute,ecitonHtmlComment
syntax region ecitonString matchgroup=ecitonString start=+\<html"""+ skip=+\\.+ end=+"""+ contains=ecitonPart,ecitonTag,ecitonAttribute,ecitonHtmlComment
highlight default link ecitonKeyword Keyword
highlight default link ecitonTag Statement
highlight default link ecitonAttribute Type
highlight default link ecitonHtmlComment Comment
highlight default link ecitonConstant Constant
highlight default link ecitonType Type
highlight default link ecitonAnnotation PreProc
highlight default link ecitonNumber Number
highlight default link ecitonFunction Function
highlight default link ecitonComment Comment
highlight default link ecitonString String

let b:current_syntax = "eciton"
