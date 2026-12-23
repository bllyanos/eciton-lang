// Package syntax turns swarm source text into a syntax tree.
package syntax

import (
	"math/big"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"unicode"
	"unicode/utf8"
)

type kind uint8

const (
	ident kind = iota
	typeName
	keyword
	number
	text
	operator
	punct
	newline
	eof
)

type token struct {
	kind  kind
	value string // as it is written
	Loc
}

func set(words string) map[string]bool {
	out := map[string]bool{}
	for w := range strings.FieldsSeq(words) {
		out[w] = true
	}
	return out
}

var (
	keywords = set(`None and as break continue defer do else elsif end extern false fn for if import in loop
		match next not or pub receive registry return self server spawn state stop struct supervisor test true
		type under while with`)
	// Names of types and of the values in them that come with the language.
	builtinTypes = set(`Int Float String Bool Unit Any List Tuple Option Result Error Future Channel Pid Ref
		Address Response Map File Some Ok Err I8 I16 I32 I64 U8 U16 U32 U64 Decimal Down`)
	declaresType = set("struct type alias newtype server supervisor")

	operators = []string{"..<", "..", "!?", "|>", "->", "=>", ":=", "<-", "==", "!=", "<=", ">=", "?.", "??", "&&", "||"}
)

const (
	singles = "+-*/%=<>!?&|^"
	puncts  = "(){}[],;:."
)

func isLetter(r rune) bool { return unicode.IsLetter(r) || r == '_' }
func isPart(r rune) bool   { return isLetter(r) || unicode.IsNumber(r) }
func isDigit(c byte) bool  { return c >= '0' && c <= '9' }
func isSpace(r rune) bool  { return unicode.IsSpace(r) && r != 0x85 || r == 0xfeff }
func upper(s string) bool  { r, _ := utf8.DecodeRuneInString(s); return unicode.IsUpper(r) }

// soft has words that mean something in one place only, and are names elsewhere:
// `call Report()` declares a handler, while `call(x)` uses a function.
var soft = func() map[string]func(after, before string) bool {
	matches := func(pattern string) func(string, string) bool {
		re := regexp.MustCompile(`^[ \t]+` + pattern)
		return func(after, _ string) bool { return re.MatchString(after) }
	}
	name := regexp.MustCompile(`^[ \t]+([\p{Ll}_][\p{L}\p{N}_]*)`)
	startsName := func(after string) (string, bool) {
		m := name.FindStringSubmatch(after)
		if m == nil {
			return "", false
		}
		return m[1], !keywords[m[1]]
	}
	quoted, count := matches(`"`), matches(`[\d(]`)
	watch := func(after, before string) bool {
		n, free := startsName(after)
		return quoted(after, before) || free || n == "self"
	}
	endsWith := func(s, chars string) bool {
		r, _ := utf8.DecodeLastRuneInString(s)
		return s == "" || isSpace(r) || strings.ContainsRune(chars, r)
	}
	duration := func(after, before string) bool {
		_, free := startsName(after)
		return endsWith(before, "[") && (free || count(after, before))
	}
	condition, digits := matches(`[^\s=:,;.)\]}]`), matches(`\d`)
	beforeType := matches(`\p{Lu}`)
	return map[string]func(string, string) bool{
		"alias": beforeType, "newtype": beforeType, "call": beforeType, "cast": beforeType,
		"child": matches(`\(?\p{Lu}`), "monitor": watch, "link": watch, "after": duration, "within": duration,
		"when":    func(after, before string) bool { return endsWith(before, "") && condition(after, before) },
		"restart": matches(`(?i:one|all|rest)(?:[^\w-]|$)`), "limit": digits,
		"per": func(after, before string) bool { return strings.HasSuffix(before, " ") && digits(after, before) },
	}
}()

var numberForm = regexp.MustCompile(`^(?i:0x[\da-f][\da-f_]*|0b[01][01_]*|\d[\d_]*(?:\.\d[\d_]*)?(?:e[+-]?\d+)?)`)

