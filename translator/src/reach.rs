//! What the program can reach: from `Main` on, every method that is called, every class that is made, and for each virtual call the methods of
//! all classes that were made.
//!
//! Methods of generic types have one code for all classes that can be their arguments, as in .NET, and one for each struct. What the program
//! reaches is still worked out for the exact types: `new List<Node>()` makes another class than `new List<string>()`.

use crate::build;
use crate::ir::*;
use crate::layout;
use crate::natives;
use crate::types::*;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// A function: the code of a method, or what makes an object and runs its constructor. The number says which arguments are lent.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Fun {
    Code(Meth, u64),
    New(Meth),
}
impl Fun {
    pub fn meth(self) -> Meth {
        match self {
            Fun::Code(m, _) | Fun::New(m) => m,
        }
    }
    pub fn shape(self) -> Fun {
        match self {
            Fun::Code(m, l) => Fun::Code(m.shape(), l),
            Fun::New(m) => Fun::New(m.shape()),
        }
    }
    pub fn fill(self, by: Meth) -> Fun {
        let (c, a) = (by.0.owner.args(), by.0.args);
        match self {
            Fun::Code(m, l) => Fun::Code(m.fill(c, a), l),
            Fun::New(m) => Fun::New(m.fill(c, a)),
        }
    }
}

/// Something that a function uses. In shared code it can be in terms of its arguments.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Use {
    Make(Ty),
    Named(Ty),
    Fun(Fun),
    Virtual(Meth),
    Delegate(Ty, Meth, bool),
    Start(Ty),
    Static(Step),
    Data(&'static FDef),
    Invoke(Meth),
}
impl Use {
    pub fn any(self) -> bool {
        match self {
            Use::Make(t) | Use::Named(t) | Use::Start(t) => t.0.any,
            Use::Fun(f) => f.meth().any(),
            Use::Virtual(m) | Use::Invoke(m) => m.any(),
            Use::Delegate(t, m, _) => t.0.any || m.any(),
            Use::Static(s) => s.0 .0.any,
            Use::Data(_) => false,
        }
    }
    pub fn fill(self, by: Meth) -> Use {
        let (c, a) = (by.0.owner.args(), by.0.args);
        match self {
            Use::Make(t) => Use::Make(t.fill(c, a)),
            Use::Named(t) => Use::Named(t.fill(c, a)),
            Use::Start(t) => Use::Start(t.fill(c, a)),
            Use::Fun(f) => Use::Fun(f.fill(by)),
            Use::Virtual(m) => Use::Virtual(m.fill(c, a)),
            Use::Invoke(m) => Use::Invoke(m.fill(c, a)),
            Use::Delegate(t, m, v) => Use::Delegate(t.fill(c, a), m.fill(c, a), v),
            Use::Static(s) => Use::Static(Step(s.0.fill(c, a), s.1)),
            Use::Data(f) => Use::Data(f),
        }
    }
}

pub struct Code {
    pub unit: Unit,
    /// What it uses that is the same for all, and what depends on the arguments.
    pub fixed: Vec<Use>,
    pub varied: Vec<Use>,
    /// The exact functions that have this code.
    pub of: Vec<Fun>,
}

