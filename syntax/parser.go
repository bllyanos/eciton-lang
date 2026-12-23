package syntax

import (
	"fmt"
	"math/big"
	"slices"
	"strings"
)

// Parse turns the text of one file into its tree. The error is an *Error.
func Parse(code string) (program *Program, err error) {
	defer func() {
		if e := recover(); e != nil {
			mistake, ok := e.(*Error)
			if !ok {
				panic(e)
			}
			program, err = nil, mistake
		}
	}()
	code = strings.TrimPrefix(code, "\ufeff")
	p := &parser{toks: layout(tokenize(code, Loc{1, 1}))}
	body := p.statements()
	if p.tok().kind != eof {
		p.unexpected()
	}
	return &Program{body}, nil
}

// maxNesting keeps absurd input from using up the stack.
const maxNesting = 5000

type parser struct {
	toks    []token
	pos     int
	nesting int
	// unclosed is the last declaration that ends with its line instead of `end`.
	unclosed Node
	wasShort bool
}

// ---- tokens

func (p *parser) tok() token { return p.toks[p.pos] }
func (p *parser) prev() token {
	if p.pos == 0 {
		return token{}
	}
	return p.toks[p.pos-1]
}
func (p *parser) peek(n int) token { return p.toks[min(p.pos+n, len(p.toks)-1)] }
func (p *parser) next() token      { t := p.toks[p.pos]; p.pos++; return t }

func (t token) is(values ...string) bool {
	return t.kind != text && t.value != "" && slices.Contains(values, t.value)
}
func (t token) isWord(word string) bool { return t.kind == keyword && t.value == word }
func (t token) isName() bool            { return t.kind == ident || t.kind == typeName }
func (t token) isUpper() bool           { return t.isName() && upper(t.value) }

func (p *parser) at(values ...string) bool { return p.tok().is(values...) }
func (p *parser) atWord(word string) bool  { return p.tok().isWord(word) }

func (p *parser) eat(value string) bool {
	if p.at(value) {
		p.pos++
		return true
	}
	return false
}

func (p *parser) eatWord(word string) bool {
	if p.atWord(word) {
		p.pos++
		return true
	}
	return false
}

func (p *parser) skipNewlines() {
	for p.tok().kind == newline {
		p.pos++
	}
}

func (t token) describe() string {
	switch t.kind {
	case eof:
		return "end of file"
	case newline:
		return "end of line"
	}
	return "`" + t.value + "`"
}

func failAt(at Loc, format string, args ...any) {
	panic(&Error{at, fmt.Sprintf(format, args...)})
}

// fail explains a word from another language if one stands here.
func (p *parser) fail(format string, args ...any) { p.failAtTok(p.tok(), format, args...) }

func (p *parser) failAtTok(t token, format string, args ...any) {
	for _, near := range []token{p.prev(), t} {
		if hint := foreign[near.value]; hint != "" && near.isName() {
			failAt(t.Loc, "`%s` is not a word in swarm: %s", near.value, hint)
		}
	}
	failAt(t.Loc, format, args...)
}

func (p *parser) unexpected() { p.fail("unexpected %s", p.tok().describe()) }

func (p *parser) expect(value, why string) token {
	if !p.at(value) {
		if why != "" {
			why = " " + why
		}
		p.fail("expected `%s`%s, found %s", value, why, p.tok().describe())
	}
	return p.next()
}

func (p *parser) name(what string) token {
	if !p.tok().isName() {
		p.fail("expected %s, found %s", what, p.tok().describe())
	}
	return p.next()
}

// attempt rewinds if what is read does not fit.
func (p *parser) attempt(read func() bool) (ok bool) {
	start := p.pos
	defer func() {
		if e := recover(); e != nil {
			if _, mistake := e.(*Error); !mistake {
				panic(e)
			}
			ok = false
		}
		if !ok {
			p.pos = start
		}
	}()
	return read()
}

func (p *parser) deeper() {
	if p.nesting++; p.nesting > maxNesting {
		failAt(p.tok().Loc, "this program is nested too deeply")
	}
}

