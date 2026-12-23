package syntax

import (
	"fmt"
	"strings"
)

// Loc is a place in a file. Both count from 1. Columns count UTF-16 units, as editors do.
type Loc struct{ Line, Col int }

// Where makes everything that has a Loc in it a [Node].
func (l Loc) Where() Loc { return l }

// Error is a mistake in the source text.
type Error struct {
	Loc
	Message string
}

func (e *Error) Error() string { return fmt.Sprintf("%d:%d: %s", e.Line, e.Col, e.Message) }

// Show prints the error with the line it is about.
func (e *Error) Show(file, code string) string {
	out := fmt.Sprintf("%s:%s", file, e.Error())
	lines := strings.Split(code, "\n")
	if e.Line < 1 || e.Line > len(lines) {
		return out
	}
	line := strings.TrimRight(lines[e.Line-1], "\r")
	var gap strings.Builder
	n := 1
	for _, r := range line {
		if n >= e.Col {
			break
		}
		if r == '\t' {
			gap.WriteByte('\t')
		} else {
			gap.WriteByte(' ')
		}
		n += width(r)
	}
	number := fmt.Sprint(e.Line)
	return fmt.Sprintf("%s\n %s | %s\n %s | %s^", out, number, line, strings.Repeat(" ", len(number)), gap.String())
}

func width(r rune) int {
	if r > 0xffff {
		return 2
	}
	return 1
}

// foreign has the words of other languages that people try, and what swarm has instead.
var foreign = map[string]string{
	"let": "a name is declared by its first value: `x = 1`", "var": "a name is declared by its first value: `x = 1`",
	"val": "a name is declared by its first value: `x = 1`", "const": "a name is declared by its first value: `x = 1`",
	"mut": "nothing can change", "func": "functions start with `fn`", "function": "functions start with `fn`",
	"def": "functions start with `fn`", "defn": "functions start with `fn`",
	"switch": "write `match`", "case": "write `match`", "elif": "write `elsif`",
	"try": "errors are values: use Result and `?`", "catch": "errors are values: use Result and `?`",
	"throw": "errors are values: return `Err(...)`", "raise": "errors are values: return `Err(...)`",
	"except": "errors are values: use Result and `?`", "rescue": "errors are values: use Result and `?`",
	"async": "use actors", "await": "use actors: `actor !? Message()` waits for an answer",
	"actor": "write `server`", "class": "write `struct`", "enum": "write `type`",
	"trait": "a type holds only data", "interface": "a type holds only data", "impl": "functions stand on their own",
	"implements": "a type holds only data", "extends": "a type holds only data", "new": "write `Name(field: value)`",
	"public": "write `pub`", "private": "everything is private unless marked `pub`",
	"null": "write `None`", "nil": "write `None`",
	"from": "write `import module`", "module": "every file is a module",
	"guard": "write a plain `if`", "unless": "write `if not`", "using": "write `defer`",
	"macro": "code cannot write code", "comptime": "code cannot write code",
	"range": "ranges look like `1..3`",
}