#[derive(Default)]
pub struct Reach {
    pub codes: HashMap<Fun, Code>,
    /// Functions that have to know their classes, so each has its own code.
    pub apart: HashSet<Fun>,
    /// How many codes each method has.
    many: HashMap<&'static MDef, usize>,
    /// Shared code that calls a function for types which only its callers know.
    callers: HashMap<Fun, Vec<Fun>>,
    /// Classes, arrays and structs of which there can be an object.
    pub made: Vec<Ty>,
    /// Whether the runtime makes boxes for elements of arrays.
    boxes: bool,
    made_set: HashSet<Ty>,
    /// Types that something asks about.
    pub named: HashSet<Ty>,
    /// Virtual methods that somebody calls, and what runs for each class.
    pub calls: HashMap<Meth, Vec<(Ty, Meth)>>,
    by_owner: HashMap<Ty, Vec<Meth>>,
    owners: HashMap<&'static TDef, Vec<Ty>>,
    made_by_def: HashMap<&'static TDef, Vec<Ty>>,
    pub delegates: HashSet<(Ty, Meth, bool)>,
    pub started: HashSet<Ty>,
    pub invoked: HashSet<Meth>,
    pub statics: HashSet<Step>,
    pub data: HashSet<&'static FDef>,
    /// All functions, and who wanted each one first.
    pub seen: HashMap<Fun, Option<Fun>>,
    now: Option<Fun>,
    next: Vec<Fun>,
    /// Code of classes that are made for an `object` in the place of any source, and what it stands for: see `types::sharp`.
    blurred: HashMap<&'static TDef, (Vec<Fun>, Vec<(usize, Ty)>)>,
    /// Methods that the program could get to, and that a gap leaves out.
    pub left_out: std::collections::BTreeSet<String>,
}
impl std::hash::Hash for Step {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.0.hash(h);
        self.1.hash(h);
    }
}
impl Eq for Step {}

/// Runs `f` on all of them, on many processors at once.
pub fn parallel<T: Sync, R: Send>(all: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let n = std::thread::available_parallelism().map_or(1, |n| n.get()).min(48).min(all.len().div_ceil(4)).max(1);
    let next = AtomicUsize::new(0);
    let out = Mutex::new(vec![]);
    std::thread::scope(|s| {
        for _ in 0..n {
            // Some methods call others in long chains, and each is looked at on the way.
            std::thread::Builder::new()
                .stack_size(1 << 30)
                .spawn_scoped(s, || {
                    let mut mine = vec![];
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= all.len() {
                            break;
                        }
                        mine.push((i, f(&all[i])));
                    }
                    out.lock().unwrap().extend(mine);
                })
                .unwrap();
        }
    });
    let mut v = out.into_inner().unwrap();
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

/// All definitions that an object of a type counts as.
fn counts_as(t: Ty) -> Vec<&'static TDef> {
    let mut v: Vec<&'static TDef> = vec![];
    for d in t.chain().chain(t.interfaces().iter().copied()).filter_map(|t| t.tdef()) {
        if !v.contains(&d) {
            v.push(d);
        }
    }
    v
}