// ---- blocks

func (p *parser) atBlockEnd() bool {
	i := p.pos
	for p.toks[i].kind == newline {
		i++
	}
	t := p.toks[i]
	return t.kind == eof || t.is("}") || t.kind == keyword && t.is("end", "else", "elsif")
}

func (p *parser) statements() []Node {
	body := []Node{}
	p.skipNewlines()
	for !p.atBlockEnd() {
		n := p.statement()
		p.terminate(n)
		body = append(body, n)
	}
	p.skipNewlines()
	return joinVersions(body, true)
}

// hasEnd is true for what closes with `end`, so another statement can follow at once.
func hasEnd(n Node) bool {
	switch n.(type) {
	case *Fn, *Handler, *TypeDecl, *ServerDecl, *SupervisorDecl, *If, *Match, *ForIn, *While, *Receive, *Test:
		return true
	}
	return false
}

func (p *parser) terminate(n Node) {
	switch {
	case n != nil && hasEnd(n) && n != p.unclosed:
		p.eat(";")
	case p.eat(";") || p.tok().kind == newline:
	default:
		if !p.atBlockEnd() {
			p.unexpected()
		}
		return
	}
	p.skipNewlines()
}

func (p *parser) open() token { return p.expect("do", "to open a block") }
func (p *parser) close(opener token) {
	p.expect("end", fmt.Sprintf("to close the block opened on line %d", opener.Line))
}

func (p *parser) block() []Node {
	opener := p.open()
	body := p.statements()
	p.close(opener)
	return body
}

// ---- statements

func (p *parser) statement() Node {
	p.deeper()
	defer func() { p.nesting-- }()
	t := p.tok()
	if t.isName() && p.peek(1).is(":") && p.peek(2).kind == keyword && p.peek(2).is("for", "while", "loop") {
		p.fail("loops in swarm have no labels")
	}
	if t.kind == keyword {
		switch t.value {
		case "fn":
			if p.peek(1).isName() {
				return p.fn("", t, false)
			}
		case "pub", "extern", "struct", "type", "alias", "newtype", "server", "supervisor":
			return p.declaration()
		case "return":
			p.next()
			if p.tok().kind == newline || p.at(";") || p.atBlockEnd() {
				return &Return{t.Loc, nil}
			}
			first := p.expression()
			if !p.at(",") {
				return &Return{t.Loc, first}
			}
			items := []Node{first}
			for p.eat(",") {
				items = append(items, p.expression())
			}
			return &Return{t.Loc, &Tuple{t.Loc, items}}
		case "break", "continue":
			p.next()
			if p.tok().isName() && p.tok().Line == t.Line {
				p.fail("loops in swarm have no labels")
			}
			if t.value == "break" {
				return &Break{t.Loc}
			}
			return &Continue{t.Loc}
		case "loop":
			p.next()
			return &While{t.Loc, &Bool{t.Loc, true}, p.block()}
		case "while":
			p.next()
			cond := p.expression()
			return &While{t.Loc, cond, p.block()}
		case "for":
			return p.forIn()
		case "next":
			p.next()
			name := p.name("a state name").value
			p.expect("=", "after the state name")
			return &Next{t.Loc, name, p.expression()}
		case "defer":
			p.next()
			return &Defer{t.Loc, p.statement()}
		case "stop":
			p.next()
			return &Stop{t.Loc}
		case "monitor":
			p.next()
			return &Monitor{t.Loc, p.expression()}
		case "link":
			p.next()
			return &Link{t.Loc, p.expression()}
		case "registry":
			p.next()
			name, ann := p.annotated("a registry name")
			return &RegistryDecl{t.Loc, name.value, ann}
		case "import":
			p.next()
			return &Import{t.Loc, p.source()}
		case "test":
			p.next()
			if p.tok().kind != text {
				p.fail("a test needs a description in quotes")
			}
			name := p.next().stringValue()
			return &Test{t.Loc, name, p.block()}
		}
	}
	if n := p.takenApart(); n != nil {
		return n
	}
	if n := p.typedLet(); n != nil {
		return n
	}
	target := p.expression()
	if p.at("=", ":=", "<-") {
		if !p.at("=") {
			p.fail("swarm assigns with `=`, not `%s`", p.tok().value)
		}
		switch target := target.(type) {
		case *Ident:
			p.next()
			return &Let{Loc: t.Loc, Names: []string{target.Name}, Implicit: true, Value: p.expression()}
		case *Field, *Index:
			p.next()
			return &Assign{t.Loc, target, p.expression()}
		}
		p.failAtTok(t, "only names, fields and elements can be assigned to")
	}
	if p.eat("!") {
		n := &Tell{Loc: t.Loc, Target: target, Message: p.expression()}
		if p.eatWord("after") {
			n.Delay = p.binary(0)
		}
		return n
	}
	return target
}