// tokenize cuts text into tokens, without spaces and comments. at is where the text starts.
func tokenize(code string, at Loc) []token {
	var out []token
	i, lastWord := 0, ""
	push := func(k kind, end int) {
		value := code[i:end]
		out = append(out, token{k, value, at})
		at = moved(at, value)
		i = end
	}
	skip := func(end int) { at = moved(at, code[i:end]); i = end }
	for i < len(code) {
		r, size := utf8.DecodeRuneInString(code[i:])
		rest := code[i:]
		switch {
		case r == utf8.RuneError && size == 1:
			panic(&Error{at, "this file is no UTF-8 text"})
		case isSpace(r):
			skip(i + size)
		case r == '#':
			end := strings.IndexByte(rest, '\n')
			if end < 0 {
				end = len(rest)
			}
			skip(i + end)
		case r == '"' || r == '\'':
			end, closed := stringEnd(code, i)
			if !closed {
				panic(&Error{at, "unterminated string"})
			}
			push(text, end)
		case isDigit(code[i]):
			push(number, i+len(numberForm.FindString(rest)))
		case isLetter(r):
			end := i
			for end < len(code) {
				p, n := utf8.DecodeRuneInString(code[end:])
				if !isPart(p) {
					break
				}
				end += n
			}
			word := code[i:end]
			k := ident
			before := code[:i]
			if keywords[word] || soft[word] != nil && !strings.HasSuffix(before, ".") && soft[word](code[end:lineEnd(code, end)], before) {
				k = keyword
			} else if builtinTypes[word] || declaresType[lastWord] || upper(word) {
				k = typeName
			}
			push(k, end)
			lastWord = word
			continue
		default:
			if j := slices.IndexFunc(operators, func(op string) bool { return strings.HasPrefix(rest, op) }); j >= 0 {
				push(operator, i+len(operators[j]))
			} else if strings.ContainsRune(singles, r) {
				push(operator, i+1)
			} else if strings.ContainsRune(puncts, r) {
				push(punct, i+1)
			} else {
				panic(&Error{at, "unexpected character " + strconv.Quote(string(r))})
			}
		}
		if len(out) > 0 && !isSpace(r) && r != '#' {
			lastWord = ""
		}
	}
	return out
}

func lineEnd(code string, from int) int {
	if n := strings.IndexByte(code[from:], '\n'); n >= 0 {
		return from + n
	}
	return len(code)
}

func moved(at Loc, over string) Loc {
	for _, r := range over {
		if r == '\n' {
			at.Line, at.Col = at.Line+1, 1
		} else {
			at.Col += width(r)
		}
	}
	return at
}

// stringEnd finds where the text that starts at i ends. Quotes inside #{...}
// belong to the value there.
func stringEnd(code string, i int) (end int, closed bool) {
	quote := code[i : i+1]
	if strings.HasPrefix(code[i:], `"""`) {
		quote = `"""`
	}
	j := i + len(quote)
	for j < len(code) && !strings.HasPrefix(code[j:], quote) {
		switch {
		case code[j] == '\n' && len(quote) == 1:
			return j, false
		case code[j] == '\\' && j+1 < len(code) && code[j+1] != '\n':
			_, size := utf8.DecodeRuneInString(code[j+1:])
			j += 1 + size
		case quote != "'" && strings.HasPrefix(code[j:], "#{"):
			j = holeEnd(code, j+2)
		default:
			j++
		}
	}
	if j < len(code) {
		return j + len(quote), true
	}
	return len(code), false
}

func holeEnd(code string, j int) int {
	for depth := 1; j < len(code) && depth > 0 && code[j] != '\n'; {
		switch code[j] {
		case '"', '\'':
			j, _ = stringEnd(code, j)
			continue
		case '{':
			depth++
		case '}':
			depth--
		}
		j++
	}
	return j
}

// numberValue gives a *big.Int, or a float64 if the number is written like one.
func (t token) numberValue() any {
	s := strings.ToLower(strings.ReplaceAll(t.value, "_", ""))
	based := strings.HasPrefix(s, "0x") || strings.HasPrefix(s, "0b")
	if !based && strings.ContainsAny(s, ".e") {
		f, _ := strconv.ParseFloat(s, 64) // too large gives infinity
		return f
	}
	n := new(big.Int)
	if based {
		n.SetString(s, 0)
	} else {
		n.SetString(s, 10)
	}
	return n
}

var escape = regexp.MustCompile(`\\(?:u\{([\da-fA-F]{1,6})\}|((?s:.)))`)

func unescape(raw string) string {
	return escape.ReplaceAllStringFunc(raw, func(m string) string {
		if strings.HasPrefix(m, `\u{`) {
			point, _ := strconv.ParseInt(m[3:len(m)-1], 16, 32)
			return string(rune(point)) // out of range gives U+FFFD
		}
		switch m[1:] {
		case "n":
			return "\n"
		case "t":
			return "\t"
		case "r":
			return "\r"
		case "0":
			return "\x00"
		}
		return m[1:]
	})
}

// line of a text, with the place where it starts in the file.
type textLine struct {
	s  string
	at Loc
}

