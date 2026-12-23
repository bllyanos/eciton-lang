//! From the tree of the swarm parser to machine code, for a part of the language:
//! Int, Bool, String and addresses; functions, if, match, for and while; servers
//! and supervisors.

use crate::runtime::{self, Server, World};
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{types::I64, AbiParam, Block, BlockArg, FuncRef, InstBuilder, MemFlagsData, Signature, StackSlotData, StackSlotKind, TrapCode, Value};
use cranelift_codegen::isa::CallConv;
use cranelift_codegen::settings::{self, Configurable};
use cranelift_codegen::Context;
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{FuncId, Linkage, Module};
use serde_json::Value as Json;
use std::collections::HashMap;

type Result<T> = std::result::Result<T, String>;

// Offsets in runtime::Ctx.
const STACK_LIMIT: i32 = 0;
const FUEL: i32 = 8;
const STATE: i32 = 16;
const NEXT: i32 = 24;

#[derive(Clone, PartialEq, Debug)]
enum Ty {
    Int,
    Bool,
    Text,
    Unit,
    Address(String), // of a server
}

impl Ty {
    fn kind(&self) -> i64 {
        match self {
            Ty::Int | Ty::Unit => 0,
            Ty::Bool => 1,
            Ty::Text => 2,
            Ty::Address(_) => 3,
        }
    }
}

fn ty(ann: &Json) -> Result<Ty> {
    match ann["name"].as_str() {
        None => Ok(Ty::Unit),
        Some("Int") => Ok(Ty::Int),
        Some("Bool") => Ok(Ty::Bool),
        Some("String") => Ok(Ty::Text),
        Some("Address") => Ok(Ty::Address(str_of(&ann["args"][0]["name"]))),
        Some(other) => Err(format!("this experiment does not know the type {other}")),
    }
}

fn str_of(j: &Json) -> String {
    j.as_str().unwrap_or_default().to_string()
}

fn items(j: &Json) -> &[Json] {
    j.as_array().map_or(&[], |a| a)
}

fn at<T>(node: &Json, message: impl std::fmt::Display) -> Result<T> {
    Err(format!("{}: {message}", node["loc"].as_str().unwrap_or("?")))
}

fn params(node: &Json) -> Result<Vec<(String, Ty)>> {
    items(&node["params"]).iter().map(|p| Ok((str_of(&p["name"]), ty(&p["ann"])?))).collect()
}

struct Function {
    id: FuncId,
    params: Vec<Ty>,
    ret: Ty,
}

struct Handler {
    name: String,
    call: bool,
    params: Vec<Ty>,
    ret: Ty,
}

struct ServerInfo {
    index: usize,
    params: Vec<Ty>,
    state: Vec<(String, Ty)>,
    handlers: Vec<Handler>,
}

#[derive(Default)]
struct Names<'j> {
    functions: HashMap<String, Function>,
    registries: HashMap<String, (usize, String)>,
    servers: HashMap<String, ServerInfo>,
    supervisors: HashMap<String, (usize, &'j Json)>,
}

pub struct Compiler {
    module: JITModule,
    runtime: HashMap<&'static str, FuncId>,
    pub dump: bool,
}

pub struct Program {
    pub world: World,
    pub main: runtime::Entry,
}

/// How a function is entered: by other swarm functions, or by the runtime with its
/// arguments in memory.
enum Kind {
    Swarm,
    Entry,
}

impl Compiler {
    pub fn new() -> Self {
        let mut flags = settings::builder();
        flags.set("opt_level", "speed").unwrap();
        flags.set("preserve_frame_pointers", "true").unwrap(); // real tail calls need them
        let isa = cranelift_native::builder().unwrap().finish(settings::Flags::new(flags)).unwrap();
        let mut builder = JITBuilder::with_isa(isa, cranelift_module::default_libcall_names());
        for (name, address, ..) in runtime::functions() {
            builder.symbol(name, address);
        }
        let mut module = JITModule::new(builder);
        let mut ids = HashMap::new();
        for (name, _, n, result) in runtime::functions() {
            let mut sig = module.make_signature();
            sig.params = vec![AbiParam::new(I64); n + 1];
            if result {
                sig.returns.push(AbiParam::new(I64));
            }
            ids.insert(name, module.declare_function(name, Linkage::Import, &sig).unwrap());
        }
        Compiler { module, runtime: ids, dump: false }
    }

