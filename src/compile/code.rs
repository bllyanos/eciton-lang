//! From the tree to machine code. Every value is one word. An expression gives a
//! value that it owns, which somebody has to let go of, or one that stays with a
//! name. Functions own their arguments, so a call at the end of a function can take
//! its place.

use super::tree::{self, Arm, Expr, Function, Message, Op, Pattern, Program};
use super::lower::how_stored;
use crate::chain;
use crate::profile::{self, Label};
use crate::check::{Length, Stored};
use crate::rt::actors::{self, HEAP_AT, Entry, Handler, Spec, Super};
use crate::rt::bytes::Around;
use crate::rt::heap::{self, Heap, Kind};
use crate::rt::values::{self, base, shapes, ty, Form};
use crate::rt::c::{self, What, Way};
use crate::rt::{bytes, decimal, library, list, text};
use crate::syntax::Str;
use cranelift_codegen::ir::condcodes::{CondCode, FloatCC, IntCC};
use cranelift_codegen::ir::types::{F32, F64, I16, I32, I64, I8};
use cranelift_codegen::ir::{AbiParam, Block, BlockArg, FuncRef, InstBuilder, InstructionData, MemFlagsData, Opcode, Signature, SourceLoc, StackSlot, StackSlotData, StackSlotKind, TrapCode, Value, ValueDef};
use cranelift_codegen::control::ControlPlane;
use cranelift_codegen::isa::CallConv;
use cranelift_codegen::settings::{self, Configurable};
use cranelift_codegen::{Context, MachBufferFinalized};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext, Switch, Variable};
use cranelift_jit::{ArenaMemoryProvider, JITBuilder, JITModule};
use cranelift_module::{FuncId, Linkage, Module, ModuleReloc};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::mem::offset_of;
use std::sync::Mutex;

// Offsets in actors::Ctx.
const STACK_LIMIT: i32 = 0;
const FUEL: i32 = 8;
const STATE: i32 = 16;
const PLACE: i32 = 24;
const TOP: i32 = 32; // two words, and then the link
// Offsets in heap::Head.
const COUNT: i32 = 0;
const TYPE: i32 = 8; // with the shape, the class and the kind behind it
const TAG: i32 = 12;

/// Where arguments wait on their way to a larger stack, so far below its end. There is
/// more room than that, see `rt::stack`.
const FURTHER_DOWN: i64 = 16 << 10;

fn part(i: usize) -> i32 {
    (heap::HEAD + i * 8) as i32
}

/// The size of an object with so many parts, as the heap counts it.
fn class_of(parts: usize) -> usize {
    (heap::HEAD + parts * 8).div_ceil(heap::STEP)
}

fn trusted() -> MemFlagsData {
    MemFlagsData::trusted()
}

/// Every program that comes later is added to the ones before, see `eciton repl`.
pub struct Compiler {
    module: JITModule,
    runtime: HashMap<&'static str, FuncId>,
    funcs: Vec<Function>,
    ids: Vec<FuncId>,
    wraps: HashMap<usize, (i64, FuncId)>, // functions as values, and how those are called
    thunks: HashMap<usize, FuncId>, // by how many arguments
    entries: HashMap<Option<usize>, FuncId>,
    to_c: Vec<FuncId>,
    made: HashSet<FuncId>, // of the wraps and thunks
    files: Vec<String>,
    supervisors: HashMap<usize, usize>, // which function plans them
    dump: bool,
    waiting: Vec<(FuncId, Context, u32)>, // functions that have no machine code yet, with their labels
    code: Vec<(FuncId, usize, u32)>, // for a profile: how long each is, and its label
    labels: Vec<Label>,
    label_at: HashMap<Label, u32>,
    known: HashMap<FuncId, (Str, chain::Kind, usize)>, // for the chain of a crash: the name, and the file
}

pub struct Compiled {
    pub main: Option<Entry>,
    pub tests: Vec<(Str, Str, Entry)>, // with their files
    pub constants: Entry,
}

/// Compiles a program, and gets the runtime ready for it. It ends here if a C library is missing.
pub fn compile(program: Program, dump: bool) -> Compiled {
    let mut c = Compiler::new(dump, false);
    let out = c.add(program).unwrap_or_else(|why| crate::fail(why));
    std::mem::forget(c); // the code has to stay
    out
}

impl Compiler {
    pub fn new(dump: bool, grows: bool) -> Self {
        let mut flags = settings::builder();
        flags.set("opt_level", "speed").unwrap();
        // It takes a fifth of the time and only finds mistakes of this file, so the tests ask for it.
        let checks = cfg!(debug_assertions) || std::env::var_os("ECITON_VERIFY").is_some();
        flags.set("enable_verifier", if checks { "true" } else { "false" }).unwrap();
        flags.set("preserve_frame_pointers", "true").unwrap(); // real tail calls need them
        let isa = cranelift_native::builder().unwrap().finish(settings::Flags::new(flags)).unwrap();
        let mut builder = JITBuilder::with_isa(isa, cranelift_module::default_libcall_names());
        // What comes later has to be near what is there, as calls only reach 2 GB. Only addresses are taken.
        if grows { builder.memory_provider(Box::new(ArenaMemoryProvider::new_with_size(1 << 30).unwrap_or_else(|e| crate::fail(format!("there is no memory for programs: {e}"))))); }
        let functions = library::functions();
        for (name, address, _) in &functions { builder.symbol(*name, *address); }
        let mut module = JITModule::new(builder);
        let runtime = functions.into_iter().map(|(name, _, n)| {
            let mut sig = module.make_signature();
            sig.params = vec![AbiParam::new(I64); n];
            sig.returns = vec![AbiParam::new(I64)];
            (name, module.declare_function(name, Linkage::Import, &sig).unwrap())
        }).collect();
        Compiler { module, runtime, funcs: vec![], ids: vec![], wraps: HashMap::new(), thunks: HashMap::new(), entries: HashMap::new(), to_c: vec![], made: HashSet::new(), files: vec![String::new()], supervisors: HashMap::new(), dump, waiting: vec![], code: vec![], labels: vec![Label::default(); 2], label_at: HashMap::new(), known: HashMap::new() }
    }

    fn label(&mut self, label: Label) -> u32 {
        *self.label_at.entry(label).or_insert_with_key(|l| {
            self.labels.push(l.clone());
            self.labels.len() as u32 - 1
        })
    }