// lines gives what stands between the quotes. Text over several lines starts
// below its quotes and loses the indentation its lines share.
func (t token) lines() []textLine {
	if !strings.HasPrefix(t.value, `"""`) {
		return []textLine{{t.value[1 : len(t.value)-1], Loc{t.Line, t.Col + 1}}}
	}
	raw := strings.Split(t.value[3:len(t.value)-3], "\n")
	lines := make([]textLine, len(raw))
	for i, s := range raw {
		lines[i] = textLine{s, Loc{t.Line + i, 1}}
	}
	lines[0].at.Col = t.Col + 3
	if len(lines) == 1 {
		return lines
	}
	blank := func(l textLine) bool { return strings.TrimFunc(l.s, isSpace) == "" }
	if blank(lines[0]) {
		lines = lines[1:]
	}
	margin := -1
	for i, l := range lines {
		if blank(l) && i < len(lines)-1 {
			continue
		}
		if n := len(l.s) - len(strings.TrimLeft(l.s, " \t")); margin < 0 || n < margin {
			margin = n
		}
	}
	if blank(lines[len(lines)-1]) {
		lines = lines[:len(lines)-1]
	}
	for i := range lines {
		cut := min(margin, len(lines[i].s))
		lines[i].s = lines[i].s[cut:]
		lines[i].at.Col += cut
	}
	return lines
}

func (t token) contents() (string, []textLine) {
	lines := t.lines()
	all := make([]string, len(lines))
	for i, l := range lines {
		all[i] = l.s
	}
	return strings.Join(all, "\n"), lines
}

func (t token) stringValue() string { s, _ := t.contents(); return unescape(s) }

// part of a text: either plain, or code with its place in the file.
type part struct {
	text string
	code string
	hole bool
	at   Loc
}

// parts cuts a text into plain parts and the values in it. It is nil if there are none.
func (t token) parts() []part {
	if t.value[0] != '"' {
		return nil
	}
	raw, lines := t.contents()
	var out []part
	from := 0
	for i := 0; i < len(raw); {
		switch {
		case raw[i] == '\\':
			i += 2
		case !strings.HasPrefix(raw[i:], "#{"):
			i++
		default:
			start := i + 2
			end := holeEnd(raw, start)
			if end == start || raw[end-1] != '}' {
				failAt(t.Loc, "a `#{` in this text has no `}` on its line")
			}
			if i > from {
				out = append(out, part{text: unescape(raw[from:i])})
			}
			line := strings.Count(raw[:start], "\n")
			begin := strings.LastIndexByte(raw[:start], '\n') + 1
			out = append(out, part{hole: true, code: raw[start : end-1], at: moved(lines[line].at, raw[begin:start])})
			from, i = end, end
		}
	}
	if out != nil && from < len(raw) {
		out = append(out, part{text: unescape(raw[from:])})
	}
	return out
}

// Whether a line goes on after this token, or before it.
var (
	openEnded = set("= := <- |> -> => <> ++ + - * / % == != <= >= ?? && || | & and or not .. ..< !? !")
	continues = set("|> . ?. | ?? && ||")
)

// layout puts tokens where a line break ends a statement. Inside ( [ and { it does
// not, unless a function without a name brings a block along.
func layout(tokens []token) []token {
	var out []token
	var open []string
	top := func() string {
		if len(open) == 0 {
			return ""
		}
		return open[len(open)-1]
	}
	pop := func() {
		if len(open) > 0 {
			open = open[:len(open)-1]
		}
	}
	for i, t := range tokens {
		inside := top() != "" && top() != "do"
		if i > 0 && t.Line > tokens[i-1].Line && !inside && !openEnded[tokens[i-1].value] && !continues[t.value] {
			out = append(out, token{newline, "", t.Loc})
		}
		switch {
		case t.kind == punct && strings.Contains("([{", t.value):
			open = append(open, t.value)
		case t.kind == punct && strings.Contains(")]}", t.value):
			for top() == "do" {
				out = append(out, token{newline, "", t.Loc})
				pop()
			}
			pop()
		case t.kind == keyword && len(open) > 0:
			if t.value == "do" && !(i+1 < len(tokens) && tokens[i+1].value == ":") {
				open = append(open, "do")
			} else if top() == "do" && (t.value == "end" || t.value == "elsif") {
				pop()
			}
		}
		out = append(out, t)
	}
	end := Loc{1, 1}
	if n := len(tokens); n > 0 {
		end = moved(tokens[n-1].Loc, tokens[n-1].value)
		out = append(out, token{newline, "", end})
	}
	return append(out, token{eof, "", end})
}