    fn signature(&self, kind: &Kind, n: usize) -> Signature {
        let mut sig = self.module.make_signature();
        if let Kind::Swarm = kind {
            sig.call_conv = CallConv::Tail;
        }
        let n = if let Kind::Swarm = kind { n } else { 1 };
        sig.params = vec![AbiParam::new(I64); n + 1];
        sig.returns = vec![AbiParam::new(I64)];
        sig
    }

    pub fn compile(mut self, program: &Json) -> Result<Program> {
        let mut names = Names::default();
        let mut world = World::default();
        let body = items(&program["body"]);
        for n in body {
            let name = str_of(&n["name"]);
            match n["type"].as_str().unwrap_or_default() {
                "Fn" => {
                    let params: Vec<Ty> = params(n)?.into_iter().map(|p| p.1).collect();
                    let sig = self.signature(&Kind::Swarm, params.len());
                    let id = self.module.declare_function(&format!("fn {name}"), Linkage::Local, &sig).map_err(|e| e.to_string())?;
                    names.functions.insert(name, Function { id, params, ret: ty(&n["ret"])? });
                }
                "RegistryDecl" => {
                    names.registries.insert(name.clone(), (world.registries.len(), str_of(&n["ann"]["name"])));
                    world.registries.push(name);
                }
                "ServerDecl" => {
                    // Handlers see the parameters too, so those stand before the state.
                    let mut state = params(n)?;
                    for s in items(&n["state"]) {
                        state.push((str_of(&s["name"]), ty(&s["ann"])?));
                    }
                    let handlers = items(&n["handlers"]).iter().map(|h| {
                        Ok(Handler { name: str_of(&h["name"]), call: h["kind"] == "call", params: params(h)?.into_iter().map(|p| p.1).collect(), ret: ty(&h["ret"])? })
                    }).collect::<Result<_>>()?;
                    let index = names.servers.len();
                    names.servers.insert(name, ServerInfo { index, params: params(n)?.into_iter().map(|p| p.1).collect(), state, handlers });
                }
                "SupervisorDecl" => {
                    if n["strategy"] != "one" || !n["limit"].is_null() {
                        return at(n, "this experiment only has `restart one` with the usual limit");
                    }
                    names.supervisors.insert(name.clone(), (world.supervisors.len(), n));
                    world.supervisors.push(name);
                }
                other => return at(n, format!("this experiment does not know {other}")),
            }
        }
        let mut servers = vec![];
        for n in body {
            let name = str_of(&n["name"]);
            if n["type"] == "Fn" {
                let f = &names.functions[&name];
                let vars = params(n)?;
                self.function(&names, f.id, Kind::Swarm, vars, &f.ret, |b| b.body(items(&n["body"])))?;
            } else if n["type"] == "ServerDecl" {
                let info = &names.servers[&name];
                let sig = self.signature(&Kind::Entry, 0);
                let declare = |c: &mut Self, what: &str| c.module.declare_function(&format!("{name}.{what}"), Linkage::Local, &sig).map_err(|e| e.to_string());
                let init = declare(&mut self, "state")?;
                self.function(&names, init, Kind::Entry, params(n)?, &Ty::Unit, |b| {
                    let state = b.field(STATE);
                    for i in 0..info.params.len() {
                        b.b.ins().store(MemFlagsData::trusted(), b.vars[i].1, state, i as i32 * 8);
                    }
                    for (i, s) in (info.params.len()..).zip(items(&n["state"])) {
                        let v = b.expect(&s["value"], &info.state[i].1)?;
                        b.b.ins().store(MemFlagsData::trusted(), v, state, i as i32 * 8);
                        b.vars.push((info.state[i].0.clone(), v, info.state[i].1.clone()));
                    }
                    Ok(Some((b.int(0), Ty::Unit)))
                })?;
                let mut handlers = vec![];
                for (h, about) in items(&n["handlers"]).iter().zip(&info.handlers) {
                    let id = declare(&mut self, &about.name)?;
                    self.function(&names, id, Kind::Entry, params(h)?, &about.ret, |b| {
                        b.server = Some(info);
                        let state = b.field(STATE);
                        let own = b.vars.len();
                        for (i, (name, t)) in info.state.iter().enumerate() {
                            let v = b.b.ins().load(I64, MemFlagsData::trusted(), state, i as i32 * 8);
                            b.vars.push((name.clone(), v, t.clone()));
                        }
                        b.vars.rotate_left(own); // parameters hide the state
                        b.body(items(&h["body"]))
                    })?;
                    handlers.push(id);
                }
                servers.push((name, info.state.len(), init, handlers));
            }
        }
        let main = names.functions.get("main").ok_or("there is no `main` function to start with")?.id;
        let sig = self.signature(&Kind::Entry, 0);
        let entry = self.module.declare_function("main", Linkage::Local, &sig).map_err(|e| e.to_string())?;
        self.function(&names, entry, Kind::Entry, vec![], &Ty::Unit, |b| {
            let f = b.c.module.declare_func_in_func(main, b.b.func);
            b.b.ins().call(f, &[b.ctx]);
            Ok(Some((b.int(0), Ty::Unit)))
        })?;
        self.module.finalize_definitions().map_err(|e| e.to_string())?;
        let get = |id| unsafe { std::mem::transmute::<*const u8, runtime::Entry>(self.module.get_finalized_function(id)) };
        for (name, slots, init, handlers) in servers {
            world.servers.push(Server { name, slots, init: get(init), handlers: handlers.into_iter().map(get).collect() });
        }
        let main = get(entry);
        std::mem::forget(self.module); // the code has to stay
        Ok(Program { world, main })
    }

