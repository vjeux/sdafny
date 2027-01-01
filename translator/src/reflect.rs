//! Types, methods, properties and attributes as objects of the running program.
//!
//! .NET answers questions about them from the tables of its assemblies, and so does this program: those of the assemblies that it asks about are part of it (`runtime/net/members.blood` reads them). What the tables cannot give is code. So the lines `// reflects: ASSEMBLY TYPE` name the types whose members the program calls while it runs, and everything that can be reached from there by reading and writing objects belongs to them.

use crate::meta::*;
use crate::natives;
use crate::program::Program;
use crate::reach::*;
use crate::types::*;
use std::collections::{BTreeMap, HashSet};
use std::sync::OnceLock;

pub struct Members {
    /// Types that need a number.
    pub named: Vec<Ty>,
    /// Types of which there can be objects.
    pub made: Vec<Ty>,
    /// Methods that the program can call.
    pub called: Vec<Meth>,
    /// Fields that it can read and write by their names.
    pub fields: Vec<crate::ir::Step>,
    /// The assemblies whose tables it looks into.
    pub assemblies: Vec<&'static str>,
}

/// What the lines of the runtime ask for, worked out once.
pub fn members() -> &'static Members {
    static ALL: OnceLock<Members> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut w = Work::default();
        w.with = natives::reflected_with();
        for t in natives::reflected().into_iter().chain(natives::reflected_all()) {
            w.push(t);
        }
        for m in natives::reflected_methods() {
            w.call(m);
        }
        // Every type of an assembly that the program looks through has a number, and so has the definition of each type that stands in it.
        for a in natives::reads() {
            w.modules.insert(a);
            let m = assembly(a).unwrap();
            // The program can ask for the attributes of everything there, without naming it. Of .NET's library it only asks for those of types.
            if !m.types().first().is_some_and(|d| library(d)) {
                w.make_attributes(m, m.all_attribute_values());
            }
            for d in m.types() {
                w.names.insert(Ty::def(d, &[]));
                w.named.push(Ty::def(d, &[]));
                w.attributes(m, (TYPE_DEF as u32) << 24 | d.row);
            }
        }
        while let Some(t) = w.next.pop() {
            w.look(t);
        }
        let mut assemblies: Vec<&'static str> = w.modules.into_iter().collect();
        if !w.named.is_empty() {
            assemblies.push(&core().m.name);
        }
        assemblies.sort();
        assemblies.dedup();
        w.named.sort_by_cached_key(|t| t.exact());
        w.made.sort_by_cached_key(|t| t.exact());
        w.called.sort_by_cached_key(|m| m.exact());
        w.fields.sort_by_cached_key(|s| (s.0.exact(), s.1.row));
        w.fields.dedup();
        Members { named: w.named, made: w.made, called: w.called, fields: w.fields, assemblies }
    })
}