// source is a quoted path, or names with dots.
func (p *parser) source() string {
	if p.tok().kind == text {
		return p.next().stringValue()
	}
	ref := p.name("a module name or a quoted path").value
	for p.eat(".") {
		ref += "." + p.name("a module name").value
	}
	return ref
}

// takenApart is `Point(x:, y:) = p`, or nil.
func (p *parser) takenApart() Node {
	t := p.tok()
	if !t.isUpper() || !p.peek(1).is("(", "{") {
		return nil
	}
	end := p.pos + 1
	for depth := 0; p.toks[end].kind != eof; end++ {
		if p.toks[end].is("(", "[", "{") {
			depth++
		} else if p.toks[end].is(")", "]", "}") {
			if depth--; depth == 0 {
				break
			}
		}
	}
	if end+1 >= len(p.toks) || !p.toks[end+1].is("=") {
		return nil
	}
	pattern := p.pattern()
	namedOnce(pattern)
	p.expect("=", "after the pattern")
	return &Let{Loc: t.Loc, Names: PatternNames(pattern), Pattern: pattern, Value: p.expression()}
}

// typedLet is `x: Int = 1` or `a, b = f()`, or nil.
func (p *parser) typedLet() Node {
	t := p.tok()
	if !t.isName() || !p.peek(1).is(":", ",") {
		return nil
	}
	let := &Let{Loc: t.Loc}
	if !p.attempt(func() bool {
		var name token
		name, let.Ann = p.annotated("a name")
		let.Names = []string{name.value}
		for p.eat(",") {
			let.Names = append(let.Names, p.name("a name").value)
		}
		return p.eat("=")
	}) {
		return nil
	}
	let.Value = p.expression()
	return let
}

func (p *parser) forIn() Node {
	n := &ForIn{Loc: p.next().Loc}
	n.Name = p.name("a loop variable").value
	if p.eat(",") {
		n.Index, n.Name = n.Name, p.name("a second loop variable").value
	}
	p.expect("in", "after the loop variable")
	n.Iter = p.expression()
	n.Body = p.block()
	return n
}

func (p *parser) ifElse() *If {
	p.deeper()
	defer func() { p.nesting-- }()
	n := &If{Loc: p.next().Loc}
	n.Cond = p.expression()
	opener := p.open()
	n.Then = p.statements()
	switch {
	case p.atWord("elsif"):
		n.Else = []Node{p.ifElse()}
		return n // its `end` was that of the last branch
	case p.eatWord("else"):
		if p.atWord("if") && p.tok().Line == p.prev().Line {
			p.fail("swarm writes `elsif` instead of `else if`")
		}
		n.Else = p.statements()
	}
	p.close(opener)
	return n
}

func (p *parser) match() Node {
	t := p.next()
	subject := p.expression()
	opener := p.open()
	arms, _ := p.arms(false)
	p.close(opener)
	if len(arms) == 0 {
		failAt(t.Loc, "`match` needs at least one branch")
	}
	return &Match{t.Loc, subject, arms}
}

func (p *parser) receive() Node {
	n := &Receive{Loc: p.next().Loc}
	opener := p.open()
	n.Arms, n.After = p.arms(true)
	p.close(opener)
	return n
}