    fn function<'n>(
        &mut self, names: &'n Names, id: FuncId, kind: Kind, params: Vec<(String, Ty)>, ret: &Ty,
        fill: impl FnOnce(&mut Builder<'_, '_, 'n>) -> Result<Option<(Value, Ty)>>,
    ) -> Result<()> {
        let mut context = Context::new();
        context.func.signature = self.signature(&kind, params.len());
        let mut fbc = FunctionBuilderContext::new();
        let mut f = FunctionBuilder::new(&mut context.func, &mut fbc);
        let start = f.create_block();
        f.append_block_params_for_function_params(start);
        f.switch_to_block(start);
        let args = f.block_params(start).to_vec();
        let mut b = Builder { b: f, c: self, names, ctx: args[0], vars: vec![], refs: HashMap::new(), loops: vec![], ret: ret.clone(), tail: matches!(kind, Kind::Swarm), server: None };
        for (i, (name, t)) in params.into_iter().enumerate() {
            let v = match kind {
                Kind::Swarm => args[i + 1],
                Kind::Entry => b.b.ins().load(I64, MemFlagsData::trusted(), args[1], i as i32 * 8),
            };
            b.vars.push((name, v, t));
        }
        if let Kind::Swarm = kind {
            b.check_stack();
            b.check_turn();
        }
        if let Some((v, t)) = fill(&mut b)? {
            let v = if *ret == Ty::Unit {
                b.int(0)
            } else if t == *ret {
                v
            } else {
                return Err(format!("a function gives {t:?} instead of {ret:?}"));
            };
            b.b.ins().return_(&[v]);
        }
        b.b.seal_all_blocks();
        let config = b.c.module.target_config();
        b.b.finalize(config);
        if self.dump {
            eprintln!("{}", context.func.display());
        }
        self.module.define_function(id, &mut context).map_err(|e| format!("{e:?}"))
    }
}

struct Builder<'a, 'c, 'n> {
    b: FunctionBuilder<'a>,
    c: &'c mut Compiler,
    names: &'n Names<'n>,
    ctx: Value,
    /// Names never change their value, so each simply stands for one.
    vars: Vec<(String, Value, Ty)>,
    refs: HashMap<FuncId, FuncRef>,
    loops: Vec<(Block, Block)>, // where break and continue go
    ret: Ty,
    tail: bool,
    server: Option<&'n ServerInfo>,
}

/// None if the code before never gets there.
type Out = Result<Option<(Value, Ty)>>;