#[derive(Default)]
struct Work {
    next: Vec<Ty>,
    seen: HashSet<Ty>,
    named: Vec<Ty>,
    names: HashSet<Ty>,
    made: Vec<Ty>,
    makes: HashSet<Ty>,
    called: Vec<Meth>,
    calls: HashSet<Meth>,
    fields: Vec<crate::ir::Step>,
    modules: HashSet<&'static str>,
    with: Vec<(natives::With, &'static TDef)>,
    withs: HashSet<Ty>,
}
/// Whether the arguments of a type fit its parameters.
fn allowed(t: Ty) -> bool {
    let Kind::Def(d, a) = t.0.k else { return true };
    let m = &d.module.m;
    (1..=m.rows(GENERIC_PARAM)).filter(|r| m.get(GENERIC_PARAM, *r, 2) == d.row << 1).all(|r| {
        let (flags, x) = (m.get(GENERIC_PARAM, r, 1), a[m.get(GENERIC_PARAM, r, 0) as usize]);
        (flags & 4 == 0 || x.is_ref())
            && (flags & 8 == 0 || x.is_value())
            && (1..=m.rows(GENERIC_CONSTRAINT)).filter(|c| m.get(GENERIC_CONSTRAINT, *c, 0) == r).all(|c| x.fits(d.module.coded_type(m.get(GENERIC_CONSTRAINT, c, 1)).with(a, &[])))
    })
}
/// Whether the library itself has the type. Its members are looked at only if a line names it.
fn library(d: &TDef) -> bool {
    d.module.m.name.starts_with("System.") || d.module.m.name == "mscorlib"
}
impl Work {
    fn push(&mut self, t: Ty) {
        if self.seen.insert(t) {
            self.next.push(t);
        }
    }
    /// The type and all that stands in it get numbers.
    fn name(&mut self, t: Ty) {
        if t.0.open || t.is_void() || !self.names.insert(t) {
            return;
        }
        self.named.push(t);
        match t.0.k {
            Kind::Def(d, a) => {
                self.modules.insert(&d.module.m.name);
                if !a.is_empty() {
                    self.name(Ty::def(d, &[]));
                }
                a.iter().for_each(|t| self.name(*t));
                if let Some(p) = t.parent() {
                    self.name(p);
                }
                t.interfaces().iter().for_each(|i| self.name(*i));
            }
            Kind::Array(e) | Kind::Multi(e, _) | Kind::ByRef(e) | Kind::Ptr(e) => self.name(e),
            _ => {}
        }
    }
    fn make(&mut self, t: Ty) {
        self.name(t);
        if self.makes.insert(t) {
            self.made.push(t);
        }
    }
    /// What an object can hold: its own members are looked at, too, if it is no type of the library.
    fn holds(&mut self, t: Ty) {
        self.name(t);
        match t.0.k {
            Kind::Def(d, a) => {
                a.iter().for_each(|t| self.holds(*t));
                if !library(d) {
                    self.push(t);
                }
            }
            Kind::Array(e) => self.holds(e),
            _ => {}
        }
        self.with(t);
    }
    /// What the program makes for the arguments of this type and of its interfaces.
    fn with(&mut self, t: Ty) {
        for i in t.interfaces().iter().copied().chain([t]) {
            let Kind::Def(d, a) = i.0.k else { continue };
            if a.is_empty() || i.0.open || !self.withs.insert(i) {
                continue;
            }
            let all: Vec<(Option<Ty>, Option<Meth>)> = self.with.iter().filter(|w| w.1 == d).map(|w| match &w.0 {
                natives::With::Type(x) => (Some(x.with(a, &[])), None),
                natives::With::Method(m, t, l) => (None, Some(Meth::new(m, t.with(a, &[]), &l.iter().map(|t| t.with(a, &[])).collect::<Vec<_>>()))),
            }).collect();
            if !all.is_empty() {
                a.iter().for_each(|t| self.holds(*t));
            }
            for (x, m) in all {
                if let Some(x) = x.filter(|x| allowed(*x)) {
                    self.name(x);
                    if !x.is_interface() && !x.is_delegate() {
                        self.constructors(x);
                        x.tdef().unwrap().methods.iter().filter(|m| m.name == ".ctor").for_each(|m| Meth::new(m, x, &[]).sig().params.iter().for_each(|p| self.holds(*p)));
                    }
                }
                m.into_iter().for_each(|m| self.call(m));
            }
        }
    }
    fn call(&mut self, m: Meth) {
        // Whoever wants an address or a pointer does not call it this way, and a generic method that is virtual has no number.
        let odd = |t: &Ty| matches!(t.0.k, Kind::Ptr(_) | Kind::ByRef(_) | Kind::Fn(_)) || t.tdef().is_some_and(|d| !d.attributes("IsByRefLikeAttribute").is_empty());
        if m.0.owner.0.open || m.0.owner.args().is_empty() && m.0.def.owner().params > 0 || m.sig().params.iter().chain([&m.sig().ret]).any(odd) || virt(m) && !m.0.args.is_empty() || m.0.def.is_abstract() && m.0.def.is_static() || !self.calls.insert(m) {
            return;
        }
        self.name(m.0.owner);
        m.0.args.iter().for_each(|t| self.name(*t));
        let s = m.sig();
        for t in s.params.iter().chain([&s.ret]) {
            if !t.is_void() {
                self.name(*t);
                // Numbers and structs go in and out in boxes, and a `Nullable` is in a box of its own on the way in.
                if t.is_value() {
                    self.make(*t);
                    if let Some(u) = t.nullable_of() {
                        self.make(u);
                    }
                }
            }
        }
        if m.name() == ".ctor" {
            self.make(m.0.owner);
        }
        self.called.push(m);
    }
    fn constructors(&mut self, t: Ty) {
        let d = t.tdef().unwrap();
        if d.is_abstract() {
            return;
        }
        for m in d.methods.iter().filter(|m| m.name == ".ctor") {
            self.call(Meth::new(m, t, &[]));
        }
    }
    /// Its fields, without constants.
    fn fields(&mut self, t: Ty) {
        if t.0.open || t.args().is_empty() && t.tdef().is_some_and(|d| d.params > 0) {
            return;
        }
        for f in t.tdef().into_iter().flat_map(|d| d.fields.iter()).filter(|f| !f.literal() && f.rva.is_none()) {
            let s = crate::ir::Step(t, f);
            // Those of a thread lie elsewhere.
            if matches!(s.ty().0.k, Kind::Ptr(_) | Kind::ByRef(_) | Kind::Fn(_)) || f.is_static() && crate::program::own(f) {
                continue;
            }
            self.name(s.ty());
            if s.ty().is_value() {
                self.make(s.ty().nullable_of().unwrap_or(s.ty()));
            }
            self.fields.push(s);
        }
    }
    /// The attributes of something: the program makes objects of them.
    fn attributes(&mut self, m: &'static Mod, token: u32) {
        self.make_attributes(m, m.attribute_values(token));
    }
    fn make_attributes(&mut self, m: &'static Mod, all: Vec<(Meth, &'static [u8])>) {
        for (c, v) in all {
            let Some(d) = c.0.owner.tdef() else { continue };
            self.call(c);
            self.typed(m, c, v);
            // Properties behind the arguments of the constructor.
            for t in c.0.owner.chain() {
                let Some(d) = t.tdef() else { continue };
                if !library(d) {
                    self.fields(t);
                }
                for (_, _, set) in d.properties() {
                    if let Some(s) = set.filter(|s| s.public() && !s.is_static()) {
                        if !library(d) || v.len() > 4 {
                            self.call(Meth::new(s, t, &[]));
                        }
                    }
                }
            }
        }
    }
    /// Types that stand as names in the values of an attribute: those are made by their names.
    fn typed(&mut self, m: &'static Mod, c: Meth, v: &'static [u8]) {
        let mut r = Reader::new(v);
        r.at = 2;
        for p in &c.sig().params {
            if *p == Ty::named("System", "Type") {
                self.type_in(m, &mut r);
            } else if *p == Ty::string() {
                r.text();
            } else if let Some(n) = p.number().or(p.underlying()) {
                r.at += n.size() as usize;
            } else {
                return;
            }
        }
        // Properties and fields behind them: what it is, its type, its name, and the value.
        if r.at + 2 > v.len() {
            return;
        }
        let n = u16::from_le_bytes([v[r.at], v[r.at + 1]]);
        r.at += 2;
        for _ in 0..n {
            r.at += 1;
            let kind = r.u8();
            if kind == 0x55 {
                // An enum has the name of its type here. How many bytes its number has is not in this file, so nothing behind it is read.
                return;
            }
            r.text();
            match kind {
                0x50 => self.type_in(m, &mut r),
                0xe => drop(r.text()),
                2 | 4 | 5 => r.at += 1,
                3 | 6 | 7 => r.at += 2,
                8 | 9 | 0xc => r.at += 4,
                0xa | 0xb | 0xd => r.at += 8,
                _ => return,
            }
        }
    }
    fn type_in(&mut self, m: &'static Mod, r: &mut Reader) {
        if let Some(t) = r.text().and_then(|n| natives::type_named(m, n)) {
            self.name(t);
            self.push(t);
        }
    }
    fn look(&mut self, t: Ty) {
        self.name(t);
        let Kind::Def(d, _) = t.0.k else { return };
        let m = d.module;
        if t.is_delegate() {
            return;
        }
        self.attributes(m, (TYPE_DEF as u32) << 24 | d.row);
        if t.underlying().is_some() {
            self.make(t);
            d.fields.iter().for_each(|f| self.attributes(m, (FIELD as u32) << 24 | f.row));
            return;
        }
        if let Some(p) = t.parent().filter(|p| p.tdef().is_some_and(|d| !library(d))) {
            self.push(p);
        }
        for i in t.interfaces().iter().filter(|i| i.tdef().is_some_and(|d| !library(d))) {
            self.push(*i);
        }
        self.with(t);
        self.constructors(t);
        self.fields(t);
        for f in d.fields.iter().filter(|f| !f.is_static()) {
            self.attributes(m, (FIELD as u32) << 24 | f.row);
        }
        for (row, get, set) in d.all_properties() {
            self.attributes(m, (PROPERTY as u32) << 24 | row);
            for a in [get, set].into_iter().flatten() {
                self.call(Meth::new(a, t, &[]));
            }
            if let Some(g) = get {
                self.holds(Meth::new(g, t, &[]).sig().ret);
            }
        }
        for c in d.methods.iter() {
            self.attributes(m, (METHOD_DEF as u32) << 24 | c.row);
            let hook = ["OnSerializing", "OnSerialized", "OnDeserializing", "OnDeserialized", "OnError"].iter().any(|n| !c.attributes(&format!("{n}Attribute")).is_empty());
            if c.sig().generic == 0 && (hook || c.name.starts_with("op_Implicit") || c.name.starts_with("op_Explicit") || c.name.starts_with("ShouldSerialize")) {
                self.call(Meth::new(c, t, &[]));
            }
            if c.name == ".ctor" {
                Meth::new(c, t, &[]).sig().params.iter().for_each(|p| self.holds(*p));
            }
        }
    }
}