    /// Makes machine code of all functions that wait for it, on several cores. That is where most of the time goes.
    fn make_all(&mut self) -> Vec<(FuncId, usize, Box<[(u32, u32)]>)> {
        let waiting: Vec<_> = std::mem::take(&mut self.waiting).into_iter().map(|w| Mutex::new(Some(w))).collect();
        let (isa, next, names) = (self.module.isa(), AtomicUsize::new(0), self.module.declarations());
        let work = || {
            let (mut out, mut control) = (vec![], ControlPlane::default());
            while let Some(one) = waiting.get(next.fetch_add(1, Relaxed)) {
                let (id, mut context, label) = one.lock().unwrap().take().unwrap();
                if let Err(e) = context.compile(isa, &mut control) { panic!("{}: {:?}", names.get_function_decl(id).linkage_name(id), e.inner) }
                let code = context.compiled_code().unwrap();
                let relocs: Vec<_> = code.buffer.relocs().iter().map(|r| ModuleReloc::from_mach_reloc(r, &context.func, id)).collect();
                out.push((id, label, code.buffer.min_alignment as u64, code.code_buffer().to_vec(), relocs, lines_of_calls(&code.buffer)));
            }
            out
        };
        // A few functions are done before another thread is there.
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8).min(waiting.len() / 16);
        let mut made = std::thread::scope(|s| {
            let others: Vec<_> = (1..cores).map(|_| std::thread::Builder::new().stack_size(crate::STACK).spawn_scoped(s, work).unwrap()).collect();
            let own = work();
            others.into_iter().flat_map(|t| t.join().unwrap()).chain(own).collect::<Vec<_>>()
        });
        made.sort_by_key(|m| m.0);
        let made = made.into_iter().map(|(id, label, align, bytes, relocs, calls)| {
            self.module.define_function_bytes(id, align, &bytes, &relocs).unwrap();
            if profile::is_on() { self.code.push((id, bytes.len(), label)) }
            (id, bytes.len(), calls)
        }).collect();
        // The other threads leave a lot of free memory behind, which would stay with the program.
        drop(waiting);
        unsafe { libc::malloc_trim(0) };
        made
    }

    /// Says where everything went.
    fn hand_over(&mut self) {
        let mut places: Vec<_> = self.code.iter().map(|(id, size, label)| {
            let start = self.module.get_finalized_function(*id) as usize;
            (start, start + size, *label)
        }).collect();
        places.sort();
        profile::set_code(profile::Code { places, labels: std::mem::take(&mut self.labels) });
    }

    /// Of a compiled function with n arguments. A context goes in front.
    fn signature(&self, n: usize) -> Signature {
        let mut sig = self.module.make_signature();
        sig.call_conv = CallConv::Tail;
        sig.params = vec![AbiParam::new(I64); n + 1];
        sig.returns = vec![AbiParam::new(I64)];
        sig
    }

    fn file(&mut self, name: &str) -> usize {
        self.files.iter().position(|f| f == name).unwrap_or_else(|| {
            self.files.push(name.into());
            self.files.len() - 1
        })
    }

    /// Fails if a C library is missing.
    pub fn add(&mut self, mut p: Program) -> Result<Compiled, String> {
        c::load(&p.c)?;
        values::set_types(std::mem::take(&mut p.forms), &p.rules);
        let find = |f: fn(&Form) -> bool| values::types().iter().position(|t| f(&t.form)).unwrap();
        text::set_type(find(|f| matches!(f, Form::Text)));
        decimal::set_type(find(|f| matches!(f, Form::Decimal)));
        self.supervisors = p.actors.iter().enumerate().filter(|(_, a)| a.sup.is_some()).map(|(i, a)| (i, a.init.unwrap())).collect();
        let old = self.funcs.len();
        self.funcs.extend(p.functions);
        for i in old..self.funcs.len() {
            let f = &self.funcs[i];
            let sig = self.signature(f.params + (f.closure > 0) as usize);
            self.ids.push(self.module.declare_function(&format!("{i} {}", f.name), Linkage::Local, &sig).unwrap());
        }
        let mut again = FunctionBuilderContext::new();
        for i in old..self.funcs.len() { self.function(i, &p.shown, &mut again) }
        for (n, id) in self.thunks.clone() { if self.made.insert(id) { self.define_thunk(n, id, &mut again) } }
        let wraps: Vec<_> = self.wraps.iter().map(|(i, (w, id))| (*i, *w, *id)).filter(|w| self.made.insert(w.2)).collect();
        for (i, _, id) in &wraps { self.wrapper(*i, *id, &mut again) }

        // The runtime calls these.
        let mut entry = |c: &mut Self, i: usize| c.entry(Some(i), &mut again);
        let constants = entry(self, p.constants);
        let main = p.main.map(|i| entry(self, i));
        let tests: Vec<_> = p.tests.into_iter().map(|(name, file, i)| (name, file, entry(self, i))).collect();
        let actors: Vec<_> = p.actors.iter().map(|a| {
            // A supervisor plans what to start, and compiled code calls that itself. Nothing
            // ever runs in a protocol.
            let init = a.init.filter(|_| a.sup.is_none()).map_or(constants, |i| entry(self, i));
            (init, a.handlers.iter().map(|h| h.func.map_or(constants, |i| entry(self, i))).collect::<Vec<_>>())
        }).collect();
        for a in &p.actors {
            let state = a.init.filter(|_| a.sup.is_none()).map(|i| (i, chain::Kind::State));
            for (i, kind) in a.handlers.iter().filter_map(|h| Some((h.func?, chain::Kind::Handler))).chain(state) {
                if let Some(k) = self.known.get_mut(&self.ids[i]) { k.1 = kind }
            }
        }
        let invoke = self.entry(None, &mut again);
        for (i, f) in p.c.iter().enumerate().skip(self.to_c.len()) {
            let id = self.to_c(i, f, &mut again);
            self.to_c.push(id);
        }
        let made = self.make_all();
        self.module.finalize_definitions().unwrap();
        chain::add(made.into_iter().map(|(id, size, calls)| {
            let (name, kind, file) = self.known.remove(&id).unwrap_or(("", chain::Kind::Named, 0));
            chain::Code { start: self.module.get_finalized_function(id) as usize, size, name, kind, file, calls }
        }).collect());
        if profile::is_on() { self.hand_over() }

        let get = |id: FuncId| unsafe { std::mem::transmute::<*const u8, Entry>(self.module.get_finalized_function(id)) };
        for (_, w, id) in wraps { heap::set(w, 0, self.module.get_finalized_function(id) as i64) }
        let specs = p.actors.into_iter().zip(actors).map(|(a, (init, handlers))| Spec {
            name: a.name.into(), home: a.home, is_quiet: a.is_quiet, params: a.params, state: a.state, init: get(init),
            handlers: a.handlers.into_iter().zip(handlers).map(|(h, id)| Handler { name: h.name, params: h.params, ret: h.ret, run: get(id) }).collect(),
            keeps: a.keeps,
            sup: a.sup.map(|s| Super { strategy: s.strategy.into(), count: s.count, per: s.per }),
        }).collect();
        c::set_thunks(self.to_c.iter().map(|id| unsafe { std::mem::transmute::<*const u8, c::Thunk>(self.module.get_finalized_function(*id)) }).collect());
        library::set_notes(p.notes);
        actors::set_program(actors::Program {
            specs, registries: p.registries.into_iter().map(|r| actors::Registry { name: r.0.to_string(), holds: r.1, across: r.2 }).collect(), files: self.files.iter().map(|f| p.shown.get(f.as_str()).unwrap_or(f).clone()).collect(),
            globals: p.globals, constants: get(constants), invoke: get(invoke), address: p.address, down: p.down,
        });
        Ok(Compiled { main: main.map(get), tests: tests.into_iter().map(|(n, f, id)| (n, f, get(id))).collect(), constants: get(constants) })
    }

    /// Lets the runtime call any function with so many arguments, which stand in memory.
    fn thunk(&mut self, n: usize) -> FuncId {
        *self.thunks.entry(n).or_insert_with(|| {
            let sig = thunk_signature(&self.module);
            self.module.declare_function(&format!("thunk {n}"), Linkage::Local, &sig).unwrap()
        })
    }

    fn define_thunk(&mut self, n: usize, id: FuncId, again: &mut FunctionBuilderContext) {
        let mut context = Context::new();
        context.func.signature = thunk_signature(&self.module);
        let mut b = FunctionBuilder::new(&mut context.func, again);
        let start = b.create_block();
        b.append_block_params_for_function_params(start);
        b.switch_to_block(start);
        let [ctx, at, code] = b.block_params(start)[..] else { unreachable!() };
        let mut args = vec![ctx];
        for i in 0..n { args.push(b.ins().load(I64, trusted(), at, i as i32 * 8)) }
        let sig = b.import_signature(self.signature(n));
        let link = begin_link(&mut b, ctx);
        let call = b.ins().call_indirect(sig, code, &args);
        let out = b.inst_results(call)[0];
        end_link(&mut b, ctx, link);
        b.ins().return_(&[out]);
        b.seal_all_blocks();
        b.finalize(self.module.target_config());
        self.waiting.push((id, context, 0));
    }

    /// Lets the runtime call a function with its arguments in memory, or without
    /// one, a function value that stands there.
    fn entry(&mut self, i: Option<usize>, again: &mut FunctionBuilderContext) -> FuncId {
        if let Some(id) = self.entries.get(&i) { return *id }
        let mut context = Context::new();
        context.func.signature.call_conv = self.module.isa().default_call_conv();
        context.func.signature.params = vec![AbiParam::new(I64); 2];
        context.func.signature.returns = vec![AbiParam::new(I64)];
        let name = i.map_or("invoke".into(), |i| format!("entry {i}"));
        let id = self.module.declare_function(&name, Linkage::Local, &context.func.signature).unwrap();
        self.entries.insert(i, id);
        let mut b = FunctionBuilder::new(&mut context.func, again);
        let start = b.create_block();
        b.append_block_params_for_function_params(start);
        b.switch_to_block(start);
        let [ctx, at] = b.block_params(start) else { unreachable!() };
        let (ctx, at) = (*ctx, *at);
        let link = begin_link(&mut b, ctx);
        let call = if let Some(i) = i {
            let mut args = vec![ctx];
            for p in 0..self.funcs[i].params { args.push(b.ins().load(I64, trusted(), at, p as i32 * 8)) }
            let f = self.module.declare_func_in_func(self.ids[i], b.func);
            b.ins().call(f, &args)
        } else {
            let f = b.ins().load(I64, trusted(), at, 0);
            let code = b.ins().load(I64, trusted(), f, part(0));
            let sig = b.import_signature(self.signature(1));
            b.ins().call_indirect(sig, code, &[ctx, f])
        };
        let out = b.inst_results(call)[0];
        end_link(&mut b, ctx, link);
        b.ins().return_(&[out]);
        b.seal_all_blocks();
        b.finalize(self.module.target_config());
        self.waiting.push((id, context, 0));
        id
    }

    /// Lets the runtime call a function of C, whose arguments stand in memory. A word that is
    /// smaller for C is made so, and one that comes back is filled up again.
    fn to_c(&mut self, i: usize, f: &c::Function, again: &mut FunctionBuilderContext) -> FuncId {
        let own = self.module.isa().default_call_conv();
        let mut context = Context::new();
        context.func.signature = Signature::new(own);
        context.func.signature.params = vec![AbiParam::new(I64); 2];
        context.func.signature.returns = vec![AbiParam::new(I64)];
        let id = self.module.declare_function(&format!("c {i} {}", f.symbol), Linkage::Local, &context.func.signature).unwrap();
        let mut b = FunctionBuilder::new(&mut context.func, again);
        let start = b.create_block();
        b.append_block_params_for_function_params(start);
        b.switch_to_block(start);
        let (at, code) = (b.block_params(start)[0], b.block_params(start)[1]);
        let mut sig = Signature::new(own);
        let mut args = vec![];
        for (i, p) in f.params.iter().enumerate() {
            let w = b.ins().load(I64, trusted(), at, i as i32 * 8);
            let what = if p.way == Way::In { p.what } else { What::Pointer };
            let param = in_c(what).unwrap();
            args.push(match what {
                What::Double => b.ins().bitcast(F64, MemFlagsData::new(), w),
                What::Float => {
                    let v = b.ins().bitcast(F64, MemFlagsData::new(), w);
                    b.ins().fdemote(F32, v)
                }
                _ if param.value_type == I64 => w,
                _ => b.ins().ireduce(param.value_type, w),
            });
            sig.params.push(param);
        }
        sig.returns.extend(in_c(f.ret.what));
        let sig = b.import_signature(sig);
        let call = b.ins().call_indirect(sig, code, &args);
        let out = b.inst_results(call).first().copied();
        let out = match (f.ret.what, out) {
            (_, None) => b.ins().iconst(I64, 0),
            (What::Double, Some(v)) => b.ins().bitcast(I64, MemFlagsData::new(), v),
            (What::Float, Some(v)) => {
                let v = b.ins().fpromote(F64, v);
                b.ins().bitcast(I64, MemFlagsData::new(), v)
            }
            (What::Bool, Some(v)) => {
                let v = b.ins().icmp_imm_u(IntCC::NotEqual, v, 0);
                b.ins().uextend(I64, v)
            }
            (What::Whole { bits, signed }, Some(v)) if bits < 64 => if signed { b.ins().sextend(I64, v) } else { b.ins().uextend(I64, v) },
            (_, Some(v)) => v,
        };
        b.ins().return_(&[out]);
        b.seal_all_blocks();
        b.finalize(self.module.target_config());
        self.waiting.push((id, context, 0));
        id
    }

    fn function(&mut self, i: usize, shown: &HashMap<Str, String>, again: &mut FunctionBuilderContext) {
        // What others want to know about it stays.
        let Function { params, closure, ret, .. } = self.funcs[i];
        let f = std::mem::replace(&mut self.funcs[i], Function {
            name: "", file: "", line: 0, params, captures: vec![], closure, vars: vec![], ret, body: Expr { op: Op::Stop, ty: 0, line: 0 },
        });
        let file = self.file(f.file);
        let is_closure = f.closure > 0;
        let label = if profile::is_on() {
            // One without a name is called like the one around it.
            let name = f.name.to_string() + if is_closure { " ->" } else { "" };
            let file = shown.get(f.file).map_or(f.file, |f| f);
            self.label((name, if file.is_empty() { String::new() } else { format!("{file}:{}", f.line) }))
        } else { 0 };
        let mut context = Context::new();
        context.func.signature = self.signature(f.params + is_closure as usize);
        let mut b = FunctionBuilder::new(&mut context.func, again);
        let start = b.create_block();
        b.append_block_params_for_function_params(start);
        b.switch_to_block(start);
        let args = b.block_params(start).to_vec();
        let vars: Vec<Variable> = f.vars.iter().map(|_| b.declare_var(I64)).collect();
        let puts_off = puts_off(&f.body);
        let mut g = Builder {
            b, c: self, label, ctx: args[0], f: &f, vars, refs: HashMap::new(), scopes: vec![vec![]], temps: vec![], loops: vec![], mark: None, file,
        };
        let given = &args[1 + is_closure as usize..];
        for (v, a) in given.iter().enumerate() { g.define(v, *a) }
        g.line(f.line);
        g.check_stack(i, &args[1..]);
        g.check_turn();
        if is_closure {
            for (i, v) in f.captures.iter().enumerate() {
                let value = g.load(args[1], i + 1);
                g.keep(value, f.vars[*v]);
                g.define(*v, value);
            }
            g.let_go(args[1], f.closure);
        }
        if puts_off { g.mark = Some(g.rt("later_mark", &[])) }
        let out = g.expr(&f.body, !puts_off);
        let out = if ty(f.ret).counted { g.own(out, f.ret) } else {
            g.done(out, f.body.ty);
            out.v
        };
        g.leave(out);
        g.b.seal_all_blocks();
        let config = g.c.module.target_config();
        g.b.finalize(config);
        if self.dump { eprintln!("; {}\n{}", f.name, context.func.display()) }
        if file != 0 { self.known.insert(self.ids[i], (f.name, if is_closure { chain::Kind::Lambda } else { chain::Kind::Named }, file)); }
        self.waiting.push((self.ids[i], context, label));
    }

    /// A function that takes nothing along, as a value that never goes.
    fn wrap(&mut self, i: usize) -> i64 {
        if let Some((w, _)) = self.wraps.get(&i) { return *w }
        let sig = self.signature(self.funcs[i].params + 1);
        let id = self.module.declare_function(&format!("value {i}"), Linkage::Local, &sig).unwrap();
        let w = forever(|| heap::new(Kind::Parts, 0, 0, 8));
        self.wraps.insert(i, (w, id));
        w
    }

    /// Function values get themselves as their first argument, which this one leaves out.
    fn wrapper(&mut self, i: usize, id: FuncId, again: &mut FunctionBuilderContext) {
        let mut context = Context::new();
        context.func.signature = self.signature(self.funcs[i].params + 1);
        let mut b = FunctionBuilder::new(&mut context.func, again);
        let start = b.create_block();
        b.append_block_params_for_function_params(start);
        b.switch_to_block(start);
        let mut args = b.block_params(start).to_vec();
        args.remove(1);
        let f = self.module.declare_func_in_func(self.ids[i], b.func);
        b.ins().return_call(f, &args);
        b.seal_all_blocks();
        b.finalize(self.module.target_config());
        self.waiting.push((id, context, profile::HIDDEN));
    }
}

/// Where each call comes back to, and its line, where that is known.
fn lines_of_calls(code: &MachBufferFinalized) -> Box<[(u32, u32)]> {
    let mut lines = code.get_srclocs_sorted().iter().peekable();
    code.call_sites().filter_map(|c| {
        while lines.next_if(|l| l.end < c.ret_addr).is_some() {}
        lines.peek().filter(|l| l.start < c.ret_addr && l.loc.is_abs()).map(|l| (c.ret_addr, l.loc.as_abs().bits()))
    }).collect()
}