func (p *parser) arms(receives bool) (arms []Arm, after *After) {
	p.skipNewlines()
	for !p.atBlockEnd() {
		at := p.tok().Loc
		var arm Arm
		var ms Node
		if receives && p.eatWord("after") {
			ms = p.binary(0)
		} else {
			arm.Pattern = p.pattern()
			arm.When = p.guard()
		}
		p.expect("->", "after the pattern")
		isBlock := p.atWord("do")
		if isBlock {
			arm.Body = p.block()
		} else {
			arm.Body = []Node{p.statement()}
		}
		if ms == nil {
			namedOnce(arm.Pattern)
			arms = append(arms, arm)
		} else {
			if after != nil {
				failAt(at, "there is an `after` already")
			}
			after = &After{ms, arm.Body}
		}
		separated := p.eat(",") || p.eat(";") || p.tok().kind == newline
		p.skipNewlines()
		if !separated && !isBlock && !p.atBlockEnd() {
			p.fail("expected `,` or a new line before the next arm")
		}
	}
	return arms, after
}

// guard is `when n > 0` after a pattern, or nil.
func (p *parser) guard() Node {
	if p.atWord("if") {
		p.fail("conditions on a pattern start with `when` in swarm")
	}
	if !p.eat("when") {
		return nil
	}
	return p.binary(0)
}

// ---- patterns

func (p *parser) pattern() Pattern {
	p.deeper()
	defer func() { p.nesting-- }()
	t := p.tok()
	at := t.Loc
	switch {
	case p.eat("["):
		n := &PList{Loc: at}
		for !p.at("]") {
			if p.at("..") {
				p.fail("a list with a rest looks like `[first | rest]` in swarm")
			}
			n.Items = append(n.Items, p.pattern())
			if p.eat("|") {
				n.Rest = p.pattern()
				break
			}
			if !p.eat(",") {
				break
			}
		}
		p.expect("]", "to close the list")
		return n
	case p.eat("("):
		items := []Pattern{p.pattern()}
		for p.eat(",") {
			items = append(items, p.pattern())
		}
		p.expect(")", "to close the pattern")
		if len(items) == 1 {
			return items[0]
		}
		return &PTuple{at, items}
	case t.kind == number || p.at("-") && p.peek(1).kind == number:
		negative := p.eat("-")
		value := p.next().numberValue()
		if negative {
			switch v := value.(type) {
			case *big.Int:
				v.Neg(v)
			case float64:
				value = -v
			}
		}
		return &PLiteral{at, value}
	case t.kind == text:
		p.next()
		if t.parts() != nil {
			failAt(at, "a text in a pattern holds no values. Compare it with `when`")
		}
		return &PLiteral{at, t.stringValue()}
	case p.at("true", "false"):
		return &PLiteral{at, p.next().value == "true"}
	case p.eat("None"):
		return &PCtor{Loc: at, Name: "None"}
	case p.eatWord("else"):
		return &PWild{at}
	case !t.isName():
		p.fail("expected a pattern, found %s", t.describe())
	}
	p.next()
	switch {
	case t.value == "_":
		return &PWild{at}
	case p.eat("("):
		return p.fieldPatterns(t)
	case t.isUpper():
		return &PCtor{Loc: at, Name: t.value}
	}
	return &PBind{at, t.value}
}

// fieldPatterns is `(first, second)`, `(x: a, y:)` or `(x:, ..)`.
func (p *parser) fieldPatterns(name token) Pattern {
	n := &PCtor{Loc: name.Loc, Name: name.value}
	for !p.at(")") {
		if p.eat("..") {
			n.Open = true
			break
		}
		if t := p.tok(); t.isName() && p.peek(1).is(":") {
			p.pos += 2
			f := FieldPattern{Name: t.value}
			if p.at(",", ")") {
				f.Pattern = &PBind{t.Loc, t.value}
			} else {
				f.Pattern = p.pattern()
			}
			n.Fields = append(n.Fields, f)
		} else {
			n.Args = append(n.Args, p.pattern())
		}
		if !p.eat(",") {
			break
		}
	}
	p.expect(")", "to close the pattern")
	if len(n.Args) > 0 && (n.Open || len(n.Fields) > 0) {
		p.fail("either all parts of a pattern have a name or none")
	}
	return n
}