/// What the program uses for all of this.
pub fn uses() -> Vec<Use> {
    let m = members();
    if std::env::var("TRANSLATOR_ROUNDS").is_ok() {
        counts();
    }
    let mut v: Vec<Use> = m.named.iter().map(|t| Use::Named(*t)).collect();
    v.extend(m.made.iter().filter(|t| !t.tdef().is_some_and(|d| d.is_abstract())).map(|t| Use::Make(*t)));
    for s in m.fields.iter().filter(|s| s.1.is_static()) {
        v.push(Use::Static(*s));
        if crate::build::starts(s.0) {
            v.push(Use::Start(s.0));
        }
    }
    for c in &m.called {
        v.push(if virt(*c) { Use::Virtual(*c) } else { Use::Fun(Fun::Code(*c, 0)) });
        if !virt(*c) && crate::build::starts(c.0.owner) && (c.0.def.is_static() || c.name() == ".ctor") {
            v.push(Use::Start(c.0.owner));
        }
    }
    v
}
/// Whether the class of the object says which method runs.
pub fn virt(m: Meth) -> bool {
    m.0.def.is_virtual() && !m.0.def.is_static() && !m.0.owner.is_value()
}

/// The lists of arguments of the generic methods that the program calls, by their numbers. The first one is empty.
fn arguments(p: &Program) -> Vec<Vec<u32>> {
    let mut v = vec![vec![]];
    for m in &members().called {
        let l: Vec<u32> = m.0.args.iter().map(|t| p.id(*t)).collect();
        if !v.contains(&l) {
            v.push(l);
        }
    }
    v
}