/// The runtime is going to call compiled code, so a profile has to find the way from there: see `profile::Link`.
fn begin_link(b: &mut FunctionBuilder, ctx: Value) -> Option<StackSlot> {
    if !profile::is_on() { return None }
    let link = b.create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, 24, 3));
    for i in 0..3 {
        let w = b.ins().load(I64, trusted(), ctx, TOP + i * 8);
        b.ins().stack_store(I64, w, link, i * 8);
    }
    let at = b.ins().stack_addr(I64, link, 0);
    b.ins().store(trusted(), at, ctx, TOP + 16);
    Some(link)
}

fn end_link(b: &mut FunctionBuilder, ctx: Value, link: Option<StackSlot>) {
    let Some(link) = link else { return };
    for i in 0..3 {
        let w = b.ins().stack_load(I64, I64, link, i * 8);
        b.ins().store(trusted(), w, ctx, TOP + i * 8);
    }
}

/// How C takes and gives something.
fn in_c(what: What) -> Option<AbiParam> {
    Some(match what {
        What::Nothing => return None,
        What::Whole { bits, signed } => {
            let p = AbiParam::new(match bits { 8 => I8, 16 => I16, 32 => I32, _ => I64 });
            if bits == 64 { p } else if signed { p.sext() } else { p.uext() }
        }
        What::Bool => AbiParam::new(I8).uext(),
        What::Double => AbiParam::new(F64),
        What::Float => AbiParam::new(F32),
        What::Text | What::Bytes | What::Pointer => AbiParam::new(I64),
    })
}

fn thunk_signature(module: &JITModule) -> Signature {
    let mut sig = Signature::new(module.isa().default_call_conv());
    sig.params = vec![AbiParam::new(I64); 3];
    sig.returns = vec![AbiParam::new(I64)];
    sig
}

/// Makes something that belongs to the program.
fn forever(f: impl FnOnce() -> i64) -> i64 {
    static mut LASTING: heap::Heap = heap::Heap::new();
    heap::with_heap(&raw mut LASTING, || {
        let w = f();
        heap::head(w).count = heap::FOREVER;
        w
    })
}

fn puts_off(e: &Expr) -> bool {
    let mut found = matches!(e.op, Op::Defer(_));
    tree::look(e, &mut |p| found |= puts_off(p));
    found
}

#[derive(Clone, Copy)]
struct Val {
    v: Value,
    owned: bool,
}

/// A name in a pattern, and the value it gets.
struct Named {
    name: usize,
    value: Value,
    part: Taken,
}

/// Which part of a value a name stands for. It is only made once the whole pattern fits.
enum Taken {
    All,
    /// A list without its first items.
    After(usize),
    /// What stands between known text or bytes.
    Between(&'static Around),
    /// Bytes from one place up to another.
    Bytes(Value, Value),
}

struct Loop {
    after: Block,
    next: Block,
    scopes: usize,
    temps: usize,
}

struct Builder<'a, 'c, 'f> {
    b: FunctionBuilder<'a>,
    c: &'c mut Compiler,
    label: u32, // for a profile
    ctx: Value,
    f: &'f Function,
    vars: Vec<Variable>,
    refs: HashMap<FuncId, FuncRef>,
    scopes: Vec<Vec<usize>>,
    temps: Vec<(Value, usize)>, // values that wait for the rest of an expression
    loops: Vec<Loop>,
    mark: Option<Value>, // what was put off before this function
    file: usize,
}