// ---- declarations

func (p *parser) declaration() Node {
	t := p.tok()
	vis := ""
	if p.eatWord("pub") {
		vis = "pub"
	}
	if p.atWord("fn") && p.peek(1).isName() {
		return p.fn(vis, t, false)
	}
	if p.eatWord("extern") {
		if !p.atWord("fn") || !p.peek(1).isName() {
			p.fail("`extern` declares a C function: extern fn name(...)")
		}
		f := p.fn(vis, p.tok(), true)
		return &ExternDecl{f.Loc, f.Name, f.Vis, f.TypeParams, f.Params, f.Ret}
	}
	word := p.tok()
	if word.kind != keyword || !word.is("struct", "type", "alias", "newtype", "server", "supervisor") {
		p.fail("expected a declaration, found %s", word.describe())
	}
	p.next()
	name := p.name("a name").value
	switch word.value {
	case "server":
		return p.server(t, name, vis)
	case "supervisor":
		return p.supervisor(t, name, vis)
	}
	params := p.typeParams()
	switch word.value {
	case "alias":
		p.expect("=", "after the new name")
		n := &AliasDecl{t.Loc, name, vis, params, p.typeExpr()}
		p.unclosed = n
		return n
	case "newtype":
		p.expect("=", "after the new name")
		variants := []Variant{{name, []FieldDecl{{Name: "value", Ann: p.typeExpr()}}}}
		n := &TypeDecl{Loc: t.Loc, Kind: "adt", Distinct: true, Name: name, Vis: vis, TypeParams: params, Variants: variants}
		p.unclosed = n
		return n
	case "type":
		n := &TypeDecl{Loc: t.Loc, Kind: "adt", Name: name, Vis: vis, TypeParams: params}
		p.expect("=", "after the type name")
		p.eat("|")
		for {
			v := Variant{Name: p.name("a variant name").value}
			if p.at("(") {
				v.Fields = p.fieldList()
			}
			n.Variants = append(n.Variants, v)
			if !p.eat("|") {
				break
			}
		}
		if len(n.Variants) == 1 && n.Variants[0].Name == name {
			failAt(t.Loc, "`%s` has only one shape: write `struct %s`", name, name)
		}
		p.unclosed = n
		return n
	}
	n := &TypeDecl{Loc: t.Loc, Kind: "struct", Name: name, Vis: vis, TypeParams: params}
	opener := p.open()
	p.skipNewlines()
	for !p.atBlockEnd() {
		if p.atWord("fn") {
			p.fail("a struct holds data only. A function that takes it stands on its own")
		}
		n.Fields = append(n.Fields, p.field())
		if !p.eat(",") && !p.eat(";") && p.tok().kind != newline && !p.atBlockEnd() {
			p.unexpected()
		}
		p.skipNewlines()
	}
	p.close(opener)
	return n
}

// field is `x: Int = 0`.
func (p *parser) field() FieldDecl {
	at := p.tok()
	if p.eatWord("pub") {
		p.failAtTok(at, "fields in swarm have no visibility of their own")
	}
	name, ann := p.annotated("a field name")
	f := FieldDecl{Name: name.value, Ann: ann}
	if p.at("=", ":=", "<-") {
		p.expect("=", "before the default value")
		f.Default = p.expression()
	}
	return f
}

func (p *parser) fieldList() []FieldDecl {
	var fields []FieldDecl
	p.expect("(", "")
	for !p.at(")") {
		fields = append(fields, p.field())
		if !p.eat(",") {
			break
		}
	}
	p.expect(")", "to close the fields")
	return fields
}