impl Builder<'_, '_, '_> {
    fn int(&mut self, v: i64) -> Value {
        self.b.ins().iconst(I64, v)
    }

    fn field(&mut self, offset: i32) -> Value {
        self.b.ins().load(I64, MemFlagsData::trusted(), self.ctx, offset)
    }

    fn func(&mut self, id: FuncId) -> FuncRef {
        if let Some(r) = self.refs.get(&id) {
            return *r;
        }
        let r = self.c.module.declare_func_in_func(id, self.b.func);
        self.refs.insert(id, r);
        r
    }

    fn rt(&mut self, name: &str, args: &[Value]) -> Value {
        let f = self.func(self.c.runtime[name]);
        let args: Vec<Value> = std::iter::once(self.ctx).chain(args.iter().copied()).collect();
        let call = self.b.ins().call(f, &args);
        match self.b.inst_results(call).first() {
            Some(v) => *v,
            None => self.int(0),
        }
    }

    /// Runs `then` in a block of its own if the condition holds. It is not expected to.
    fn rarely(&mut self, cond: Value, comes_back: bool, then: impl FnOnce(&mut Self)) {
        let (cold, go) = (self.b.create_block(), self.b.create_block());
        self.b.set_cold_block(cold);
        self.b.ins().brif(cond, cold, &[], go, &[]);
        self.b.switch_to_block(cold);
        then(self);
        if comes_back {
            self.b.ins().jump(go, &[]);
        } else {
            self.b.ins().trap(TrapCode::unwrap_user(1));
        }
        self.b.switch_to_block(go);
    }

    fn check_stack(&mut self) {
        let sp = self.b.ins().get_stack_pointer(I64);
        let limit = self.field(STACK_LIMIT);
        let low = self.b.ins().icmp(IntCC::UnsignedLessThan, sp, limit);
        self.rarely(low, false, |b| { b.rt("overflow", &[]); });
    }

    /// Stands at the start of functions and loops, so that everybody gets a turn.
    fn check_turn(&mut self) {
        let fuel = self.field(FUEL);
        let fuel = self.b.ins().iadd_imm_s(fuel, -1);
        self.b.ins().store(MemFlagsData::trusted(), fuel, self.ctx, FUEL);
        let empty = self.b.ins().icmp_imm_s(IntCC::SignedLessThan, fuel, 0);
        self.rarely(empty, true, |b| { b.rt("turn", &[]); });
    }

    fn fail_if(&mut self, cond: Value, code: i64) {
        self.rarely(cond, false, |b| { let code = b.int(code); b.rt("fail", &[code]); });
    }

    fn slots(&mut self, values: &[Value]) -> Value {
        let slot = self.b.create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, 8 * values.len().max(1) as u32, 3));
        let p = self.b.ins().stack_addr(I64, slot, 0);
        for (i, v) in values.iter().enumerate() {
            self.b.ins().store(MemFlagsData::trusted(), *v, p, i as i32 * 8);
        }
        p
    }

    // ---- statements

    fn body(&mut self, nodes: &[Json]) -> Out {
        self.block(nodes, self.tail)
    }

    /// `last` is true if the function returns whatever this block gives.
    fn block(&mut self, nodes: &[Json], last: bool) -> Out {
        let scope = self.vars.len();
        let mut value = Some((self.int(0), Ty::Unit));
        for (i, n) in nodes.iter().enumerate() {
            value = self.statement(n, last && i == nodes.len() - 1)?;
            if value.is_none() {
                break;
            }
        }
        self.vars.truncate(scope);
        Ok(value)
    }

    fn unit(&mut self) -> Out {
        Ok(Some((self.int(0), Ty::Unit)))
    }

    fn statement(&mut self, n: &Json, last: bool) -> Out {
        match n["type"].as_str().unwrap_or_default() {
            "Let" if n["pattern"].is_null() && items(&n["names"]).len() == 1 => {
                let Some((v, t)) = self.expr(&n["value"], false)? else { return Ok(None) };
                self.vars.push((str_of(&n["names"][0]), v, t));
                self.unit()
            }
            "Return" => {
                let v = if n["value"].is_null() {
                    self.int(0)
                } else {
                    match self.expr(&n["value"], self.tail)? {
                        Some((v, t)) if t == self.ret => v,
                        Some((_, t)) => return at(n, format!("this returns {t:?} instead of {:?}", self.ret)),
                        None => return Ok(None),
                    }
                };
                self.b.ins().return_(&[v]);
                Ok(None)
            }
            "Next" => {
                let name = str_of(&n["name"]);
                let Some(i) = self.server.and_then(|s| s.state.iter().position(|(s, _)| *s == name)) else { return at(n, format!("no state `{name}`")) };
                let t = self.server.unwrap().state[i].1.clone();
                let v = self.expect(&n["value"], &t)?;
                let next = self.field(NEXT);
                self.b.ins().store(MemFlagsData::trusted(), v, next, i as i32 * 8);
                self.unit()
            }
            "Tell" if n["delay"].is_null() => {
                self.message(n, false)?;
                self.unit()
            }
            "Monitor" => {
                let Some((v, Ty::Address(_))) = self.expr(&n["value"], false)? else { return at(n, "`monitor` works on actors") };
                self.rt("monitor", &[v]);
                self.unit()
            }
            "While" => {
                let (head, inside, out) = (self.b.create_block(), self.b.create_block(), self.b.create_block());
                self.b.ins().jump(head, &[]);
                self.b.switch_to_block(head);
                self.check_turn();
                let c = self.expect(&n["cond"], &Ty::Bool)?;
                self.b.ins().brif(c, inside, &[], out, &[]);
                self.b.switch_to_block(inside);
                self.loops.push((out, head));
                if self.block(items(&n["body"]), false)?.is_some() {
                    self.b.ins().jump(head, &[]);
                }
                self.loops.pop();
                self.b.switch_to_block(out);
                self.unit()
            }
            "ForIn" if n["iter"]["type"] == "Range" && n["index"].is_null() => {
                let from = self.expect(&n["iter"]["from"], &Ty::Int)?;
                let to = self.expect(&n["iter"]["to"], &Ty::Int)?;
                let (head, inside, step, up, out) = (self.b.create_block(), self.b.create_block(), self.b.create_block(), self.b.create_block(), self.b.create_block());
                let i = self.b.append_block_param(inside, I64);
                self.b.ins().jump(head, &[]);
                self.b.switch_to_block(head);
                let some = self.b.ins().icmp(IntCC::SignedLessThanOrEqual, from, to);
                self.b.ins().brif(some, inside, &[BlockArg::Value(from)], out, &[]);
                self.b.switch_to_block(inside);
                self.check_turn();
                let scope = self.vars.len();
                self.vars.push((str_of(&n["name"]), i, Ty::Int));
                self.loops.push((out, step));
                if self.block(items(&n["body"]), false)?.is_some() {
                    self.b.ins().jump(step, &[]);
                }
                self.loops.pop();
                self.vars.truncate(scope);
                self.b.switch_to_block(step);
                let done = self.b.ins().icmp(IntCC::Equal, i, to); // before adding, so the largest Int works
                self.b.ins().brif(done, out, &[], up, &[]);
                self.b.switch_to_block(up);
                let next = self.b.ins().iadd_imm_s(i, 1);
                self.b.ins().jump(inside, &[BlockArg::Value(next)]);
                self.b.switch_to_block(out);
                self.unit()
            }
            "Break" | "Continue" => {
                let Some(&(out, head)) = self.loops.last() else { return at(n, "outside a loop") };
                self.b.ins().jump(if n["type"] == "Break" { out } else { head }, &[]);
                Ok(None)
            }
            _ => self.expr(n, last),
        }
    }

    // ---- expressions

    fn expect(&mut self, n: &Json, want: &Ty) -> Result<Value> {
        match self.expr(n, false)? {
            Some((v, t)) if t == *want => Ok(v),
            Some((_, t)) => at(n, format!("expected {want:?}, found {t:?}")),
            None => at(n, "this has no value"),
        }
    }

    /// Several ways that meet again: each gives its value to `meet`.
    fn meet(&mut self, meet: Block, found: &mut Option<Ty>, out: Option<(Value, Ty)>) {
        let Some((v, t)) = out else { return };
        // Branches of different types are fine as long as nobody uses the value.
        let t = match found.take() {
            Some(before) if before != t => Ty::Unit,
            _ => t,
        };
        *found = Some(t);
        self.b.ins().jump(meet, &[BlockArg::Value(v)]);
    }

    fn met(&mut self, meet: Block, found: Option<Ty>) -> Out {
        let Some(t) = found else { return Ok(None) };
        self.b.switch_to_block(meet);
        Ok(Some((self.b.block_params(meet)[0], t)))
    }

    fn expr(&mut self, n: &Json, last: bool) -> Out {
        let some = |v, t| Ok(Some((v, t)));
        match n["type"].as_str().unwrap_or_default() {
            "Num" => {
                let Some(v) = n["value"]["int"].as_str().and_then(|s| s.parse().ok()) else { return at(n, "only whole numbers with 64 bits") };
                some(self.int(v), Ty::Int)
            }
            "Bool" => some(self.int(n["value"].as_bool().unwrap_or(false) as i64), Ty::Bool),
            "Str" => some(self.text(&str_of(&n["value"])), Ty::Text),
            "Template" => {
                let mut all = self.text("");
                for part in items(&n["parts"]) {
                    let Some((v, t)) = self.expr(part, false)? else { return Ok(None) };
                    let v = self.to_text(v, &t);
                    all = self.rt("concat", &[all, v]);
                }
                some(all, Ty::Text)
            }
            "Ident" => {
                let name = str_of(&n["name"]);
                match self.vars.iter().rev().find(|v| v.0 == name) {
                    Some((_, v, t)) => some(*v, t.clone()),
                    None => at(n, format!("`{name}` is not defined here")),
                }
            }
            "Unary" if n["op"] == "-" => {
                let v = self.expect(&n["value"], &Ty::Int)?;
                let zero = self.int(0);
                let (v, bad) = self.b.ins().ssub_overflow(zero, v);
                self.fail_if(bad, 0);
                some(v, Ty::Int)
            }
            "Unary" => {
                let v = self.expect(&n["value"], &Ty::Bool)?;
                some(self.b.ins().bxor_imm_u(v, 1), Ty::Bool)
            }
            "Binary" => self.binary(n),
            "If" => {
                let c = self.expect(&n["cond"], &Ty::Bool)?;
                let (yes, no, meet) = (self.b.create_block(), self.b.create_block(), self.b.create_block());
                self.b.append_block_param(meet, I64);
                self.b.ins().brif(c, yes, &[], no, &[]);
                let mut found = None;
                for (block, body) in [(yes, &n["then"]), (no, &n["else"])] {
                    self.b.switch_to_block(block);
                    let out = self.block(items(body), last)?;
                    self.meet(meet, &mut found, out);
                }
                self.met(meet, found)
            }
            "Match" => {
                let Some((v, t)) = self.expr(&n["subject"], false)? else { return Ok(None) };
                let meet = self.b.create_block();
                self.b.append_block_param(meet, I64);
                let mut found = None;
                for arm in items(&n["arms"]) {
                    let next = self.b.create_block();
                    let scope = self.vars.len();
                    let p = &arm["pattern"];
                    match p["type"].as_str().unwrap_or_default() {
                        "PWild" => {}
                        "PBind" => self.vars.push((str_of(&p["name"]), v, t.clone())),
                        "PLiteral" => {
                            let same = match (&p["value"], &t) {
                                (Json::Bool(want), Ty::Bool) => self.b.ins().icmp_imm_s(IntCC::Equal, v, *want as i64),
                                (Json::String(want), Ty::Text) => { let want = self.text(want); self.rt("same_text", &[v, want]) }
                                (want, Ty::Int) if want["int"].is_string() => {
                                    let want: i64 = want["int"].as_str().unwrap().parse().map_err(|_| "a number is too large")?;
                                    self.b.ins().icmp_imm_s(IntCC::Equal, v, want)
                                }
                                _ => return at(p, format!("this never fits {t:?}")),
                            };
                            let go = self.b.create_block();
                            self.b.ins().brif(same, go, &[], next, &[]);
                            self.b.switch_to_block(go);
                        }
                        other => return at(p, format!("this experiment does not know {other} here")),
                    }
                    if !arm["when"].is_null() {
                        let c = self.expect(&arm["when"], &Ty::Bool)?;
                        let go = self.b.create_block();
                        self.b.ins().brif(c, go, &[], next, &[]);
                        self.b.switch_to_block(go);
                    }
                    let out = self.block(items(&arm["body"]), last)?;
                    self.meet(meet, &mut found, out);
                    self.vars.truncate(scope);
                    self.b.switch_to_block(next);
                }
                let code = self.int(2); // the checker of a real compiler proves that nobody gets here
                self.rt("fail", &[code]);
                self.b.ins().trap(TrapCode::unwrap_user(1));
                self.met(meet, found)
            }
            "Call" => self.call(n, last),
            "Ask" if n["limit"].is_null() => self.message(n, true),
            "Spawn" => self.spawn(n),
            "Receive" => {
                let [arm] = items(&n["arms"]) else { return at(n, "this experiment receives only Down") };
                let p = &arm["pattern"];
                if p["name"] != "Down" || items(&p["args"]).len() != 2 || !n["after"].is_null() {
                    return at(n, "this experiment receives only Down(who, reason)");
                }
                let zero = self.int(0);
                let slots = self.slots(&[zero, zero]);
                self.rt("receive", &[slots]);
                let scope = self.vars.len();
                for (i, (p, t)) in items(&p["args"]).iter().zip([Ty::Address(String::new()), Ty::Text]).enumerate() {
                    if p["type"] == "PBind" {
                        let v = self.b.ins().load(I64, MemFlagsData::trusted(), slots, i as i32 * 8);
                        self.vars.push((str_of(&p["name"]), v, t));
                    }
                }
                let out = self.block(items(&arm["body"]), last)?;
                self.vars.truncate(scope);
                Ok(out)
            }
            other => at(n, format!("this experiment does not know {other}")),
        }
    }

    fn text(&mut self, s: &str) -> Value {
        // The compiler and the program share their memory, so the text can stay where it is.
        self.int(runtime::string(s.to_string()))
    }

    fn to_text(&mut self, v: Value, t: &Ty) -> Value {
        if *t == Ty::Text {
            return v;
        }
        let kind = self.int(t.kind());
        self.rt("to_text", &[kind, v])
    }

    fn binary(&mut self, n: &Json) -> Out {
        let op = n["op"].as_str().unwrap_or_default();
        let Some((a, t)) = self.expr(&n["left"], false)? else { return Ok(None) };
        if op == "&&" || op == "||" {
            let (more, meet) = (self.b.create_block(), self.b.create_block());
            self.b.append_block_param(meet, I64);
            let known = [BlockArg::Value(a)];
            if op == "&&" { self.b.ins().brif(a, more, &[], meet, &known) } else { self.b.ins().brif(a, meet, &known, more, &[]) };
            self.b.switch_to_block(more);
            let b = self.expect(&n["right"], &Ty::Bool)?;
            self.b.ins().jump(meet, &[BlockArg::Value(b)]);
            self.b.switch_to_block(meet);
            return Ok(Some((self.b.block_params(meet)[0], Ty::Bool)));
        }
        let b = self.expect(&n["right"], &t)?;
        let compare = match op {
            "==" => Some(IntCC::Equal),
            "!=" => Some(IntCC::NotEqual),
            "<" => Some(IntCC::SignedLessThan),
            ">" => Some(IntCC::SignedGreaterThan),
            "<=" => Some(IntCC::SignedLessThanOrEqual),
            ">=" => Some(IntCC::SignedGreaterThanOrEqual),
            _ => None,
        };
        if t == Ty::Text {
            return match op {
                "+" => Ok(Some((self.rt("concat", &[a, b]), Ty::Text))),
                "==" => Ok(Some((self.rt("same_text", &[a, b]), Ty::Bool))),
                "!=" => {
                    let same = self.rt("same_text", &[a, b]);
                    Ok(Some((self.b.ins().bxor_imm_u(same, 1), Ty::Bool)))
                }
                _ => at(n, format!("this experiment does not know `{op}` for texts")),
            };
        }
        if let Some(cc) = compare {
            if t != Ty::Int && !matches!(cc, IntCC::Equal | IntCC::NotEqual) {
                return at(n, format!("{t:?} has no order"));
            }
            let c = self.b.ins().icmp(cc, a, b);
            return Ok(Some((self.b.ins().uextend(I64, c), Ty::Bool)));
        }
        if t != Ty::Int {
            return at(n, format!("`{op}` does not work on {t:?}"));
        }
        let (v, bad) = match op {
            "+" => self.b.ins().sadd_overflow(a, b),
            "-" => self.b.ins().ssub_overflow(a, b),
            "*" => self.b.ins().smul_overflow(a, b),
            _ => {
                let zero = self.b.ins().icmp_imm_s(IntCC::Equal, b, 0);
                self.fail_if(zero, 1);
                let least = self.b.ins().icmp_imm_s(IntCC::Equal, a, i64::MIN);
                let minus = self.b.ins().icmp_imm_s(IntCC::Equal, b, -1);
                let bad = self.b.ins().band(least, minus);
                self.fail_if(bad, 0);
                let v = if op == "/" { self.b.ins().sdiv(a, b) } else { self.b.ins().srem(a, b) };
                return Ok(Some((v, Ty::Int)));
            }
        };
        self.fail_if(bad, 0);
        Ok(Some((v, Ty::Int)))
    }

    fn args(&mut self, n: &Json, want: &[Ty]) -> Result<Vec<Value>> {
        let given = items(&n["args"]);
        if given.len() != want.len() {
            return at(n, format!("this takes {} values, got {}", want.len(), given.len()));
        }
        given.iter().zip(want).map(|(a, t)| self.expect(a, t)).collect()
    }

    fn call(&mut self, n: &Json, last: bool) -> Out {
        let name = str_of(&n["callee"]["name"]);
        if let Some(f) = self.names.functions.get(&name) {
            let mut args = vec![self.ctx];
            args.extend(self.args(n, &f.params)?);
            let r = self.func(f.id);
            if last && f.ret == self.ret {
                self.b.ins().return_call(r, &args); // takes the place of this call, so it needs no stack
                return Ok(None);
            }
            let call = self.b.ins().call(r, &args);
            return Ok(Some((self.b.inst_results(call)[0], f.ret.clone())));
        }
        if let Some((index, server)) = self.names.registries.get(&name) {
            let args = self.args(n, &[Ty::Text])?;
            let index = self.int(*index as i64);
            return Ok(Some((self.rt("address", &[index, args[0]]), Ty::Address(server.clone()))));
        }
        match name.as_str() {
            "print" => {
                let mut values = vec![];
                for a in items(&n["args"]) {
                    let Some(v) = self.expr(a, false)? else { return Ok(None) };
                    values.push(v);
                }
                let count = values.len();
                for (i, (v, t)) in values.into_iter().enumerate() {
                    let (kind, end) = (self.int(t.kind()), self.int((i + 1 == count) as i64));
                    self.rt("print", &[kind, v, end]);
                }
                self.unit()
            }
            "str" => {
                let Some((v, t)) = self.expr(&n["args"][0], false)? else { return Ok(None) };
                Ok(Some((self.to_text(v, &t), Ty::Text)))
            }
            "panic" => {
                let v = self.expect(&n["args"][0], &Ty::Text)?;
                self.rt("panic", &[v]);
                self.b.ins().trap(TrapCode::unwrap_user(1));
                Ok(None)
            }
            _ => at(n, format!("this experiment does not know the function `{name}`")),
        }
    }

    fn message(&mut self, n: &Json, asks: bool) -> Out {
        let Some((to, Ty::Address(server))) = self.expr(&n["target"], false)? else { return at(n, "messages go to actors") };
        let Some(info) = self.names.servers.get(&server) else { return at(n, format!("there is no server {server}")) };
        let m = &n["message"];
        let name = if m["type"] == "Call" { str_of(&m["callee"]["name"]) } else { str_of(&m["name"]) };
        let Some(tag) = info.handlers.iter().position(|h| h.name == name && h.call == asks) else {
            return at(n, format!("{server} has no {} `{name}`", if asks { "call" } else { "cast" }));
        };
        let args = self.args(m, &info.handlers[tag].params)?;
        let count = self.int(args.len() as i64);
        let (tag_value, p) = (self.int(tag as i64), self.slots(&args));
        let v = self.rt(if asks { "ask" } else { "send" }, &[to, tag_value, p, count]);
        Ok(Some((v, info.handlers[tag].ret.clone())))
    }

    fn actor(&mut self, call: &Json, address: &Json, restart: i64) -> Out {
        let name = str_of(&call["callee"]["name"]);
        let Some(info) = self.names.servers.get(&name) else { return at(call, format!("`{name}` is no server")) };
        if address.is_null() {
            return at(call, "in this experiment every actor needs an address");
        }
        let args = self.args(call, &info.params)?;
        let to = self.expect(address, &Ty::Address(name.clone()))?;
        let (index, count, restart) = (self.int(info.index as i64), self.int(args.len() as i64), self.int(restart));
        let p = self.slots(&args);
        Ok(Some((self.rt("actor", &[index, to, p, count, restart]), Ty::Address(name))))
    }

    fn spawn(&mut self, n: &Json) -> Out {
        let call = &n["value"];
        let name = str_of(&call["callee"]["name"]);
        let Some(&(index, sup)) = self.names.supervisors.get(&name) else { return self.actor(call, &n["address"], -1) };
        if !items(&sup["params"]).is_empty() {
            return at(n, "supervisors take no arguments in this experiment");
        }
        for c in items(&sup["children"]) {
            let restart = match c["restart"].as_str() { Some("transient") => 1, Some("temporary") => 2, _ => 0 };
            self.actor(&c["value"], &c["address"], restart)?;
        }
        let index = self.int(index as i64);
        self.rt("supervisor", &[index]);
        self.unit()
    }
}