impl Builder<'_, '_, '_> {
    // ---- small steps

    fn int(&mut self, v: i64) -> Value {
        self.b.ins().iconst(I64, v)
    }

    fn load(&mut self, w: Value, i: usize) -> Value {
        self.b.ins().load(I64, trusted(), w, part(i))
    }

    fn store(&mut self, w: Value, i: usize, v: Value) {
        self.b.ins().store(trusted(), v, w, part(i));
    }

    fn rt(&mut self, name: &str, args: &[Value]) -> Value {
        let id = *self.c.runtime.get(name).unwrap_or_else(|| panic!("the runtime has no {name}"));
        let f = self.func(id);
        self.leads_to(name);
        let call = self.b.ins().call(f, args);
        self.b.inst_results(call)[0]
    }

    /// Has to come before every call that leaves compiled code, as a profile finds the way back with it.
    fn leads_to(&mut self, name: &str) {
        if !profile::is_on() { return }
        let to = self.c.label((format!("({})", name.replace("::", ".")), String::new()));
        let frame = self.b.ins().get_frame_pointer(I64);
        let calls = self.int((self.label as i64) << 32 | to as i64);
        self.b.ins().store(trusted(), frame, self.ctx, TOP);
        self.b.ins().store(trusted(), calls, self.ctx, TOP + 8);
    }

    fn func(&mut self, id: FuncId) -> FuncRef {
        if let Some(r) = self.refs.get(&id) { return *r }
        let r = self.c.module.declare_func_in_func(id, self.b.func);
        self.refs.insert(id, r);
        r
    }

    /// Remembers what runs, for a crash.
    /// The library leaves the place
    /// of whoever called it.
    fn at(&mut self, line: u32) {
        if self.file == 0 { return }
        let v = self.int((self.file as i64) << 32 | line as i64);
        self.b.ins().store(trusted(), v, self.ctx, PLACE);
    }

    /// Goes on in a new block if this holds.
    fn only_if(&mut self, cond: Value, other: Block) {
        let go = self.b.create_block();
        self.b.ins().brif(cond, go, &[], other, &[]);
        self.b.switch_to_block(go);
    }

    /// Does something that never comes back if this holds.
    fn fail_if(&mut self, cond: Value, line: u32, fail: impl FnOnce(&mut Self)) {
        let (bad, go) = (self.b.create_block(), self.b.create_block());
        self.b.set_cold_block(bad);
        self.b.ins().brif(cond, bad, &[], go, &[]);
        self.b.switch_to_block(bad);
        self.at(line);
        fail(self);
        self.b.ins().trap(TrapCode::unwrap_user(1));
        self.b.switch_to_block(go);
    }

    /// Nothing runs from here on, but there has to be a place for it.
    fn dead(&mut self) -> Val {
        let nowhere = self.b.create_block();
        self.b.switch_to_block(nowhere);
        self.nothing()
    }

    fn nothing(&mut self) -> Val {
        Val { v: self.int(0), owned: true }
    }

    fn slots(&mut self, values: &[Value]) -> Value {
        if values.is_empty() { return self.int(0) }
        let slot = self.b.create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, values.len() as u32 * 8, 3));
        for (i, v) in values.iter().enumerate() { self.b.ins().stack_store(I64, *v, slot, i as i32 * 8); }
        self.b.ins().stack_addr(I64, slot, 0)
    }

    /// Whoever has no more room calls itself again, on a larger stack.
    fn check_stack(&mut self, i: usize, args: &[Value]) {
        let sp = self.b.ins().get_stack_pointer(I64);
        let limit = self.b.ins().load(I64, trusted(), self.ctx, STACK_LIMIT);
        let over = self.b.ins().icmp(IntCC::UnsignedLessThan, sp, limit);
        let (full, go) = (self.b.create_block(), self.b.create_block());
        self.b.set_cold_block(full);
        self.b.ins().brif(over, full, &[], go, &[]);
        self.b.switch_to_block(full);
        self.at(self.f.line);
        // Nobody else gets down there before they are read.
        let at = self.b.ins().iadd_imm_s(sp, -FURTHER_DOWN);
        for (i, a) in args.iter().enumerate() { self.b.ins().store(trusted(), *a, at, i as i32 * 8); }
        let thunk = self.c.thunk(args.len());
        let (thunk, code) = (self.func(thunk), self.func(self.c.ids[i]));
        let (thunk, code) = (self.b.ins().func_addr(I64, thunk), self.b.ins().func_addr(I64, code));
        self.line(self.f.line | chain::GROWS);
        let out = self.rt("grow", &[thunk, code, at]);
        self.line(self.f.line);
        self.b.ins().return_(&[out]);
        self.b.switch_to_block(go);
    }

    fn check_turn(&mut self) {
        let fuel = self.b.ins().load(I64, trusted(), self.ctx, FUEL);
        let fuel = self.b.ins().iadd_imm_s(fuel, -1);
        self.b.ins().store(trusted(), fuel, self.ctx, FUEL);
        let over = self.b.ins().icmp_imm_s(IntCC::SignedLessThan, fuel, 0);
        let (turn, go) = (self.b.create_block(), self.b.create_block());
        self.b.set_cold_block(turn);
        self.b.ins().brif(over, turn, &[], go, &[]);
        self.b.switch_to_block(turn);
        self.at(self.f.line);
        self.rt("turn", &[]);
        self.b.ins().jump(go, &[]);
        self.b.switch_to_block(go);
    }

    // ---- who holds what

    /// Values of this type may also be small numbers.
    fn has_small(t: usize) -> bool {
        shapes(base(t)).iter().any(|s| s.fields.is_empty())
    }

    fn if_object(&mut self, v: Value, f: impl FnOnce(&mut Self)) {
        let (yes, go) = (self.b.create_block(), self.b.create_block());
        let object = self.b.ins().icmp_imm_u(IntCC::UnsignedGreaterThanOrEqual, v, heap::SMALL);
        self.b.ins().brif(object, yes, &[], go, &[]);
        self.b.switch_to_block(yes);
        f(self);
        self.b.ins().jump(go, &[]);
        self.b.switch_to_block(go);
    }

    fn keep(&mut self, v: Value, t: usize) {
        if !ty(t).counted { return }
        let more = |g: &mut Self| {
            let n = g.b.ins().load(I64, trusted(), v, COUNT);
            // What belongs to the program is shared by all threads, and never written to.
            let counts = g.b.ins().icmp_imm_s(IntCC::SignedGreaterThan, n, 0);
            let (yes, go) = (g.b.create_block(), g.b.create_block());
            g.b.ins().brif(counts, yes, &[], go, &[]);
            g.b.switch_to_block(yes);
            let n = g.b.ins().iadd_imm_s(n, 1);
            g.b.ins().store(trusted(), n, v, COUNT);
            g.b.ins().jump(go, &[]);
            g.b.switch_to_block(go);
        };
        if Self::has_small(t) { self.if_object(v, more) } else { more(self) }
    }

    /// Whether this is known to be 0, as after a name handed its value on.
    fn is_gone(&self, v: Value) -> bool {
        let ValueDef::Result(inst, _) = self.b.func.dfg.value_def(v) else { return false };
        matches!(self.b.func.dfg.insts[inst], InstructionData::UnaryImm { opcode: Opcode::Iconst, imm } if imm.bits() == 0)
    }

    fn let_go(&mut self, v: Value, t: usize) {
        if !ty(t).counted || self.is_gone(v) { return }
        self.if_object(v, |g| {
            let n = g.b.ins().load(I64, trusted(), v, COUNT);
            let many = g.b.ins().icmp_imm_s(IntCC::SignedGreaterThan, n, 1);
            let [less, one, last, go] = [(); 4].map(|_| g.b.create_block());
            g.b.ins().brif(many, less, &[], one, &[]);
            g.b.switch_to_block(less);
            let n1 = g.b.ins().iadd_imm_s(n, -1);
            g.b.ins().store(trusted(), n1, v, COUNT);
            g.b.ins().jump(go, &[]);
            g.b.switch_to_block(one);
            let is_last = g.b.ins().icmp_imm_s(IntCC::Equal, n, 1);
            g.b.ins().brif(is_last, last, &[], go, &[]);
            g.b.switch_to_block(last);
            g.destroy(v, t);
            g.b.ins().jump(go, &[]);
            g.b.switch_to_block(go);
        });
    }

    fn own(&mut self, v: Val, t: usize) -> Value {
        if !v.owned { self.keep(v.v, t) }
        v.v
    }

    fn done(&mut self, v: Val, t: usize) {
        if v.owned { self.let_go(v.v, t) }
    }

    /// Gives a name a value, which it owns from here on.
    fn define(&mut self, v: usize, value: Value) {
        self.b.def_var(self.vars[v], value);
        self.scopes.last_mut().unwrap().push(v);
    }

    fn let_go_of(&mut self, names: &[usize]) {
        for v in names.iter().rev() {
            if ty(self.f.vars[*v]).counted {
                let value = self.b.use_var(self.vars[*v]);
                self.let_go(value, self.f.vars[*v]);
            }
        }
    }

    fn end_scope(&mut self) {
        let names = self.scopes.pop().unwrap();
        self.let_go_of(&names);
    }

    /// Lets go of everything down to a place outside, without forgetting it: the
    /// code after this still needs it.
    fn let_go_down_to(&mut self, scopes: usize, temps: usize) {
        for (v, t) in self.temps[temps..].to_vec().into_iter().rev() { self.let_go(v, t) }
        let names: Vec<usize> = self.scopes[scopes..].concat();
        self.let_go_of(&names);
    }

    /// Leaves the function with a value that it owns.
    fn leave(&mut self, v: Value) {
        self.let_go_down_to(0, 0);
        if let Some(mark) = self.mark { self.rt("run_later", &[mark]); }
        self.b.ins().return_(&[v]);
    }

    // ---- several values

    /// Whether working it out can neither hand on a value nor end one.
    fn is_plain(e: &Expr) -> bool {
        match &e.op {
            Op::Int(_) | Op::Text(_) | Op::Bytes(_) | Op::Decimal(_) | Op::Var(_, false) | Op::State(_, false) | Op::Global(_) | Op::Function(_) => true,
            Op::Get(e, _) | Op::Same(e) => Self::is_plain(e),
            _ => false,
        }
    }

    /// Works out expressions one after the other. Those that are taken are owned.
    fn values(&mut self, list: &[&Expr], taken: impl Fn(usize) -> bool) -> Vec<Val> {
        let before = self.temps.len();
        let mut out = vec![];
        for (i, e) in list.iter().enumerate() {
            let mut v = self.expr(e, false);
            // What a later one does must not end a value that only a name holds.
            if !v.owned && ty(e.ty).counted && (taken(i) || !list[i + 1..].iter().all(|e| Self::is_plain(e))) {
                self.keep(v.v, e.ty);
                v.owned = true;
            }
            if v.owned && ty(e.ty).counted { self.temps.push((v.v, e.ty)) }
            out.push(v);
        }
        self.temps.truncate(before);
        out
    }

    fn owned(&mut self, list: &[Expr]) -> Vec<Value> {
        self.values(&list.iter().collect::<Vec<_>>(), |_| true).into_iter().map(|v| v.v).collect()
    }

    /// Calls something that leaves these values with us, and lets go of them.
    fn borrowing(&mut self, list: &[&Expr], line: u32, call: impl FnOnce(&mut Self, &[Value]) -> Value) -> Value {
        let given = self.values(list, |_| false);
        self.at(line);
        let out = call(self, &given.iter().map(|v| v.v).collect::<Vec<_>>());
        for (v, e) in given.iter().zip(list).rev() { self.done(*v, e.ty) }
        out
    }

    // ---- expressions

    /// If it stands at the very end of the function, a call takes the place of this one.
    fn expr(&mut self, e: &Expr, last: bool) -> Val {
        let around = self.b.srcloc();
        self.line(e.line);
        let out = self.value(e, last);
        self.b.set_srcloc(around);
        out
    }

    /// What comes next belongs to this line, for the chain of a crash. It costs nothing when the program runs.
    fn line(&mut self, line: u32) {
        if self.file != 0 && line != 0 { self.b.set_srcloc(SourceLoc::new(line)) }
    }

    fn value(&mut self, e: &Expr, last: bool) -> Val {
        let owned = |v| Val { v, owned: true };
        let line = e.line;
        match &e.op {
            Op::Int(n) => owned(self.int(*n)),
            Op::Text(s) => {
                let w = forever(|| text::make(s));
                Val { v: self.int(w), owned: false }
            }
            Op::Bytes(b) => {
                let w = forever(|| bytes::forever(b));
                Val { v: self.int(w), owned: false }
            }
            Op::Decimal(s) => {
                let w = forever(|| decimal::Decimal::parse(s).unwrap().write());
                Val { v: self.int(w), owned: false }
            }
            Op::Var(v, handed) => {
                let value = self.b.use_var(self.vars[*v]);
                if *handed && ty(e.ty).counted {
                    let gone = self.int(0);
                    self.b.def_var(self.vars[*v], gone);
                }
                Val { v: value, owned: *handed }
            }
            Op::State(i, handed) => {
                let state = self.b.ins().load(I64, trusted(), self.ctx, STATE);
                let v = self.b.ins().load(I64, trusted(), state, *i as i32 * 8);
                if *handed && ty(e.ty).counted {
                    let gone = self.int(0);
                    self.b.ins().store(trusted(), gone, state, *i as i32 * 8);
                }
                Val { v, owned: *handed }
            }
            Op::SetState(i, value) => {
                let v = self.expr(value, false);
                let v = self.own(v, value.ty);
                let state = self.b.ins().load(I64, trusted(), self.ctx, STATE);
                self.b.ins().store(trusted(), v, state, *i as i32 * 8);
                self.nothing()
            }
            Op::Next(i, value) => {
                let v = self.expr(value, false);
                let v = self.own(v, value.ty);
                let i = self.int(*i as i64);
                self.rt("next_state", &[i, v]);
                self.nothing()
            }
            Op::Global(i) => {
                let all = self.int(&raw const actors::GLOBALS as i64);
                let all = self.b.ins().load(I64, trusted(), all, 0);
                Val { v: self.b.ins().load(I64, trusted(), all, *i as i32 * 8), owned: false }
            }
            Op::SetGlobal(i, value) => {
                let v = self.expr(value, false);
                let v = self.own(v, value.ty);
                let i = self.int(*i as i64);
                self.rt("set_global", &[i, v]);
                self.nothing()
            }
            Op::Own => owned(self.rt("own_address", &[])),
            Op::Function(i) => {
                let w = self.c.wrap(*i);
                Val { v: self.int(w), owned: false }
            }
            Op::Lambda(i, along) => {
                let values = self.owned(along);
                let closure = self.c.funcs[*i].closure;
                let (n, t, tag) = (self.int(values.len() as i64 + 1), self.int(closure as i64), self.int(0));
                let w = self.rt("make", &[n, t, tag]);
                let f = self.func(self.c.ids[*i]);
                let code = self.b.ins().func_addr(I64, f);
                self.store(w, 0, code);
                for (i, v) in values.into_iter().enumerate() { self.store(w, i + 1, v) }
                owned(w)
            }
            Op::Call(i, args) => {
                let mut given = vec![self.ctx];
                given.extend(self.owned(args));
                if self.c.funcs[*i].file.is_empty() { self.at(line) }
                let f = self.func(self.c.ids[*i]);
                // Whoever wants nothing back does not look at what comes.
                if last && self.temps.is_empty() && (self.f.ret == self.c.funcs[*i].ret || !ty(self.f.ret).counted && !ty(self.c.funcs[*i].ret).counted) {
                    self.let_go_down_to(0, 0);
                    self.b.ins().return_call(f, &given);
                    return self.dead();
                }
                let call = self.b.ins().call(f, &given);
                owned(self.b.inst_results(call)[0])
            }
            Op::CallValue(callee, args) => {
                let mut list = vec![&**callee];
                list.extend(args);
                let values: Vec<Value> = self.values(&list, |_| true).into_iter().map(|v| v.v).collect();
                let code = self.load(values[0], 0);
                let sig = self.b.import_signature(self.c.signature(values.len()));
                let given = [&[self.ctx], &values[..]].concat();
                if last && self.temps.is_empty() && ty(self.f.ret).counted == ty(e.ty).counted {
                    self.let_go_down_to(0, 0);
                    self.b.ins().return_call_indirect(sig, code, &given);
                    return self.dead();
                }
                let call = self.b.ins().call_indirect(sig, code, &given);
                owned(self.b.inst_results(call)[0])
            }
            Op::Runtime(name, args) => self.library(name, args, e),
            Op::C(i, args) => owned(self.borrowing(&args.iter().collect::<Vec<_>>(), line, |g, v| {
                let (i, p, t) = (g.int(*i as i64), g.slots(v), g.int(e.ty as i64));
                g.rt("c::call", &[i, p, t])
            })),
            Op::Make(tag, parts) => {
                if parts.is_empty() { return owned(self.int(*tag as i64 + 1)) }
                let values: Vec<Value> = self.values(&parts.iter().map(|p| &p.1).collect::<Vec<_>>(), |_| true).into_iter().map(|v| v.v).collect();
                let w = self.make(parts.len(), e.ty, *tag);
                for ((i, _), v) in parts.iter().zip(values) { self.store(w, *i, v) }
                owned(w)
            }
            Op::Get(object, places) => {
                let w = self.expr(object, false);
                let v = if places.iter().all(|p| *p == places[0]) {
                    self.load(w.v, places[0])
                } else {
                    let at = self.place(w.v, places);
                    self.b.ins().load(I64, trusted(), at, 0)
                };
                if !w.owned { return Val { v, owned: false } }
                self.keep(v, e.ty);
                self.let_go(w.v, object.ty);
                owned(v)
            }
            Op::With(object, places, values) => {
                let mut list = vec![&**object];
                list.extend(values);
                let given = self.values(&list, |_| true);
                let w = self.rt("values::unique", &[given[0].v]);
                for (i, (v, value)) in given[1..].iter().zip(values).enumerate() {
                    let places: Vec<usize> = places.iter().map(|p| p[i]).collect();
                    let at = self.place(w, &places);
                    let old = self.b.ins().load(I64, trusted(), at, 0);
                    self.b.ins().store(trusted(), v.v, at, 0);
                    self.let_go(old, value.ty);
                }
                owned(w)
            }
            Op::List(items, rest) => {
                let mut list: Vec<&Expr> = items.iter().collect();
                list.extend(rest.as_deref());
                let mut values: Vec<Value> = self.values(&list, |_| true).into_iter().map(|v| v.v).collect();
                let rest = rest.as_ref().map(|_| values.pop().unwrap());
                let (n, t, p) = (self.int(values.len() as i64), self.int(base(e.ty) as i64), self.slots(&values));
                owned(match rest {
                    Some(rest) => self.rt("list::prepend", &[p, n, rest]),
                    None => self.rt("list_of", &[t, p, n]),
                })
            }
            Op::Map(pairs) => {
                let (t, n) = (self.int(base(e.ty) as i64), self.int(pairs.len() as i64));
                let mut w = self.rt("new_map", &[t, n]);
                for (k, v) in pairs {
                    self.temps.push((w, e.ty));
                    let given = self.values(&[k, v], |_| true);
                    self.temps.pop();
                    w = self.rt("map::put", &[w, given[0].v, given[1].v]);
                }
                owned(w)
            }
            Op::Binary(op, a, b) => self.binary(op, a, b, e),
            Op::Negative(a) => {
                let t = base(e.ty);
                match ty(t).form {
                    Form::Decimal => owned(self.borrowing(&[a], line, |g, v| g.rt("decimal_negative", v))),
                    Form::Float => {
                        let v = self.expr(a, false).v;
                        let v = self.float(v);
                        let v = self.b.ins().fneg(v);
                        owned(self.word(v))
                    }
                    _ => {
                        let v = self.expr(a, false).v;
                        let zero = self.int(0);
                        owned(self.arithmetic("-", zero, v, t, line))
                    }
                }
            }
            Op::Not(a) => {
                let v = self.expr(a, false).v;
                owned(self.b.ins().bxor_imm_u(v, 1))
            }
            Op::Widen(a) => {
                if let Form::Decimal = ty(base(e.ty)).form {
                    let t = self.int(a.ty as i64);
                    return owned(self.borrowing(&[a], line, |g, v| g.rt("decimal_of", &[v[0], t])));
                }
                let v = self.expr(a, false).v;
                let v = self.b.ins().fcvt_from_sint(F64, v);
                owned(self.word(v))
            }
            Op::Same(a) => self.expr(a, last),
            Op::Block(body) => self.block(body, e.ty, last),
            Op::If(cond, then, other) => {
                let c = self.expr(cond, false).v;
                let (yes, no, meet) = (self.b.create_block(), self.b.create_block(), self.b.create_block());
                self.b.append_block_param(meet, I64);
                self.b.ins().brif(c, yes, &[], no, &[]);
                self.b.switch_to_block(yes);
                self.branch(then, e.ty, meet, last);
                self.b.switch_to_block(no);
                match other {
                    Some(other) => self.branch(other, e.ty, meet, last),
                    None => {
                        let v = self.int(0);
                        self.b.ins().jump(meet, &[BlockArg::Value(v)]);
                    }
                }
                self.b.switch_to_block(meet);
                owned(self.b.block_params(meet)[0])
            }
            Op::Match(subjects, arms) => {
                // A condition may hand on what a later branch still looks at.
                let own = arms.iter().any(|a| a.when.is_some());
                let given = self.values(&subjects.iter().collect::<Vec<_>>(), |_| own);
                let kinds: Vec<usize> = subjects.iter().map(|s| s.ty).collect();
                let meet = self.b.create_block();
                self.b.append_block_param(meet, I64);
                let nowhere = self.b.create_block();
                self.arms(arms, &given, &kinds, e.ty, meet, nowhere, last);
                self.b.switch_to_block(nowhere);
                self.at(line);
                self.rt("no_branch", &[]);
                self.b.ins().trap(TrapCode::unwrap_user(1));
                self.b.switch_to_block(meet);
                owned(self.b.block_params(meet)[0])
            }
            Op::Try(value, leave) => {
                let v = self.expr(value, false);
                let v = self.own(v, value.ty);
                let (good, bad) = (self.b.create_block(), self.b.create_block());
                let from = base(value.ty);
                let is_option = shapes(from)[1].fields.is_empty();
                let ok = if is_option {
                    self.b.ins().icmp_imm_u(IntCC::UnsignedGreaterThanOrEqual, v, heap::SMALL)
                } else {
                    let tag = self.tag(v);
                    self.b.ins().icmp_imm_s(IntCC::Equal, tag, 0)
                };
                self.b.ins().brif(ok, good, &[], bad, &[]);
                self.b.switch_to_block(bad);
                let out = if is_option || base(*leave) == from { v } else {
                    let error = self.load(v, 0);
                    self.keep(error, shapes(from)[1].fields[0].1);
                    self.let_go(v, value.ty);
                    let w = self.make(1, *leave, 1);
                    self.store(w, 0, error);
                    w
                };
                self.leave(out);
                self.b.switch_to_block(good);
                let inner = self.load(v, 0);
                self.keep(inner, e.ty);
                self.let_go(v, value.ty);
                owned(inner)
            }
            Op::Address(reg, name) => {
                let v = self.expr(name, false);
                let v = self.own(v, name.ty);
                self.at(line);
                let reg = self.int(*reg as i64);
                owned(self.rt("address", &[reg, v]))
            }
            Op::Registered(reg) => {
                let (reg, t) = (self.int(*reg as i64), self.int(e.ty as i64));
                owned(self.rt("registered", &[reg, t]))
            }
            Op::Plan(actor, children) => {
                let (spec, zero) = (self.int(*actor as i64), self.int(0));
                let plan = self.rt("plan", &[spec, zero, zero]);
                for c in children {
                    let mut list: Vec<&Expr> = c.args.iter().collect();
                    list.extend(&c.address);
                    let given = self.values(&list, |_| false);
                    self.at(c.line);
                    let at = if c.address.is_some() { given.last().unwrap().v } else { zero };
                    let child = self.plan(c.actor, &given[..c.args.len()], &c.args);
                    let restart = self.int(c.restart);
                    self.rt("plan_child", &[plan, child, at, restart]);
                    for (v, e) in given.iter().zip(list).rev() { self.done(*v, e.ty) }
                }
                owned(plan)
            }
            Op::Spawn(actor, args, address, under, unless_taken) => {
                let mut list: Vec<&Expr> = args.iter().collect();
                list.extend(address.as_deref());
                list.extend(under.as_deref());
                let given = self.values(&list, |_| false);
                self.at(line);
                let plan = self.plan(*actor, &given[..args.len()], args);
                self.at(line);
                let mut more = given[args.len()..].iter().map(|v| v.v);
                let zero = self.int(0);
                let at = if address.is_some() { more.next().unwrap() } else { zero };
                let under = if under.is_some() { more.next().unwrap() } else { zero };
                let unless_taken = self.int(*unless_taken as i64);
                let out = self.rt("spawn", &[plan, at, under, unless_taken]);
                for (v, e) in given.iter().zip(list).rev() { self.done(*v, e.ty) }
                owned(out)
            }
            Op::SpawnFunction(f, name) => {
                let v = self.expr(f, false);
                let v = self.own(v, f.ty);
                let name = self.int(forever(|| text::make(name)));
                owned(self.rt("spawn_function", &[v, name]))
            }
            Op::Delegate(f, name, t) => {
                let v = self.expr(f, false);
                let v = self.own(v, f.ty);
                let (name, t) = (self.int(forever(|| text::make(name))), self.int(*t as i64));
                self.rt("delegate", &[v, name, t]);
                self.nothing()
            }
            Op::Send(m) => {
                self.message("send", m, line, 0);
                self.nothing()
            }
            Op::Ask(m) => owned(self.message("ask", m, line, -1)),
            Op::Watch(link, who) => {
                self.borrowing(&[who], line, |g, v| {
                    let link = g.int(*link as i64);
                    g.rt("watch", &[v[0], link])
                });
                self.nothing()
            }
            Op::Receive(down, arms, limit, after) => self.receive(*down, arms, limit.as_deref(), after.as_deref(), e),
            Op::Let(name, value) => {
                let v = self.expr(value, false);
                match name {
                    Some(name) => {
                        let v = self.own(v, value.ty);
                        self.define(*name, v);
                    }
                    None => self.done(v, value.ty),
                }
                self.nothing()
            }
            Op::Take(ways, value) => {
                let v = self.expr(value, false);
                let go = self.b.create_block();
                let depth = self.scopes.last().unwrap().len();
                for pattern in ways {
                    let next = self.b.create_block();
                    let mut names = vec![];
                    self.fits(pattern, v.v, value.ty, next, &mut names);
                    self.scopes.last_mut().unwrap().truncate(depth);
                    self.name(names);
                    self.done(v, value.ty);
                    self.b.ins().jump(go, &[]);
                    self.b.switch_to_block(next);
                }
                self.b.ins().trap(TrapCode::unwrap_user(1)); // the checker knows that it always fits
                self.b.switch_to_block(go);
                self.nothing()
            }
            Op::Return(value) => {
                let v = match value {
                    Some(value) => {
                        let v = self.expr(value, self.mark.is_none());
                        if ty(self.f.ret).counted { self.own(v, value.ty) } else {
                            self.done(v, value.ty);
                            v.v
                        }
                    }
                    None => self.int(0),
                };
                self.leave(v);
                self.dead()
            }
            Op::Defer(f) => {
                let v = self.expr(f, false);
                let v = self.own(v, f.ty);
                self.rt("put_off", &[v]);
                self.nothing()
            }
            Op::Note(at) => {
                let (one, at) = (self.b.ins().iconst(I8, 1), self.int(*at));
                self.b.ins().store(trusted(), one, at, 0);
                self.nothing()
            }
            Op::Stop => {
                self.rt("stop", &[]);
                self.b.ins().trap(TrapCode::unwrap_user(1));
                self.dead()
            }
            Op::Break | Op::Continue => {
                let l = self.loops.last().unwrap();
                let (to, scopes, temps) = (if let Op::Break = e.op { l.after } else { l.next }, l.scopes, l.temps);
                self.let_go_down_to(scopes, temps);
                self.b.ins().jump(to, &[]);
                self.dead()
            }
            Op::While(cond, body) => {
                let l = self.start_loop();
                self.b.ins().jump(l.next, &[]);
                self.b.switch_to_block(l.next);
                self.check_turn();
                let (next, after) = (l.next, l.after);
                self.loops.push(l);
                if let Some(cond) = cond {
                    let c = self.expr(cond, false).v;
                    self.only_if(c, after);
                }
                let v = self.expr(body, false);
                self.done(v, body.ty);
                self.b.ins().jump(next, &[]);
                self.loops.pop();
                self.b.switch_to_block(after);
                self.nothing()
            }
            Op::Range { index, item, from, to, body } => self.range(*index, *item, from, to, body),
            Op::Each { index, item, over, body } => self.each(*index, *item, over, body),
        }
    }

    fn block(&mut self, body: &[Expr], t: usize, last: bool) -> Val {
        self.scopes.push(vec![]);
        let mut out = self.nothing();
        for (i, e) in body.iter().enumerate() {
            let is_last = i + 1 == body.len();
            let v = self.expr(e, last && is_last);
            if is_last && ty(t).counted {
                out = Val { v: self.own(v, e.ty), owned: true };
            } else {
                self.done(v, e.ty);
                if is_last { out = Val { v: v.v, owned: true } }
            }
        }
        self.end_scope();
        out
    }

    /// One way through an if or a match, which gives its value to where they meet.
    fn branch(&mut self, e: &Expr, t: usize, meet: Block, last: bool) {
        let v = self.expr(e, last);
        let v = if ty(t).counted { self.own(v, e.ty) } else {
            self.done(v, e.ty);
            v.v
        };
        self.b.ins().jump(meet, &[BlockArg::Value(v)]);
    }

    /// A new object with n parts. It takes the memory of one that went, and asks the runtime if there is none.
    fn make(&mut self, n: usize, t: usize, tag: usize) -> Value {
        let (class, t) = (class_of(n), base(t));
        let slow = |g: &mut Self| {
            let (n, t, tag) = (g.int(n as i64), g.int(t as i64), g.int(tag as i64));
            g.rt("make", &[n, t, tag])
        };
        let [look, take, none, go] = [(); 4].map(|_| self.b.create_block());
        self.b.append_block_param(go, I64);
        self.b.set_cold_block(none);
        self.if_free(class, look, none);
        self.b.switch_to_block(look);
        let last = self.free_place(class);
        let w = self.b.ins().load(I64, trusted(), last, 0);
        self.b.ins().brif(w, take, &[], none, &[]);
        self.b.switch_to_block(take);
        let before = self.b.ins().load(I64, trusted(), w, 0);
        self.b.ins().store(trusted(), before, last, 0);
        // The whole head at once: the count, and then the type, the shape, the class and the kind.
        let (one, head) = (self.int(1), self.int(t as i64 | (tag as i64) << 32 | (class as i64) << 48 | (Kind::Parts as i64) << 56));
        self.b.ins().store(trusted(), one, w, COUNT);
        self.b.ins().store(trusted(), head, w, TYPE);
        self.b.ins().jump(go, &[BlockArg::Value(w)]);
        self.b.switch_to_block(none);
        let w = slow(self);
        self.b.ins().jump(go, &[BlockArg::Value(w)]);
        self.b.switch_to_block(go);
        self.b.block_params(go)[0]
    }

    /// Whether this heap has a place for what it gets back of a class.
    fn if_free(&mut self, class: usize, yes: Block, no: Block) {
        // The runtime never makes a place for the large ones.
        let classes = self.b.ins().load(I64, trusted(), self.ctx, HEAP_AT + offset_of!(Heap, classes) as i32);
        let is = self.b.ins().icmp_imm_u(IntCC::UnsignedGreaterThan, classes, class as i64);
        self.b.ins().brif(is, yes, &[], no, &[]);
    }

    /// Where the last object is that this heap got back of a class.
    fn free_place(&mut self, class: usize) -> Value {
        let free = self.b.ins().load(I64, trusted(), self.ctx, HEAP_AT + offset_of!(Heap, free) as i32);
        self.b.ins().iadd_imm_s(free, class as i64 * 8)
    }

    /// Ends an object that nobody holds any more. If nothing in it counts, its memory is all there is to give back.
    fn destroy(&mut self, w: Value, t: usize) {
        let all = shapes(base(t));
        let mut classes = all.iter().filter(|s| !s.fields.is_empty()).map(|s| class_of(s.fields.len()));
        match classes.next() {
            Some(class) if classes.all(|c| c == class) && !all.iter().any(|s| s.fields.iter().any(|f| ty(f.1).counted)) => self.give_back(w, class, "values::destroy"),
            _ => { self.rt("values::destroy", &[w]); }
        }
    }

    /// Gives the memory of an object back. The runtime function does the same where that is not so quick.
    fn give_back(&mut self, w: Value, class: usize, or: &str) {
        let [quick, slow, go] = [(); 3].map(|_| self.b.create_block());
        self.b.set_cold_block(slow);
        self.if_free(class, quick, slow);
        self.b.switch_to_block(quick);
        let last = self.free_place(class);
        let before = self.b.ins().load(I64, trusted(), last, 0);
        self.b.ins().store(trusted(), before, w, 0);
        self.b.ins().store(trusted(), w, last, 0);
        self.b.ins().jump(go, &[]);
        self.b.switch_to_block(slow);
        self.rt(or, &[w]);
        self.b.ins().jump(go, &[]);
        self.b.switch_to_block(go);
    }

    fn tag(&mut self, w: Value) -> Value {
        self.b.ins().uload16(I64, trusted(), w, TAG)
    }

    /// The address of a part that stands somewhere else in every shape.
    fn place(&mut self, w: Value, places: &[usize]) -> Value {
        let mut at = self.int(places[0] as i64);
        if places.iter().any(|p| *p != places[0]) {
            let tag = self.tag(w);
            for (i, p) in places.iter().enumerate().skip(1) {
                let is = self.b.ins().icmp_imm_s(IntCC::Equal, tag, i as i64);
                let p = self.int(*p as i64);
                at = self.b.ins().select(is, p, at);
            }
        }
        let bytes = self.b.ins().ishl_imm_u(at, 3);
        let at = self.b.ins().iadd(w, bytes);
        self.b.ins().iadd_imm_s(at, heap::HEAD as i64)
    }

    fn plan(&mut self, actor: usize, given: &[Val], args: &[Expr]) -> Value {
        if let Some(init) = self.c.supervisors.get(&actor).copied() {
            let mut all = vec![self.ctx];
            for (v, e) in given.iter().zip(args) {
                self.keep(v.v, e.ty);
                all.push(v.v);
            }
            let f = self.func(self.c.ids[init]);
            let call = self.b.ins().call(f, &all);
            return self.b.inst_results(call)[0];
        }
        let p = self.slots(&given.iter().map(|v| v.v).collect::<Vec<_>>());
        let (spec, n) = (self.int(actor as i64), self.int(given.len() as i64));
        self.rt("plan", &[spec, p, n])
    }

    fn message(&mut self, how: &str, m: &Message, line: u32, no_time: i64) -> Value {
        let list: Vec<&Expr> = [&*m.to].into_iter().chain(&m.args).chain(m.time.as_deref()).collect();
        self.borrowing(&list, line, |g, v| {
            let n = m.args.len();
            let time = if m.time.is_some() {
                let zero = g.int(0);
                g.b.ins().smax(v[n + 1], zero)
            } else {
                g.int(no_time)
            };
            let p = g.slots(&v[1..=n]);
            let (spec, tag, n) = (g.int(m.actor as i64), g.int(m.handler as i64), g.int(n as i64));
            g.rt(how, &[v[0], spec, tag, p, n, time])
        })
    }

    // ---- branches

    /// Tries branches in their order. Whatever is left goes nowhere.
    fn arms(&mut self, arms: &[Arm], given: &[Val], kinds: &[usize], t: usize, meet: Block, nowhere: Block, last: bool) {
        let temps = self.temps.len();
        // Where each way of a branch begins, and what comes after the last one.
        let count = arms.iter().map(|a| a.ways.len()).sum::<usize>();
        let heads: Vec<Block> = (0..=count).map(|_| self.b.create_block()).collect();
        self.look_up(arms, given, kinds, &heads);
        let mut head = 0;
        for a in arms {
            // Several ways lead to one body, and each gives the names their values.
            let body = if a.ways.len() > 1 { Some(self.b.create_block()) } else { None };
            for (n, way) in a.ways.iter().enumerate() {
                self.b.switch_to_block(heads[head]);
                head += 1;
                let next = heads[head];
                let mut names = vec![];
                for ((p, v), t) in way.iter().zip(given).zip(kinds) { self.fits(p, v.v, *t, next, &mut names) }
                self.scopes.push(vec![]);
                let hands_on = a.when.is_none() && given.iter().any(|v| v.owned);
                if hands_on {
                    for ((p, v), t) in way.iter().zip(given).zip(kinds) {
                        if v.owned { self.hand_on(p, v.v, *t, &names) } else { self.hold_names(p, &names) }
                    }
                    self.scopes.last_mut().unwrap().extend(names.iter().map(|n| n.name));
                } else {
                    self.name(names);
                }
                if let Some(when) = &a.when {
                    let owned: Vec<_> = given.iter().zip(kinds).filter(|(v, t)| v.owned && ty(**t).counted).map(|(v, t)| (v.v, *t)).collect();
                    self.temps.extend(owned);
                    let c = self.expr(when, false).v;
                    self.temps.truncate(temps);
                    let (go, no) = (self.b.create_block(), self.b.create_block());
                    self.b.ins().brif(c, go, &[], no, &[]);
                    self.b.switch_to_block(no);
                    let names = self.scopes.last().unwrap().clone();
                    self.let_go_of(&names);
                    self.b.ins().jump(next, &[]);
                    self.b.switch_to_block(go);
                }
                // From here on only the names matter, so what nobody else holds can be used again.
                if !hands_on { for (v, t) in given.iter().zip(kinds) { self.done(*v, *t) } }
                if let Some(body) = body {
                    self.b.ins().jump(body, &[]);
                    if n + 1 < a.ways.len() { self.scopes.pop(); }
                }
            }
            if let Some(body) = body { self.b.switch_to_block(body) }
            let v = self.expr(&a.body, last);
            let v = if ty(t).counted { self.own(v, a.body.ty) } else {
                self.done(v, a.body.ty);
                v.v
            };
            self.end_scope();
            self.b.ins().jump(meet, &[BlockArg::Value(v)]);
        }
        self.b.switch_to_block(heads[count]);
        self.b.ins().jump(nowhere, &[]);
    }

    /// Goes to the first branch that can fit. Where very many of them ask for different shapes or numbers, that
    /// one is found at once.
    fn look_up(&mut self, arms: &[Arm], given: &[Val], kinds: &[usize], heads: &[Block]) {
        /// What a pattern asks for, or nothing if it takes any value.
        fn key(p: &Pattern) -> Result<Option<i64>, ()> {
            match p {
                Pattern::Any | Pattern::Bind(_) => Ok(None),
                Pattern::Whole(p, _) => key(p),
                Pattern::Shape(_, tag, _) => Ok(Some(*tag as i64)),
                Pattern::Same(e) if let Op::Int(n) = e.op && matches!(ty(base(e.ty)).form, Form::Int | Form::Sized { .. }) => Ok(Some(n)),
                _ => Err(()),
            }
        }
        for (i, (v, t)) in given.iter().zip(kinds).enumerate() {
            let Ok(keys) = arms.iter().flat_map(|a| &a.ways).map(|w| key(&w[i])).collect::<Result<Vec<_>, _>>() else { continue };
            let first = |k: Option<i64>| heads[keys.iter().position(|own| own.is_none() || *own == k).unwrap_or(heads.len() - 1)];
            let different: HashSet<i64> = keys.iter().flatten().copied().collect();
            // A few are tried as quickly, because a processor guesses well.
            if different.len() < 16 { continue }
            let mut switch = Switch::new();
            for k in &different { switch.set_entry(*k as u64 as u128, first(Some(*k))) }
            let shapes = shapes(base(*t));
            let small = shapes.iter().filter(|s| s.fields.is_empty()).count();
            let value = if shapes.is_empty() {
                v.v
            } else if small == 0 {
                self.tag(v.v)
            } else {
                // One without parts is a number, and has no head.
                let (object, go) = (self.b.create_block(), self.b.create_block());
                self.b.append_block_param(go, I64);
                let tag = self.b.ins().iadd_imm_s(v.v, -1);
                let is = self.b.ins().icmp_imm_u(IntCC::UnsignedGreaterThanOrEqual, v.v, heap::SMALL);
                self.b.ins().brif(is, object, &[], go, &[BlockArg::Value(tag)]);
                self.b.switch_to_block(object);
                let tag = self.tag(v.v);
                self.b.ins().jump(go, &[BlockArg::Value(tag)]);
                self.b.switch_to_block(go);
                self.b.block_params(go)[0]
            };
            return switch.emit(&mut self.b, value, first(None));
        }
        self.b.ins().jump(heads[0], &[]);
    }

    /// Goes to another block if a value does not fit. The names still belong to the value.
    fn fits(&mut self, p: &Pattern, v: Value, t: usize, other: Block, names: &mut Vec<Named>) {
        match p {
            Pattern::Any => {}
            Pattern::Bind(name) => names.push(Named { name: *name, value: v, part: Taken::All }),
            Pattern::Same(e) => {
                let want = self.expr(e, false).v;
                let same = self.same(v, want, e.ty);
                self.only_if(same, other);
            }
            Pattern::Shape(t, tag, parts) => {
                let all = shapes(base(*t));
                let shape = &all[*tag];
                if shape.fields.is_empty() {
                    let same = self.b.ins().icmp_imm_u(IntCC::Equal, v, *tag as i64 + 1);
                    return self.only_if(same, other);
                }
                let small = all.iter().filter(|s| s.fields.is_empty()).count();
                if small > 0 {
                    let object = self.b.ins().icmp_imm_u(IntCC::UnsignedGreaterThanOrEqual, v, heap::SMALL);
                    self.only_if(object, other);
                }
                if all.len() - small > 1 {
                    let own = self.tag(v);
                    let same = self.b.ins().icmp_imm_s(IntCC::Equal, own, *tag as i64);
                    self.only_if(same, other);
                }
                for (i, p) in parts.iter().enumerate() {
                    if let Pattern::Any = p { continue }
                    let part = self.load(v, i);
                    self.fits(p, part, shape.fields[i].1, other, names);
                }
            }
            Pattern::Items(parts, rest) => {
                let t = base(t);
                // A list in the place of the rest is more of the same list.
                let (mut parts, mut rest, mut tails) = (parts.iter().collect::<Vec<_>>(), rest.as_deref(), vec![]);
                while let Some(p) = rest {
                    match p {
                        Pattern::Bind(name) => tails.push((*name, parts.len())),
                        Pattern::Whole(p, name) => {
                            tails.push((*name, parts.len()));
                            rest = Some(p);
                            continue;
                        }
                        Pattern::Items(more, after) => {
                            parts.extend(more);
                            rest = after.as_deref();
                            continue;
                        }
                        _ => {}
                    }
                    break;
                }
                let len = self.load(v, list::LEN);
                let cc = if rest.is_some() { IntCC::SignedGreaterThanOrEqual } else { IntCC::Equal };
                let enough = self.b.ins().icmp_imm_s(cc, len, parts.len() as i64);
                self.only_if(enough, other);
                for (i, p) in parts.iter().enumerate() {
                    if let Pattern::Any = p { continue }
                    let i = self.int(i as i64);
                    let part = self.item(v, i);
                    self.fits(p, part, item_of(t), other, names);
                }
                names.extend(tails.into_iter().map(|(name, start)| Named { name, value: v, part: if start == 0 { Taken::All } else { Taken::After(start) } }));
            }
            Pattern::Whole(p, name) => {
                self.fits(p, v, t, other, names);
                names.push(Named { name: *name, value: v, part: Taken::All });
            }
            Pattern::Join(around, part) => {
                let how = self.int(*around as *const Around as i64);
                let same = self.rt("bytes::is_around", &[v, how]);
                self.only_if(same, other);
                if let Pattern::Bind(name) = **part { names.push(Named { name, value: v, part: Taken::Between(around) }) }
            }
            Pattern::Packed(parts, rest) => self.unpack(parts, rest.as_deref(), v, other, names),
        }
    }

    /// Goes through bytes part by part.
    fn unpack(&mut self, parts: &[(Pattern, usize, Stored)], rest: Option<&Pattern>, v: Value, other: Block, names: &mut Vec<Named>) {
        let mut at = self.int(0);
        let mut found: Vec<Option<Value>> = vec![]; // the numbers, which can say how long others are
        let mut bit = 0; // how far in a row of bits is
        for (i, (p, t, how)) in parts.iter().enumerate() {
            let mut number = None;
            match how {
                Stored::Bytes(length) => {
                    let end = match (length, p) {
                        (Some(length), _) => {
                            let n = self.length(length, &found, parts);
                            self.rt("bytes::skip", &[v, at, n])
                        }
                        (None, Pattern::Same(e)) => {
                            let want = self.expr(e, false).v;
                            self.rt("bytes::is_at", &[v, at, want])
                        }
                        _ => unreachable!("only known bytes have no length"),
                    };
                    self.is_there(end, other);
                    if let Pattern::Bind(name) = p { names.push(Named { name: *name, value: v, part: Taken::Bytes(at, end) }) }
                    at = end;
                }
                Stored::Bits(n) => {
                    if bit == 0 {
                        // They fill whole bytes together.
                        let all: u32 = parts[i..].iter().map_while(|p| if let Stored::Bits(n) = p.2 { Some(n) } else { None }).sum();
                        let all = self.int(all as i64 / 8);
                        let end = self.rt("bytes::skip", &[v, at, all]);
                        self.is_there(end, other);
                    }
                    let (from, how) = (self.int(bit), self.int(how_stored(how)));
                    number = Some(self.rt("bytes::number", &[v, at, from, how]));
                    bit += *n as i64;
                    if !matches!(parts.get(i + 1), Some((_, _, Stored::Bits(_)))) {
                        at = self.b.ins().iadd_imm_s(at, bit / 8);
                        bit = 0;
                    }
                }
                Stored::Number { bits, .. } | Stored::Float { bits, .. } => {
                    let size = self.int(*bits as i64 / 8);
                    let end = self.rt("bytes::skip", &[v, at, size]);
                    self.is_there(end, other);
                    let (from, how) = (self.int(0), self.int(how_stored(how)));
                    number = Some(self.rt("bytes::number", &[v, at, from, how]));
                    at = end;
                }
            }
            if let Some(n) = number { self.fits(p, n, *t, other, names) }
            found.push(number);
        }
        let end = self.load(v, bytes::LEN);
        match rest {
            None => {
                let same = self.b.ins().icmp(IntCC::Equal, at, end);
                self.only_if(same, other);
            }
            Some(Pattern::Bind(name)) => names.push(Named { name: *name, value: v, part: Taken::Bytes(at, end) }),
            Some(_) => {}
        }
    }

    /// Goes to another block if a part does not end in the bytes.
    fn is_there(&mut self, end: Value, other: Block) {
        let is = self.b.ins().icmp_imm_s(IntCC::SignedGreaterThanOrEqual, end, 0);
        self.only_if(is, other);
    }

    fn length(&mut self, l: &Length, found: &[Option<Value>], parts: &[(Pattern, usize, Stored)]) -> Value {
        let (op, a, b) = match l {
            Length::Known(n) => return self.int(*n),
            Length::Part(i) => {
                let n = found[*i].expect("a number");
                if !matches!(parts[*i].2, Stored::Number { bits: 64, signed: false, .. }) { return n }
                ('u', n, self.int(0))
            }
            Length::Of(op, a, b) => (*op, self.length(a, found, parts), self.length(b, found, parts)),
        };
        let op = self.int(op as i64);
        self.rt("bytes::length", &[op, a, b])
    }

    /// Gives the names of a pattern their values, once all of it fits.
    fn name(&mut self, names: Vec<Named>) {
        for n in names {
            let value = self.held(&n);
            self.define(n.name, value);
        }
    }

    /// The value of a name, which holds it once more. A part that is made for it belongs to it already.
    fn held(&mut self, n: &Named) -> Value {
        match n.part {
            Taken::All => {
                self.keep(n.value, self.f.vars[n.name]);
                n.value
            }
            Taken::After(start) => {
                let start = self.int(start as i64);
                self.rt("list::rest", &[n.value, start])
            }
            Taken::Between(around) => {
                let how = self.int(around as *const Around as i64);
                self.rt("bytes::between", &[n.value, how])
            }
            Taken::Bytes(from, to) => self.rt("bytes::part", &[n.value, from, to]),
        }
    }

    /// Gives the names in a pattern their values, while the whole stays with somebody else.
    fn hold_names(&mut self, p: &Pattern, names: &[Named]) {
        let mut inside = vec![];
        tree::names(p, &mut inside);
        for name in inside {
            let value = self.held(names.iter().find(|n| n.name == name).unwrap());
            self.b.def_var(self.vars[name], value);
        }
    }

    /// Takes a value apart that nobody needs as a whole any more. If nobody else holds it, its parts go to
    /// the names as they are, and what no name stands for is let go.
    fn hand_on(&mut self, p: &Pattern, v: Value, t: usize, names: &[Named]) {
        match p {
            Pattern::Any => self.let_go(v, t),
            Pattern::Bind(name) => self.b.def_var(self.vars[*name], v),
            Pattern::Shape(_, tag, parts) if !parts.is_empty() => {
                let fields = &shapes(base(t))[*tag].fields;
                let n = self.b.ins().load(I64, trusted(), v, COUNT);
                let is_own = self.b.ins().icmp_imm_s(IntCC::Equal, n, 1);
                let [own, shared, less, go] = [(); 4].map(|_| self.b.create_block());
                self.b.ins().brif(is_own, own, &[], shared, &[]);
                self.b.switch_to_block(own);
                for (i, (p, f)) in parts.iter().zip(fields).enumerate() {
                    if matches!(p, Pattern::Any) && !ty(f.1).counted { continue }
                    let part = self.load(v, i);
                    self.hand_on(p, part, f.1, names);
                }
                self.give_back(v, class_of(parts.len()), "end_shell");
                self.b.ins().jump(go, &[]);
                self.b.switch_to_block(shared);
                self.hold_names(p, names);
                let counts = self.b.ins().icmp_imm_s(IntCC::SignedGreaterThan, n, 0);
                self.b.ins().brif(counts, less, &[], go, &[]);
                self.b.switch_to_block(less);
                let n = self.b.ins().iadd_imm_s(n, -1);
                self.b.ins().store(trusted(), n, v, COUNT);
                self.b.ins().jump(go, &[]);
                self.b.switch_to_block(go);
            }
            Pattern::Items(parts, Some(rest)) if let Pattern::Bind(rest) = **rest && !parts.is_empty() && parts.iter().all(|p| matches!(p, Pattern::Any | Pattern::Bind(_))) => {
                for p in parts { self.hold_names(p, names) }
                let n = self.int(parts.len() as i64);
                let v = self.rt("list::into_rest", &[v, n]);
                self.b.def_var(self.vars[rest], v);
            }
            _ => {
                self.hold_names(p, names);
                self.let_go(v, t);
            }
        }
    }

    fn receive(&mut self, kind: usize, arms: &[Arm], limit: Option<&Expr>, after: Option<&Expr>, e: &Expr) -> Val {
        let t = e.ty;
        let limit = match limit {
            Some(limit) => self.expr(limit, false).v,
            None => self.int(i64::MAX),
        };
        let (again, late, meet) = (self.b.create_block(), self.b.create_block(), self.b.create_block());
        self.b.append_block_param(meet, I64);
        self.b.ins().jump(again, &[]);
        self.b.switch_to_block(again);
        self.at(e.line);
        let down = self.rt("receive", &[limit]);
        let came = self.b.ins().icmp_imm_s(IntCC::NotEqual, down, 0);
        self.only_if(came, late);
        let no_fit = self.b.create_block();
        self.arms(arms, &[Val { v: down, owned: true }], &[kind], t, meet, no_fit, false);
        self.b.switch_to_block(no_fit);
        self.let_go(down, kind);
        self.b.ins().jump(again, &[]);
        self.b.switch_to_block(late);
        match after {
            Some(after) => self.branch(after, t, meet, false),
            None => { self.b.ins().trap(TrapCode::unwrap_user(1)); }
        }
        self.b.switch_to_block(meet);
        Val { v: self.b.block_params(meet)[0], owned: true }
    }

    // ---- loops

    fn start_loop(&mut self) -> Loop {
        Loop { next: self.b.create_block(), after: self.b.create_block(), scopes: self.scopes.len(), temps: self.temps.len() }
    }

    fn range(&mut self, index: Option<usize>, item: Option<usize>, from: &Expr, to: &Expr, body: &Expr) -> Val {
        let from = self.expr(from, false).v;
        let to = self.expr(to, false).v;
        let at = self.b.declare_var(I64);
        self.b.def_var(at, from);
        let l = self.start_loop();
        let (next, after) = (l.next, l.after);
        let turn = self.b.create_block();
        let any = self.b.ins().icmp(IntCC::SignedLessThanOrEqual, from, to);
        self.b.ins().brif(any, turn, &[], after, &[]);
        self.b.switch_to_block(turn);
        self.check_turn();
        self.loops.push(l);
        self.scopes.push(vec![]);
        let now = self.b.use_var(at);
        if let Some(v) = item { self.define(v, now) }
        if let Some(v) = index {
            let i = self.b.ins().isub(now, from);
            self.define(v, i);
        }
        let v = self.expr(body, false);
        self.done(v, body.ty);
        self.end_scope();
        self.b.ins().jump(next, &[]);
        self.loops.pop();
        self.b.switch_to_block(next);
        let now = self.b.use_var(at);
        let more = self.b.ins().icmp(IntCC::SignedLessThan, now, to);
        self.only_if(more, after);
        let then = self.b.ins().iadd_imm_s(now, 1);
        self.b.def_var(at, then);
        self.b.ins().jump(turn, &[]);
        self.b.switch_to_block(after);
        self.nothing()
    }

    fn each(&mut self, index: Option<usize>, item: Option<usize>, over: &Expr, body: &Expr) -> Val {
        let w = self.expr(over, false);
        let w = self.own(w, over.ty);
        self.temps.push((w, over.ty));
        let t = base(over.ty);
        let at = self.b.declare_var(I64);
        let zero = self.int(0);
        self.b.def_var(at, zero);
        let l = self.start_loop();
        let (next, after) = (l.next, l.after);
        let head = self.b.create_block();
        self.b.ins().jump(head, &[]);
        self.b.switch_to_block(head);
        self.check_turn();
        self.loops.push(l);
        self.scopes.push(vec![]);
        let mut now = self.b.use_var(at);
        if let Form::Map(key, value) = ty(t).form {
            now = self.rt("map::next", &[w, now]);
            let more = self.b.ins().icmp_imm_s(IntCC::SignedGreaterThanOrEqual, now, 0);
            self.only_if(more, after);
            self.b.def_var(at, now);
            for (name, part, t) in [(index, "key_at", key), (item, "value_at", value)] {
                let Some(name) = name else { continue };
                let v = self.rt(part, &[w, now]);
                self.keep(v, t);
                self.define(name, v);
            }
        } else {
            let len = self.load(w, list::LEN);
            let more = self.b.ins().icmp(IntCC::SignedLessThan, now, len);
            self.only_if(more, after);
            if let Some(name) = index { self.define(name, now) }
            if let Some(name) = item {
                let v = self.item(w, now);
                self.keep(v, item_of(t));
                self.define(name, v);
            }
        }
        let v = self.expr(body, false);
        self.done(v, body.ty);
        self.end_scope();
        self.b.ins().jump(next, &[]);
        self.loops.pop();
        self.b.switch_to_block(next);
        let now = self.b.use_var(at);
        let then = self.b.ins().iadd_imm_s(now, 1);
        self.b.def_var(at, then);
        self.b.ins().jump(head, &[]);
        self.b.switch_to_block(after);
        self.temps.pop();
        self.let_go(w, over.ty);
        self.nothing()
    }

    /// An item of a list, which has one there. It stays with the list.
    fn item(&mut self, w: Value, i: Value) -> Value {
        let items = self.load(w, list::ITEMS);
        let start = self.load(w, list::START);
        let at = self.b.ins().iadd(start, i);
        let at = self.b.ins().ishl_imm_u(at, 3);
        let at = self.b.ins().iadd(items, at);
        self.b.ins().load(I64, trusted(), at, part(list::FIRST))
    }

    // ---- operators

    fn float(&mut self, w: Value) -> Value {
        self.b.ins().bitcast(F64, MemFlagsData::new(), w)
    }

    fn word(&mut self, x: Value) -> Value {
        self.b.ins().bitcast(I64, MemFlagsData::new(), x)
    }

    fn truth(&mut self, c: Value) -> Value {
        self.b.ins().uextend(I64, c)
    }

    /// Whether two values are equal. They stay where they are.
    fn same(&mut self, a: Value, b: Value, t: usize) -> Value {
        let c = match ty(base(t)).form {
            Form::Unit => return self.int(1),
            Form::Int | Form::Infinity | Form::Bool | Form::Sized { .. } => self.b.ins().icmp(IntCC::Equal, a, b),
            Form::Float => {
                let (a, b) = (self.float(a), self.float(b));
                self.b.ins().fcmp(FloatCC::Equal, a, b)
            }
            _ => {
                let t = self.int(base(t) as i64);
                return self.rt("equals", &[a, b, t]);
            }
        };
        self.truth(c)
    }

    fn binary(&mut self, op: &str, a: &Expr, b: &Expr, e: &Expr) -> Val {
        let owned = |v| Val { v, owned: true };
        if op == "&&" || op == "||" {
            let first = self.expr(a, false).v;
            let (more, meet) = (self.b.create_block(), self.b.create_block());
            self.b.append_block_param(meet, I64);
            let known = [BlockArg::Value(first)];
            if op == "&&" { self.b.ins().brif(first, more, &[], meet, &known) } else { self.b.ins().brif(first, meet, &known, more, &[]) };
            self.b.switch_to_block(more);
            let second = self.expr(b, false).v;
            self.b.ins().jump(meet, &[BlockArg::Value(second)]);
            self.b.switch_to_block(meet);
            return owned(self.b.block_params(meet)[0]);
        }
        let (s, t) = (base(a.ty), base(b.ty));
        let line = e.line;
        let order = match op {
            "==" => Some((IntCC::Equal, FloatCC::Equal)),
            "!=" => Some((IntCC::NotEqual, FloatCC::NotEqual)),
            "<" => Some((IntCC::SignedLessThan, FloatCC::LessThan)),
            ">" => Some((IntCC::SignedGreaterThan, FloatCC::GreaterThan)),
            "<=" => Some((IntCC::SignedLessThanOrEqual, FloatCC::LessThanOrEqual)),
            ">=" => Some((IntCC::SignedGreaterThanOrEqual, FloatCC::GreaterThanOrEqual)),
            _ => None,
        };
        let is_float = |t: usize| matches!(ty(t).form, Form::Float);
        if let Some((cc, fcc)) = order {
            let out = self.borrowing(&[a, b], line, |g, v| {
                if is_float(s) != is_float(t) {
                    // An Int and a Float. nan is 2, and so on neither side.
                    let (c, cc) = if is_float(t) { (g.rt("compares_mixed", &[v[0], v[1]]), cc) } else { (g.rt("compares_mixed", &[v[1], v[0]]), cc.swap_args()) };
                    return g.ordered(c, cc);
                }
                match ty(s).form {
                    Form::Float => {
                        let (x, y) = (g.float(v[0]), g.float(v[1]));
                        let c = g.b.ins().fcmp(fcc, x, y);
                        g.truth(c)
                    }
                    Form::Int | Form::Bool | Form::Infinity | Form::Sized { .. } => {
                        let cc = if let Form::Sized { signed: false, .. } = ty(s).form { cc.unsigned() } else { cc };
                        let c = g.b.ins().icmp(cc, v[0], v[1]);
                        g.truth(c)
                    }
                    _ if op == "==" => g.same(v[0], v[1], s),
                    _ if op == "!=" => {
                        let c = g.same(v[0], v[1], s);
                        g.b.ins().bxor_imm_u(c, 1)
                    }
                    _ => {
                        let t = g.int(s as i64);
                        let c = g.rt("compares", &[v[0], v[1], t]);
                        g.ordered(c, cc)
                    }
                }
            });
            return owned(out);
        }
        match ty(s).form {
            Form::Text | Form::Bytes | Form::List(_) => {
                let given = self.values(&[a, b], |i| i == 0);
                let name = match ty(s).form { Form::Text => "text::concat", Form::Bytes => "bytes::concat", _ => "list::concat" };
                let out = self.rt(name, &[given[0].v, given[1].v]);
                self.done(given[1], b.ty);
                owned(out)
            }
            Form::Decimal => owned(self.borrowing(&[a, b], line, |g, v| {
                let op = g.int(op.as_bytes()[0] as i64);
                g.rt("decimal", &[op, v[0], v[1]])
            })),
            Form::Float => {
                let v = self.values(&[a, b], |_| false);
                let (x, y) = (self.float(v[0].v), self.float(v[1].v));
                let out = match op {
                    "+" => self.b.ins().fadd(x, y),
                    "-" => self.b.ins().fsub(x, y),
                    "*" => self.b.ins().fmul(x, y),
                    _ => {
                        let zero = self.b.ins().f64const(0.0);
                        let zero = self.b.ins().fcmp(FloatCC::Equal, y, zero);
                        self.fail_if(zero, line, |g| { g.rt("no_division", &[]); });
                        if op == "%" { return owned(self.rt("float_rest", &[v[0].v, v[1].v])) }
                        self.b.ins().fdiv(x, y)
                    }
                };
                owned(self.word(out))
            }
            _ => {
                let v = self.values(&[a, b], |_| false);
                owned(self.arithmetic(op, v[0].v, v[1].v, s, line))
            }
        }
    }

    /// From -1, 0, 1, or 2 for what has no order.
    fn ordered(&mut self, c: Value, cc: IntCC) -> Value {
        let fits = self.b.ins().icmp_imm_s(cc, c, 0);
        if matches!(cc, IntCC::SignedGreaterThan | IntCC::SignedGreaterThanOrEqual) {
            let known = self.b.ins().icmp_imm_s(IntCC::NotEqual, c, 2);
            let both = self.b.ins().band(fits, known);
            return self.truth(both);
        }
        self.truth(fits)
    }

    /// Whole numbers. Whatever does not fit ends in a crash.
    fn arithmetic(&mut self, op: &str, a: Value, b: Value, t: usize, line: u32) -> Value {
        let (bits, signed) = match ty(t).form { Form::Sized { bits, signed, .. } => (bits, signed), _ => (64, true) };
        let wide = signed || bits < 64; // small ones without a sign fit into one with a sign
        let bad = |g: &mut Self| {
            let (op, t) = (g.int(op.as_bytes()[0] as i64), g.int(t as i64));
            g.rt("bad_number", &[op, a, b, t]);
        };
        let v = match op {
            "+" | "-" | "*" => {
                let (v, over) = match (op, wide) {
                    ("+", true) => self.b.ins().sadd_overflow(a, b),
                    ("-", true) => self.b.ins().ssub_overflow(a, b),
                    ("*", true) => self.b.ins().smul_overflow(a, b),
                    ("+", _) => self.b.ins().uadd_overflow(a, b),
                    ("-", _) => self.b.ins().usub_overflow(a, b),
                    _ => self.b.ins().umul_overflow(a, b),
                };
                if bits == 64 || op == "*" { self.fail_if(over, line, bad) }
                v
            }
            _ => {
                let zero = self.b.ins().icmp_imm_s(IntCC::Equal, b, 0);
                self.fail_if(zero, line, bad);
                if !wide {
                    return if op == "/" { self.b.ins().udiv(a, b) } else { self.b.ins().urem(a, b) };
                }
                if signed && bits == 64 {
                    let least = self.b.ins().icmp_imm_s(IntCC::Equal, a, i64::MIN);
                    let minus = self.b.ins().icmp_imm_s(IntCC::Equal, b, -1);
                    let over = self.b.ins().band(least, minus);
                    if op == "%" {
                        // The rest is 0, but the processor would stumble over it.
                        let one = self.int(1);
                        let b = self.b.ins().select(over, one, b);
                        return self.b.ins().srem(a, b);
                    }
                    self.fail_if(over, line, bad);
                }
                if op == "/" { self.b.ins().sdiv(a, b) } else { self.b.ins().srem(a, b) }
            }
        };
        if bits < 64 {
            let back = if signed {
                let short = self.b.ins().ishl_imm_u(v, 64 - bits as i64);
                self.b.ins().sshr_imm_u(short, 64 - bits as i64)
            } else {
                self.b.ins().band_imm_u(v, (1i64 << bits) - 1)
            };
            let over = self.b.ins().icmp(IntCC::NotEqual, back, v);
            self.fail_if(over, line, bad);
        }
        v
    }

    // ---- the standard library

    fn library(&mut self, name: &str, args: &[Expr], e: &Expr) -> Val {
        let owned = |v| Val { v, owned: true };
        let line = e.line;
        let list: Vec<&Expr> = args.iter().collect();
        match name {
            "print" | "template" | "html" => {
                let types: &'static [i64] = Box::leak(args.iter().map(|a| a.ty as i64).collect::<Vec<_>>().into_boxed_slice());
                return owned(self.borrowing(&list, line, |g, v| {
                    let (p, types, n) = (g.slots(v), g.int(types.as_ptr() as i64), g.int(v.len() as i64));
                    g.rt(name, &[p, types, n])
                }));
            }
            "index" => {
                let t = base(args[0].ty);
                let given = self.values(&list, |_| false);
                let (w, i) = (given[0].v, given[1].v);
                let v = if let Some((key, _)) = map_of(t) {
                    self.at(line);
                    let key = self.int(key as i64);
                    self.rt("at_key", &[w, i, key])
                } else {
                    let len = self.load(w, list::LEN);
                    let out = self.b.ins().icmp(IntCC::UnsignedGreaterThanOrEqual, i, len);
                    self.fail_if(out, line, |g| { g.rt("no_item", &[i, len]); });
                    self.item(w, i)
                };
                self.done(given[1], args[1].ty);
                if !given[0].owned { return Val { v, owned: false } }
                self.keep(v, e.ty);
                self.let_go(w, args[0].ty);
                return owned(v);
            }
            "length" if list_of(base(args[0].ty)).is_some() => {
                return owned(self.borrowing(&list, line, |g, v| g.load(v[0], list::LEN)));
            }
            "append" | "put" => {
                let given: Vec<Value> = self.values(&list, |_| true).into_iter().map(|v| v.v).collect();
                return owned(self.rt(if name == "put" { "map::put" } else { "list::append" }, &given));
            }
            "list_put" => {
                let given: Vec<Value> = self.values(&list, |_| true).into_iter().map(|v| v.v).collect();
                self.at(line);
                return owned(self.rt("list::put", &given));
            }
            "remove" => {
                let given = self.values(&list, |i| i == 0);
                let out = self.rt("map::remove", &[given[0].v, given[1].v]);
                self.done(given[1], args[1].ty);
                return owned(out);
            }
            _ => {}
        }
        let known = if name.len() <= 3 && name.starts_with(['U', 'I']) { "size" } else { name };
        let f = library::find(known).unwrap_or_else(|| panic!("the library has no {name}"));
        let code = f as usize as i64;
        let out = self.borrowing(&list, line, |g, v| {
            let zero = g.int(0);
            let mut all = v.to_vec();
            all.resize(3, zero);
            all.push(g.int(base(e.ty) as i64));
            // `inspect` also shows the name of a newtype, which can have rules. The values for a statement come last.
            let typed = if name.starts_with("sqlite_") { args.last() } else { args.first() };
            all.push(g.int(typed.map_or(0, |a| if name == "inspect" || name.starts_with("validations_") { a.ty } else { base(a.ty) }) as i64));
            let mut sig = g.c.module.make_signature();
            sig.params = vec![AbiParam::new(I64); 5];
            sig.returns = vec![AbiParam::new(I64)];
            let sig = g.b.import_signature(sig);
            let code = g.int(code);
            g.leads_to(name);
            let call = g.b.ins().call_indirect(sig, code, &all);
            g.b.inst_results(call)[0]
        });
        if name == "panic" || name == "system_exit" {
            self.b.ins().trap(TrapCode::unwrap_user(1));
            return self.dead();
        }
        owned(out)
    }
}

fn list_of(t: usize) -> Option<usize> {
    match ty(t).form { Form::List(item) => Some(item), _ => None }
}

fn item_of(t: usize) -> usize {
    list_of(t).expect("a list")
}

fn map_of(t: usize) -> Option<(usize, usize)> {
    match ty(t).form { Form::Map(k, v) => Some((k, v)), _ => None }
}