func (p *parser) server(t token, name, vis string) Node {
	n := &ServerDecl{Loc: t.Loc, Name: name, Vis: vis}
	if p.at("(") {
		n.Params = p.params(false)
	}
	opener := p.open()
	p.skipNewlines()
	var handlers []Node
	for !p.atBlockEnd() {
		at := p.tok()
		if at.kind != keyword || !at.is("state", "call", "cast") {
			p.fail("a server holds `state` and `call` / `cast` handlers, found %s", at.describe())
		}
		p.next()
		if at.value == "state" {
			field, ann := p.annotated("a state name")
			p.expect("=", "after the state name")
			n.State = append(n.State, StateVar{at.Loc, field.value, ann, p.expression()})
			p.terminate(nil)
			continue
		}
		message := p.name("a message name")
		if !message.isUpper() {
			p.failAtTok(message, "message names start with a capital letter")
		}
		h := &Handler{Kind: at.value, Fn: Fn{Loc: at.Loc, Name: message.value}}
		if p.at("(") {
			h.Params = p.params(true)
		}
		if at.value == "call" {
			h.Ret = p.returnType()
		}
		p.body(&h.Fn, h)
		p.terminate(h)
		handlers = append(handlers, h)
	}
	p.close(opener)
	for _, h := range joinVersions(handlers, false) {
		n.Handlers = append(n.Handlers, h.(*Handler))
	}
	return n
}

func (p *parser) supervisor(t token, name, vis string) Node {
	n := &SupervisorDecl{Loc: t.Loc, Name: name, Vis: vis, Strategy: "one"}
	if p.at("(") {
		n.Params = p.params(false)
	}
	opener := p.open()
	p.skipNewlines()
	for !p.atBlockEnd() {
		at := p.tok()
		if !at.is("child", "restart", "limit") {
			p.fail("a supervisor holds `restart`, `limit` and `child`, found %s", at.describe())
		}
		p.next()
		switch at.value {
		case "restart":
			n.Strategy = p.wordOf("a strategy", [][2]string{{"one", "one"}, {"all", "all"}, {"rest", "rest"}})
		case "limit":
			count := p.wholeNumber()
			p.expect("per", "between the number of restarts and the milliseconds")
			n.Limit = &Limit{count, p.wholeNumber()}
		case "child":
			n.Children = append(n.Children, p.child(at))
		}
		p.terminate(nil)
	}
	p.close(opener)
	return n
}

func (p *parser) child(at token) *Child {
	n := &Child{Loc: at.Loc, Value: p.unary(), Restart: "permanent"}
	if _, ok := n.Value.(*Call); !ok {
		p.failAtTok(at, "`child` needs a call, like child Worker()")
	}
	if p.eat("as") {
		n.Address = p.binary(0)
	}
	if p.tok().isName() && p.tok().Line == at.Line {
		n.Restart = p.wordOf("when to restart", [][2]string{{"always", "permanent"}, {"on_crash", "transient"}, {"never", "temporary"}})
	}
	return n
}

// wordOf reads one word out of a few. They are written first, and what they mean second.
func (p *parser) wordOf(what string, options [][2]string) string {
	plain := func(s string) string { return strings.ToLower(strings.ReplaceAll(s, "_", "")) }
	names := make([]string, len(options))
	for i, o := range options {
		if plain(o[0]) == plain(p.tok().value) {
			p.next()
			return o[1]
		}
		names[i] = o[0]
	}
	p.fail("expected %s (%s), found %s", what, strings.Join(names, ", "), p.tok().describe())
	return ""
}

func (p *parser) wholeNumber() int64 {
	if p.tok().kind == number {
		if n, ok := p.tok().numberValue().(*big.Int); ok && n.IsInt64() {
			p.next()
			return n.Int64()
		}
	}
	p.fail("expected a whole number, found %s", p.tok().describe())
	return 0
}

func (p *parser) fn(vis string, at token, signature bool) *Fn {
	p.expect("fn", "")
	f := &Fn{Loc: at.Loc, Vis: vis, Name: p.name("a function name").value}
	f.TypeParams = p.typeParams()
	f.Params = p.params(!signature)
	f.Ret = p.returnType()
	if !signature {
		p.body(f, f)
	}
	return f
}

