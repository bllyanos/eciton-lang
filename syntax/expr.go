package syntax

// levels has the signs between two values, loosest first.
var levels = [][]string{{"??"}, {"||", "or"}, {"&&", "and"}, {"==", "!="}, {"<", ">", "<=", ">="}, {"..", "..<"}, {"+", "-"}, {"*", "/", "%"}}

func (p *parser) expression() Node {
	if n := p.lambda(); n != nil {
		return n
	}
	left := p.binary(0)
	if t := p.tok(); p.eat("!?") {
		n := &Ask{Loc: t.Loc, Target: left, Message: p.binary(0)}
		if p.eatWord("within") {
			n.Limit = p.binary(0)
		}
		left = n
	}
	for p.at("|>") {
		t := p.next()
		left = &Pipe{t.Loc, left, p.binary(0)}
	}
	return left
}

// lambda is `x => value` or `(a, b) => do ... end`, or nil.
func (p *parser) lambda() Node {
	p.deeper()
	defer func() { p.nesting-- }()
	t := p.tok()
	var params []string
	switch {
	case t.isName():
		arrow := p.peek(1)
		if !arrow.is("=>", "->") {
			return nil
		}
		params = []string{t.value}
		p.next()
	case p.at("("):
		if !p.attempt(func() bool {
			p.next()
			for p.tok().isName() {
				params = append(params, p.next().value)
				if !p.eat(",") {
					break
				}
			}
			return p.eat(")") && p.at("=>", "->")
		}) {
			return nil
		}
	default:
		return nil
	}
	if !p.eat("=>") {
		p.failAtTok(t, "functions without a name look like `n => n * 2` in swarm")
	}
	if p.atWord("do") {
		return &Lambda{t.Loc, params, &Block{t.Loc, p.block()}}
	}
	return &Lambda{t.Loc, params, p.expression()}
}

func (p *parser) binary(level int) Node {
	if level == len(levels) {
		return p.unary()
	}
	left := p.binary(level + 1)
	for p.at(levels[level]...) {
		t := p.next()
		op := t.value
		switch op {
		case "??":
			p.failAtTok(t, "swarm has no `??`: write `unwrap_or(value, other)`")
		case "..<":
			p.failAtTok(t, "ranges in swarm look like `1..3`")
		case "..":
			left = &Range{t.Loc, left, p.binary(level + 1)}
			continue
		case "or":
			op = "||"
		case "and":
			op = "&&"
		}
		left = &Binary{t.Loc, op, left, p.binary(level + 1)}
	}
	return left
}

func (p *parser) unary() Node {
	p.deeper()
	defer func() { p.nesting-- }()
	t := p.tok()
	switch {
	case p.at("-", "!", "not"):
		p.next()
		op := "!"
		if t.value == "-" {
			op = "-"
		}
		return &Unary{t.Loc, op, p.unary()}
	case p.eatWord("spawn"):
		n := &Spawn{Loc: t.Loc, Value: p.unary()}
		if p.eat("as") {
			n.Address = p.binary(0)
		}
		if p.eat("under") {
			n.Under = p.unary()
		}
		return n
	case p.at("&"):
		p.fail("swarm has no `&`: values never change, so they are simply passed on")
	}
	return p.postfix(p.primary())
}

func (p *parser) postfix(n Node) Node {
	for {
		t := p.tok()
		// A parenthesis after `end` starts the next statement.
		_, isIf := n.(*If)
		_, isMatch := n.(*Match)
		switch {
		case !isIf && !isMatch && p.eat("("):
			args, named := p.args()
			if !named {
				n = &Call{n.Where(), n, values(args)}
				break
			}
			callee, ok := n.(*Ident)
			if !ok {
				p.failAtTok(t, "named arguments only work when building a value")
			}
			n = &Construct{callee.Loc, callee.Name, args}
		case p.eat("["):
			index := p.expression()
			p.expect("]", "to close the index")
			n = &Index{t.Loc, n, index}
		case p.at(".", "?."):
			p.next()
			if t.value == "?." { // `find(id)?.name`
				n = &Propagate{t.Loc, n}
			}
			if !p.tok().isName() && p.tok().kind != keyword {
				p.fail("expected a member name, found %s", p.tok().describe())
			}
			name := p.next().value
			if !p.eat("(") {
				n = &Field{t.Loc, n, name}
				break
			}
			if args, named := p.args(); named {
				n = &NamedCall{t.Loc, n, name, args}
			} else {
				n = &MethodCall{t.Loc, n, name, values(args)}
			}
		case p.eat("?"):
			n = &Propagate{t.Loc, n}
		case p.eatWord("with"):
			p.expect("(", "before the fields that change")
			changes, _ := p.args()
			for _, c := range changes {
				if c.Name == "" {
					changes = nil
					break
				}
			}
			if len(changes) == 0 {
				p.failAtTok(t, "name the fields that change, like price: 5")
			}
			n = &Update{t.Loc, n, changes}
		default:
			return n
		}
	}
}