impl Reach {
    pub fn go(roots: Vec<Use>) -> Reach {
        let mut r = Reach::default();
        roots.into_iter().for_each(|u| r.uses(u));
        while !r.next.is_empty() {
            let now = std::mem::take(&mut r.next);
            if std::env::var("TRANSLATOR_ROUNDS").is_ok() {
                eprintln!("{} functions, {} next, {} made, {} calls", r.codes.len(), now.len(), r.made.len(), r.calls.len());
            }
            // First the shared code, then that of functions which turn out to need their own.
            r.build(now.iter().map(|f| f.shape()));
            let own: Vec<Fun> = now.iter().filter(|f| r.apart.contains(&f.shape())).copied().collect();
            r.build(own.into_iter());
            for f in now {
                let k = r.code_of(f);
                let Some(c) = r.codes.get_mut(&k) else { continue };
                let first = c.of.is_empty();
                c.of.push(f);
                let mut uses: Vec<Use> = c.varied.iter().map(|u| u.fill(f.meth())).collect();
                if first {
                    uses.extend(&c.fixed);
                }
                if first && k.meth().0.owner.tdef().is_some_and(|d| d.blurs() != 0) {
                    r.blurred_code(k);
                }
                r.now = Some(f);
                uses.into_iter().for_each(|u| r.uses(u));
            }
            for (d, i, t) in crate::types::sharp() {
                let e = r.blurred.entry(d).or_default();
                e.1.push((i, t));
                for f in e.0.clone() {
                    r.sharpen(f, i, t);
                }
            }
        }
        r
    }
    fn blurred_code(&mut self, f: Fun) {
        let e = self.blurred.entry(f.meth().0.owner.tdef().unwrap()).or_default();
        e.0.push(f);
        for (i, t) in e.1.clone() {
            self.sharpen(f, i, t);
        }
    }
    /// The virtual methods that the code calls with this argument in the place where it has an `object`.
    fn sharpen(&mut self, f: Fun, i: usize, t: Ty) {
        let Some(c) = self.codes.get(&f) else { return };
        // The others are `object`, so that a method that also has one of those in its type is not found here. There is none in LINQ.
        let o = f.meth().0.owner;
        let args: Vec<Ty> = o.args().iter().enumerate().map(|(k, a)| if k == i { t } else { a.any_as_object() }).collect();
        // Code for a struct is not for references.
        if Ty::def(o.tdef().unwrap(), &args).shape() != o {
            assert!(o.args()[i] != Ty::object(), "{f:?} has an `object` for its source, and code of its own");
            return;
        }
        let all: Vec<Meth> = c.varied.iter().filter_map(|u| if let Use::Virtual(m) = u { Some(*m) } else { None }).filter(|m| m.0.owner.stands_for(0, i as u8)).collect();
        for m in all {
            self.uses(Use::Virtual(m.fill(&args, &[])));
        }
    }
    /// Such code, and the virtual methods that it calls for what it has an `object` for.
    pub fn blurred_calls(&self) -> Vec<(Fun, Meth)> {
        let mut v = vec![];
        for (d, (l, _)) in &self.blurred {
            for f in l {
                let Some(c) = self.codes.get(f) else { continue };
                v.extend(c.varied.iter().filter_map(|u| if let Use::Virtual(m) = u { Some((*f, *m)) } else { None }).filter(|x| (0..8).any(|i| d.blurs() >> i & 1 != 0 && x.1.0.owner.stands_for(0, i))));
            }
        }
        v
    }
    /// Which code a function has.
    pub fn code_of(&self, f: Fun) -> Fun {
        let s = f.shape();
        if self.apart.contains(&s) { f } else { s }
    }
    fn build(&mut self, all: impl Iterator<Item = Fun>) {
        let mut some = HashSet::new();
        let mut new: Vec<Fun> = all.filter(|f| !self.codes.contains_key(f) && !self.apart.contains(f) && some.insert(*f)).collect();
        // A method can ask for itself with other types, without an end. .NET only makes what the program gets to.
        const MANY: usize = 3000;
        new.retain(|f| {
            let n = self.many.entry(f.meth().0.def).or_default();
            *n += 1;
            if *n == MANY {
                natives::note_missing(&format!("{} for more than {MANY} types", f.meth().0.def.full()));
            }
            *n < MANY
        });
        // A mistake of the translator in one method is a gap in the program, not the end of the translation.
        let done = parallel(&new, |f| {
            std::panic::catch_unwind(|| unit(*f)).unwrap_or_else(|e| {
                let why = e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
                natives::note_missing(&format!("a mistake in reading {}: {why}", f.meth()));
                None
            })
        });
        for (f, u) in new.into_iter().zip(done) {
            match u {
                Some((_, true)) => {
                    assert!(f.meth().any(), "{f:?} should know its classes");
                    self.set_apart(f);
                }
                Some((unit, _)) => {
                    let (varied, fixed): (Vec<Use>, Vec<Use>) = uses(&unit).into_iter().partition(|u| u.any());
                    self.codes.insert(f, Code { unit, fixed, varied: varied.clone(), of: vec![] });
                    // Who calls such a function has to know the classes, too.
                    let mut own = false;
                    for u in &varied {
                        let g = match u {
                            Use::Fun(g) => g.shape(),
                            Use::Delegate(_, m, false) => Fun::Code(m.shape(), 0),
                            _ => continue,
                        };
                        own |= self.apart.contains(&g);
                        self.callers.entry(g).or_default().push(f);
                    }
                    if own && f.meth().any() {
                        self.set_apart(f);
                    }
                }
                None => natives::note_missing(&match f.meth().0.def.import() {
                    Some((lib, name)) if f.meth().0.def.pinvoke() => format!("no function {lib}!{name} for {}", f.meth()),
                    _ => format!("no code for {}", f.meth()),
                }),
            }
        }
    }
    /// The function needs its own code for each of its classes, and so does all shared code that calls it. What had the shared one so far is looked at again.
    fn set_apart(&mut self, f: Fun) {
        if !f.meth().any() || !self.apart.insert(f) {
            return;
        }
        if let Some(c) = self.codes.remove(&f) {
            self.next.extend(c.of);
        }
        for g in self.callers.get(&f).cloned().unwrap_or_default() {
            self.set_apart(g);
        }
    }
    pub fn want(&mut self, f: Fun) {
        if let Fun::Code(m, _) = f {
            if let Some(n) = natives::of(m) {
                if n.boxes && !self.boxes {
                    self.boxes = true;
                    self.made.clone().into_iter().for_each(|t| self.box_elements(t));
                }
                return;
            }
        }
        if natives::gap(f.meth()) {
            self.left_out.insert(natives::key(f.meth().0.def));
            return;
        }
        // Generic code can call itself for a type that has the last one in it, and so on. .NET makes each when the program gets there.
        const DEEPEST: u32 = 12;
        if f.meth().0.owner.0.deep > DEEPEST || f.meth().0.args.iter().any(|t| t.0.deep > DEEPEST) {
            natives::note_missing(&format!("types that stand in each other without an end in {}.{}", f.meth().0.def.owner().full(), f.meth().name()));
            return;
        }
        if !self.seen.contains_key(&f) {
            self.seen.insert(f, self.now);
            self.next.push(f);
        }
    }
    /// Whether there can be an object of the type.
    pub fn is_made(&self, t: Ty) -> bool {
        self.made_set.contains(&t)
    }
    /// All types of which there can be an object that counts as one of this definition.
    pub fn made_as(&self, d: &'static TDef) -> &[Ty] {
        self.made_by_def.get(d).map_or(&[], |v| v)
    }
    /// The runtime makes boxes for elements of arrays, for which nothing in the code asks.
    fn box_elements(&mut self, t: Ty) {
        if let Kind::Array(e) | Kind::Multi(e, _) = t.0.k {
            if e.is_value() && !e.0.any && !e.is_void() {
                self.make(e.nullable_of().unwrap_or(e));
            }
        }
    }
    pub fn make(&mut self, t: Ty) {
        if !self.made_set.insert(t) {
            return;
        }
        self.made.push(t);
        if self.boxes {
            self.box_elements(t);
        }
        // To compare two structs, the runtime makes objects of their fields.
        if t.is_struct() && !layout::own_equality(t, false) {
            for f in &layout::layout(t).fields {
                if f.1.is_value() && !f.1.0.any {
                    self.make(f.1.nullable_of().unwrap_or(f.1));
                    self.uses(Use::Named(f.1));
                }
            }
            // And its hash is that of the first field of its first field, whatever `GetHashCode` that one has.
            let mut inner: Vec<Ty> = layout::layout(t).fields.iter().map(|f| f.1).collect();
            while let Some(f) = inner.pop() {
                if f.is_struct() && !f.0.any && !layout::plain(f) {
                    for x in &layout::layout(f).fields {
                        if x.1.is_value() && !x.1.0.any {
                            self.uses(Use::Named(x.1));
                            if matches!(x.1.number(), Some(Prim::R4 | Prim::R8)) {
                                self.make(x.1);
                            }
                            inner.push(x.1);
                        }
                    }
                }
            }
        }
        for d in counts_as(t) {
            self.made_by_def.entry(d).or_default().push(t);
            for o in self.owners.get(d).cloned().unwrap_or_default() {
                if t.fits(o) {
                    for m in self.by_owner[&o].clone() {
                        self.target(m, t);
                    }
                }
            }
        }
    }
    fn target(&mut self, m: Meth, t: Ty) {
        match t.runs(m) {
            Some(r) => {
                self.calls.get_mut(&m).unwrap().push((t, r));
                self.want(Fun::Code(r, 0));
            }
            None => natives::note_missing(&format!("{t} has nothing for {m}")),
        }
    }
    fn call(&mut self, m: Meth) {
        if self.calls.contains_key(&m) {
            return;
        }
        self.calls.insert(m, vec![]);
        let o = m.0.owner;
        let d = o.tdef().unwrap();
        let l = self.by_owner.entry(o).or_default();
        if l.is_empty() {
            self.owners.entry(d).or_default().push(o);
        }
        l.push(m);
        for t in self.made_by_def.get(d).cloned().unwrap_or_default() {
            if t.fits(o) {
                self.target(m, t);
            }
        }
    }
    fn uses(&mut self, u: Use) {
        match u {
            Use::Make(t) => self.make(t),
            Use::Named(t) => {
                // Who asks for the attributes of a class gets them in an array of that class.
                if self.named.insert(t) && !t.0.any && crate::reflect::more_types() != 0 && t.chain().any(|c| c.is_def("System", "Attribute")) {
                    self.make(Ty::array(t));
                }
            }
            Use::Fun(f) => {
                if let Fun::New(m) = f {
                    self.make(m.0.owner);
                }
                self.want(f);
            }
            Use::Virtual(m) => self.call(m),
            Use::Delegate(t, m, virt) => {
                self.make(t);
                if self.delegates.insert((t, m, virt)) {
                    if virt && m.0.def.is_virtual() {
                        self.call(m);
                    } else {
                        self.want(Fun::Code(m, 0));
                        if m.0.def.is_static() && !m.0.owner.tdef().unwrap().before_field_init() {
                            self.uses(Use::Start(m.0.owner));
                        }
                    }
                }
            }
            Use::Start(t) => {
                if build::starts(t) && self.started.insert(t) {
                    self.want(Fun::Code(Meth::new(t.tdef().unwrap().method(".cctor"), t, &[]), 0));
                }
            }
            Use::Static(s) => {
                self.statics.insert(s);
            }
            Use::Data(f) => {
                self.data.insert(f);
            }
            Use::Invoke(m) => {
                self.invoked.insert(m);
            }
        }
    }
}

