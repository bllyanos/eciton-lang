package syntax

import (
	"fmt"
	"strings"
)

func (t *Type) String() string {
	if t == nil {
		return "?"
	}
	args := make([]string, len(t.Args))
	for i, a := range t.Args {
		args[i] = a.String()
	}
	switch {
	case t.Name == "Tuple":
		return "(" + strings.Join(args, ", ") + ")"
	case t.Name == "Function":
		n := len(args) - 1
		ret := " " + args[n]
		if ret == " Unit" {
			ret = ""
		}
		return "fn(" + strings.Join(args[:n], ", ") + ")" + ret
	case len(args) > 0:
		return t.Name + "[" + strings.Join(args, ", ") + "]"
	}
	return t.Name
}

func signature(name string, params []Param, ret *Type) string {
	parts := make([]string, len(params))
	for i, p := range params {
		if parts[i] = p.Name; p.Ann != nil {
			parts[i] += ": " + p.Ann.String()
		}
	}
	s := name + "(" + strings.Join(parts, ", ") + ")"
	if ret != nil {
		s += " " + ret.String()
	}
	return s
}

// Outline has one line for everything a file declares.
func (p *Program) Outline() []string {
	var out []string
	add := func(at Loc, format string, args ...any) {
		out = append(out, fmt.Sprintf("%4d  ", at.Line)+fmt.Sprintf(format, args...))
	}
	versions := func(body []Node) string {
		if len(body) == 1 {
			if v, ok := body[0].(*Versions); ok {
				return fmt.Sprintf("  (%d versions)", len(v.Arms))
			}
		}
		return ""
	}
	for _, n := range p.Body {
		switch n := n.(type) {
		case *Import:
			add(n.Loc, "import %s", n.Ref)
		case *Fn:
			add(n.Loc, "fn %s%s", signature(n.Name, n.Params, n.Ret), versions(n.Body))
		case *ExternDecl:
			add(n.Loc, "extern fn %s", signature(n.Name, n.Params, n.Ret))
		case *TypeDecl:
			names := make([]string, 0, len(n.Variants)+len(n.Fields))
			for _, v := range n.Variants {
				names = append(names, v.Name)
			}
			for _, f := range n.Fields {
				names = append(names, f.Name+": "+f.Ann.String())
			}
			switch {
			case n.Distinct:
				add(n.Loc, "newtype %s = %s", n.Name, n.Variants[0].Fields[0].Ann)
			case n.Kind == "struct":
				add(n.Loc, "struct %s (%s)", n.Name, strings.Join(names, ", "))
			default:
				add(n.Loc, "type %s = %s", n.Name, strings.Join(names, " | "))
			}
		case *AliasDecl:
			add(n.Loc, "alias %s = %s", n.Name, n.To)
		case *RegistryDecl:
			add(n.Loc, "registry %s: %s", n.Name, n.Ann)
		case *ServerDecl:
			add(n.Loc, "server %s", signature(n.Name, n.Params, nil))
			for _, s := range n.State {
				add(s.Loc, "  state %s: %s", s.Name, s.Ann)
			}
			for _, h := range n.Handlers {
				add(h.Loc, "  %s %s%s", h.Kind, signature(h.Name, h.Params, h.Ret), versions(h.Body))
			}
		case *SupervisorDecl:
			add(n.Loc, "supervisor %s, restart %s", signature(n.Name, n.Params, nil), n.Strategy)
			for _, c := range n.Children {
				name := "?"
				if callee, ok := c.Value.(*Call).Callee.(*Ident); ok {
					name = callee.Name
				}
				add(c.Loc, "  child %s, %s", name, c.Restart)
			}
		case *Test:
			add(n.Loc, "test %q", n.Name)
		case *Let:
			add(n.Loc, "%s = ...", strings.Join(n.Names, ", "))
		default:
			add(n.Where(), "statement")
		}
	}
	return out
}