/// How many types the running program can make of its own: open ones, and those that nothing in the code names.
pub fn more_types() -> u32 {
    if members().assemblies.is_empty() { 0 } else { 1 << 16 }
}

/// Words behind the objects of types: where the tables of each assembly lie, lists of types with the same hash, and what each type is that the running program makes.
pub fn more_words() -> u32 {
    if more_types() == 0 { 0 } else { 256 + 8192 + more_types() * 24 }
}

pub struct Tables {
    /// For each assembly of the program, its place in the list of those with tables, or `u32::MAX`.
    pub of: Vec<u32>,
    /// The bytes of each one, as words.
    pub data: Vec<Vec<u32>>,
    /// For each one: where its names and its blobs begin, and the number of its assembly; for each of 64 tables the place, the number of rows, the length of a row, and nine columns.
    pub shape: Vec<u32>,
    /// For each one: where the rows of `types`, `refs`, `members` and `methods` begin.
    pub starts: Vec<u32>,
    pub refs: Vec<u32>,
    pub virtuals: Vec<u32>,
    pub lists: Vec<u32>,
    /// Class, row of the method, list of arguments: sorted.
    pub calls: Vec<([u32; 3], Meth)>,
    /// Class, row of the field, its place in an object or that of a static one, and the class of what it holds: sorted.
    pub fields: Vec<[u32; 4]>,
    /// Each generic definition with the classes made of it.
    pub instances: Vec<u32>,
}
/// How many numbers a table of an assembly takes in `shape`.
pub const TABLE: usize = 12;
pub const HEAD: usize = 3;