/// Everything that a method uses.
fn uses(u: &Unit) -> Vec<Use> {
    let mut v = vec![];
    for r in &u.regions {
        if let Part::Catch(t, _) = r.part {
            v.push(Use::Named(t));
        }
    }
    for s in u.blocks.iter().flat_map(|b| &b.stms) {
        match &s.op {
            Op::Load(p, _) | Op::Store(p, _) | Op::Addr(p) if p.base == Base::Static => v.push(Use::Static(p.path[0])),
            Op::New(m) => v.push(Use::Fun(Fun::New(*m))),
            Op::Alloc(t) | Op::NewMulti(t) => v.push(Use::Make(*t)),
            Op::NewArr(t) => v.push(Use::Make(Ty::array(*t))),
            Op::Box(t) => v.push(Use::Make(t.nullable_of().unwrap_or(*t))),
            Op::Cast(t) | Op::Is(t) | Op::IsA(t) | Op::TypeOf(t) | Op::Unbox(t) | Op::Open(t) | Op::Exactly(t) => v.push(Use::Named(*t)),
            Op::Delegate(t, m, virt) => v.push(Use::Delegate(*t, *m, *virt)),
            Op::Call(c) if c.by_class => v.push(Use::Virtual(c.m)),
            Op::Call(c) => v.push(Use::Fun(Fun::Code(c.m, c.lent))),
            Op::Invoke(m) => v.push(Use::Invoke(*m)),
            Op::Extra(_, m) => v.push(Use::Named(m.0.owner)),
            Op::Start(t) => v.push(Use::Start(*t)),
            Op::Fill(f) | Op::Data(f) => v.push(Use::Data(f)),
            Op::Callback(m) => {
                v.push(Use::Fun(Fun::Code(*m, 0)));
                if build::exact_start(m.0.owner) {
                    v.push(Use::Start(m.0.owner));
                }
            }
            _ => {}
        }
    }
    let mut seen = HashSet::new();
    v.retain(|u| seen.insert(*u));
    v
}

