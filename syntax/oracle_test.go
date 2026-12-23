package syntax

import (
	"encoding/json"
	"fmt"
	"os"
	"reflect"
	"testing"
)

// The programs in testdata/oracle.json and their trees come from PL Studio, where
// the language was designed. SWARM_ORACLE names another file of that kind.
func TestSameTreesAsPLStudio(t *testing.T) {
	file := os.Getenv("SWARM_ORACLE")
	if file == "" {
		file = "testdata/oracle.json"
	}
	data, err := os.ReadFile(file)
	if err != nil {
		t.Fatal(err)
	}
	var cases []struct {
		Name, Code string
		Tree       any
		Error      *struct {
			Line, Col int
			Message   string
		}
	}
	if err := json.Unmarshal(data, &cases); err != nil {
		t.Fatal(err)
	}
	wrong := 0
	for _, c := range cases {
		program, err := Parse(c.Code)
		problem := ""
		switch {
		case c.Error != nil && err == nil:
			problem = "accepted, but PL Studio says: " + c.Error.Message
		case c.Error == nil && err != nil:
			problem = "rejected: " + err.Error()
		case c.Error != nil:
			if e := err.(*Error); e.Line != c.Error.Line || e.Col != c.Error.Col {
				want := Error{Loc{c.Error.Line, c.Error.Col}, c.Error.Message}
				problem = "another place: " + e.Error() + "\nPL Studio: " + want.Error()
			}
		default:
			raw, err := program.JSON()
			if err != nil {
				t.Fatal(err)
			}
			var tree any
			json.Unmarshal(raw, &tree)
			if !reflect.DeepEqual(tree, c.Tree) {
				problem = "another tree: " + difference("", tree, c.Tree)
			}
		}
		if problem != "" {
			if wrong++; wrong <= 12 {
				t.Errorf("%s: %.1500s\n---\n%.400s\n", c.Name, problem, c.Code)
			}
		}
	}
	t.Logf("%d of %d differ", wrong, len(cases))
}

// difference says where two trees part.
func difference(at string, got, want any) string {
	switch g := got.(type) {
	case map[string]any:
		if w, ok := want.(map[string]any); ok {
			for k := range w {
				if !reflect.DeepEqual(g[k], w[k]) {
					return difference(at+"."+k, g[k], w[k])
				}
			}
			for k := range g {
				if !reflect.DeepEqual(g[k], w[k]) {
					return difference(at+"."+k, g[k], w[k])
				}
			}
		}
	case []any:
		if w, ok := want.([]any); ok && len(g) == len(w) {
			for i := range g {
				if !reflect.DeepEqual(g[i], w[i]) {
					return difference(fmt.Sprintf("%s[%d]", at, i), g[i], w[i])
				}
			}
		}
	}
	return fmt.Sprintf("%s\n  got       %.200v\n  PL Studio %.200v", at, got, want)
}
