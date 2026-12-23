package syntax

import (
	"encoding/json"
	"fmt"
	"math/big"
	"reflect"
	"strings"
	"unicode/utf8"
)

// JSON gives the tree in the shape PL Studio has it, so the two can be compared.
// What is empty or false is left out.
func (p *Program) JSON() ([]byte, error) { return json.Marshal(plain(reflect.ValueOf(p))) }

var nodeType = reflect.TypeFor[Node]()

func plain(v reflect.Value) any {
	switch v.Kind() {
	case reflect.Pointer, reflect.Interface:
		if v.IsNil() {
			return nil
		}
		if n, ok := v.Interface().(*big.Int); ok {
			return map[string]any{"int": n.String()}
		}
		return plain(v.Elem())
	case reflect.Slice:
		out := make([]any, v.Len())
		for i := range out {
			out[i] = plain(v.Index(i))
		}
		if len(out) == 0 {
			return nil
		}
		return out
	case reflect.Struct:
		out := map[string]any{}
		if reflect.PointerTo(v.Type()).Implements(nodeType) {
			switch v.Interface().(type) {
			case Param, StateVar, Version: // have a place, and no type
			default:
				out["type"] = v.Type().Name()
			}
		} else if v.Type() == reflect.TypeFor[Program]() {
			out["type"] = "Program"
		}
		fields(v, out)
		return out
	case reflect.Float64:
		return map[string]any{"float": fmt.Sprint(v.Float())}
	}
	return v.Interface()
}

func fields(v reflect.Value, out map[string]any) {
	for i := range v.NumField() {
		f := v.Type().Field(i)
		switch {
		case f.Type == reflect.TypeFor[Loc]():
			if at := v.Field(i).Interface().(Loc); at != (Loc{}) {
				out["loc"] = fmt.Sprintf("%d:%d", at.Line, at.Col)
			}
		case f.Anonymous:
			fields(v.Field(i), out)
		case f.IsExported():
			_, literal := v.Interface().(PLiteral)
			value := plain(v.Field(i))
			if _, arg := v.Interface().(Arg); arg && value == "" {
				continue
			}
			if value == nil || !literal && (value == false || value == "" && (f.Name == "Vis" || f.Name == "Index")) {
				continue
			}
			first, size := utf8.DecodeRuneInString(f.Name)
			out[strings.ToLower(string(first))+f.Name[size:]] = value
		}
	}
}
