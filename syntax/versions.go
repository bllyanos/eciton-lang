package syntax

import "fmt"

func asFn(n Node) *Fn {
	switch n := n.(type) {
	case *Fn:
		return n
	case *Handler:
		return &n.Fn
	}
	return nil
}

// takes counts the values a function takes, without self.
func (f *Fn) takes() int {
	n := 0
	for _, p := range f.Params {
		if p.Name != "self" {
			n++
		}
	}
	return n
}

func sameFn(a, b Node) bool {
	f, g := asFn(a), asFn(b)
	_, aHandler := a.(*Handler)
	_, bHandler := b.(*Handler)
	return aHandler == bHandler && f.Name == g.Name && len(f.Params) == len(g.Params) && f.takes() == g.takes()
}

// joinVersions makes one function of neighbours with the same name and number of
// parameters. A line without a body comes first and holds the types. If counts is
// false, the number of parameters does not tell functions apart.
func joinVersions(nodes []Node, counts bool) []Node {
	out := []Node{}
	for i := 0; i < len(nodes); {
		first := nodes[i]
		i++
		if asFn(first) == nil {
			out = append(out, first)
			continue
		}
		group := []Node{first}
		for i < len(nodes) && asFn(nodes[i]) != nil && sameFn(first, nodes[i]) {
			group = append(group, nodes[i])
			i++
		}
		join(group)
		out = append(out, first)
	}
	seen := map[string]Node{}
	for _, n := range out {
		f := asFn(n)
		if f == nil {
			continue
		}
		full := fmt.Sprint(f.Name, " ", len(f.Params), f.takes())
		if seen[full] != nil {
			failAt(f.Loc, "the versions of `%s` have to stand together", f.Name)
		}
		if !counts && seen[f.Name] != nil {
			failAt(f.Loc, "every version of `%s` takes the same number of values", f.Name)
		}
		seen[full], seen[f.Name] = n, n
	}
	return out
}

// join turns the first of a group into the whole function.
func join(group []Node) {
	first := asFn(group[0])
	name := first.Name
	versions := group
	if first.noBody {
		versions = group[1:]
		if len(versions) == 0 {
			failAt(first.Loc, "`%s` only has a line with its types. Give it a body, or put its versions below", name)
		}
	} else if len(group) == 1 && first.When == nil {
		plain := true
		for _, p := range first.Params {
			plain = plain && p.Pattern == nil
		}
		if plain {
			return
		}
	}
	for _, n := range versions {
		v := asFn(n)
		if v.noBody {
			failAt(v.Loc, "the line with the types of `%s` goes above its first version", name)
		}
		typed := v.Ret != nil || v.TypeParams != nil
		for _, p := range v.Params {
			typed = typed || p.Ann != nil
		}
		switch {
		case typed && first.noBody:
			failAt(v.Loc, "`%s` has its types in the line above, so its versions only have patterns", name)
		case typed && len(versions) > 1:
			failAt(v.Loc, "`%s` has several versions, so its types go in a line of their own above", name)
		case typed:
			failAt(v.Loc, "`%s` has a pattern, so its types go in a line of their own above", name)
		case v.Vis != first.Vis && !(first.noBody && v.Vis == ""):
			failAt(v.Loc, "every version of `%s` has to start the same way", name)
		}
	}
	all := &Versions{Loc: first.Loc, Name: name}
	for _, n := range versions {
		v := asFn(n)
		arm := Version{Loc: v.Loc, When: v.When, Body: v.Body}
		for _, p := range v.Params {
			switch {
			case p.Name == "self":
				continue
			case p.Pattern != nil:
				arm.Patterns = append(arm.Patterns, p.Pattern)
			case p.Name == "_":
				arm.Patterns = append(arm.Patterns, &PWild{p.Loc})
			default:
				arm.Patterns = append(arm.Patterns, &PBind{p.Loc, p.Name})
			}
		}
		namedOnce(arm.Patterns...)
		all.Arms = append(all.Arms, arm)
	}
	if !first.noBody {
		first.Params = commonNames(versions)
	}
	first.When, first.Body, first.noBody = nil, []Node{all}, false
}

// commonNames names the parameters of a function that has no line with types. A
// name that all versions agree on is kept. Nobody can write the others, so they
// only show up in messages.
func commonNames(versions []Node) []Param {
	params := make([]Param, len(asFn(versions[0]).Params))
	n := 0
	for i := range params {
		if asFn(versions[0]).Params[i].Name == "self" {
			params[i].Name = "self"
			continue
		}
		n++
		names := map[string]bool{}
		for _, v := range versions {
			if name := asFn(v).Params[i].Name; name != "" && name != "_" {
				names[name] = true
			}
		}
		params[i].Name = fmt.Sprintf("argument %d", n)
		if len(names) == 1 {
			for name := range names {
				params[i].Name = name
			}
		}
	}
	return params
}

// namedOnce fails if a name stands for two parts. `(x, x)` looks like a test for
// equal parts, and would not be one.
func namedOnce(patterns ...Pattern) {
	seen := map[string]bool{}
	var walk func(Pattern)
	walk = func(p Pattern) {
		if b, ok := p.(*PBind); ok {
			if seen[b.Name] {
				failAt(b.Loc, "`%s` stands for two parts of this pattern. Give them different names, and compare those", b.Name)
			}
			seen[b.Name] = true
		}
		for _, q := range patternParts(p) {
			walk(q)
		}
	}
	for _, p := range patterns {
		walk(p)
	}
}
