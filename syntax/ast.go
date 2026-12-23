package syntax

// Node is any part of the tree that has a place in the file.
type Node interface{ Where() Loc }

// Pattern takes values apart: PWild, PBind, PLiteral, PCtor, PList or PTuple.
type Pattern interface {
	Node
	pattern()
}

// Type as it is written. Functions are called Function, with the result last;
// (A, B) is called Tuple.
type Type struct {
	Name string
	Args []*Type
}

// Program is one file.
type Program struct{ Body []Node }

// ---- declarations

type (
	Import struct {
		Loc
		Ref string
	}
	// Fn has versions if its body is one [Versions].
	Fn struct {
		Loc
		Name       string
		Vis        string // "pub" or ""
		TypeParams []TypeParam
		Params     []Param
		Ret        *Type
		When       Node // only before versions are joined
		Body       []Node
		noBody     bool // a line that only holds types
	}
	ExternDecl struct {
		Loc
		Name       string
		Vis        string
		TypeParams []TypeParam
		Params     []Param
		Ret        *Type
	}
	TypeParam struct {
		Name   string
		Bounds []string
	}
	// Param has a pattern only before versions are joined.
	Param struct {
		Loc
		Name    string
		Ann     *Type
		Pattern Pattern
	}
	// Versions looks at the arguments of a function and takes the first arm that fits.
	Versions struct {
		Loc
		Name string
		Arms []Version
	}
	Version struct {
		Loc
		Patterns []Pattern
		When     Node
		Body     []Node
	}
	// TypeDecl is a struct, with Fields, or a type with Variants. A newtype is
	// Distinct and has one variant with the field `value`.
	TypeDecl struct {
		Loc
		Kind       string // "struct" or "adt"
		Distinct   bool
		Name       string
		Vis        string
		TypeParams []TypeParam
		Fields     []FieldDecl
		Variants   []Variant
	}
	Variant struct {
		Name   string
		Fields []FieldDecl
	}
	FieldDecl struct {
		Name    string
		Ann     *Type
		Default Node
	}
	AliasDecl struct {
		Loc
		Name       string
		Vis        string
		TypeParams []TypeParam
		To         *Type
	}
	RegistryDecl struct {
		Loc
		Name string
		Ann  *Type
	}
	ServerDecl struct {
		Loc
		Name     string
		Vis      string
		Params   []Param
		State    []StateVar
		Handlers []*Handler
	}
	StateVar struct {
		Loc
		Name  string
		Ann   *Type
		Value Node
	}
	Handler struct {
		Kind string // "call" or "cast"
		Fn
	}
	SupervisorDecl struct {
		Loc
		Name     string
		Vis      string
		Params   []Param
		Strategy string // "one", "all" or "rest"
		Limit    *Limit
		Children []*Child
	}
	Limit struct{ Count, Per int64 }
	Child struct {
		Loc
		Value   Node // a Call
		Address Node
		Restart string // "permanent", "transient" or "temporary"
	}
	Test struct {
		Loc
		Name string
		Body []Node
	}
)

// ---- statements

type (
	// Let gives a name a value, or takes one apart if there is a pattern.
	Let struct {
		Loc
		Names    []string
		Implicit bool // `x = 1`, without a type
		Ann      *Type
		Pattern  Pattern
		Value    Node
	}
	// Assign changes something, which swarm does not have. The checker says so.
	Assign struct {
		Loc
		Target, Value Node
	}
	Return struct {
		Loc
		Value Node
	}
	Defer struct {
		Loc
		Value Node
	}
	Next struct {
		Loc
		Name  string
		Value Node
	}
	Stop    struct{ Loc }
	Monitor struct {
		Loc
		Value Node
	}
	Link struct {
		Loc
		Value Node
	}
	Tell struct {
		Loc
		Target, Message, Delay Node
	}
	Break    struct{ Loc }
	Continue struct{ Loc }
	While    struct {
		Loc
		Cond Node
		Body []Node
	}
	ForIn struct {
		Loc
		Index, Name string
		Iter        Node
		Body        []Node
	}
)

// ---- expressions