// body reads the condition of a version, and then a block, `, do: value` or
// nothing at all for a line that only holds types.
func (p *parser) body(f *Fn, whole Node) {
	f.When = p.guard()
	switch {
	case p.at(",") && p.peek(1).is("do"):
		p.pos += 2
		p.expect(":", "after `do`")
		p.skipNewlines()
		f.Body = []Node{p.statement()}
		p.unclosed = whole
	case p.at("=>", "=", ":=", "<-"):
		p.fail("functions in swarm fit on one line as `fn double(n), do: n * 2`")
	case p.tok().kind == newline || p.at(";") || p.tok().kind == eof:
		f.noBody = true
		p.unclosed = whole
	default:
		f.Body = p.block()
	}
}

func (p *parser) params(patterns bool) []Param {
	p.expect("(", "before the parameters")
	var params []Param
	for !p.at(")") {
		at := p.tok()
		switch {
		case p.eatWord("self"):
			params = append(params, Param{Name: "self"})
		case patterns && (!at.isName() || at.isUpper()):
			params = append(params, Param{Loc: at.Loc, Pattern: p.pattern()})
			if p.at(":") {
				p.fail("types go in a line of their own above the versions, with a name for every parameter")
			}
		default:
			name, ann := p.annotated("a parameter name")
			params = append(params, Param{Loc: at.Loc, Name: name.value, Ann: ann})
			if p.at("=", ":=", "<-") {
				p.fail("parameters in swarm have no default values")
			}
		}
		if !p.eat(",") {
			break
		}
	}
	p.expect(")", "to close the parameters")
	return params
}

// ---- types

// annotated is a name with an optional type.
func (p *parser) annotated(what string) (token, *Type) {
	name := p.name(what)
	if p.eat(":") {
		return name, p.typeExpr()
	}
	return name, nil
}

func (p *parser) typeExpr() *Type {
	p.deeper()
	defer func() { p.nesting-- }()
	list := func(close, why string) []*Type {
		types := []*Type{p.typeExpr()}
		for p.eat(",") {
			types = append(types, p.typeExpr())
		}
		p.expect(close, why)
		return types
	}
	switch {
	case p.eatWord("fn"):
		p.expect("(", "before the parameter types")
		var args []*Type
		for !p.at(")") {
			args = append(args, p.typeExpr())
			if !p.eat(",") {
				break
			}
		}
		p.expect(")", "to close the parameter types")
		ret := p.returnType()
		if ret == nil {
			ret = &Type{Name: "Unit"}
		}
		return &Type{"Function", append(args, ret)}
	case p.eat("("):
		return &Type{"Tuple", list(")", "")}
	case !p.tok().isUpper():
		p.fail("expected a type, found %s", p.tok().describe())
	}
	t := &Type{Name: p.next().value}
	if p.eat("[") {
		t.Args = list("]", "to close the type arguments")
	}
	return t
}

// typeParams is `[T, U: Ord + Num]` after a name that is being declared.
func (p *parser) typeParams() []TypeParam {
	if !p.eat("[") {
		return nil
	}
	var params []TypeParam
	for {
		name := p.name("a type parameter")
		if !name.isUpper() {
			p.failAtTok(name, "type parameters start with a capital letter")
		}
		param := TypeParam{Name: name.value}
		if p.eat(":") {
			param.Bounds = append(param.Bounds, p.name("what the type has to do, like Ord").value)
			for p.eat("+") {
				param.Bounds = append(param.Bounds, p.name("what the type has to do, like Ord").value)
			}
		}
		params = append(params, param)
		if !p.eat(",") {
			break
		}
	}
	p.expect("]", "to close the type parameters")
	return params
}

func (p *parser) returnType() *Type {
	if p.tok().isUpper() || p.at("(") || p.atWord("fn") {
		return p.typeExpr()
	}
	return nil
}
