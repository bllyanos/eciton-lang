package syntax

import (
	"errors"
	"io/fs"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"
)

func examples(t testing.TB) map[string]string {
	files := map[string]string{}
	err := filepath.WalkDir("../examples", func(path string, d fs.DirEntry, err error) error {
		if err == nil && strings.HasSuffix(path, ".swr") {
			var code []byte
			code, err = os.ReadFile(path)
			files[path] = string(code)
		}
		return err
	})
	if err != nil || len(files) == 0 {
		t.Fatal(len(files), err)
	}
	return files
}

func TestExamples(t *testing.T) {
	for file, code := range examples(t) {
		if _, err := Parse(code); err != nil {
			t.Errorf("%s:%v", file, err)
		}
	}
}

func TestMistakes(t *testing.T) {
	for code, want := range map[string]string{
		"let x = 1":                              "1:5: `let` is not a word in swarm",
		"fn main() do\n  print(1":                "expected `)`",
		"fn main() do\n  x = 1\n":                "to close the block opened on line 1",
		"x = \"abc":                              "1:5: unterminated string",
		"x = map([1], n => do n)":                "1:23: unexpected `)`",
		"fn f(a: (Int String)), do: 1":           "1:14: expected `)`",
		"fn f(x, x) do 1 end\nfn f(1, y), do: 2": "stands for two parts",
		"x = @":                                  "1:5: unexpected character",
		"match x do \"#{y}\" -> 1 end":           "a text in a pattern holds no values",
		"type A = A(x: Int)":                     "write `struct A`",
		"x = " + strings.Repeat("(", 1e6):        "nested too deeply",
	} {
		_, err := Parse(code)
		if err == nil || !strings.Contains(err.Error(), want) {
			t.Errorf("%.60q: %v, wanted %s", code, err, want)
		}
	}
}

func TestAnErrorPointsAtItsPlace(t *testing.T) {
	code := "fn main() do\n\tprint(\"👋\", )\n  x = = 2\nend\n"
	_, err := Parse(code)
	var e *Error
	if !errors.As(err, &e) {
		t.Fatal(err)
	}
	if got, want := e.Show("a.swr", code), "a.swr:3:7: unexpected `=`\n 3 |   x = = 2\n   |       ^"; got != want {
		t.Errorf("got\n%s\nwanted\n%s", got, want)
	}
}

// Whatever the text is, Parse gives a tree or an error, soon.
func FuzzParse(f *testing.F) {
	for _, code := range examples(f) {
		f.Add(code)
	}
	f.Add("x = \"\"\"\n  a #{b(\"c\")}\n  \"\"\"")
	f.Add("f(x => do y)")
	f.Fuzz(func(t *testing.T, code string) {
		begin := time.Now()
		if p, err := Parse(code); err == nil {
			if _, err := p.JSON(); err != nil {
				t.Fatal(err)
			}
			p.Outline()
		}
		if time.Since(begin) > 2*time.Second {
			t.Fatal("slow")
		}
	})
}