pub fn tables(p: &Program) -> Tables {
    let all = members();
    let mut t = Tables { of: p.modules.iter().map(|m| all.assemblies.iter().position(|a| a == m).map_or(u32::MAX, |i| i as u32)).collect(), data: vec![], shape: vec![], starts: vec![], refs: vec![], virtuals: vec![], lists: vec![], calls: vec![], fields: vec![], instances: vec![] };
    let id = |x: Ty| p.ids.get(&x).copied().unwrap_or(0);
    // A type without a number is named by its assembly and its row, if the program has the tables.
    let named = |d: &'static TDef| match id(Ty::def(d, &[])) {
        0 => all.assemblies.iter().position(|a| **a == *d.module.m.name).map_or(0, |k| 1 << 31 | (k as u32) << 24 | d.row),
        i => i,
    };
    for a in &all.assemblies {
        let m = assembly(a).unwrap();
        let (d, strings, blobs, tables) = m.m.raw();
        t.data.push(d.chunks(4).map(|c| c.iter().enumerate().map(|(i, b)| (*b as u32) << (8 * i)).sum()).collect());
        t.shape.extend([strings, blobs, p.module(a) as u32]);
        for (at, rows, size, cols) in tables {
            t.shape.extend([at, rows, size]);
            t.shape.extend((0..TABLE - 3).map(|i| cols.get(i).map_or(0, |c| c.0 | (c.1 as u32) << 16)));
        }
        // The class of each type that the assembly defines or names, or 0 if the program has none.
        let defs = m.types();
        let by: BTreeMap<u32, &'static TDef> = defs.iter().map(|d| (d.row, *d)).collect();
        t.starts.push(t.refs.len() as u32);
        t.refs.push(0);
        t.refs.extend((1..=m.m.rows(TYPE_DEF)).map(|r| by.get(&r).map_or(0, |d| named(d))));
        t.starts.push(t.refs.len() as u32);
        t.refs.push(0);
        // A name of a type that the program's files do not have is no mistake until somebody asks for it.
        t.refs.extend((1..=m.m.rows(TYPE_REF)).map(|r| m.type_token((TYPE_REF as u32) << 24 | r).tdef().map_or(0, named)));
        // For the constructors that attributes name: the class, and the row of the method in its assembly.
        t.starts.push(t.refs.len() as u32);
        t.refs.extend([0, 0]);
        let used: HashSet<u32> = (1..=m.m.rows(CUSTOM_ATTRIBUTE)).map(|r| Kinds::CustomAttributeType.read(m.m.get(CUSTOM_ATTRIBUTE, r, 1))).filter(|x| x.0 == MEMBER_REF).map(|x| x.1).collect();
        for r in 1..=m.m.rows(MEMBER_REF) {
            let c = used.contains(&r).then(|| m.method_known((MEMBER_REF as u32) << 24 | r)).flatten();
            t.refs.extend(c.map_or([0, 0], |c| [if c.0.owner.args().is_empty() { named(c.0.def.owner()) } else { id(c.0.owner) }, c.0.def.row]));
        }
        // For each method its place among the virtual ones, and one more, or 0.
        t.starts.push(t.refs.len() as u32);
        let first = t.refs.len();
        t.refs.extend((0..=m.m.rows(METHOD_DEF)).map(|_| 0));
        for d in defs.iter() {
            if d.interface() {
                for (i, x) in d.methods.iter().filter(|x| x.is_virtual() && !x.is_static()).enumerate() {
                    t.refs[first + x.row as usize] = i as u32 + 1;
                }
                continue;
            }
            for x in d.methods.iter().filter(|x| x.is_virtual() && !x.is_static()) {
                t.refs[first + x.row as usize] = Meth::open(x, d.own()).slot() as u32 + 1;
            }
        }
        // For each type where its virtual methods begin, and there for each one how many classes above it the method is, and its row.
        t.starts.push(t.refs.len() as u32);
        t.refs.push(0);
        for r in 1..=m.m.rows(TYPE_DEF) {
            t.refs.push(t.virtuals.len() as u32);
            let Some(d) = by.get(&r) else { continue };
            if d.interface() {
                t.virtuals.extend(d.methods.iter().filter(|x| x.is_virtual() && !x.is_static()).map(|x| x.row));
                continue;
            }
            for s in d.own().slots() {
                let up = d.own().chain().position(|k| k.tdef() == s.runs.0.owner.tdef()).unwrap() as u32;
                t.virtuals.push(up << 24 | s.runs.0.def.row);
            }
        }
        t.refs.push(t.virtuals.len() as u32);
    }
    let lists = arguments(p);
    for l in &lists {
        t.lists.push(l.len() as u32);
        t.lists.extend((0..4).map(|i| l.get(i).copied().unwrap_or(0)));
    }
    for m in &all.called {
        let l: Vec<u32> = m.0.args.iter().map(|t| p.id(*t)).collect();
        t.calls.push(([p.id(m.0.owner), m.0.def.row, lists.iter().position(|x| *x == l).unwrap() as u32], *m));
    }
    t.calls.sort_by_key(|x| x.0);
    for s in &all.fields {
        if s.1.is_static() {
            let Some(x) = p.statics.get(&s.0).and_then(|x| Some((x.at, *x.fields.get(&s.1)?))) else { continue };
            t.fields.push([p.id(s.0), s.1.row, x.0 * 4 + x.1, p.id(s.ty())]);
            continue;
        }
        // In the box of a struct its fields stand behind the head.
        let at = crate::layout::offset(s.0, s.1) + if s.0.is_value() { crate::layout::HEAD } else { 0 };
        t.fields.push([p.id(s.0), s.1.row, at, p.id(s.ty())]);
    }
    t.fields.sort();
    let mut by: Vec<(u32, u32)> = p.classes.iter().enumerate().skip(1).filter_map(|(i, t)| if let Kind::Def(d, [_, ..]) = t.0.k { Some((id(Ty::def(d, &[])), i as u32)).filter(|x| x.0 != 0) } else { None }).collect();
    by.sort();
    t.instances = by.into_iter().flat_map(|(d, i)| [d, i]).collect();
    t
}
/// What the lists are made of, by their generic definitions: to see what makes them long.
pub fn counts() {
    let m = members();
    for (what, l) in [("named", m.named.clone()), ("made", m.made.clone()), ("called", m.called.iter().map(|c| c.0.owner).collect())] {
        let mut by: BTreeMap<String, usize> = BTreeMap::new();
        l.iter().for_each(|t| *by.entry(t.tdef().map_or("-".into(), |d| d.full())).or_default() += 1);
        let mut v: Vec<_> = by.into_iter().collect();
        v.sort_by_key(|x| std::cmp::Reverse(x.1));
        eprintln!("{what}: {} of {} kinds", l.len(), v.len());
        v.iter().take(28).for_each(|(n, c)| eprintln!("   {c} {n}"));
    }
}