/// The blocks of a function, and whether it should have been made for its exact classes. None if .NET has no code for it, and neither has the runtime.
pub fn unit(f: Fun) -> Option<(Unit, bool)> {
    match f {
        Fun::Code(m, lent) => crate::il::body(m.0.def).is_some().then(|| build::unit(m, lent)),
        Fun::New(c) => {
            // Its arguments, then the object, the call, and the result.
            let t = c.0.owner;
            let names = c.0.def.param_names();
            let mut vars: Vec<Var> = c.sig().params.iter().enumerate().map(|(i, t)| Var { ty: *t, kind: VKind::Param(i as u32), name: names[i].to_string(), framed: false, pinned: false }).collect();
            let params: Vec<V> = (0..vars.len() as V).collect();
            let o = vars.len() as V;
            vars.push(Var { ty: t, kind: VKind::Temp, name: "this".into(), framed: false, pinned: false });
            let mut stms = vec![];
            if build::starts(t) && !t.tdef().unwrap().before_field_init() {
                stms.push(Stm { dst: None, op: Op::Start(t), args: vec![], at: 0 });
            }
            stms.push(Stm { dst: Some(o), op: Op::Alloc(t), args: vec![], at: 0 });
            if !natives::nothing(c) {
                stms.push(Stm { dst: None, op: Op::Call(Call { m: c, lent: 0, by_class: false }), args: [o].iter().chain(&params).map(|v| Arg::Val(Opd::Var(*v))).collect(), at: 0 });
            }
            Some((Unit { m: c, lent: 0, vars, blocks: vec![Block { at: 0, stms, end: End::Ret(Some(Opd::Var(o))), region: 0 }], regions: vec![Region { part: Part::Whole, parent: 0, entry: 0 }], params }, false))
        }
    }
}
/// What the runtime itself uses.
pub fn runtime_uses() -> Vec<Use> {
    let mut v = vec![Use::Make(Ty::string()), Use::Make(Ty::runtime_type()), Use::Make(Ty::array(Ty::prim(Prim::U1))), Use::Make(Ty::array(Ty::string()))];
    v.extend(natives::makes().into_iter().map(Use::Make));
    v.extend(natives::names().into_iter().map(Use::Named));
    // What the program finds by names only while it runs.
    for m in natives::generic() {
        v.push(Use::Fun(Fun::Code(m, 0)));
        let t = m.sig().ret;
        v.push(if t.is_ref() { Use::Named(t) } else { Use::Make(t.nullable_of().unwrap_or(t)) });
    }
    v.extend(crate::reflect::uses());
    for (d, virt) in natives::needs() {
        let m = Meth::new(d, d.owner().own(), &[]);
        if let Some(t) = d.owner().own().args().first() {
            panic!("the runtime cannot use {m}: {t}");
        }
        if !virt && d.is_static() && build::exact_start(m.0.owner) {
            v.push(Use::Start(m.0.owner));
        }
        v.push(if virt { Use::Virtual(m) } else if d.name == ".ctor" { Use::Fun(Fun::New(m)) } else { Use::Fun(Fun::Code(m, 0)) });
    }
    v
}