type (
	Ident struct {
		Loc
		Name string
	}
	// Num has a *big.Int or a float64.
	Num struct {
		Loc
		Value any
	}
	Str struct {
		Loc
		Value string
	}
	Template struct {
		Loc
		Parts []Node
	}
	Bool struct {
		Loc
		Value bool
	}
	Null struct{ Loc } // None
	List struct {
		Loc
		Items []Node
		Rest  Node
	}
	Map struct {
		Loc
		Entries []Entry
	}
	Entry struct{ Key, Value Node }
	Tuple struct {
		Loc
		Items []Node
	}
	// If has an Else that is nil if there is none. `elsif` is an If in there.
	If struct {
		Loc
		Cond Node
		Then []Node
		Else []Node
	}
	Match struct {
		Loc
		Subject Node
		Arms    []Arm
	}
	Arm struct {
		Pattern Pattern
		When    Node
		Body    []Node
	}
	Receive struct {
		Loc
		Arms  []Arm
		After *After
	}
	After struct {
		Ms   Node
		Body []Node
	}
	// Lambda has a [Block] as its body, or one expression.
	Lambda struct {
		Loc
		Params []string
		Body   Node
	}
	Block struct {
		Loc
		Body []Node
	}
	Binary struct {
		Loc
		Op          string
		Left, Right Node
	}
	Unary struct {
		Loc
		Op    string // "-" or "!"
		Value Node
	}
	Range struct {
		Loc
		From, To Node
	}
	Pipe struct {
		Loc
		Left, Right Node
	}
	Ask struct {
		Loc
		Target, Message, Limit Node
	}
	Spawn struct {
		Loc
		Value, Address, Under Node
	}
	Call struct {
		Loc
		Callee Node
		Args   []Node
	}
	// Construct makes a value by the names of its fields.
	Construct struct {
		Loc
		Name string
		Args []Arg
	}
	Arg struct {
		Name  string
		Value Node
	}
	MethodCall struct {
		Loc
		Object Node
		Name   string
		Args   []Node
	}
	// NamedCall is `shapes.Point(x: 1)`.
	NamedCall struct {
		Loc
		Object Node
		Name   string
		Args   []Arg
	}
	Field struct {
		Loc
		Object Node
		Name   string
	}
	Index struct {
		Loc
		Object, Index Node
	}
	Propagate struct { // `value?`
		Loc
		Value Node
	}
	Update struct { // `value with (...)`
		Loc
		Object  Node
		Changes []Arg
	}
)

// ---- patterns

type (
	PWild struct{ Loc }
	PBind struct {
		Loc
		Name string
	}
	// PLiteral has a *big.Int, float64, string or bool.
	PLiteral struct {
		Loc
		Value any
	}
	// PCtor has Args in order, or Fields by name. Open means that `..` leaves out the others.
	PCtor struct {
		Loc
		Name   string
		Args   []Pattern
		Fields []FieldPattern
		Open   bool
	}
	FieldPattern struct {
		Name    string
		Pattern Pattern
	}
	PList struct {
		Loc
		Items []Pattern
		Rest  Pattern
	}
	PTuple struct {
		Loc
		Items []Pattern
	}
)

func (*PWild) pattern()    {}
func (*PBind) pattern()    {}
func (*PLiteral) pattern() {}
func (*PCtor) pattern()    {}
func (*PList) pattern()    {}
func (*PTuple) pattern()   {}

// PatternNames gives every name a pattern has for a part of the value.
func PatternNames(p Pattern) []string {
	if b, ok := p.(*PBind); ok {
		return []string{b.Name}
	}
	var names []string
	for _, q := range patternParts(p) {
		names = append(names, PatternNames(q)...)
	}
	return names
}

func patternParts(p Pattern) []Pattern {
	switch p := p.(type) {
	case *PCtor:
		parts := p.Args[:len(p.Args):len(p.Args)]
		for _, f := range p.Fields {
			parts = append(parts, f.Pattern)
		}
		return parts
	case *PTuple:
		return p.Items
	case *PList:
		if p.Rest != nil {
			return append(p.Items[:len(p.Items):len(p.Items)], p.Rest)
		}
		return p.Items
	}
	return nil
}
