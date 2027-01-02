use super::*;

/// Most of these tests are about something else than imports.
fn with_imports(code: &str) -> String {
    super::builtins::LIBRARY.iter().map(|l| format!("import {}\n", l.0)).collect::<String>() + code
}

/// The code goes into main.
fn mistakes(name: &str, code: &str) -> Vec<Problem> {
    mistakes_in(name, &format!("fn main() do\n {code}\nend\n"))
}

/// Values can stand alone in these, which keeps them short.
fn mistakes_in(name: &str, code: &str) -> Vec<Problem> {
    looked_at(name, code, true).0
}

/// All that is said about a program, and what is only a warning.
fn looked_at(name: &str, code: &str, shows: bool) -> (Vec<Problem>, Vec<Problem>) {
    let root = std::env::temp_dir().join(format!("eciton-check-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("a.etn"), with_imports(code)).unwrap();
    let out = look(&Project { root: root.clone(), name: "a".into(), main: Some("a.etn".into()), shows, ..Default::default() });
    std::fs::remove_dir_all(root).unwrap();
    (out.errors, out.warnings)
}

#[test]
fn finds_mistakes() {
    let fine = "";
    let cases = [
        ("x = 1\n io.print(x + \"a\")", "cannot apply `+` to Int and String; convert with strings.from(...)"),
        ("io.print(1 + 2.5, 1 < 2.5, 1 == 1.0)", fine),
        ("io.print(U64(18446744073709551615))", fine),
        ("io.print(U64(18446744073709551616))", "18446744073709551616 does not fit in a U64"),
        ("io.print(U8(300))", "300 does not fit in a U8"),
        ("io.print(U8(1) + 1000)", "1000 does not fit in a U8, which goes from 0 to 255"),
        ("x = 1\n io.print(U8(1) + x)", "U8 and Int do not mix by themselves. Convert one of them, as in math.to_int(...)"),
        ("io.print(9223372036854775808)", "9223372036854775808 does not fit in an Int, which has 64 bits"),
        ("io.print(-9223372036854775808)", fine),
        ("x: List[Float] = [1, 2.5]\n io.print(x)", fine),
        ("io.print([1, \"a\"])", "a list holds values of one type, and this one has Int and String"),
        ("io.print(lists.map([1, 2], x -> x + \"a\"))", "cannot apply `+` to Int and String; convert with strings.from(...)"),
        ("io.print([1, 2] |> lists.map(x -> strings.from(x)) |> lists.join(\", \"))", fine),
        ("f = x -> x + 1\n io.print(f(2))", fine),
        ("a = true\n f = match 1 do\n n when a -> x -> x + n\n _ -> x -> x\n end\n io.print(f(2))", fine),
        ("total = 0\n for x in [1] do\n total = total + x\n io.print(total)\n end\n io.print(total)", fine),
        ("x = 1\n x = x + 1\n io.print(x)", fine),
        ("files.read(\"a\")", "this can fail, and nobody looks at the result"),
        ("_ = files.read(\"a\")", fine),
        ("match [1] do\n [] -> io.print(\"none\")\n [_] -> io.print(\"one\")\n end", "match is not exhaustive: `[_, _ | _]` not covered"),
        ("match Some(true) do\n Some(true) -> io.print(1)\n None -> io.print(2)\n end", "match is not exhaustive: `Some(false)` not covered"),
        ("match Some(true) do\n Some(true) as a -> io.print(a)\n None as b -> io.print(b)\n end", "match is not exhaustive: `Some(false)` not covered"),
        ("match Some(1) do\n Some(n) as all -> io.print(n + all)\n None -> io.print(0)\n end", "cannot apply `+` to Int and Option[Int]"),
        ("io.print(\"a\" + b\"b\")", "cannot apply `+` to String and Bytes; `strings.bytes` turns a string into bytes"),
        ("io.print(b\"ab\"[0])", "Bytes have no `[...]`: `bytes.at` gives the byte"),
        ("for (a, b) in [(1, 2)] do\n io.print(a, b)\n end\n for i, (_, b) in [(1, 2)] do\n io.print(i, b)\n end", fine),
        ("io.print(lists.map([(1, \"a\")], (n, text) -> strings.repeat(text, n)))", fine),
        ("io.print(lists.map([(1, \"a\")], (_, _) -> 1))", fine),
        ("io.print(lists.map([], (a, _) -> [a]))", fine),
        ("io.print(lists.reduce([(\"a\", 1)], 0, (sum, (_, n)) -> sum + n))", fine),
        ("io.print(lists.map([(1, (2, (3, \"a\")))], (a, (b, (c, d))) -> \"#{a + b + c}#{d}\"))", fine),
        ("io.print(lists.map([((1, 2), (3, 4))], ((a, b), (c, d)) -> do\n x = a + b\n x + c + d\n end))", fine),
        ("add = (sum, (a, b)) -> sum + a + b + 0\n io.print(add(1, (2, 3)))", "the type of `sum` is not known here"),
        ("add = ((a, b)) -> [a, b]\n io.print(add((2, 3)))", fine),
        ("for i, (a, (b, c)) in [(1, (2, 3))] do\n io.print(i, a, b, c)\n end", fine),
        ("io.print(lists.reduce([1], 0, (sum, (a, b)) -> sum + a + b))", "there are 2 names for one value of the type Int"),
        ("io.print(lists.reduce([(1, 2, 3)], 0, (sum, (a, b)) -> sum + a + b))", "there are 2 names for 3 values"),
        ("io.print(lists.reduce([(1, 2)], 0, (sum, (a, b)) -> sum + a))", "`b` is never used"),
        ("io.print(lists.map([(1, 2)], (a, b) -> a))", "`b` is never used"),
        ("io.print(lists.reduce([(1, 2)], 0, (sum, n) -> 1))", fine),
        ("io.print(lists.reduce([1], 0, (sum, (a)) -> sum + a))", "a tuple has at least two parts, as in `(a, b)`"),
        ("f: fn((Int, Int)) Int = (a, b) -> a + b\n io.print(f((1, 2)))", fine),
        ("io.print(lists.map([(1, 2.5)], (a, b) -> a + b))", fine),
        ("io.print(lists.map([(1, \"a\")], (n, text) -> n + text))", "cannot apply `+` to Int and String"),
        ("io.print(lists.map([(1, 2, 3)], (a, b) -> a + b))", "this function has 2 names for the 3 values of (Int, Int, Int). Write `_` for what it does not need"),
        ("io.print(lists.map([1], (a, b) -> a + b))", "this function takes 2 arguments, but it is called with one, which is Int"),
        ("io.print(lists.reduce([(1, 2)], 0, (a, b, c) -> a + b + c))", "this function takes 3 arguments, but it is called with 2"),
        ("io.print(lists.map([(1, 2)], () -> 1))", "this function takes 0 arguments, but it is called with 1"),
        ("f = n -> n + 1\n io.print(lists.length(lists.unique([f])))", "what `unique` compares has to be comparable, and functions are not"),
        ("f = n -> n + 1\n io.print(maps.length(lists.group_by([1], n -> f)))", "a key has to be comparable, and functions are not"),
        ("io.print(lists.max([[1]]))", "`max` needs a type that can be compared, and List[Int] cannot"),
        ("for (a, b) in [1] do\n io.print(a, b)\n end", "there are 2 names for one value of the type Int"),
        ("for (a, b) in [(1, 2)] do\n io.print(a)\n end", "`b` is never used"),
        ("io.print(lists.sort([(1, \"a\")]), (1, 2.5) < (2, 1.5))", fine),
        ("io.print(lists.sort([(1, [2])]))", "`sort` needs a type that can be compared, and (Int, List[Int]) cannot"),
        ("x: Result[Void, String] = Ok()\n io.inspect(x == Ok())", fine),
        ("x: Result[Int, String] = Ok()\n io.inspect(x)", "`Ok()` carries nothing, and this result has to carry Int"),
        ("x: Result[Int, String] = Ok(1)\n match x do\n Ok() -> io.print(1)\n Err(_) -> io.print(2)\n end", "this Ok carries Int: write `Ok(_)` if it does not matter"),
        ("x: Option[Unit] = None\n io.inspect(x)", "Eciton calls it `Void`"),
        ("match \"a\" do\n \"GET \" + _ -> 1\n \"GET /\" + x -> strings.length(x)\n _ -> 2\n end", "this never runs"),
        ("match \"a\" do\n \"GET \" + _ -> 1\n \"GET me\" -> 3\n _ -> 2\n end", "this never runs"),
        ("match \"a\" do\n \"GET \" + _ -> 1\n end", "match is not exhaustive: `_` not covered"),
        ("match b\"a\" do\n \"a\" + _ -> 1\n _ -> 2\n end", "this is Bytes, which is never String"),
        ("match b\"a\" do\n <<20: Bits(4), _: Bits(4)>> -> 1\n _ -> 2\n end", "20 does not fit in 4 bits"),
        ("match b\"a\" do\n <<1: F32>> -> 1\n _ -> 2\n end", "a float is taken out with a name"),
        ("io.print(<<\"a\": F32>>)", "this part"),
        ("match b\"a\" do\n <<a: Bytes(1), _: Bytes(a)>> -> 1\n _ -> 2\n end", "a size is an integer, and `a` is Bytes"),
        ("match b\"a\" do\n <<a: U8, _: Bytes(2)>> -> 1\n _ -> 2\n end", "`a` is never used"),
        ("io.print(<<300: U8>>)", "300 does not fit in a U8"),
        ("io.print(<<1.5: U8>>)", "this part is an integer, and not Float"),
        ("io.print(<<1: U8 | \"a\">>)", "the rest has to be Bytes, got String"),
        ("db = results.unwrap(sqlite.open(\"a\"))\n s: Result[Store[Float, Int], String] = kv.store(db, \"a\")\n io.print(results.is_ok(s))", "Float cannot be in a key"),
        ("db = results.unwrap(sqlite.open(\"a\"))\n s: Store[(String, Int), Int] = results.unwrap(kv.store(db, \"a\"))\n io.print(kv.list(s, \"a\"), kv.list(s, 1))", "the keys of this store are (String, Int), and none begins with Int"),
        ("log.info(\"a\", {\"f\": x -> 1})", "fn(Void) Int, which is in Map[String, fn(Void) Int], cannot be written as data"),
        ("for x in b\"ab\" do\n io.print(x)\n end", "Bytes are no list: `bytes.to_list` gives them"),
        ("match b\"a\" do\n b\"a\" -> io.print(1)\n end", "match is not exhaustive"),
        ("match b\"a\" do\n b\"a\" -> io.print(1)\n b\"\\x61\" -> io.print(2)\n _ -> io.print(3)\n end", "this never runs, because"),
        ("match 1 do\n _ -> io.print(1)\n 1 -> io.print(2)\n end", "this never runs, because what stands above covers it already"),
        ("match 1 do\n 1 or 2 -> io.print(1)\n _ -> io.print(2)\n end", fine),
        ("match (1, 2) do\n (1, _) or (_, 1) when true -> io.print(1)\n _ -> io.print(2)\n end", fine),
        ("match Some(1) do\n Some(1 or 2) or None as x -> io.print(x)\n end", "match is not exhaustive: `Some(_)` not covered"),
        ("match true do\n true or false -> io.print(1)\n end", fine),
        ("match true do\n true or false -> io.print(1)\n _ -> io.print(2)\n end", "this never runs, because what stands above covers it already"),
        ("match 1 do\n 1 or 2 -> io.print(1)\n 2 or 3 -> io.print(3)\n _ -> io.print(2)\n end", "a part of this never fits, because what stands before it covers it already"),
        ("match 1 do\n 1 or 1 -> io.print(1)\n _ -> io.print(2)\n end", "a part of this never fits"),
        ("match (Some(1), Some(\"a\")) do\n (Some(x), _) or (_, Some(x)) -> io.print(x)\n _ -> io.print(2)\n end", "`x` is Int on one side of `or`, and String on another"),
        ("r: Result[Int, Int] = Ok(1)\n Ok(n) or Err(n) = r\n io.print(n)", fine),
        ("x = if true do 1 end\n io.print(x)", "this `if` has no value if its condition is false, so it needs an `else`"),
        ("lists.for_each([1], n -> if n > 0 do io.print(n) end)", fine),
        ("for n in [1, 2] do\n if n > 1 do return end\n io.print(n)\n end", fine),
        ("for n in [1, 2] do\n io.print(n)\n return\n end", "this loop ends after its first round, because `return` stands on every way through it"),
        ("for n in [1, 2] do\n if n > 1 do continue end\n return\n end", fine),
        ("loop do\n io.print(1)\n break\n end", "this loop ends after its first round, because `break` stands on every way"),
        ("for n in [1, 2] do\n panic(\"#{n}\")\n end", fine),
        ("x = if true do\n 1\n else\n \"a\"\n end\n io.print(x)", "this value is Int or String, depending on the branch. It needs one type"),
        ("io.print(let_me)", "`let_me` is not defined"),
        ("io.print(\"abc\"[0])", "a String has no positions in Eciton"),
        ("x = []\n io.print(lists.length(lists.append(x, 1)))", fine),
        ("io.print(lists.sort_by([\"b\", \"a\"], strings.length))", fine),
        ("io.print(sort_with([1], [2]))", "`sort_with` is not defined"),
        ("io.print(lists.map([\"b\", \"a\"], strings.upper) |> lists.length)", fine),
        ("io.print(lists.map([1, 2], strings.from))", fine),
        ("io.print(lists.sort([Some(1)]))", "`sort` needs a type that can be compared, and Option[Int] cannot"),
        ("io.print(strings.parse_int(\"4\") |> options.unwrap_or(\"a\"))", "`other` in `unwrap_or` expects Int, got String"),
        ("x = files.read(\"a\")?\n io.print(x)", "`?` leaves `main` with the error, so `main` has to return a Result, not nothing"),
        ("a, b = (1, \"x\")\n io.print(a, b)", fine),
        ("io.print({\"a\": 1}[\"a\"], maps.get({\"a\": 1}, \"b\"))", fine),
        ("time.sleep(time.infinity)\n time.sleep(1.5)", "a time is an integer, in milliseconds, not Float"),
        ("return 1", "`main` gives nothing back, so `return` stands alone"),
        ("io.print(math.max(1, 2.5), math.min(\"a\", \"b\"), math.abs(-3), lists.sum([1.5]), math.to_int(2.7), math.round(2.5))", fine),
        ("io.print(lists.reduce([1, 2], 0, (a, b) -> a + b))", fine),
        ("assert.equal(1, \"a\")", "`want` in `equal` expects Int, got String"),
        ("x = lists.map([1], n -> do\n if n > 1 do\n return \"big\"\n end\n \"small\"\n end)\n io.print(x)", fine),
        ("print(1)", "`print` belongs to module `io`: write `io.print`"),
        ("io.print(length([1]))", "`length` belongs to the modules bytes, jobs, kv, lists, maps, queues, sets, strings and tables: write `lists.length`, for example"),
        ("io.print(str(1))", "`str` is called `strings.from`"),
        ("time.sleep(infinity)", "`infinity` is called `time.infinity`"),
        ("assert(true)", "`assert` is a module: write `assert.` and one of its functions"),
        ("io.shout(1)", "module `io` has no `shout`"),
        ("lists.sort_with([1], [2])", "`sort_with` is private to module `lists`"),
        ("files = [1]\n _ = files.read(\"a\")", "List[Int] has no method `read`. `files` is a value here and hides the module `files`, so give it another name"),
        ("io.print(lists.sort_by([\"a\"], lists.length))", "`list` in `length` expects List[_], got String"),
        ("io.print(maps.put({}, x -> 1, 2))", "a key has to be comparable, and functions are not"),
        ("io.print(maps.from([(\"a\", 1)]) |> maps.keys |> lists.join(\"\"), options.unwrap(Some(1)), lists.sum([]))", fine),
        ("io.print(math.pow(2, 3), math.pow(2, 0.5), math.pow(2.5, 2), math.pow(Decimal(2), 3), math.round(2, 1), math.bit_and(U8(1), 3))", fine),
        ("io.print(math.pow(2, \"a\"))", "the exponent of `pow` is an Int or a Float, not String"),
        ("io.print(math.pow(\"a\", 2))", "`pow` needs a type that can be calculated with, and String cannot"),
        ("io.print(math.pow(Decimal(2), 0.5))", "Decimal and Float do not mix by themselves. Convert one of them, as in math.to_float(...)"),
        ("io.print(math.bit_and(1.5, 2.0))", "`bit_and` works on the bits of integers, not Float"),
        ("io.print(math.shift_left(Decimal(1), 2))", "`shift_left` works on the bits of integers, not Decimal"),
        ("[1, 2] |> lists.for_each(io.print)\n math.min(1)", "`min` takes 2 arguments, got 1"),
        ("x = json.parse(\"1\") |> results.unwrap\n io.print(json.as_int(x), json.get(x, \"a\"), yaml.write(x), json.write([Some(1)]))", fine),
        ("io.print(json.write(x -> 1))", "fn(Void) Int cannot be written as data"),
        ("io.print(yaml.write({\"a\": [Ok(1), Err(\"x\")]}))", "Result[Int, String], which is in Map[String, List[Result[Int, String]]], cannot be written as data"),
        ("io.print(json.write({1.5: 1}))", "Map[Float, Int] cannot be written as data"),
        ("x = json.from(1)\n io.print(x.nope())", "Json has no method `nope`"),
        ("match json.from(1) do\n Null -> io.print(1)\n Text(value:) -> io.print(value)\n end", "match is not exhaustive: `Flag(..)`"),
        ("io.print([1].length())", "List[Int] has no method `length`. Functions of the library stand in modules: write `lists.length(...)`"),
        ("x = json.from(1)\n io.print(x.as_int())", "Json has no method `as_int`. Functions of the library stand in modules: write `json.as_int(...)`"),
        ("x = lists.map([json.from(1)], v -> do\n w = v |> json.get(\"a\")? |> json.get(\"b\")?\n Some(w)\n end)\n io.print(x)", fine),
        ("x = \"a\" |> strings.parse_int?\n io.print(x)", "`?` leaves `main` with None, so `main` has to return an Option, not nothing"),
        ("spawn Listener(0, 1)", "`start` in `Listener` expects fn(Address[Socket]) Address[Connection], got Int"),
        ("spawn Socket(1, _ -> panic(\"no\"))", "`handle` in `Socket` expects Handle, got Int"),
        ("x = spawn Listener(0, s -> panic(\"no\"))\n x ! Ready()", "Listener does not accept Ready. It accepts Port, Close"),
        ("s = http.websocket(w -> do\n w ! Look()\n panic(\"no\")\n end)\n io.print(s.status)", "WebSocket does not accept Look. It accepts Send, SendBytes, Close, Peer"),
        ("call Run(\"\") on (sqlite.open(\"a\"))", "messages go to actors, not Result[Address[Database], String]"),
        ("db = results.unwrap(sqlite.open(\"a\"))\n io.print(call Run(\"\", (1, None, b\"a\")) on db)\n x: Result[List[Bytes], String] = call Query(\"\", [1]) on db\n io.print(x)", fine),
        ("db = results.unwrap(sqlite.open(\"a\"))\n io.print(call Run(\"\", (1, x -> 1)) on db)", "fn(Void) Int, which is in (Int, fn(Void) Int), cannot be written as data"),
        ("db = results.unwrap(sqlite.open(\"a\"))\n io.print(call Query(\"\") on db)", "nothing says what to read here"),
        ("db = results.unwrap(sqlite.open(\"a\"))\n x: Result[Option[Address], String] = call First(\"\") on db\n io.print(x)", "Address cannot be read from data"),
        ("tcp.listen(80)", "`listen` is private to module `tcp`"),
        ("for _ in 1..2 do\n defer break\n end", "`break` only works inside a loop"),
        // Names that are nearly right, or right in another language.
        ("count = 1\n io.print(cuont)\n io.print(count)", "`cuont` is not defined. Did you mean `count`?"),
        ("io.print(lists.lenght([1]))", "module `lists` has no `lenght`. Did you mean `lists.length`?"),
        ("io.print(lists.push([1], 2))", "module `lists` has no `push`. Did you mean `lists.append`?"),
        ("io.print(lists.zzz([1]))", "module `lists` has no `zzz`"),
        ("[1].forEach(x -> io.print(x))", "List[Int] has no method `forEach`. Functions of the library stand in modules: write `lists.for_each(...)`"),
        ("io.print([1].length)", "List[Int] has no field `length`. Functions of the library stand in modules: write `lists.length(...)`"),
        ("x = 1\n io.print(x.toString())", "Int has no method `toString`: write `strings.from(...)`"),
        ("io.print(Int(\"5\"))", "`Int` is a type, and no function that converts: `strings.parse_int(text)`"),
        ("io.print(True)", "`True` is not a word in Eciton: write `true` or `false`"),
        ("io.print({name: 1})", "no value is called `name` here. A key that is a string has quotes: `\"name\": ...`"),
        ("x: Array = [1]\n io.print(x)", "there is no type called `Array`: write `List[...]`"),
        ("for i in 10 do io.print(i) end", "cannot loop over Int. `1..n` counts from 1 to n"),
        ("io.print([1, 2][0..1])", "an index must be Int, got List[Int]. A part of a list is"),
        ("io.print(lists.first([1]) + 1)", "cannot apply `+` to Option[Int] and Int. There may be no value in it"),
        ("if 1 do io.print(1) end", "a condition must be Bool, got Int. Compare it"),
        ("x = 1\n io.print(\"${x}\")", "`x` is never used. A string takes a value with `#{...}`, not `${...}`"),
        // Something else is wrong already, and nobody knows what could be left out.
        ("match nothing() do\n Some(a) -> io.print(a)\n None -> io.print(1)\n end", "`nothing` is not defined"),
        ("a, b = nothing()\n io.print(a + 1, b.c)", "`nothing` is not defined"),
        ("match panic(\"a\") do\n [1 | _] -> io.print(1)\n _ -> io.print(2)\n end", fine),
        ("x = []\n io.print(x[0].b)", "the type of this value is not known here. Give it a name with a type first"),
    ];
    for (i, (code, want)) in cases.iter().enumerate() {
        let found = mistakes(&i.to_string(), code);
        let good = if *want == fine { found.is_empty() } else { found.len() == 1 && found[0].error.message.starts_with(want) };
        assert!(good, "{code}\n  gives: {found:?}\n  wants: {want:?}");
    }
}

const TWO: &str = "actor Two do\n on Find Int, do: 1\n on Find[A](a: A) A, do: a\nend\n";
const OPEN: &str = "protocol Open do\n on Get[A](a: A) A\nend\nactor Any() do\n on Get[B](b: B) B, do: b\nend\nactor Sorted() do\n on Get[B: Ord](b: B) B, do: b\nend\nactor Fixed() do\n on Get(b: Int) Int, do: b\nend\n";

#[test]
fn wants_a_value_from_every_clause() {
    let cases = [
        ("fn f(n: Int) String\nfn f(1) do\nend\nfn f(_), do: \"a\"\nfn main() do\n io.print(f(1))\nend\n", "`f` promises String but gives nothing here"),
        ("fn f(n: Int) String do\nend\nfn main() do\n io.print(f(1))\nend\n", "`f` promises String but gives nothing"),
        ("fn f(n: Int)\nfn f(1) do\nend\nfn f(n) do\n io.print(n)\nend\nfn main() do\n f(1)\nend\n", ""),
    ];
    for (code, message) in cases {
        let found: Vec<String> = mistakes_in("clauses", code).into_iter().map(|p| p.error.message).collect();
        let expected: Vec<&str> = if message.is_empty() { vec![] } else { vec![message] };
        assert_eq!(found, expected, "{code}");
    }
}

#[test]
fn knows_what_stays_on_a_node() {
    let start = "import io\ntype Shape = Dot | Line(to: Int)\nstruct Work do\n run: fn() Int\nend\nregistry rooms: Room across nodes\nregistry own: Other\nactor Other() do\n on Do(work: fn() Int) Int, do: work()\nend\n";
    let room = |on: &str| format!("actor Room() do\n {on}\nend\nfn main() do\n spawn Room() as rooms(\"a\") unless taken\n spawn Other() as own(\"b\") unless taken under spawn Boss()\n io.print(own(\"b\"))\nend\nsupervisor Boss() do\n restart one\n child Other()\nend\n");
    let cases = [
        (room("on Draw(shape: Shape, who: Address[Other]) Option[Address], do: Some(who)"), ""),
        (room("on Do(work: fn() Int) Int, do: work()"), "Room is in `rooms`, which is `across nodes`, and fn() Int cannot leave its node"),
        (room("on Do(all: List[Work]), do: io.print(1)"), "Room is in `rooms`, which is `across nodes`, and fn() Int cannot leave its node"),
        (room("on Table() Table[Int, Int], do: tables.new()"), "Room is in `rooms`, which is `across nodes`, and Table[Int, Int] cannot leave its node"),
        ("fn main(), do: spawn Other() unless taken\n".into(), "`unless taken` is about a name"),
        ("fn main(), do: spawn Other() as own(\"a\") unless free\n".into(), "`unless` is not a word in Eciton"),
        ("registry more: Other across all\nfn main(), do: io.print(1)\n".into(), "expected `nodes`"),
    ];
    for (i, (code, want)) in cases.iter().enumerate() {
        let found = mistakes_in(&format!("nodes-{i}"), &format!("{start}{code}"));
        let good = if want.is_empty() { found.is_empty() } else { found.iter().any(|f| f.error.message.starts_with(want)) };
        assert!(good, "{code}\n  gives: {found:?}\n  wants: {want:?}");
    }
}

#[test]
fn compares_servers_with_protocols() {
    let start = "protocol Heard do\n on Heard(text: String)\n on Count() Int\nend\nregistry all: Heard\nregistry others: Other\nfn tell(to: Address[Heard]) do\n to ! Heard(\"hi\")\nend\n";
    let good = "actor Other do\n on Count() Int, do: 1\n on Heard(text: String), do: io.print(text)\n on More() do\n stop\n end\nend\n";
    let main = |code: &str| format!("{good}fn main() do\n {code}\nend\n");
    let other = |body: &str| format!("actor Other do\n {body}\nend\nfn main() do\n tell(others(\"x\"))\nend\n");
    let cases = [
        (main("tell(others(\"x\"))\n spawn Other() as all(\"x\")\n tell(all(\"x\"))\n io.print(all(\"x\") !? Count())"), ""),
        (main("start: fn(Int) Address[Heard] = _ -> spawn Other()\n tell(start(1))"), ""),
        (main("all(\"x\") ! More()"), "Heard does not accept More. It accepts Heard, Count"),
        (main("x: Address[Other] = all(\"x\")\n x ! More()"), "`x` expects Address[Other], got Address[Heard]"),
        (main("spawn Heard()"), "Heard is a protocol, which nothing can start. Start an actor that accepts its messages"),
        (main("x: Heard = 1\n io.print(x)"), "`Heard` is a protocol. What leads to it is an Address[Heard]"),
        (other("on Count() Int, do: 1"), "`to` in `tell` expects Address[Heard], got Address[Other]. Other has no `on Heard(text: String)`"),
        (other("on Count() String, do: \"\"\n on Heard(text: String), do: io.print(text)"), "`to` in `tell` expects Address[Heard], got Address[Other]. Other has `on Count() String`, not `on Count() Int`"),
        (other("on Count() Int, do: 1\n on Heard(text: Int), do: io.print(text)"), "`to` in `tell` expects Address[Heard], got Address[Other]. Other has `on Heard(text: Int)`, not"),
        (format!("{}actor Not do\n on Go(), do: io.print(1)\nend\nfn main() do\n spawn Not() as all(\"x\")\nend\n", good), "this registry holds what keeps the protocol Heard. Not has no `on Heard(text: String)`"),
        (main("io.print(actors.as(all(\"x\"), Other), actors.as(others(\"x\"), Heard), spawn Other() |> actors.as(Other))"), ""),
        (main("match actors.as(all(\"x\"), Other) do\n Some(other) -> other ! More()\n None -> io.print(1)\n end"), ""),
        (main("io.print(actors.as(all(\"x\"), Int))"), "`as` needs the name of an actor or a protocol"),
        (main("io.print(actors.as(1, Other))"), "`as` works on actors, not Int"),
        (format!("actor Not do\n on Go(), do: io.print(1)\nend\n{}", main("io.print(actors.as(others(\"x\"), Not))")), "this Address[Other] is never one of Not. It always leads to Other"),
        (format!("actor Not do\n on Go(), do: io.print(1)\nend\n{}", main("io.print(actors.as(spawn Not(), Heard))")), "this Address[Not] is never one of Heard. Not has no `on Heard(text: String)`"),
        (format!("{OPEN}{}", main("x: Address[Open] = spawn Any()\n io.print(call Get(1) on x)")), ""),
        (format!("{OPEN}{}", main("x: Int = call Get(\"a\") on (spawn Any())\n io.print(x)")), "`x` expects Int, got String"),
        (format!("{OPEN}{}", main("io.print(call Get([1]) on (spawn Sorted()))")), "`Get` needs a type that can"),
        (format!("{OPEN}{}", main("x: Address[Open] = spawn Sorted()\n io.print(x)")), "`x` expects Address[Open], got Address[Sorted]. Sorted has `on Get[B: Ord](b: B) B`, not `on Get[A](a: A) A`"),
        (format!("{OPEN}{}", main("x: Address[Open] = spawn Fixed()\n io.print(x)")), "`x` expects Address[Open], got Address[Fixed]"),
        (format!("{TWO}{}", main("a = spawn Two()\n io.print(call Find on a, call Find(1) on a)")), ""),
        (format!("{TWO}{}", main("a = spawn Two()\n io.print(call Find(1, 2) on a)")), "Find carries 0 or 1 values, got 2"),
        (format!("protocol A do\n on X()\n on X()\nend\n{}", main("tell(all(\"x\"))")), "A lists X twice"),
        (format!("protocol A do\n on X(n)\nend\n{}", main("tell(all(\"x\"))")), "`n` in `X` needs a type"),
        (format!("protocol A do\n on X() do\n stop\n end\nend\n{}", main("tell(all(\"x\"))")), "a protocol only names its messages"),
    ];
    for (i, (code, want)) in cases.iter().enumerate() {
        let found = mistakes_in(&format!("protocol-{i}"), &format!("{start}{code}"));
        let good = if want.is_empty() { found.is_empty() } else { found.len() == 1 && found[0].error.message.starts_with(want) };
        assert!(good, "{code}\n  gives: {found:?}\n  wants: {want:?}");
    }
}

#[test]
fn checks_traits() {
    let start = "trait Shape do\n fn area(shape: Self) Int\n fn label(shape: Self) String\nend\nstruct Circle do\n r: Int\nend\nstruct Dot do\n x: Int\nend\n\
        impl Shape for Circle do\n fn area(c), do: 3 * c.r\n fn label(_), do: \"circle\"\nend\nimpl Shape for List[T: Shape] do\n fn area(all), do: all |> lists.map(Shape.area) |> lists.sum\n fn label(_), do: \"list\"\nend\n\
        fn describe[T: Shape](shape: T) String, do: Shape.label(shape)\n";
    let main = |code: &str| format!("fn main() do\n {code}\nend\n");
    let dot = |body: &str| format!("impl Shape for Dot do\n {body}\nend\n{}", main("io.print(1)"));
    let other = |code: &str| format!("{code}\n{}", main("io.print(1)"));
    let whole = "fn area(d), do: 1\n fn label(d), do: \"\"";
    let cases = [
        (main("io.print(Shape.area(Circle(r: 2)), Circle(r: 1) |> Shape.label, describe([[Circle(r: 1)], []]))"), ""),
        (main("io.print([Circle(r: 1)] |> lists.map(Shape.area))"), ""),
        (dot(whole), ""),
        (dot("fn area(d: Self) Int, do: d.x\n fn label(d: Dot), do: \"\""), ""),
        (dot("fn area(d), do: 1"), "`Dot` is no `Shape` yet: it has no `label`"),
        (dot(&format!("{whole}\n fn more(d), do: 1")), "`Shape` has no `more`. It lists `area`, `label`"),
        (dot("fn area(d, e), do: 1\n fn label(d), do: \"\""), "`area` takes 1 argument in `Shape`, and 2 in `Dot`"),
        (dot("fn area(d), do: \"no\"\n fn label(d), do: \"\""), "`area` expects Int, got String"),
        (dot("fn area(d: Circle), do: 1\n fn label(d), do: \"\""), "`shape` is Dot in `Shape`, not Circle. An impl can leave its types out"),
        (dot("fn area(d) String, do: \"\"\n fn label(d), do: \"\""), "what `area` gives is Int in `Shape`, not String"),
        (other(&format!("impl Shape for Circle do\n {whole}\nend")), "`Circle` has two impls of `Shape`"),
        (other(&format!("impl Sharp for Dot do\n {whole}\nend")), "there is no trait called `Sharp`"),
        (other(&format!("impl Shape for Nope do\n {whole}\nend")), "there is no type called `Nope`"),
        (other(&format!("impl Shape for Option[Int] do\n {whole}\nend")), "an impl is for every `Option`, so what it holds has a name of its own, like `T`. `Int` is a type"),
        (other(&format!("impl Shape for Option do\n {whole}\nend")), "`Option` takes 1 type, not 0"),
        (other(&format!("impl Shape for Void do\n {whole}\nend")), "`Void` cannot have a trait"),
        (other(&format!("alias Spot = Dot\nimpl Shape for Spot do\n {whole}\nend")), "`Spot` is another name for a type. Write the impl for the type itself"),
        (other(&format!("impl Dot do\n {whole}\nend")), "a function of one type stands on its own in Eciton. An impl belongs to a trait: `impl Trait for Dot`"),
        (other("trait A do\n fn a(n: Int) Int\nend"), "`A.a` needs a parameter of type `Self`: that is what decides which impl runs"),
        (other("trait A do\n fn a(self) Int\nend"), "values have no methods in Eciton. Give this parameter a name, and the type `Self`"),
        (other("trait A do\n fn a(n) Int\nend"), "`n` in `a` needs a type"),
        (other("trait A do\n fn a[U](n: Self, u: U) Int\nend"), "`A.a` has no type parameters"),
        (other("trait A do\n fn a(n: Self)\n fn a(n: Self)\nend"), "`A` lists `a` twice"),
        (other("trait A do\n fn a(n: Self), do: 1\nend"), "a trait only lists its functions. What they do stands in an impl"),
        (other("trait Ord do\n fn a(n: Self)\nend"), "`Ord` is built into eciton"),
        (other("trait Dot do\n fn a(n: Self)\nend"), "`Dot` is declared twice"),
        (main("io.print(Shape.area(Dot(x: 1)))"), "`Shape.area` does not work with Dot: there is no `impl Shape for Dot`"),
        (main("io.print(describe([Dot(x: 1)]))"), "`describe` does not work with List[Dot]: there is no `impl Shape for Dot`"),
        (main("io.print([Dot(x: 1)] |> lists.map(Shape.area))"), "`Shape.area` does not work with Dot"),
        (other("fn f[T](x: T) Int, do: Shape.area(x)"), "`Shape.area` does not work with T: `T` can be any type. Ask for the trait in the signature: T: Shape"),
        (other("fn f(x: Shape) Int, do: 1"), "`Shape` is a trait, and not a type of a value. Take any type that has it: T: Shape"),
        (main("io.print(area(Circle(r: 1)))"), "`area` belongs to the trait `Shape`: write `Shape.area`"),
        (main("io.print(Shape.size(Circle(r: 1)))"), "trait `Shape` has no `size`. It lists `area`, `label`"),
        (main("io.print(Shape)"), "`Shape` is a trait. Use one of its functions, like `Shape.area`"),
        (main("io.print(Circle(r: 1).area())"), "Circle has no method `area`. It belongs to a trait: write `Shape.area(...)`"),
    ];
    let mut wrong = vec![];
    for (i, (code, want)) in cases.iter().enumerate() {
        let found = mistakes_in(&format!("trait-{i}"), &format!("{start}{code}"));
        let good = if want.is_empty() { found.is_empty() } else { found.len() == 1 && found[0].error.message.starts_with(want) };
        if !good { wrong.push(format!("{code}\n  gives: {found:?}\n  wants: {want:?}")) }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

#[test]
fn wants_every_name_used() {
    let cases = [
        ("x = 1", "`x` is never used. Take it out, write `_` for it, or end the line with `# --ignore`"),
        ("x = 1 # --ignore", ""),
        ("x = 1 # --ignore: for later", ""),
        ("x = 1 # one # --ignore", ""),
        ("x = 1 # --ignored", "`x` is never used"),
        ("x = 1 # ignore", "`x` is never used"),
        ("x = \"# --ignore\"", "`x` is never used"),
        ("# --ignore\n x = 1", "`x` is never used"),
        ("_x = 1", "`_x` is never used"),
        ("_ = 1", ""),
        ("a, b = (1, 2) # --ignore\n io.print(a)", ""),
        ("for i, x in [1] do\n io.print(x)\n end", "`i` is never used"),
        ("for i, x in [1] do # --ignore\n io.print(x)\n end", ""),
        ("match Some(1) do\n Some(n) -> io.print(1)\n None -> io.print(2)\n end", "`n` is never used"),
        ("match Some(1) do\n Some(n) -> io.print(1) # --ignore\n None -> io.print(2)\n end", ""),
        ("n = 1\n for x in [1] do\n n = n + x\n end\n io.print(n)", "this `n` is never used, and is gone at the end of its block"),
        // Another mistake comes first, as it can be the reason.
        ("x = 1\n io.print(y)", "`y` is not defined"),
        // Parameters can be there for others.
        ("f = x -> 1\n io.print(f(2))", ""),
    ];
    let mut wrong = vec![];
    for (i, (code, want)) in cases.iter().enumerate() {
        let found = mistakes(&format!("unused-{i}"), code);
        let good = if want.is_empty() { found.is_empty() } else { found.len() == 1 && found[0].error.message.starts_with(want) };
        if !good { wrong.push(format!("{code}\n  gives: {found:?}\n  wants: {want:?}")) }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

#[test]
fn says_nothing_about_branches_below_a_wrong_pattern() {
    let code = "type S =\n  | A(n: Int, m: Int)\n  | B(s: String)\n  | C\nfn f(s: S) Int do\n  match s do\n    A(n) -> n\n    B(_) -> 2\n  end\nend\nfn g(s: S) Int\nfn g(A(n)), do: n\nfn g(B(_)), do: 2\nfn g(C), do: 3\nfn main(), do: io.print(f(C), g(C))\n";
    let found = mistakes_in("wrong-pattern", code);
    assert!(found.len() == 2 && found.iter().all(|p| p.error.message.starts_with("`A` has 2 fields, got 1")), "{found:?}");
}

#[test]
fn constants_can_use_those_of_the_library() {
    let code = "NIGHT = cron.parse(\"0 3 * * *\") |> results.unwrap\nDAY = time.parse(\"2026-05-01\", \"yyyy-MM-dd\")\nfn main(), do: io.print(NIGHT, DAY)\n";
    let found = mistakes_in("constants-library", code);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn knows_the_variant_after_as_and_what_main_returns() {
    let shapes = "type S =\n  | A(n: Int, all: List[Int])\n  | B(n: Int)\n  | C\n";
    let cases = [
        ("fn f(A(..) as a), do: a with (all: [a.n], n: 2)\nfn f(B(..) or C as s), do: s", ""),
        ("fn f(A(..) as a), do: a.x", "S has no field `x`"),
        ("fn f(B(..) as b), do: b with (all: [])", "only A has `all`, so look first which S it is"),
        ("fn f(A(..) or B(..) as s), do: s with (all: [])", "only A has `all`, so look first which S it is"),
        ("fn f((A(..) as s) or (B(..) as s)), do: s with (all: [])", "only A has `all`, so look first which S it is"),
        ("fn f((B(..) as s) or (A(..) as s)), do: s with (all: [])", "only A has `all`, so look first which S it is"),
        ("fn f((A(n: 1, ..) as s) or (A(n: 2, ..) as s)), do: s with (all: [])", ""),
        ("fn f(A(n: 1, ..) or A(n: 2, ..) as s), do: s", "`f` is not exhaustive"),
    ];
    for (i, (code, want)) in cases.iter().enumerate() {
        let rest = if (want.is_empty() && !code.contains("n: 1")) || want.contains("exhaustive") { "" } else { "\nfn f(s), do: s" };
        let found = mistakes_in(&format!("as-{i}"), &format!("{shapes}fn f(s: S) S\n{code}{rest}\nfn main(), do: io.print(f(C))\n"));
        let good = if want.is_empty() { found.is_empty() } else { found.iter().any(|p| p.error.message.starts_with(want)) };
        assert!(good, "{code}\n  gives: {found:?}\n  wants: {want:?}");
    }
    for (i, (code, want)) in [
        ("fn main() Result[Void, String] do\n  io.print(files.read(\"a\")?)\n  Ok()\nend", ""),
        ("type E = Bad\nfn main() Result[Void, E], do: Err(Bad)", ""),
        ("fn main() Int, do: 1", "`main` returns nothing, or `Result[Void, String]` if it can fail"),
        ("fn main() Result[Int, String], do: Ok(1)", "`main` returns nothing, or `Result[Void, String]` if it can fail"),
        ("type E = Num(Float)\nfn main(), do: io.print(1)", "a field needs a name in front of its type: `Num(value: Float)`"),
    ].iter().enumerate() {
        let found = mistakes_in(&format!("main-{i}"), &format!("{code}\n"));
        let good = if want.is_empty() { found.is_empty() } else { found.first().is_some_and(|p| p.error.message.starts_with(want)) };
        assert!(good, "{code}\n  gives: {found:?}\n  wants: {want:?}");
    }
}

#[test]
fn checks_how_handlers_end() {
    let cases = [
        ("on Add(n: Int), do: next with (count: count + n)", ""),
        ("on Take(n: Int) Int, do: reply n with (count: count - n)", ""),
        ("on Set(count: Int) Int, do: reply count with (count:)", ""),
        ("on Reset(), do: next with (count: 0, name: \"\")", ""),
        ("on Make() Pair, do: reply (Pair(a: 1) with (a: 2)) with (count: 1)", ""),
        ("on Make() List[Pair], do: reply [Pair(a: 1) with (a: 2)] with (count: 1)", ""),
        ("on Max(n: Int) Int, do: reply if n > count do n else count end with (count: n)", ""),
        ("on Bad() Int do\n if count > 1 do\n reply 1 with (count: 1)\n end\n 2\n end", ""),
        ("on Add(n: Int) do\n next count = count + n\n end", "the next state is said at the end of a handler: write `next with (count: ...)`, or `reply ... with (count: ...)` in a call"),
        ("on Add(n: Int) do\n count = count + n\n end", "state is never reassigned in Eciton: write `next with (count: ...)`"),
        ("on Add(n: Int), do: reply n with (count: n)", "Add says no type for its reply"),
        ("on Take() Int, do: next with (count: 1)", "Take has to reply with Int: write `reply ... with (...)`"),
        ("on Take(), do: reply 1 with (count: 1)", "Take says no type for its reply"),
        ("on Take() Int, do: reply \"a\" with (count: 1)", "`Take` expects Int, got String"),
        ("on Add(all: List[Int]) do\n for n in all do\n match n do\n 1 -> next with (count: 1)\n _ -> next with (count: count + n)\n end\n end\n end", "this loop ends after its first round, because `next` ends the whole handler"),
        ("on Add(all: List[Int]) do\n for n in all do\n if n == 1 do next with (count: 1) end\n end\n end", ""),
        ("on Add(), do: next", "`next` also says how the state changes, as in `next with (count: 1)`. If nothing changes, write `return`"),
        ("on Take() Int, do: reply 1", "`reply` also says how the state changes"),
        ("on Take() Int, do: reply with (count: 1)", "`reply` needs a value before `with`"),
        ("on Add(), do: next (count: 1)", "expected `with` after `next`, as in `next with (count: 1)`"),
        ("on Add(), do: next with ()", "name the parts of the state that change, like count: 1"),
        ("on Add(), do: next with (1)", "name the parts of the state that change, like count: 1"),
        ("on Add(), do: next with (total: 1)", "`total` is not part of the state of Sum"),
        ("on Add(), do: next with (count: 1, count: 2)", "`count` is given twice"),
        ("on Add(), do: next with (count: \"a\")", "`count` expects Int, got String"),
        ("on Add() do\n defer next with (count: 1)\n end", "`next` only works inside a message handler"),
        ("on Add(), do: delegate io.print(count) with (count: 1)", ""),
        ("on Add() Int, do: delegate \"a\"", "`Add` expects Int, got String"),
        ("on Add() Int, do: delegate if count > 0 do reply 1 with (count: 1) else 2 end", "`reply` only works inside a message handler"),
        ("on Later() Int from who do\n io.print(actors.reply(who, 1), actors.address(who))\n next with (count: 1)\n end", ""),
        ("on Later() Int from who do\n io.print(who)\n next\n end", ""),
        ("on Later() Int from who do\n if count > 0 do\n return 1\n end\n io.print(who)\n reply 1 with (count: 1)\n end", ""),
        ("on Later(n: Int) Float from who\n on Later(0), do: 0.5\n on Later(n) do\n actors.reply(who, n)\n next\n end", ""),
        ("on Later from who, do: actors.reply(who)", ""),
        ("on Later from from, do: actors.reply(from)", ""),
        ("on Later() Int from who, do: 1", "`who` is never used"),
        ("on Later() Int from who do\n actors.reply(who, \"a\")\n next\n end", "`value` in `reply` expects Int, got String"),
        ("on Later() Int from who do\n actors.reply(who)\n next\n end", "`to` in `reply` expects Caller[Void], got Caller[Int]"),
        ("on Later() Int from who do\n io.print(json.write(who))\n next\n end", "Caller[Int] cannot be written as data"),
        ("on Later() Int, do: next", "`next` also says how the state changes"),
        ("on Later() Int from who, do: delegate lists.length([who])", "`delegate` hands over whoever waits"),
        ("on Later[A](a: A) A from who do\n io.print(who)\n a\n end", "Later leaves types open"),
        ("on Later(who: Int) Int from who, do: who", "`who` is a value of the message already"),
        ("on Later() Int do\n who: Caller[Int] = actors.Caller()\n actors.reply(who, 1)\n 1\n end", "nobody writes a Caller"),
        ("on Same[A](a: A) A, do: a", ""),
        ("on Most[A: Ord](a: A, b: A) Bool, do: a > b", ""),
        ("on Most[A](a: A, b: A) Bool, do: a > b", "`A` can be any type"),
        ("on Keep[A](a: A), do: next with (count: a)", "`count` expects Int, got A"),
        ("on Add() do\n lists.map([1], n -> do\n next with (count: n)\n end)\n end", "`next` only works inside a message handler"),
    ];
    let mut wrong = vec![];
    for (i, (code, want)) in cases.iter().enumerate() {
        let found = mistakes_in(&format!("ends-{i}"), &format!("import actors\nimport io\nimport json\nimport lists\nstruct Pair do\n a: Int\nend\npub actor Sum() do\n state count: Int = 0\n state name: String = \"\"\n {code}\n on Both() (Int, String) do\n io.print(lists.length([Pair(a: 1)]))\n (count, name)\n end\nend\nfn main() do\n spawn Sum()\nend\n"));
        let good = if want.is_empty() { found.is_empty() } else { found.len() == 1 && found[0].error.message.starts_with(want) };
        if !good { wrong.push(format!("{code}\n  gives: {found:?}\n  wants: {want:?}")) }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

#[test]
fn declares_messages_with_on() {
    let cases = [
        ("actor A do\n call B() Int, do: 1\nend\nfn main() do\n spawn A()\nend\n", "a message is declared with `on B`"),
        ("protocol A do\n cast B()\nend\nfn main() do\nend\n", "a message is declared with `on B`"),
        ("actor A do\n on Down(who, why) Int, do: 1\nend\nfn main() do\n spawn A()\nend\n", "news about an actor arrive as `on Down(who, reason)`"),
        ("actor A do\n on Shutdown(n: Int), do: io.print(n)\nend\nfn main() do\n spawn A()\nend\n", "`on Shutdown` takes nothing"),
        ("actor A do\n state n: Int = 0\n on Start do\n cast B on self after n\n next with (n: 1)\n end\n on B, do: stop\nend\nfn main() do\n spawn A()\nend\n", ""),
        ("actor A do\n on Start(n: Int), do: io.print(n)\nend\nfn main() do\n spawn A()\nend\n", "`on Start` takes nothing and replies nothing"),
        ("actor A do\n on Start Int, do: 1\nend\nfn main() do\n spawn A()\nend\n", "`on Start` takes nothing and replies nothing"),
        ("actor A do\n on Start from who, do: actors.reply(who)\nend\nfn main() do\n spawn A()\nend\n", "nobody waits for a reply to Start"),
        ("actor A do\n on Start, do: stop\n on B, do: stop\nend\nfn main() do\n a = spawn A()\n cast Start on a\nend\n", "nobody sends Start: `on Start` of A runs by itself when it starts. It accepts B"),
        ("actor A do\n on B, do: stop\nend\nfn main() do\n a = spawn A()\n cast Start on a\nend\n", "A does not accept Start. It accepts B"),
        ("protocol A do\n on Start\nend\nfn main() do\nend\n", "Start runs by itself when an actor starts"),
        ("actor A do\n on B, do: stop\n on C Int, do: 1\nend\nfn main() do\n on = spawn A()\n cast C on on\n cast B on on\nend\n", ""),
    ];
    for (i, (code, want)) in cases.iter().enumerate() {
        let found = mistakes_in(&format!("on-{i}"), code);
        let good = if want.is_empty() { found.is_empty() } else { !found.is_empty() && found[0].error.message.starts_with(want) };
        assert!(good, "{code}\n  gives: {found:?}\n  wants: {want:?}");
    }
}

#[test]
fn checks_messages_of_functions() {
    let start = "actor Sum() do\n state total: Int = 0\n on Add(n: Int) do\n next with (total: total + n)\n end\n on Total() Int, do: total\nend\nfn main() do\n sum = spawn Sum()\n ";
    let cases = [
        ("sum |> actors.cast(Add(1)) |> actors.cast(Add(2), 10) |> actors.call(Total(), 100) |> io.print", ""),
        ("x: Address[Sum] = actors.cast(sum, Add(1))\n io.print(actors.call(x, Total()) + 1)", ""),
        ("actors.call(sum, Add(1))\n sum |> actors.cast(Total())\n sum ! Total()\n cast Total on sum\n call Add(1) on sum", ""),
        ("cast Add(1) on sum\n cast Add(2) on sum after 5\n io.print(call Total() on sum + 1, call Total() on sum within 100)", ""),
        ("ask = (f) -> f()\n ask(() -> cast Add(1) on sum)\n ask(() -> sum ! Add(2))\n ask(() -> cast Add(3) on sum after 5)\n lists.for_each([1], n -> cast Add(n) on sum)", ""),
        ("on = 2\n call = 3\n cast Add(on) on sum\n io.print(call Total() on sum * call)", ""),
        ("sum |> cast Add(1) |> cast Add(2) after 10 |> call Total() within 100 |> io.print", ""),
        ("x: Address[Sum] = sum |> cast Add(1)\n io.print(x)", ""),
        ("SOON = 5\n cast Add(1) on sum after SOON\n io.print(call Total on sum within SOON)", ""),
        ("cast Add(1) on sum\n _ = call Total on sum\n sum |> cast Add(1) |> call Total |> io.print\n io.print(call Total on sum + 1, sum !? Total, sum |> actors.call(Total))", ""),
        ("sum |> cast Total |> cast Add(1)", ""),
        ("cast Add on sum", "`Add` "),
        ("sum |> cast Add(1) on sum", "the address comes from `|>`, so there is no `on` here"),
        ("sum |> cast Add(1) within 100", "nobody waits for a cast"),
        ("cast Add(1) on sum within 100", "nobody waits for a cast"),
        ("io.print(call Total() on sum after 100)", "a call is sent at once"),
        ("x: Int = call Add(1) on sum\n io.print(x)", "`x` expects Int"),
        ("cast Sub(1) on sum", "Sum does not accept Sub"),
        ("cast Add(1) on \"x\"", "a String is no address"),
        ("io.print(call Total())", "expected `on` and an address, as in `call Total on actor`"),
        ("sum |> actors.cast(Sub(1))", "Sum does not accept Sub. It accepts Add, Total"),
        ("sum |> actors.cast(Add(\"x\"))", "`n` in `Add` expects Int, got String"),
        ("m = 1\n sum |> actors.cast(m)", "write the message to Sum where it is sent"),
        ("sum |> actors.cast(Add(1), \"x\")", "a time is an integer, in milliseconds, not String"),
        ("1 |> actors.cast(Add(1))", "messages go to actors, not Int"),
        ("actors.cast(sum)", "`cast` takes 2 or 3 arguments, got 1"),
        ("cast(sum, 1)", "`cast` belongs to module `actors`: write `actors.cast`"),
        ("f: fn(Address, Int) Address = actors.cast\n io.print(f(sum, 1))", "`cast` is only called: the message is written right there, as in `actors.cast(to, Message())`"),
    ];
    for (i, (code, want)) in cases.iter().enumerate() {
        let found = mistakes_in(&format!("send-{i}"), &format!("{start}{code}\nend\n"));
        let good = if want.is_empty() { found.is_empty() } else { found.len() == 1 && found[0].error.message.starts_with(want) };
        assert!(good, "{code}\n  gives: {found:?}\n  wants: {want:?}");
    }
}

#[test]
fn keeps_constants_private() {
    for (i, (limits, want)) in [("pub MOST: Int = 3\npub A, B = (1, 2)\n", ""), ("MOST = 3\npub A, B = (1, 2)\n", "`MOST` is private to module `limits`")].iter().enumerate() {
        let root = std::env::temp_dir().join(format!("eciton-constants-{}-{i}", std::process::id()));
        std::fs::create_dir_all(root.join("src")).unwrap();
        let main = "import io\nimport a.limits\nfn main() do\n io.print(limits.MOST, limits.A, limits.B)\nend\n";
        for (file, text) in [("limits", *limits), ("main", main)] { std::fs::write(root.join(format!("src/{file}.etn")), text).unwrap() }
        let out = check(&Project { root: root.clone(), name: "a".into(), main: Some("src/main.etn".into()), ..Default::default() });
        std::fs::remove_dir_all(root).unwrap();
        let found = out.err().unwrap_or_default();
        assert!(if want.is_empty() { found.is_empty() } else { found.len() == 1 && found[0].error.message == *want }, "{limits}: {found:?}");
    }
}

#[test]
fn finds_traits_in_other_files() {
    let shapes = "pub trait Shape do\n fn area(x: Self) Int\nend\ntrait Hidden do\n fn h(x: Self) Int\nend\npub struct Dot do\n n: Int\nend\npub fn twice[T: Shape](x: T) Int, do: Shape.area(x) * 2\n";
    let rooms = "import a.shapes\npub struct Room do\n n: Int\nend\nimpl Shape for Room do\n fn area(r), do: r.n\nend\n";
    let both = "import a.rooms\nimport a.shapes\n";
    let cases = [
        (format!("{both}fn main() do\n r = rooms.Room(n: 4)\n io.print(Shape.area(r), shapes.twice(r))\nend\n"), ""),
        (format!("{both}fn main() do\n io.print(shapes.Shape.area(rooms.Room(n: 4)))\nend\n"), "a trait goes by its own name, as in `Shape.area`"),
        (format!("{both}fn main() do\n io.print(Hidden.h(1), rooms.Room(n: 1))\nend\n"), "`Hidden` is private to module `shapes`"),
        (format!("{both}impl Shape for Dot do\n fn area(r), do: 1\nend\nfn main() do\n io.print(rooms.Room(n: 1))\nend\n"), "an impl stands with its trait or with its type: in module `shapes`"),
        ("import a.rooms\nfn main() do\n io.print(Shape.area(rooms.Room(n: 1)))\nend\n".into(), "`Shape` belongs to module `shapes` and is not imported here"),
    ];
    for (i, (code, want)) in cases.iter().enumerate() {
        let root = std::env::temp_dir().join(format!("eciton-traits-{}-{i}", std::process::id()));
        std::fs::create_dir_all(root.join("src")).unwrap();
        // Not all of the library: a module that is imported has its own `Shape`.
        for (file, text) in [("shapes", shapes), ("rooms", rooms), ("main", code)] { std::fs::write(root.join(format!("src/{file}.etn")), format!("import io\n{text}")).unwrap() }
        let out = check(&Project { root: root.clone(), name: "a".into(), main: Some("src/main.etn".into()), ..Default::default() });
        std::fs::remove_dir_all(root).unwrap();
        let found = out.err().unwrap_or_default();
        let good = if want.is_empty() { found.is_empty() } else { found.len() == 1 && found[0].error.message.starts_with(want) };
        assert!(good, "{code}\n  gives: {found:?}\n  wants: {want:?}");
    }
}

#[test]
fn accepts_the_examples() {
    let project = |root: &str, name: &str, main: String, tests| Project { root: root.into(), name: name.into(), main: Some(main), tests, ..Default::default() };
    for name in ["values", "data_types", "control_flow", "user_service", "crashes", "json_data", "errors", "anagram", "accounts"] {
        match check(&project("programs", name, format!("{name}.etn"), vec![])) {
            Ok(p) => assert_eq!(p.warnings, [], "{name}"),
            Err(e) => panic!("{name}: {e:?}"),
        }
    }
    let found = check(&project("programs/project", "hello", "src/main.etn".into(), vec!["tests/users_test.etn".into()]));
    assert_eq!(found.ok().unwrap().tests.len(), 1);
}

#[test]
fn supervises_servers_of_other_files() {
    let root = std::env::temp_dir().join(format!("eciton-children-{}", std::process::id()));
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/shop.etn"), "registry shops: Shop\npub actor Shop(n: Int) do\n on Total Int, do: n\nend\npub fn open() Int, do: 1\n").unwrap();
    for (child, want) in [("shop.Shop(1) as shops(\"a\")", ""), ("shop.Shop(\"x\")", "expects Int"), ("shop.open()", "`child` needs a call, like child Worker()"), ("shop.Shop", "`child` needs a call")] {
        std::fs::write(root.join("src/main.etn"), format!("import a.shop\nsupervisor App do\n restart one\n child {child}\nend\nfn main() do\n spawn App()\nend\n")).unwrap();
        let out = check(&Project { root: root.clone(), name: "a".into(), main: Some("src/main.etn".into()), ..Default::default() });
        let found = out.err().unwrap_or_default();
        assert!(if want.is_empty() { found.is_empty() } else { found.len() == 1 && found[0].error.message.contains(want) }, "{child}: {found:?}");
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn looks_after_assets() {
    let root = std::env::temp_dir().join(format!("eciton-assets-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for dir in ["app/src", "app/public/deep", "app/empty", "app/packages/hats/public", "outside"] { std::fs::create_dir_all(root.join(dir)).unwrap() }
    let put = |file: &str, data: &[u8]| std::fs::write(root.join(file), data).unwrap();
    put("app/public/a.txt", b"a");
    put("app/public/deep/b.bin", b"\xff");
    put("app/public/.hidden", b"x");
    put("app/empty/.keep", b"");
    put("outside/secret", b"x");
    let link = |to: &str, from: &str| std::os::unix::fs::symlink(root.join(to), root.join(from)).unwrap();
    link("outside/secret", "app/secret");
    link("app/public/a.txt", "app/same.txt");
    std::fs::create_dir(root.join("app/loop")).unwrap();
    link("app/loop", "app/loop/again");
    let found = |call: &str| {
        put("app/src/main.etn", format!("import assets\nimport io\nimport lists\nfn main() do\n  _ = [1] |> lists.first\n  io.print({call})\nend\n").as_bytes());
        let out = check(&Project { root: root.join("app"), name: "a".into(), main: Some("src/main.etn".into()), ..Default::default() });
        out.map(|p| p.assets.into_keys().collect::<Vec<_>>()).map_err(|all| all[0].error.message.clone())
    };
    // What is used is what a built program gets.
    assert_eq!(found("assets.folder(\"public\")").unwrap(), ["public/a.txt", "public/deep/b.bin"]);
    assert_eq!(found("assets.text(\"same.txt\"), assets.bytes(\"public/deep/b.bin\")").unwrap(), ["public/deep/b.bin", "same.txt"]);
    for (call, why) in [
        ("text(\"public/c.txt\")", "there is no public/c.txt"), ("text(\"public\")", "public is a folder. `assets.folder` takes all"), ("folder(\"public/a.txt\")", "public/a.txt is a file"),
        ("text(\"public/deep/b.bin\")", "is no text in UTF-8. `assets.bytes` takes any"), ("text(\"../outside/secret\")", "is no path for `assets`"), ("text(\"/etc/passwd\")", "is no path for `assets`"),
        ("folder(\".\")", "is no path for `assets`"), ("text(\"\")", "is no path for `assets`"), ("text(\"secret\")", "secret is a link that leads out of the project"), ("folder(\"loop\")", "loop/again is a link to a folder"),
        ("folder(\"empty\")", "there are no files in the folder empty"), ("text(\"a\" + \"b\")", "needs a path that is written out"),
    ] {
        let got = found(&format!("assets.{call}")).unwrap_err();
        assert!(got.contains(why), "{call}: {got}");
    }
    assert!(found("[\"public/a.txt\"] |> lists.map(assets.text)").unwrap_err().contains("needs a path that is written out"));
    // More than belongs into a program. The file has no blocks, so this takes no room.
    std::fs::File::create(root.join("app/public/large")).unwrap().set_len(65 << 20).unwrap();
    assert!(found("assets.folder(\"public\")").unwrap_err().contains("have more than 64 MB"));
    std::fs::remove_dir_all(root).unwrap();
}

/// What a package names inside does not get in the way of whoever uses it, nor of other packages.
#[test]
fn keeps_registries_apart() {
    let root = std::env::temp_dir().join(format!("eciton-registries-{}", std::process::id()));
    let put = |file: &str, code: &str| {
        let file = root.join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, code).unwrap();
    };
    let hats = "registry rooms: Hat\nactor Hat do\n on Size Int, do: 1\nend\nfn notes() Int, do: 1\npub fn all() Int do\n spawn Hat() as rooms(\"a\")\n notes() + call Size on rooms(\"a\")\nend\n";
    put("packages/hats/hats.etn", hats);
    put("packages/caps/caps.etn", hats);
    put("src/other.etn", "import io\npub fn tell(), do: io.print(call Name on rooms(\"b\"), notes(\"c\") == notes(\"d\"))\n");
    let start = "import a.other\nimport caps\nimport hats\nimport io\nregistry rooms: Room\nregistry notes: Room\nactor Room do\n on Name String, do: self.name\nend\nfn main() do\n spawn Room() as rooms(\"b\")\n other.tell()\n io.print(hats.all() + caps.all())\nend\n";
    let found = |code: &str| {
        put("src/main.etn", code);
        let out = check(&Project { root: root.clone(), name: "a".into(), main: Some("src/main.etn".into()), ..Default::default() });
        out.err().unwrap_or_default().into_iter().map(|p| format!("{}:{}: {}", p.file, p.error.loc.line, p.error.message)).collect::<Vec<_>>()
    };
    let none: [&str; 0] = [];
    assert_eq!(found(start), none);
    // Inside of one project it is still one name for all.
    put("src/other.etn", "pub fn tell(), do: None\nfn notes() Int, do: 1\npub fn count() Int, do: notes()\n");
    let out = found(start);
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(out, ["src/main.etn:6: `notes` is a registry, and also a function in src/other.etn:2. One of them needs another name"]);
}

#[test]
fn asks_for_imports() {
    let root = std::env::temp_dir().join(format!("eciton-imports-{}", std::process::id()));
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::create_dir_all(root.join("packages/hats")).unwrap();
    std::fs::write(root.join("src/users.etn"), "pub fn all() Int, do: 1\npub struct User do\n n: Int\nend\n").unwrap();
    std::fs::write(root.join("packages/hats/hats.etn"), "pub fn all() Int, do: 1\n").unwrap();
    let found = |code: &str| {
        std::fs::write(root.join("src/main.etn"), code).unwrap();
        let out = check(&Project { root: root.clone(), name: "a".into(), main: Some("src/main.etn".into()), ..Default::default() });
        out.err().unwrap_or_default().into_iter().map(|p| format!("{}: {}", p.error.loc.line, p.error.message)).collect::<Vec<_>>()
    };
    let none: [&str; 0] = [];
    assert_eq!(found("import io\nfn main() do\n io.print(Some(1), U8(1))\nend\n"), none);
    // Once for each module, where it is used first.
    assert_eq!(found("fn main() do\n helper()\n io.print(1)\n io.print(lists.sum([1]))\nend\nfn helper(), do: io.print(2)\n"),
        ["3: `io` is not imported here: add `import io`", "4: `lists` is not imported here: add `import lists`"]);
    assert_eq!(found("fn answer(r: Request) Int, do: 1\nfn main() do\n _ = answer\nend\n"), ["1: `Request` belongs to module `http`, which is not imported here: add `import http`"]);
    assert_eq!(found("fn main() do\n spawn HttpServer(0, _ -> panic(1))\nend\n"), ["2: `HttpServer` belongs to module `http`, which is not imported here: add `import http`"]);
    assert_eq!(found("fn main() do\n x = users.all() + hats.all()\n panic(x)\nend\n"), ["2: `users` is not imported here: add `import a.users`", "2: `hats` is not imported here: add `import hats`"]);
    // The own type wins, and nothing of the library is needed.
    assert_eq!(found("struct Request do\n n: Int\nend\nfn main() do\n panic(Request(n: 1).n)\nend\n"), none);
    std::fs::remove_dir_all(root).unwrap();
}

/// The work for this doubled with every parameter once.
#[test]
fn covers_many_values_at_once() {
    let row = |i: usize| (0..24).map(|n| if n == i % 24 || n == (i * 11 + 5) % 24 { "true" } else if n == (i * 7 + 3) % 24 { "false" } else { "_" }).collect::<Vec<_>>().join(", ");
    let params = (0..24).map(|n| format!("_{n}: Bool")).collect::<Vec<_>>().join(", ");
    let all = (0..24).map(|i| format!("fn f({}), do: {i}\n", row(i))).collect::<String>();
    let main = format!("fn main(), do: io.print(f({}))\n", ["true"; 24].join(", "));
    let last = format!("fn f({}), do: 24\n", ["_"; 24].join(", "));
    assert_eq!(mistakes_in("covers", &format!("fn f({params}) Int\n{all}{last}{main}")), []);
}

#[test]
fn hides_names_in_blocks() {
    let server = |body: &str| format!("actor Counter() do\n state count: Int = 0\n on Get() Int do\n {body}\n count\n end\nend\nfn main() do\n io.print(spawn Counter() !? Get())\nend\n");
    assert_eq!(mistakes_in("hides-loop", &server("for count in [1] do\n io.print(count)\n end")), []);
    assert_eq!(mistakes_in("hides-arm", &server("match Some(1) do\n Some(count) -> io.print(count)\n None -> io.print(0)\n end")), []);
    let found = mistakes_in("hides-state", &server("count = 1"));
    assert!(found.len() == 1 && found[0].error.message.starts_with("state is never reassigned"), "{found:?}");
}

#[test]
fn checks_annotations() {
    let main = "fn main() do\n u: Result[User, String] = json.read(\"\")\n io.print(u)\nend\n";
    let cases = [
        ("struct User do\n @json.Name(\"userName\")\n name: String\nend\n", ""),
        ("annotation Column(name: String, width: Int)\n@Column(\"users\", 1)\nstruct User do\n @Column(\"n\", -2) @json.Name(\"b\") name: String\nend\n", ""),
        ("type User =\n | @json.Name(\"a\") Admin\n | Guest(@json.Name(\"b\") n: Int)\n", ""),
        ("struct User do\n @json.Nmae(\"a\")\n name: String\nend\n", "module `json` has no annotation called `Nmae`"),
        ("struct User do\n @Name(\"a\")\n name: String\nend\n", "there is no annotation called `Name` here: write `@json.Name`"),
        ("struct User do\n @json.Name(5)\n name: String\nend\n", "`value` in `Name`"),
        ("struct User do\n @json.Name\n name: String\nend\n", "`Name` takes 1 argument, got 0"),
        ("struct User do\n @json.Name(strings.upper(\"a\"))\n name: String\nend\n", "`@Name` takes values that are written out here"),
        ("struct User do\n @json.Name(\"b\")\n a: Int\n b: Int\nend\n", "`a` and `b` have the same name for `json`: `b`"),
        ("type User =\n | Admin\n | Guest(@json.Name(\"type\") n: Int)\n", "`n` cannot be called `type`"),
        ("@json.Name(\"a\")\nfn f(), do: 1\nstruct User do\n n: Int\nend\n", "an annotation stands before a type, a variant or a field"),
        ("struct User do\n f: fn(Int) Int\nend\n", "fn(Int) Int, which is in User, cannot be read from data"),
        ("fn now() Int, do: 1\nstruct User do\n at: Int = now()\nend\n", "`at` in `User` has a default value that is worked out each time"),
    ];
    for (i, (code, want)) in cases.iter().enumerate() {
        let found = mistakes_in(&format!("notes-{i}"), &format!("{code}{main}"));
        let good = if want.is_empty() { found.is_empty() } else { found.len() == 1 && found[0].error.message.starts_with(want) };
        assert!(good, "{code}\n  gives: {found:?}\n  wants: {want:?}");
    }
    let found = mistakes("notes-open", "match json.read(\"1\") do\n Ok(_) -> io.print(1)\n Err(e) -> io.print(e)\n end");
    assert!(found.len() == 1 && found[0].error.message.starts_with("nothing says what to read here"), "{found:?}");
}

#[test]
fn checks_rows_of_csv() {
    let types = "newtype Cents = Int\ntype Kind =\n | Food\n | Drink\ntype Shape =\n | Dot\n | Round(r: Int)\nstruct Good do\n a: String\n b: Option[Cents]\n c: Kind = Food\n d: U8\nend\nstruct Box[A] do\n item: A\nend\nstruct Bad do\n @csv.Name(\"All tags\") tags: List[String]\nend\n";
    let read = |t: &str| format!("rows: Result[List[{t}], String] = csv.read(\"\")\n io.print(rows)");
    let cases = [
        (read("Good"), ""),
        (read("Box[Float]"), ""),
        ("io.print(csv.write([Box(item: 1)]))".into(), ""),
        (read("Bad"), "`tags` in Bad is a List[String], and a cell of CSV holds a single value"),
        (read("Box[Shape]"), "`item` in Box[Shape] is a Shape, and a cell of CSV holds a single value"),
        (read("Int"), "`Int` is no struct, so it has no fields"),
        ("io.print(csv.write([Box(item: Some([1]))]))".into(), "`item` in Box[Option[List[Int]]] is an Option[List[Int]], and a cell of CSV holds a single value"),
        ("io.print(csv.read(\"\") |> results.is_ok)".into(), "nothing says what to read here"),
    ];
    for (i, (code, want)) in cases.iter().enumerate() {
        let found = mistakes_in(&format!("csv-{i}"), &format!("{types}fn main() do\n {code}\nend\n"));
        let good = if want.is_empty() { found.is_empty() } else { found.len() == 1 && found[0].error.message.starts_with(want) };
        assert!(good, "{code}\n  gives: {found:?}\n  wants: {want:?}");
    }
}

#[test]
fn checks_fields_alone() {
    let start = "struct User do\n name: String\n age: Option[Int]\nend\nstruct Dog do\n name: String\nend\nstruct Box[A] do\n item: A\nend\ntype Form =\n | Dot\n | Round(r: Int)\nalias Person = User\nnewtype Id = Int\nTOP = Dog(name: \"a\")\n\
        AGE = User.age\nfn is[A, B](_: FieldOf[A, B], _: B) List[A], do: []\nfn any[A](x: A) A do\n io.print(CODE)\n x\nend\n";
    let cases = [
        ("io.print(is(User.name, \"a\") + is(Person.age, 1) + is(AGE, 2), TOP.name, is(Box.item, 1))", ""),
        ("io.print(User.age |> is(\"a\"))", "`_` in `is` expects Int, got String"),
        ("io.print(is(User.name, \"a\") + is(Dog.name, \"a\"))", "cannot apply `+` to List[User] and List[Dog]"),
        ("io.print(User.nmae)", "User has no field `nmae`"),
        ("io.print(Form.r)", "`Form` is no struct, so there is no field `Form.r`"),
        ("io.print(Id.r)", "`Id` is no struct, so there is no field `Id.r`"),
        ("io.print(Nobody.r)", "`Nobody` is not defined"),
        ("io.print(jobs.Taken.id)", "`Taken` is private to module `jobs`"),
        ("io.print(jobs.Nobody.id)", "module `jobs` has no `Nobody`"),
        ("io.print(is(reflection.Field.name, \"a\"))", ""),
    ];
    for (i, (code, want)) in cases.iter().enumerate() {
        let found = mistakes_in(&format!("alone-{i}"), &format!("{}fn main() do\n {code}\n _ = any(1)\nend\n", start.replace("CODE", "1")));
        let good = if want.is_empty() { found.is_empty() } else { found.len() == 1 && found[0].error.message.starts_with(want) };
        assert!(good, "{code}\n  gives: {found:?}\n  wants: {want:?}");
    }
    let found = mistakes_in("alone-any", &format!("{}fn main() do\n _ = any(1)\nend\n", start.replace("CODE", "A.name")));
    assert!(found.len() == 1 && found[0].error.message.starts_with("`A` can be any type, so nobody knows"), "{found:?}");
}

#[test]
fn checks_topics() {
    let start = "import io\nimport topics\nstruct Work do\n run: fn() Int\nend\nactor A do\n on Hi(), do: io.print(1)\nend\nfn main() do\n t: Topic[Int] = topics.topic(\"t\")\n io.print(t.name)\n ";
    let cases = [
        ("topics.publish(t, 1)\n topics.watch(t, n -> io.print(n + 1))", ""),
        ("w: Topic[(Address[A], List[String])] = topics.across_nodes(\"w\")\n topics.publish(w, (spawn A(), [\"a\"]))", ""),
        ("topics.publish(t, \"a\")", "`value` in `publish` expects Int, got String"),
        ("w: Topic[fn() Int] = topics.topic(\"w\")\n io.print(w.name)", "fn() Int cannot be in a topic"),
        ("w: Topic[List[Work]] = topics.across_nodes(\"w\")\n io.print(w.name)", "fn() Int cannot be in a topic"),
        ("w: Topic[Int] = topics.Topic(name: \"w\", is_across: true)\n io.print(w.name)", "nobody writes a Topic: it comes from `topics.topic`"),
    ];
    for (i, (code, want)) in cases.iter().enumerate() {
        let found = mistakes_in(&format!("topics-{i}"), &format!("{start}{code}\nend\n"));
        let good = if want.is_empty() { found.is_empty() } else { found.len() == 1 && found[0].error.message.starts_with(want) };
        assert!(good, "{code}\n  gives: {found:?}\n  wants: {want:?}");
    }
}

#[test]
fn checks_tables() {
    let start = "import io\nimport json\nimport lists\nimport tables\nprotocol Any do\n on Hi()\nend\nactor A do\n on Hi(), do: io.print(1)\nend\nfn main() do\n t: Table[Int, String] = tables.new()\n v = tables.view(t)\n a: Table[Int, Address[A]] = tables.new()\n io.print(v, a)\n ";
    let cases = [
        ("io.print(tables.get(v, 1), tables.get(t, 1), t |> tables.length)", ""),
        ("w: View[Int, String] = t\n io.print(w, [v] |> lists.map(x -> tables.length(x)))", ""),
        ("w: View[Int, Address[Any]] = a\n io.print(w)", ""),
        ("w: Table[Int, Address[Any]] = a\n io.print(w)", "`w` expects Table[Int, Address[Any]], got Table[Int, Address[A]]"),
        ("tables.put(v, 1, \"a\")", "`table` in `put` expects Table[_, _], got View[Int, String]"),
        ("tables.put(t, 1, 2)", "`value` in `put` expects String, got Int"),
        ("io.print(tables.add(t, 1, \"a\"))", "`add` needs a type that can be calculated with, and String cannot"),
        ("w: Table[Int, Int] = tables.Table()\n io.print(w)", "nobody writes a Table: it comes from `tables.new`"),
        ("w: View[Int, Int] = tables.View()\n io.print(w)", "nobody writes a View: it comes from `tables.view`"),
        ("io.print(json.write(t))", "Table[Int, String] cannot be written as data"),
    ];
    for (i, (code, want)) in cases.iter().enumerate() {
        let found = mistakes_in(&format!("tables-{i}"), &format!("{start}{code}\nend\n"));
        let good = if want.is_empty() { found.is_empty() } else { found.len() == 1 && found[0].error.message.starts_with(want) };
        assert!(good, "{code}\n  gives: {found:?}\n  wants: {want:?}");
    }
}

#[test]
fn makes_shapes_in_order() {
    let start = "type Shape =\n | Rect(w: Int, h: Int = 1)\n | Dot\nstruct One do\n x: Int\nend\n";
    let cases = [
        ("io.print(Rect(3, 4), Rect(3), Rect(h: 1, w: 2), [1] |> lists.map(w -> Rect(w)), 3 |> Rect(4))", ""),
        ("match Rect(1, 2) do\n Rect(0, _) -> io.print(1)\n Rect(w, h) -> io.print(w, h)\n Dot -> io.print(0)\n end", ""),
        ("match Rect(1, 2) do\n Rect(0, h) -> io.print(h)\n Dot -> io.print(0)\n end", "match is not exhaustive"),
        ("match Rect(1, 2) do\n Rect(_) -> io.print(1)\n Dot -> io.print(0)\n end", "`Rect` has 2 fields, got 1"),
        ("io.print(Rect())", "the fields of `Rect` are given by name"),
        ("io.print(Rect(1, 2, 3))", "`Rect` takes 2 arguments, got 3"),
        ("io.print(Rect(1, h: 2))", "the fields of `Rect` are given by name"),
        ("io.print(One(1))", "the fields of `One` are given by name, like `One(x: ...)`"),
        ("One(x) = One(x: 1)\n io.print(1)", "`One` is destructured by name"),
    ];
    for (i, (code, want)) in cases.iter().enumerate() {
        let found = mistakes_in(&format!("order-{i}"), &format!("{start}fn main() do\n {code}\nend\n"));
        let good = if want.is_empty() { found.is_empty() } else { found.iter().any(|f| f.error.message.starts_with(want)) };
        assert!(good, "{code}\n  gives: {found:?}\n  wants: {want:?}");
    }
}

#[test]
fn looks_at_types() {
    let cases = [
        ("io.print(reflection.name(A), reflection.note(A, json.Name))", ""),
        ("io.print(reflection.fields(B))", "`B` has several variants"),
        ("io.print(reflection.fields(Int))", "`Int` is no struct"),
        ("io.print(reflection.fields(Nope))", "there is no type called `Nope`"),
        ("io.print(reflection.name(3))", "`of` in `name` expects Type[_], got Int"),
        ("io.print(reflection.note(A, Nope))", "there is no annotation called `Nope` here"),
        ("io.print(reflection.note(3, json.Name))", "`note` looks at a type, or at a `Field` or `Variant`"),
        ("io.print(Shape.area(1))\n\ntrait Shape do\n fn area(x: Self) Int\nend\nimpl Shape for Int do\n fn area(x), do: x\nend", ""),
        ("io.print(args.read(B))", "`B` has several variants"),
        ("io.print(args.read(C))", "Address, which is in C, cannot be read from data"),
    ];
    for (i, (code, want)) in cases.iter().enumerate() {
        let found = mistakes_in(&format!("types-{i}"), &format!("struct A do\n x: Int\nend\ntype B = Dot | Line(x: Int)\nstruct C do\n x: Address\nend\nfn main(), do: {code}\n"));
        let good = if want.is_empty() { found.is_empty() } else { found.len() == 1 && found[0].error.message.starts_with(want) };
        assert!(good, "{code}\n  gives: {found:?}\n  wants: {want:?}");
    }
}

#[test]
fn puts_rules_where_they_fit() {
    let cases = [
        ("@validations.Min(Fixed(1))\n x: Int", ""),
        ("@validations.Max(Config(\"a\"))\n x: Option[List[Bool]]", ""),
        ("@validations.Email\n x: Id", ""),
        ("@validations.Url\n x: Int", "the rule `Url` looks at strings, not at Int"),
        ("@validations.Email\n x: List[String]", "the rule `Email` looks at strings, not at List[String]"),
        ("@validations.Min(Fixed(1))\n x: Bool", "the rule `Min` looks at numbers, strings, bytes, lists and maps, not at Bool"),
        ("@validations.Min(1)\n x: Int", "`limit` in `Min` expects Limit, got Int"),
        ("@validations.Min(Fixed(\"a\"))\n x: Int", "`value` in `Fixed` expects Int, got String"),
        ("@validations.Pattern(r\"\\d+\", \"is no number\")\n x: Option[Id]", ""),
        ("@validations.Pattern(\"a\", \"b\")\n x: Int", "the rule `Pattern` looks at strings, not at Int"),
        ("@validations.Pattern(\"(a\", \"b\")\n x: Id", "`(a` is no pattern, at character 1: this group has no `)`"),
        ("x: Int\nend\n@validations.Email\nstruct B do\n y: Int", "the rule `Email` stands before a field or a newtype"),
    ];
    for (i, (code, want)) in cases.iter().enumerate() {
        let found = mistakes_in(&format!("rules-{i}"), &format!("newtype Id = String\nstruct A do\n {code}\nend\nfn main(), do: io.print(1)\n"));
        let good = if want.is_empty() { found.is_empty() } else { found.len() == 1 && found[0].error.message.starts_with(want) };
        assert!(good, "{code}\n  gives: {found:?}\n  wants: {want:?}");
    }
    // Those of the program itself, between the fields of a struct or for one value.
    let cases = [
        ("At(\"to\", trip.from <= trip.to, \"no\"), At(\"stops[#{trip.to}].x\", true, \"no\"), At(\"\", true, \"no\"), Holds(true, \"no\")", ""),
        ("At(\"till\", true, \"no\")", "`till` is no field of Trip. It has `from`, `to`, `stops`"),
        ("At(\"till[#{trip.to}]\", true, \"no\")", "`till` is no field of Trip"),
        ("Holds(trip.from + 1, \"no\")", "`is_true` in `Holds` expects Bool, got Int"),
        ("Holds(trip.from == \"a\", \"no\")", "Int and String are never equal"),
    ];
    for (i, (code, want)) in cases.iter().enumerate() {
        let found = mistakes_in(&format!("rules-own-{i}"), &format!("struct Trip do\n from: Int\n to: Int\n stops: List[Int]\nend\nimpl Rules for Trip do\n fn of(trip), do: [{code}]\nend\nfn main(), do: io.print(1)\n"));
        let good = if want.is_empty() { found.is_empty() } else { found.len() == 1 && found[0].error.message.starts_with(want) };
        assert!(good, "{code}\n  gives: {found:?}\n  wants: {want:?}");
    }
    let found = mistakes_in("rules-newtype", "newtype Id = Int\nimpl Rules for Id do\n fn of(Id(n)), do: [At(\"id\", n > 0, \"no\")]\nend\nfn main(), do: io.print(1)\n");
    assert!(found.len() == 1 && found[0].error.message.starts_with("Id has no fields, so nothing can stand at `id`"), "{found:?}");
    let found = mistakes_in("rules-constant", "FIRST = results.is_ok(validations.check(Id(1)))\nLEAST = 5\nnewtype Id = Int\nimpl Rules for Id do\n fn of(Id(n)), do: [Holds(n > LEAST, \"no\")]\nend\nfn main(), do: io.print(FIRST)\n");
    assert!(found.len() == 1 && found[0].error.message.starts_with("this needs `LEAST`, which gets its value later (used in `of`)"), "{found:?}");
    let found = mistakes("rules-read", "x = validations.json(\"\")\n io.print(x)");
    assert!(found.len() == 1 && found[0].error.message.starts_with("nothing says what to read here"), "{found:?}");
    let found = mistakes("rules-address", "x: Result[Address, List[Problem]] = validations.json(\"\")\n io.print(x)");
    assert!(found.len() == 1 && found[0].error.message.starts_with("Address cannot be read from data"), "{found:?}");
}

#[test]
fn knows_what_goes_over_to_c() {
    let cases = [
        ("type T\n pub type U\n fn f(a: Option[T], b: InOut[Option[U]], c: Out[B], d: Id, e: InOut[Bytes], f: Out[F32]) Option[String] as \"F\"", "", ""),
        ("fn f(x: List[Int])", "List[Int] does not go over to C. What does is an integer", ""),
        ("fn f() (Int, Int)", "(Int, Int) does not go over to C", ""),
        ("fn f(x: Option[Int])", "Int is never NULL for C, so it cannot be missing", ""),
        ("fn f(x: Out[Option[Bytes]])", "Bytes is never NULL for C", ""),
        ("fn f(x: Out[String])", "a string that C hands out this way has to be given back to C", ""),
        ("type T\n fn f(x: Out[T])", "C may leave NULL there, above all if something went wrong: write `Option[T]` in it", ""),
        ("fn f(x: Void)", "Void is only what a function gives that gives nothing", ""),
        ("fn f() Out[Int]", "there is no type called `Out`", ""),
        ("fn f[A](x: A)", "`f` is a function of C, which knows no open types", ""),
        ("fn f(x)", "`x` in `f` needs a type", ""),
        ("fn f(x: Int, x: Int)", "two parameters are called `x`", ""),
        ("fn f(x: Int, ...)", "`...` stands for any number of values", ""),
        ("fn printf(x: String) I32", "`printf` takes any number of values at its end", ""),
        ("fn f(x: String) I32 as \"printf\"", "`printf` takes any number of values at its end", ""),
        ("fn f() as g", "the name that a function has in C is a string", ""),
        ("fn f() do\n end", "a function of C has its body in the library", ""),
        ("pub fn f()", "the functions of a C library stay in this file", ""),
        ("fn f()\n fn f()", "`f` is defined twice", ""),
        ("type T = A | B\n fn f()", "only C knows what is in this type", ""),
        ("type T", "nothing of `libx.so` is used here", ""),
        ("x = 1", "a C library has `fn` and `type`, found", ""),
        ("type T\n fn f() T", "`T` is not defined", "fn g() T, do: T(1)"),
        ("type T\n fn f() T", "cannot compare T with T", "fn g(a: T, b: T) Bool, do: a < b"),
        ("type T\n fn f() T", "cannot apply `+` to T and Int", "fn g(a: T) T, do: a + 1"),
        ("type T\n fn f() T", "T, which is in List[T], cannot be written as data", "fn g() String, do: json.write([f()])"),
        ("type T\n type U\n fn f(x: T)", "`x` in `f` expects T, got U", "fn g(x: U), do: f(x)"),
        ("fn f(a: Out[Bytes], b: Out[Int], c: Int)", "", "fn g() (Bytes, Int), do: f(1, 2)"),
        ("fn f(a: Out[Bytes], b: Out[Int], c: Int)", "`f` takes 2 arguments, got 3", "fn g() (Bytes, Int), do: f(1, 2, 3)"),
        ("fn f() F32", "there is no type called `F32`", "fn g() F32, do: f()"),
    ];
    let look = |i: usize, start: &str, of_c: &str, more: &str| mistakes_in(&format!("c-{i}"), &format!("alias B = Bytes\nnewtype Id = I32\n{start} do\n {of_c}\nend\n{more}\nfn main() do\nend\n"));
    for (i, (of_c, want, more)) in cases.iter().enumerate() {
        let found = look(i, "extern \"libx.so\"", of_c, more);
        let good = if want.is_empty() { found.is_empty() } else { found.len() == 1 && found[0].error.message.starts_with(want) };
        assert!(good, "{of_c} {more}\n  gives: {found:?}\n  wants: {want:?}");
    }
    let starts = [
        ("extern \"/opt/libx.so\" on one thread", ""), ("extern \"libx.so\" on other threads", ""), ("extern \"lib/x.so\"", ""), ("extern \"../x.so\"", "`../x.so` is no name of a C library"), ("extern \"lib//x.so\"", "`lib//x.so` is no name of a C library"), ("extern \"\"", "`` is no name of a C library"),
        ("extern \"libx.so\" on two threads", "expected which threads call it (one, other)"), ("extern \"libx.so\" on one threads", "expected `thread`"), ("pub extern \"libx.so\"", "the functions of a C library stay in this file"),
    ];
    for (i, (start, want)) in starts.iter().enumerate() {
        let found = look(100 + i, start, "fn f()", "");
        assert!(if want.is_empty() { found.is_empty() } else { found.len() == 1 && found[0].error.message.starts_with(want) }, "{start}: {found:?}");
    }
    assert!(mistakes_in("c-old", "extern fn f(x: Int)\nfn main() do\nend\n")[0].error.message.starts_with("a function of C stands with its library"));
}

#[test]
fn values_only_stand_in_a_page_where_they_are_text() {
    let cases = [
        ("<p>#{text} #{1}</p><a title='#{text}' href='/a/#{text}'>#{page}#{[page]}#{Some(page)}</a><!--#{text}--><title>#{text}</title>", ""),
        ("<input checked='#{true}' value='#{Some(text)}'><p style='width: #{1}px' data-a='#{text}' aria-hidden='#{false}'>", ""),
        ("<script src='/assets/#{text}.js'></script><script src='https://a.b/#{text}'></script><img src='data:image/png;base64,#{text}'>", ""),
        ("<style>a > b { }</style><script>if (a < b) { x = '<p' }</script>", ""),
        ("<script>x = '#{text}'</script>", "a value cannot stand in a `<script>`"), ("<SCRIPT type='a'>#{page}</script>", "a value cannot stand in a `<script>`"),
        ("<style>#{text}</style>", "a value cannot stand in a `<style>`"),
        ("<#{text}>", "the name of a tag has to be written out"), ("<h#{1}>", "the name of a tag has to be written out"), ("</#{text}>", "no value can stand in here"),
        ("<p #{text}>", "attributes have to be written out"), ("<p a#{text}='b'>", "attributes have to be written out"), ("<p a='b'#{text}>", "attributes have to be written out"),
        ("<p id=#{text}>", "this value needs quotes around it, as it could have a space in it: `id="), ("<p id=a#{text}>", "this value needs quotes"), ("<p id = #{text}>", "this value needs quotes"),
        ("<p onclick='f(#{1})'>", "`onclick` is a script"), ("<p OnClick='#{text}'>", "`onclick` is a script"), ("<iframe srcdoc='#{text}'></iframe>", "`srcdoc` is a page of its own"),
        ("<p style='#{text}'>", "only numbers can stand in `style`"), ("<p id='#{page}'>", "`Html` cannot stand in an attribute"), ("<p id='#{[page]}'>", "`Html` cannot stand in an attribute"),
        ("<p id='a#{Some(text)}'>", "only a whole attribute can be missing"), ("<title>#{page}</title>", "in `<title>` there are no other elements"),
        ("#{Some(text)}", "say what stands in the page for `None`"), ("#{[text]}", "a page would show this like `[1, 2]`. Make List[String] a string"), ("#{{text: 1}}", "Map[String, Int] is no text for a page"),
        ("#{Id(1)}", "a page would show this like `Id(...)`"),
        ("<a href='javascript:#{text}'>", "a value cannot stand in an address with `javascript:`"), ("<iframe src=' data:text/html,#{text}'></iframe>", "a value cannot stand in an address with `data:`"),
        ("<script src='#{text}'></script>", "whoever chooses this address can run a script"), ("<script src='/#{text}'></script>", "whoever chooses this address"), ("<base href='https://#{text}/'>", "whoever chooses this address"),
        ("<p", "this HTML ends inside of a tag"), ("<p id='a>", "this HTML ends inside of `id`, so a `'` is missing"), ("a <", "this HTML ends with a `<`"), ("<!-- a", "this HTML ends inside of a comment"),
        ("<title>a", "this HTML ends inside of `<title>`, so `</title>` is missing"), ("<script>'</scripts>'", "this HTML ends inside of `<script>`"),
        ("#{nobody}", "`nobody`"),
    ];
    for (i, (code, want)) in cases.iter().enumerate() {
        let found = mistakes_in(&format!("html-{i}"), &format!("import html\nnewtype Id = Int\nfn f(text: String, page: Html) Html, do: html\"{code}\"\nfn main(), do: io.print(f(\"\", html\"\"), Id(1))\n"));
        let good = if want.is_empty() { found.is_empty() } else { found.len() == 1 && found[0].error.message.contains(want) };
        assert!(good, "{code}\n  gives: {found:?}\n  wants: {want:?}");
    }
    let found = mistakes_in("html-text", "import http\nfn main(), do: io.print(http.html(\"<b>\").status)\n");
    assert!(found.len() == 1 && found[0].error.message == "`page` in `html` expects Html, got String. Write a page as `html\"...\"`", "{found:?}");
}

#[test]
fn examples_of_a_description_can_be_read() {
    let look = |i: usize, code: &str| mistakes_in(&format!("openapi-{i}"), &format!("import openapi\nstruct A do\n f: fn(Int) Int\nend\nfn main(), do: io.print({code}.means)\n"));
    for (i, ok) in ["openapi.gives_json(200, \"a\", 7)", "openapi.gives_json(200, \"a\", [Some(1.5)])", "openapi.in_path(\"a\", \"b\", \"c\")"].iter().enumerate() {
        let found = look(i, ok);
        assert!(found.is_empty(), "{ok}: {found:?}");
    }
    let found = look(9, "openapi.gives_json(200, \"a\", A(f: n -> n))");
    assert!(found.len() == 1 && found[0].error.message == "fn(Int) Int, which is in A, cannot be read from data", "{found:?}");
}

thread_local!(pub static USED: std::cell::RefCell<std::collections::BTreeSet<(Str, Str)>> = Default::default());

/// Programs only look into the modules that they can come to, so somebody has to look into all of them.
#[test]
fn the_whole_library_is_right() {
    let imports: String = builtins::LIBRARY.iter().map(|(name, _)| format!("import {name}  # --ignore\n")).collect();
    let open = HashMap::from([("main.etn".to_string(), format!("{imports}\nfn main() do\nend\n"))]);
    let look = look(&Project { root: "/dev/null/eciton".into(), main: Some("main.etn".into()), open, ..Project::default() });
    let wrong: Vec<_> = look.errors.iter().filter(|p| p.file != "main.etn").map(|p| format!("{}:{}: {}", p.file, p.error.loc.line, p.error.message)).collect();
    assert_eq!(wrong, Vec::<String>::new());
    let near = module::within_reach(&look.modules);
    assert!(builtins::LIBRARY.iter().all(|(name, _)| near.iter().any(|m| m.is_library && m.name == *name)));

    // Every module that another one really uses is seen by the quick look at its words.
    let library: Vec<_> = look.modules.iter().copied().filter(|m| m.is_library && m.file.is_empty()).collect();
    let homes = module::homes(&library);
    let used = USED.take();
    assert!(used.len() > 100, "{used:?}");
    for (name, other) in used {
        let Some(m) = library.iter().find(|m| m.name == name) else { continue };
        assert!(module::mentioned(*m, &library, &homes).iter().any(|m| m.name == other), "{name} uses {other}");
    }
}

/// Only the bodies of functions may be missing in a module that a program does not come to.
#[test]
fn leaves_out_nothing_but_bodies() {
    for (name, code) in builtins::LIBRARY {
        let short = syntax::keep(module::without_bodies(code));
        assert_eq!(short.lines().count(), code.lines().count(), "{name}");
        let (short, whole) = (syntax::parse(short).unwrap(), syntax::parse(code).unwrap());
        let seen = |p: &syntax::Program| -> Vec<String> {
            p.body.iter().map(|n| match &n.kind {
                syntax::Kind::Fn(f) => format!("{:?} {} {} {}", n.loc, f.name, f.params.len(), f.ret.is_some()),
                _ => format!("{:?}", n.loc),
            }).collect()
        };
        assert_eq!(seen(&short), seen(&whole), "{name}");
    }
}

#[test]
fn wants_every_value_used() {
    let cases = [
        ("lists.append([1], 2)", true), ("[1] |> lists.append(2)", true), ("1 == 2", true), ("\"a\"", true), ("strings.upper(\"a\")", true), ("Some(1)", true), ("[1, 2]", true),
        ("lists.map([1], n -> n + 1)", true), ("if true do\n 1 + 1\n end", true), ("match 1 do\n 1 -> 2\n _ -> None\n end", true),
        // These do something, or can.
        ("_ = lists.append([1], 2)", false), ("lists.map([1], n -> io.print(n))", false), ("results.unwrap(json.parse(\"1\"))", false), ("other()", false), ("lists.append([1], other())", false),
        ("true and other() == 1", true), ("match 1 do\n 1 -> io.print(1)\n _ -> None\n end", false), ("io.inspect(1)", false), ("tasks.async(() -> 1)", false), ("io.print(1)", false),
    ];
    for (i, (code, is_lost)) in cases.iter().enumerate() {
        let (errors, _) = looked_at(&format!("lost-{i}"), &format!("fn other() Int do\n io.print(0)\n 1\nend\nfn main() do\n {code}\n io.print(other())\nend\n"), false);
        let good = if *is_lost { errors.len() == 1 && errors[0].error.message.starts_with("nobody uses this value") } else { errors.is_empty() };
        assert!(good, "{code}: {errors:?}");
    }
}

#[test]
fn warns_about_what_is_lost() {
    let cases = [
        ("x: Float = 1 / 2\n io.print(x)", "Write `1.0 / ...` to keep it"), ("n = 1\n x: Float = n / 2\n io.print(x)", "Write `math.to_float(...) / ...` to keep it"),
        ("x: Decimal = 1 / 2\n io.print(x)", "Write `Decimal(...) / ...` to keep it"), ("io.print(0.5 + 1 / 2)", "becomes a Float"), ("x: List[Float] = [1 / 2]\n io.print(x)", "becomes a Float"),
        ("io.print(\"%d of %5.2f\", 1)", "`%` stands for nothing"), ("x: Float = 1.0 / 2\n io.print(x, 7 / 2)", ""), ("io.print(\"100% sure\", 1)", ""), ("io.print(\"%d\")", ""), ("io.print(\"5 %\", 1)", ""),
    ];
    for (i, (code, want)) in cases.iter().enumerate() {
        let (errors, warnings) = looked_at(&format!("warns-{i}"), &format!("fn main() do\n {code}\nend\n"), false);
        let good = if want.is_empty() { warnings.is_empty() } else { warnings.len() == 1 && warnings[0].error.message.contains(want) };
        assert!(errors.is_empty() && good, "{code}: {errors:?} {warnings:?}");
    }
}

/// A program with texts, as an editor could have it.
fn with_texts(files: &[(&str, &str)], line: &str) -> Vec<String> {
    let code = format!("import io\nimport locales\nimport texts\n\nfn main() do\n  l = locales.Locale(tag: \"id-ID\")\n  io.print({line})\nend\n");
    let open = files.iter().map(|(name, text)| (name.to_string(), text.to_string())).chain([("main.etn".to_string(), code)]).collect();
    let look = look(&Project { root: "/dev/null/eciton".into(), name: "a".into(), main: Some("main.etn".into()), open, ..Project::default() });
    look.errors.iter().map(|p| format!("{}:{}: {}", p.file, p.error.loc.line, p.error.message)).collect()
}

#[test]
fn defaults_use_constants() {
    let good = "struct S do\n a: Int = A\n b: Int = half(A)\nend\nA = half(8)\nONE = S()\nfn half(n: Int) Int, do: n / 2\nfn main(), do: io.print(ONE, S())\n";
    assert!(mistakes_in("defaults-good", good).is_empty(), "{:?}", mistakes_in("defaults-good", good));
    // Also through a function, and through another struct.
    for (i, (default, by)) in [("A", "S"), ("later()", "later"), ("T().n", "T")].iter().enumerate() {
        let code = format!("struct S do\n a: Int = {default}\nend\nstruct T do\n n: Int = A\nend\nONE = S()\nA = half(8)\nfn later() Int, do: A\nfn half(n: Int) Int, do: n / 2\nfn main(), do: io.print(ONE, T(), later())\n");
        let found = mistakes_in(&format!("defaults-early-{i}"), &code);
        assert!(found.len() == 1 && found[0].error.message == format!("this needs `A`, which gets its value later (used in `{by}`)"), "{found:?}");
    }
    // What a field is given needs no default.
    let given = "struct S do\n a: Int = A\nend\nONE = S(a: 1)\nA = 2\nfn main(), do: io.print(ONE, S())\n";
    assert!(mistakes_in("defaults-given", given).is_empty());
    let read = "struct S do\n a: Int = A\nend\nA = 2\nONE: Result[S, String] = json.read(\"{}\")\nfn main(), do: io.print(ONE)\n";
    let found = mistakes_in("defaults-read", read);
    assert!(found.len() == 1 && found[0].error.message.contains("has a default value that is worked out each time"), "{found:?}");
}

#[test]
fn says_what_was_meant() {
    for (i, (code, want)) in [
        ("x = 0\n while x < 3 do\n  io.print(x)\n end", "this loop never ends once it began: `x` keeps its value"),
        ("io.print(strings.join([\"a\"], \",\"))", "There is `lists.join`"),
        ("io.print(files.read_text(\"a\"))", "Did you mean `files.read`?"),
        ("lists = [1]\n io.print(lists.length(lists))", "`lists` is a value here and hides the module `lists`"),
        ("io.print(strings.upper(files.read(\"a\")))", "got Result[String, String]. It may be an error"),
        ("io.print(User(name: \"a\").title)", "User has no field `title`. It has `name`"),
        ("io.print(Some(1) == 1)", "never equal"),
    ].into_iter().enumerate() {
        let found = mistakes_in(&format!("meant-{i}"), &format!("struct User do\n name: String\nend\nfn main() do\n {code}\nend\n"));
        assert!(found.len() == 1 && found[0].error.message.contains(want), "{code}: {found:?}");
    }
    for (i, code) in ["while true do\n  io.print(1)\n end", "x = 0\n while x < 3 do\n  if system.cores() > 2 do break end\n end"].into_iter().enumerate() {
        assert_eq!(mistakes_in(&format!("loops-{i}"), &format!("fn main() do\n {code}\nend\n")), []);
    }
}

#[test]
fn finds_mistakes_in_texts() {
    let en = "# Hello\nhello: \"Hello, {name}!\"\ncart:\n  one: \"{count} thing\"\n  other: \"{count} things\"\n";
    let id = "cart: \"{count} barang\"\nhello: \"Halo, {name}!\"\n";
    let both = "texts.hello(l, name: \"Ana\"), texts.cart(l, count: 2), texts.offered()";
    let none: &[&str] = &[];
    assert_eq!(with_texts(&[("locales/en.yaml", en), ("locales/id.yaml", id)], both), none);
    assert_eq!(with_texts(&[("locales/id-ID.yaml", id)], "l |> texts.hello(name: \"Ana\"), texts.cart(l, count: 1)"), none);
    // How they are used.
    for (line, why) in [
        ("texts.helo(l, name: \"a\")", "main.etn:7: module `texts` has no `helo`. Did you mean `texts.hello`?"),
        ("texts.helo(l)", "main.etn:7: module `texts` has no `helo`. Did you mean `texts.hello`?"),
        ("texts.hello(l)", "main.etn:7: `hello` is missing `name: ...`"),
        ("texts.hello(name: \"a\")", "main.etn:7: `hello` is missing `locale: ...`"),
        ("texts.hello(l, \"a\")", "main.etn:7: the values in a text are given by name: `texts.hello(locale, name: ...)`"),
        ("texts.hello(l, name: \"a\", nam: \"b\")", "main.etn:7: the text `hello` has no `{nam}`, only `name`"),
        ("texts.hello(l, name: \"a\", name: \"b\")", "main.etn:7: `name` is given twice"),
        ("texts.hello(l, name: 1)", "main.etn:7: `name` in `hello` expects String, got Int"),
        ("texts.cart(l, count: \"1\")", "main.etn:7: `count` in `cart` expects Int, got String"),
        ("texts.which(l)", "main.etn:7: `which` is private to module `texts`"),
    ] { assert_eq!(with_texts(&[("locales/en.yaml", en), ("locales/id.yaml", id)], line), [why], "{line}") }
    // And how they are written.
    for (name, text, why) in [
        ("id.yaml", "hello: \"Halo, {name}!\"", "locales/id.yaml:1: this has no `cart`, and locales/en.yaml does"),
        ("id.yaml", "cart: a\nhello: \"{name}\"\nmore: a", "locales/id.yaml:3: locales/en.yaml has no `more`"),
        ("id.yaml", "cart: a\nhello: Halo", "locales/id.yaml:2: `hello` has no `{name}` here, and it does in locales/en.yaml"),
        ("id.yaml", "cart: a\nhello: \"{name} {nama}\"", "locales/id.yaml:2: `hello` has a `{nama}` here, and not in locales/en.yaml"),
        ("id.yaml", "cart: a\nhello: \"{name\"", "locales/id.yaml:2: `hello`: a `{` that belongs to the text is written twice, as `{{`"),
        ("id.yaml", "cart: a\nhello: 5", "locales/id.yaml:2: `hello` is no text: put it into quotes"),
        ("id.yaml", "cart: a\nhello:", "locales/id.yaml:2: `hello` has no text. One that is empty on purpose is `\"\"`"),
        ("id.yaml", "hello: a\ncart:\n  one: a", "locales/id.yaml:2: `cart` needs the form `other`, for every number that has none of its own"),
        ("id.yaml", "hello: a\ncart:\n  title: a", "locales/id.yaml:2: `cart` has the forms `zero`, `one` and `other`, and no `title`. Texts are not in groups: `cart_title` can be one"),
        ("id.yaml", "Hello: a", "locales/id.yaml:1: `Hello` cannot be the name of a text, as it becomes a function: write it like `order_sent`"),
        ("id.yaml", "end: a", "locales/id.yaml:1: `end` cannot be the name of a text, as it becomes a function: write it like `order_sent`"),
        ("id.yaml", "offered: a", "locales/id.yaml:1: the module `texts` needs the name `offered` for itself"),
        ("id.yaml", "hello: \"{locale}\"", "locales/id.yaml:1: `{locale}` in `hello` needs another name, as the function has a `locale` already"),
        ("fil.yaml", "cart: a\nhello: \"{name}\"", "locales/fil.yaml:1: `cart` depends on `{count}`, and fil-PH has another form for one thing: write `one` and `other`, or give a number that only stands there another name"),
        ("id.yml", "", "locales/id.yml:1: the texts of a language are in a file that ends with .yaml: call this one id.yaml"),
        ("en-US.yaml", "", "locales/en.yaml:1: locales/en-US.yaml is for en-US as well"),
    ] { assert_eq!(with_texts(&[("locales/en.yaml", en), (&format!("locales/{name}"), text)], both), [why], "{text}") }
    let wrong = with_texts(&[("locales/fr.yaml", "")], both).remove(0);
    assert!(wrong.starts_with("locales/fr.yaml:1: there is no locale `fr`"), "{wrong}");
    assert!(with_texts(&[("locales/en.yaml", "a: \"b\nc")], both)[0].starts_with("locales/en.yaml:"));
    assert_eq!(with_texts(&[], both), ["main.etn:3: cannot find `texts`. Looked for packages/texts/texts.etn. Texts in several languages are in the folder `locales`, with a file for each, like locales/en.yaml"]);
}

#[test]
fn every_language_can_have_texts() {
    let names = ["en-US", "en-GB", "en-SG", "en-PH", "id", "ms", "ms-BN", "fil", "th", "vi", "km", "lo", "my", "pt"];
    let files: Vec<_> = names.iter().map(|n| (format!("locales/{n}.yaml"), "a:\n  zero: none\n  one: \"{count} {b}\"\n  other: \"{count} {b}\"\n")).collect();
    let files: Vec<_> = files.iter().map(|(name, text)| (name.as_str(), *text)).collect();
    assert!(with_texts(&files, "texts.a(l, count: 1, b: \"x\")").is_empty());
}