func values(args []Arg) []Node {
	out := make([]Node, len(args))
	for i, a := range args {
		out[i] = a.Value
	}
	return out
}

// args reads up to and including `)`. named is true if any has a name.
func (p *parser) args() (args []Arg, named bool) {
	for !p.at(")") {
		t := p.tok()
		if p.at("..") {
			p.failAtTok(p.prev(), "`..` does not copy fields in swarm: write `value with (field: ...)`")
		}
		var a Arg
		if t.isName() && p.peek(1).is(":") {
			p.pos += 2
			a.Name, named = t.value, true
		}
		if a.Name != "" && p.at(",", ")") {
			a.Value = &Ident{t.Loc, t.value}
		} else {
			a.Value = p.expression()
		}
		args = append(args, a)
		if !p.eat(",") {
			break
		}
	}
	p.expect(")", "to close the arguments")
	return args, named
}

func (p *parser) primary() Node {
	t := p.tok()
	switch {
	case t.kind == number:
		p.next()
		return &Num{t.Loc, t.numberValue()}
	case t.kind == text:
		p.next()
		return p.text(t)
	case t.isName():
		p.next()
		return &Ident{t.Loc, t.value}
	case t.kind == keyword:
		switch t.value {
		case "true", "false":
			p.next()
			return &Bool{t.Loc, t.value == "true"}
		case "None":
			p.next()
			return &Null{t.Loc}
		case "self":
			p.next()
			return &Ident{t.Loc, "self"}
		case "if":
			return p.ifElse()
		case "match":
			return p.match()
		case "receive":
			return p.receive()
		}
	case p.eat("{"):
		return p.entries(t)
	case p.eat("["):
		n := &List{Loc: t.Loc}
		for !p.at("]") {
			if p.at("..") {
				p.fail("a list with a rest looks like `[first | rest]` in swarm")
			}
			n.Items = append(n.Items, p.expression())
			if p.eat("|") {
				n.Rest = p.expression()
				break
			}
			if !p.eat(",") {
				break
			}
		}
		if p.at(":") && len(n.Items) == 1 {
			p.fail("maps in swarm look like `{\"tea\": 3}`")
		}
		p.expect("]", "to close the list")
		return n
	case p.eat("("):
		items := []Node{p.expression()}
		for p.eat(",") {
			items = append(items, p.expression())
		}
		p.expect(")", "to close the parenthesis")
		if len(items) == 1 {
			return items[0]
		}
		return &Tuple{t.Loc, items}
	}
	p.unexpected()
	return nil
}

func (p *parser) entries(t token) Node {
	n := &Map{Loc: t.Loc}
	p.skipNewlines()
	for !p.at("}") {
		key := p.expression()
		p.expect(":", "between a key and its value")
		n.Entries = append(n.Entries, Entry{key, p.expression()})
		more := p.eat(",")
		p.skipNewlines()
		if !more {
			break
		}
	}
	p.expect("}", "to close the map")
	return n
}

// text reads the values that are written inside a text.
func (p *parser) text(t token) Node {
	parts := t.parts()
	if parts == nil {
		return &Str{t.Loc, t.stringValue()}
	}
	n := &Template{Loc: t.Loc}
	for _, part := range parts {
		if !part.hole {
			n.Parts = append(n.Parts, &Str{t.Loc, part.text})
			continue
		}
		tokens := tokenize(part.code, part.at)
		if len(tokens) == 0 {
			failAt(t.Loc, "nothing to insert here: write a value, or put a backslash before the brace")
		}
		inner := &parser{toks: layout(tokens), nesting: p.nesting + 1}
		n.Parts = append(n.Parts, inner.expression())
		inner.skipNewlines()
		if inner.tok().kind != eof {
			inner.unexpected()
		}
	}
	return n
}
