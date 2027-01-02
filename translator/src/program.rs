//! What the functions of a program have to know of each other: numbers of classes, places of static fields, the rows of exact types for shared
//! code, and what each function can do.

use crate::build;
use crate::ir::*;
use crate::layout;
use crate::names::{clean, Names};
use crate::natives::{self, FAILS, GC, OS, TH, VM};
use crate::reach::*;
use crate::types::*;
use std::collections::{BTreeMap, HashMap, HashSet};

/// Shared code gets the exact types from a row of numbers. Methods of a type share one, a method with arguments of its own has another.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Row {
    Type(Ty),
    Meth(Meth),
}
impl Row {
    fn text(self) -> String {
        match self {
            Row::Type(t) => t.exact(),
            Row::Meth(m) => m.exact(),
        }
    }
}
/// Something that a row says.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Look {
    Class(Ty),
    /// Where the static fields of a type begin.
    Statics(Ty),
    /// The same for those of which each thread has its own: the word behind the beginning of what the thread has.
    Own(Ty),
    Row(Row),
}
impl Look {
    fn text(self) -> String {
        match self {
            Look::Class(t) => format!("0 {}", t.exact()),
            Look::Statics(t) => format!("1 {}", t.exact()),
            Look::Own(t) => format!("3 {}", t.exact()),
            Look::Row(r) => format!("2 {}", r.text()),
        }
    }
}

/// How a function learns which types it works for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Context {
    None,
    /// The class of `this` says it: which generic class above it is meant.
    This(u32),
    /// It gets the row as an argument.
    Given,
}

/// A virtual call, for all exact types that share its code.
pub struct Slot {
    pub name: String,
    /// For each class that can come: what runs.
    pub arms: Vec<(Ty, Meth)>,
    pub fx: u32,
    /// The exact methods, for those where the caller has to say which one it means.
    pub exact: Vec<Meth>,
    /// Whether it has to: a generic method, or one of an interface that a class has several times, as `IHandler<Open>` and `IHandler<Close>`.
    pub select: bool,
}

pub struct Statics {
    /// The word that says whether the class has been initialized. The fields come behind it, each at so many bytes.
    pub at: u32,
    /// The word that the fields of a thread begin at, behind the beginning of what the thread has.
    pub own: u32,
    pub fields: HashMap<&'static FDef, u32>,
}

pub struct Program {
    pub r: Reach,
    pub names: Names,
    /// The number of each class that the program can meet, and its name in the code.
    pub ids: HashMap<Ty, u32>,
    pub classes: Vec<Ty>,
    /// The last number below a class.
    pub last: Vec<u32>,
    pub consts: Vec<String>,
    pub statics: HashMap<Ty, Statics>,
    pub static_refs: Vec<u32>,
    pub statics_end: u32,
    /// References of each thread that functions written by hand have: the name of the constant, and the word.
    pub own_places: Vec<(String, u32)>,
    /// Static fields of which each thread has its own: how many words, and where references are.
    pub local_bytes: u32,
    pub local_refs: Vec<u32>,
    pub looks: HashMap<Row, Vec<Look>>,
    pub rows: HashMap<Row, u32>,
    pub row_table: Vec<u32>,
    pub slots: HashMap<Meth, Slot>,
    /// Functions that need a row.
    pub with_row: HashSet<Fun>,
    pub fx: HashMap<Fun, u32>,
    /// Of the arguments that are lent to a function, those that it changes.
    pub writes: HashMap<Fun, u64>,
    /// The functions that delegates can stand for, by the shape of the delegate.
    pub delegates: BTreeMap<String, (Ty, Vec<Target>)>,
    pub target_ids: HashMap<(Fun, bool, Ty), u32>,
    pub invoke_fx: HashMap<Ty, u32>,
    /// Virtual calls and delegates that can come to a function written by hand. Such a function leaves it to its caller to keep the arguments.
    pub slots_by_hand: HashSet<Meth>,
    pub invokes_by_hand: HashSet<Ty>,
    /// Where data of the program lie, and their words.
    pub data: HashMap<&'static FDef, u32>,
    /// Where texts begin.
    pub texts: Vec<u32>,
    /// Where the objects for classes begin, and how many words each has.
    pub types_at: u32,
    pub type_words: u32,
    /// Where the data and texts begin.
    pub image_at: u32,
    pub image_end: u32,
    /// The assemblies, by their names, and where a word for the object of each one lies.
    pub modules: Vec<String>,
    pub assemblies_at: u32,
}
/// What a delegate calls: a function, or a virtual method.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Target {
    pub m: Meth,
    pub virt: bool,
    pub id: u32,
}

/// The first word of static fields. The words before it are for null, which nothing may write to, and for flags of the runtime.
pub const FIRST_STATIC: u32 = 4096 + 64;

/// Whether each thread has its own copy of a static field.
pub fn own(f: &FDef) -> bool {
    !f.attributes("ThreadStaticAttribute").is_empty()
}

/// The row that a method in shared code gets.
pub fn row_of(m: Meth) -> Option<Row> {
    if m.0.args.iter().any(|t| t.0.any) {
        // What .NET has for arrays is generic methods, but which one it is says the array.
        if m.0.owner.is_def("System", "SZArrayHelper") {
            return Some(Row::Type(Ty::array(m.0.args[0])));
        }
        return Some(Row::Meth(m));
    }
    m.0.owner.0.any.then_some(Row::Type(m.0.owner))
}
/// The interfaces of a type as .NET lists them: an array has some for its elements, too.
pub fn interfaces_of(t: Ty) -> Vec<Ty> {
    let mut v = t.interfaces().to_vec();
    if let Kind::Array(e) = t.0.k {
        v = Ty::array_class().interfaces().to_vec();
        v.extend(["IList`1", "ICollection`1", "IEnumerable`1", "IReadOnlyList`1", "IReadOnlyCollection`1"].map(|n| Ty::def(core().find("System.Collections.Generic", n).unwrap(), &[e])));
    }
    v
}
/// The row that a caller passes to a method. What kind of row it is says the shared code, which can know less than this method.
pub fn row_for(m: Meth) -> Option<Row> {
    Some(match row_of(m.shape())? {
        Row::Meth(_) => Row::Meth(m),
        Row::Type(_) => Row::Type(m.0.owner),
    })
}
/// Whether an object has a row for this class that it is or that stands above it: `CLASS_ROWS` has them from the top. That is so for a generic class in terms of any class, also where the program names the class: `Checker<E> : Visitor<object>`.
pub fn has_row(t: Ty) -> bool {
    t.shape().0.any || matches!(t.0.k, Kind::Array(e) if e.is_ref() || e.shape().0.any)
}
/// How many of them stand above a type.
fn level(t: Ty) -> u32 {
    t.chain().skip(1).filter(|p| has_row(*p)).count() as u32
}

impl Program {
    pub fn new(r: Reach) -> Program {
        let mut defs: Vec<&'static TDef> = vec![];
        let mut done: HashSet<Ty> = HashSet::new();
        let mut add = |t: Ty| {
            fn all(t: Ty, v: &mut Vec<&'static TDef>, done: &mut HashSet<Ty>) {
                if !done.insert(t) {
                    return;
                }
                match t.0.k {
                    Kind::Def(d, a) => {
                        v.push(d);
                        a.iter().for_each(|t| all(*t, v, done));
                        // A struct in Blood names the types of its fields.
                        if t.is_value() && t.number().is_none() {
                            d.fields.iter().filter(|f| !f.is_static()).for_each(|f| all(Step(t, f).ty(), v, done));
                        }
                    }
                    Kind::Array(t) | Kind::Multi(t, _) | Kind::ByRef(t) | Kind::Ptr(t) => all(t, v, done),
                    _ => {}
                }
                if let Some(p) = t.parent() {
                    all(p, v, done);
                }
            }
            all(t, &mut defs, &mut done);
        };
        for (f, c) in &r.codes {
            add(f.meth().0.owner);
            f.meth().0.args.iter().chain(&f.meth().takes()).chain([&f.meth().sig().ret]).for_each(|t| add(*t));
            c.unit.vars.iter().for_each(|v| add(v.ty));
            for s in c.unit.blocks.iter().flat_map(|b| &b.stms) {
                match &s.op {
                    Op::Load(p, _) | Op::Store(p, _) | Op::Addr(p) => p.path.iter().for_each(|s| {
                        add(s.0);
                        add(s.ty());
                    }),
                    Op::Call(c) => {
                        add(c.m.0.owner);
                        c.m.takes().iter().for_each(|t| add(*t));
                        add(c.m.sig().ret);
                    }
                    Op::Invoke(m) | Op::New(m) => {
                        add(m.0.owner);
                        m.takes().iter().for_each(|t| add(*t));
                        add(m.sig().ret);
                    }
                    _ => {}
                }
            }
        }
        r.made.iter().chain(&r.named).chain(&r.started).for_each(|t| add(*t));
        r.calls.keys().for_each(|m| {
            add(m.0.owner);
            m.takes().iter().for_each(|t| add(*t));
            add(m.sig().ret);
        });
        r.statics.iter().for_each(|s| add(s.0));
        crate::natives::names().into_iter().for_each(|t| add(t));
        crate::reflect::members().named.iter().for_each(|t| add(*t));
        for t in r.made.iter().chain(&r.named) {
            t.interfaces().iter().for_each(|t| add(*t));
        }
        let mut modules: Vec<String> = defs.iter().map(|d| d.module.m.name.clone()).collect();
        modules.extend(r.codes.keys().map(|f| f.meth().0.def.module.m.name.clone()));
        modules.extend(crate::natives::by_name().iter().map(|t| t.tdef().unwrap().module.m.name.clone()));
        modules.extend(crate::natives::resources().into_iter().map(|x| x.0));
        modules.extend(crate::reflect::members().assemblies.iter().map(|a| a.to_string()));
        modules.sort();
        modules.dedup();
        let mut names = Names::new(defs);
        let all: Vec<Fun> = r.codes.keys().copied().collect();
        names.functions(&all, &build::lendable);
        let mut p = Program {
            r,
            names,
            ids: HashMap::new(),
            classes: vec![],
            last: vec![],
            consts: vec![],
            statics: HashMap::new(),
            static_refs: vec![],
            statics_end: 0,
            own_places: vec![],
            local_bytes: 0,
            local_refs: vec![],
            looks: HashMap::new(),
            rows: HashMap::new(),
            row_table: vec![],
            slots: HashMap::new(),
            with_row: HashSet::new(),
            fx: HashMap::new(),
            writes: HashMap::new(),
            delegates: BTreeMap::new(),
            target_ids: HashMap::new(),
            invoke_fx: HashMap::new(),
            slots_by_hand: HashSet::new(),
            invokes_by_hand: HashSet::new(),
            data: HashMap::new(),
            texts: vec![],
            types_at: 0,
            type_words: 0,
            image_at: 0,
            image_end: 0,
            modules,
            assemblies_at: 0,
        };
        // Types that the runtime itself names.
        for t in [Ty::object(), Ty::string(), Ty::runtime_type(), Ty::exception(), Ty::delegate()].into_iter().chain(crate::natives::names()) {
            p.names.ty(t);
        }
        p.number_delegates();
        p.make_slots();
        p.find_rows();
        p.number_classes();
        p.place_statics();
        p.fill_rows();
        p.effects();
        p.find_writes();
        p.place_image();
        p
    }

    /// The Blood type whose function `on` starts a class.
    pub fn starter(&self, t: Ty) -> String {
        format!("on{}", &self.consts[self.id(t) as usize][1..])
    }
    /// The number of an assembly.
    pub fn module(&self, name: &str) -> usize {
        self.modules.iter().position(|m| m == name).unwrap_or_else(|| panic!("no assembly {name}"))
    }
    /// The word where the data of a field are.
    pub fn data_at(&self, f: &'static FDef) -> u32 {
        self.data[&f]
    }

    /// The value of a type that has only zeros.
    pub fn zero(&self, t: Ty) -> String {
        match (t.number(), t.0.k) {
            _ if t.is_void() => "()".into(),
            (Some(n), _) => crate::emit::number(n, 0),
            (_, Kind::ByRef(_)) => "Loc.null".into(),
            _ if t.is_ref() => format!("{}.null", self.names.ty(t)),
            _ => format!("{}.zero", self.names.ty(t)),
        }
    }

    /// The code of a function that is named in shared or in exact terms.
    pub fn code(&self, f: Fun) -> Fun {
        self.r.code_of(f)
    }

    fn number_delegates(&mut self) {
        let mut all: Vec<(Ty, Meth, bool)> = self.r.delegates.iter().copied().collect();
        all.sort_by_cached_key(|(t, m, v)| (t.shape().exact(), m.exact(), *v, t.exact()));
        let mut n = 0;
        for (t, m, virt) in all {
            let virt = virt && m.0.def.is_virtual();
            let s = t.shape();
            let f = if virt { Fun::Code(m.shape(), 0) } else { self.code(Fun::Code(m, 0)) };
            let e = self.delegates.entry(s.exact()).or_insert((s, vec![]));
            self.target_ids.entry((f, virt, s)).or_insert_with(|| {
                n += 1;
                e.1.push(Target { m: f.meth(), virt, id: n });
                n
            });
        }
    }

    fn make_slots(&mut self) {
        let mut l: Vec<(&Meth, &Vec<(Ty, Meth)>)> = self.r.calls.iter().collect();
        l.sort_by_cached_key(|x| x.0.exact());
        let mut taken = HashSet::new();
        let mut has: HashMap<(Meth, Ty), Meth> = HashMap::new();
        for (m, arms) in l {
            let s = m.shape();
            let name = || {
                let same = m.0.owner.tdef().unwrap().methods.iter().filter(|x| x.is_virtual() && x.name == m.0.def.name).count() > 1;
                let mut n = format!("{}.{}_v", self.names.class(s.0.owner), clean(m.0.def.name.rsplit('.').next().unwrap()));
                // The types of its parameters, as for other functions with a name that several have. Not its number: each system has other ones in .NET's library.
                if same {
                    for t in &m.0.def.sig().params {
                        n.push('_');
                        n.push_str(&self.names.param(*t));
                    }
                }
                for t in s.0.args.iter().filter(|t| !t.is_ref()) {
                    n.push('_');
                    n.push_str(&self.names.exact(t.plain()));
                }
                match n.split_once('.') {
                    Some((c, f)) => format!("{c}.{}", crate::names::short_name(f.to_string())),
                    None => n,
                }
            };
            let e = self.slots.entry(s).or_insert_with(|| {
                let mut n = name();
                while !taken.insert(n.clone()) {
                    n.push('_');
                }
                Slot { name: n, arms: vec![], fx: 0, exact: vec![], select: !s.0.args.is_empty() }
            });
            if m.0.args.is_empty() {
                for a in arms {
                    match has.get(&(s, a.0)) {
                        Some(m) if *m == a.1 => {}
                        Some(_) => e.select = true,
                        None => {
                            has.insert((s, a.0), a.1);
                            e.arms.push(*a);
                        }
                    }
                }
            }
            e.exact.push(*m);
        }
        for s in self.slots.values_mut() {
            if s.select { s.arms.clear() } else { s.exact.clear() }
        }
        for (f, m) in self.r.blurred_calls() {
            assert!(!self.selects(m), "{f:?} has an `object` for its source, but {m} needs the exact type");
        }
    }
    /// Whether a call of this virtual method says which exact one it means.
    pub fn selects(&self, m: Meth) -> bool {
        self.slots.get(&m.shape()).is_some_and(|s| s.select)
    }

    // ------------------------------------------------------------ rows

    /// What the code of a function has to look up, and the shared functions that it passes a row to.
    fn looks_of(&self, u: &Unit) -> Vec<Look> {
        let mut v = vec![];
        for r in &u.regions {
            if let Part::Catch(t, _) = r.part {
                if t.0.any {
                    v.push(Look::Class(t));
                }
            }
        }
        for s in u.blocks.iter().flat_map(|b| &b.stms) {
            match &s.op {
                Op::Alloc(t) | Op::NewMulti(t) | Op::Cast(t) | Op::Is(t) | Op::IsA(t) | Op::TypeOf(t) | Op::Unbox(t) if t.0.any => v.push(Look::Class(*t)),
                Op::Box(t) if t.0.any => v.push(Look::Class(t.nullable_of().unwrap_or(*t))),
                Op::Open(t) if t.0.any => v.extend([Look::Class(t.nullable_of().unwrap_or(*t)), Look::Class(*t)]),
                Op::Exactly(t) if t.0.any => v.push(Look::Class(*t)),
                Op::NewArr(t) if t.0.any => v.push(Look::Class(Ty::array(*t))),
                Op::Start(t) if t.0.any => v.push(Look::Statics(*t)),
                Op::Load(p, _) | Op::Store(p, _) | Op::Addr(p) if p.base == Base::Static && p.path[0].0 .0.any => v.push(if own(p.path[0].1) { Look::Own(p.path[0].0) } else { Look::Statics(p.path[0].0) }),
                Op::Delegate(t, m, virt) => {
                    if t.0.any {
                        v.push(Look::Class(*t));
                    }
                    if !(*virt && m.0.def.is_virtual()) {
                        self.pass(Fun::Code(*m, 0), &mut v);
                    } else if m.any() && self.selects(*m) {
                        v.push(Look::Row(Row::Meth(*m)));
                    }
                }
                Op::Call(c) if !c.by_class => self.pass(Fun::Code(c.m, c.lent), &mut v),
                Op::Call(c) if c.m.any() && self.selects(c.m) => v.push(Look::Row(Row::Meth(c.m))),
                Op::New(m) => self.pass(Fun::New(*m), &mut v),
                _ => {}
            }
        }
        v
    }
    fn pass(&self, f: Fun, v: &mut Vec<Look>) {
        if f.meth().any() && self.context(f) == Context::Given {
            v.push(Look::Row(row_for(f.meth()).unwrap()));
        }
    }
    /// How a function gets its row.
    pub fn context(&self, f: Fun) -> Context {
        let c = self.code(f);
        if !self.with_row.contains(&c) {
            return Context::None;
        }
        let m = c.meth();
        if let Fun::New(_) = f {
            return Context::Given;
        }
        if m.0.owner.is_def("System", "SZArrayHelper") {
            return Context::This(0);
        }
        if m.0.def.is_static() || m.0.owner.is_value() || m.0.owner.is_interface() || m.0.args.iter().any(|t| t.0.any) {
            Context::Given
        } else {
            Context::This(level(m.0.owner))
        }
    }

    fn find_rows(&mut self) {
        // A function needs a row if it looks something up, or if one that it calls gets a row from it.
        loop {
            let new: Vec<Fun> = self.r.codes.iter().filter(|(f, _)| f.meth().any() && !self.with_row.contains(f)).filter(|(_, c)| !self.looks_of(&c.unit).is_empty()).map(|(f, _)| *f).collect();
            if new.is_empty() {
                break;
            }
            self.with_row.extend(new);
        }
        for (f, c) in &self.r.codes {
            if self.with_row.contains(f) {
                let r = row_of(f.meth()).unwrap();
                let l = self.looks_of(&c.unit);
                self.looks.entry(r).or_default().extend(l);
            }
        }
        for l in self.looks.values_mut() {
            l.sort_by_cached_key(|l| l.text());
            l.dedup();
        }
    }
    /// The place of something in the row of a function.
    pub fn place(&self, f: Fun, l: Look) -> usize {
        let r = row_of(f.meth()).unwrap_or_else(|| panic!("{f:?} has no row for {l:?}"));
        self.looks.get(&r).and_then(|v| v.iter().position(|x| *x == l)).unwrap_or_else(|| panic!("{f:?} does not know {l:?}"))
    }

    /// All rows that there have to be, each for exact types.
    fn exact_rows(&self) -> Vec<Row> {
        let mut v: Vec<Row> = vec![];
        for (f, c) in &self.r.codes {
            if self.with_row.contains(f) {
                for x in &c.of {
                    let m = x.meth();
                    v.push(match row_of(f.meth()).unwrap() {
                        Row::Meth(_) => Row::Meth(m),
                        Row::Type(t) if matches!(t.0.k, Kind::Array(_)) => Row::Type(Ty::array(m.0.args[0])),
                        Row::Type(_) => Row::Type(m.0.owner),
                    });
                }
            }
        }
        for s in self.slots.values() {
            v.extend(s.exact.iter().map(|m| Row::Meth(*m)));
        }
        v.sort_by_cached_key(|r| r.text());
        v.dedup();
        v
    }
    fn shape_row(r: Row) -> Row {
        match r {
            Row::Type(t) => match t.0.k {
                Kind::Array(e) => {
                    let h = core().find("System", "SZArrayHelper").unwrap();
                    let m = Meth::new(h.methods.iter().find(|m| m.sig().generic == 1).unwrap(), Ty::def(h, &[]), &[e]);
                    Row::Type(Ty::array(m.shape().0.args[0]))
                }
                _ => Row::Type(t.shape()),
            },
            Row::Meth(m) => Row::Meth(m.shape()),
        }
    }
    fn fill_look(l: Look, r: Row) -> Look {
        let (c, m): (&[Ty], &[Ty]) = match r {
            Row::Type(t) => match &t.0.k {
                Kind::Array(e) => (&[], std::slice::from_ref(e)),
                _ => (t.args(), &[]),
            },
            Row::Meth(x) => (x.0.owner.args(), x.0.args),
        };
        match l {
            Look::Class(t) => Look::Class(t.fill(c, m)),
            Look::Statics(t) => Look::Statics(t.fill(c, m)),
            Look::Own(t) => Look::Own(t.fill(c, m)),
            Look::Row(Row::Type(t)) => Look::Row(Row::Type(t.fill(c, m))),
            Look::Row(Row::Meth(x)) => Look::Row(Row::Meth(x.fill(c, m))),
        }
    }
    fn fill_rows(&mut self) {
        let all = self.exact_rows();
        let mut at = 1;
        for r in &all {
            self.rows.insert(*r, at);
            at += self.looks.get(&Self::shape_row(*r)).map_or(1, |l| l.len().max(1)) as u32;
        }
        let mut table = vec![0; 1];
        for r in &all {
            let l = self.looks.get(&Self::shape_row(*r)).cloned().unwrap_or_default();
            if l.is_empty() {
                table.push(0);
            }
            for l in l {
                table.push(match Self::fill_look(l, *r) {
                    Look::Class(t) => self.id(t),
                    Look::Statics(t) => self.statics[&t].at,
                    Look::Own(t) => self.statics[&t].own,
                    // Where nothing leads, nobody asks for the row.
                    Look::Row(r) => self.rows.get(&r).copied().unwrap_or(0),
                });
            }
        }
        self.row_table = table;
    }

    // ------------------------------------------------------------ classes

    /// The number of a class.
    pub fn id(&self, t: Ty) -> u32 {
        *self.ids.get(&t).unwrap_or_else(|| panic!("{t} has no number"))
    }
    fn number_classes(&mut self) {
        let mut all: HashSet<Ty> = HashSet::new();
        let mut add = |t: Ty| {
            fn all_of(t: Ty, all: &mut HashSet<Ty>) {
                for t in std::iter::successors(Some(t), |t| t.above()) {
                    if !all.insert(t) {
                        break;
                    }
                    // What it is made of has a number, too: its name needs that.
                    match t.0.k {
                        Kind::Def(d, a) => {
                            a.iter().for_each(|t| all_of(*t, all));
                            // A generic type can be asked for its definition.
                            if !a.is_empty() {
                                all_of(Ty::def(d, &[]), all);
                            }
                        }
                        Kind::Array(t) | Kind::Multi(t, _) | Kind::ByRef(t) | Kind::Ptr(t) => all_of(t, all),
                        _ => {}
                    }
                }
            }
            all_of(t, &mut all);
        };
        self.r.made.iter().chain(&self.r.named).chain(&self.r.started).for_each(|t| add(*t));
        for r in self.exact_rows() {
            for l in self.looks.get(&Self::shape_row(r)).into_iter().flatten() {
                if let Look::Class(t) = Self::fill_look(*l, r) {
                    add(t);
                }
            }
            if let Row::Type(t) = r {
                add(t);
            }
        }
        // A class, then all below it, so that a class and its subclasses are a range.
        let mut below: HashMap<Option<Ty>, Vec<Ty>> = HashMap::new();
        for t in &all {
            below.entry(t.above()).or_default().push(*t);
        }
        below.values_mut().for_each(|v| v.sort_by_cached_key(|t| t.exact()));
        self.classes.push(Ty::object());
        self.last.push(0);
        fn visit(p: &mut Program, t: Ty, below: &HashMap<Option<Ty>, Vec<Ty>>) {
            let id = p.classes.len() as u32;
            p.classes.push(t);
            p.last.push(id);
            p.ids.insert(t, id);
            for c in below.get(&Some(t)).into_iter().flatten() {
                visit(p, *c, below);
            }
            p.last[id as usize] = p.classes.len() as u32 - 1;
        }
        // System.Object is the first one, and those without a parent come last: interfaces, and types that are only asked for.
        let mut top = below.get(&None).cloned().unwrap_or_default();
        top.sort_by_key(|t| *t != Ty::object());
        for t in top {
            visit(self, t, &below);
        }
        if std::env::var("TRANSLATOR_COUNTS").is_ok() {
            let mut by: BTreeMap<String, usize> = BTreeMap::new();
            all.iter().for_each(|t| *by.entry(t.tdef().map_or("-".into(), |d| d.full())).or_default() += 1);
            let mut v: Vec<_> = by.into_iter().collect();
            v.sort_by_key(|x| std::cmp::Reverse(x.1));
            v.iter().take(60).for_each(|(n, c)| eprintln!("{c} {n}"));
            all.iter().filter(|t| !self.ids.contains_key(t)).take(20).for_each(|t| eprintln!("no number: {t}, below {:?}", t.parent()));
        }
        let mut taken = HashSet::new();
        for (i, t) in self.classes.iter().enumerate() {
            let mut n = format!("C_{}", self.names.exact(*t));
            if n.len() > 60 {
                n.truncate(50);
                n = format!("{n}_{i}");
            }
            if i > 0 && !taken.insert(n.clone()) {
                n = format!("{n}_{i}");
                taken.insert(n.clone());
            }
            self.consts.push(n);
        }
    }

    fn place_statics(&mut self) {
        let mut by: HashMap<Ty, Vec<&'static FDef>> = HashMap::new();
        for s in &self.r.statics {
            by.entry(s.0).or_default().push(s.1);
        }
        for t in &self.r.started {
            by.entry(*t).or_default();
        }
        for r in self.exact_rows() {
            for l in self.looks.get(&Self::shape_row(r)).into_iter().flatten() {
                if let Look::Statics(t) | Look::Own(t) = Self::fill_look(*l, r) {
                    by.entry(t).or_default();
                }
            }
        }
        let mut all: Vec<(Ty, Vec<&'static FDef>)> = by.into_iter().collect();
        all.sort_by_cached_key(|x| x.0.exact());
        let mut at = FIRST_STATIC;
        for (t, mut l) in all {
            // All fields of a generic type, because other exact types can use others of them, and they have to be at the same places.
            if !t.args().is_empty() {
                l = t.tdef().unwrap().fields.iter().filter(|f| f.is_static() && !f.literal() && f.rva.is_none()).copied().collect();
            }
            l.sort_by_key(|f| f.row);
            l.dedup();
            // Those of which each thread has its own are together, too: shared code only learns where they begin.
            let from = self.local_bytes.div_ceil(8) * 2;
            let mut s = Statics { at, own: from, fields: HashMap::new() };
            let (mut k, mut n_own) = (8u32, 0u32);
            for f in l {
                let ft = Step(t, f).ty();
                let (n, align) = layout::size(ft);
                let own = own(f);
                let place = if own { &mut n_own } else { &mut k };
                *place = place.div_ceil(align) * align;
                s.fields.insert(f, *place);
                let at = *place / 4 + if own { from } else { at };
                *place += n;
                if own { &mut self.local_refs } else { &mut self.static_refs }.extend(layout::refs(ft).iter().map(|r| at + r));
            }
            if n_own > 0 {
                self.local_bytes = from * 4 + n_own;
            }
            at += k.div_ceil(8) * 2;
            self.statics.insert(t, s);
        }
        for (n, t, f) in crate::natives::own_fields() {
            let f = t.tdef().unwrap().field(&f);
            assert!(own(f), "{n} is no field of a thread");
            let s = &self.statics[&t];
            self.own_places.push((n, s.own * 4 + s.fields[f]));
        }
        for (n, t, f) in crate::natives::static_fields() {
            let s = &self.statics[&t];
            self.own_places.push((n, s.at + s.fields[t.tdef().unwrap().field(&f)] / 4));
        }
        for n in crate::natives::own() {
            self.local_bytes = self.local_bytes.div_ceil(4) * 4;
            self.local_refs.push(self.local_bytes / 4);
            self.own_places.push((n, self.local_bytes / 4));
            self.local_bytes += 4;
        }
        for n in crate::natives::shared() {
            self.static_refs.push(at);
            self.own_places.push((n, at));
            at += 2;
        }
        self.assemblies_at = at;
        let n = self.modules.len() as u32;
        self.static_refs.extend(at..at + n);
        self.statics_end = at + n.div_ceil(2) * 2;
    }

    /// Behind the static fields: objects for classes, data, and texts. All of them are there when the program starts.
    fn place_image(&mut self) {
        let mut at = self.statics_end;
        self.types_at = at;
        self.type_words = layout::object(Ty::runtime_type());
        // Behind them those that the running program makes.
        at += self.type_words * (self.classes.len() as u32 + crate::reflect::more_types()) + crate::reflect::more_words();
        self.image_at = at;
        let mut data: Vec<&'static FDef> = self.r.data.iter().copied().collect();
        data.sort_by_key(|f| (f.module.m.name.clone(), f.row));
        for f in data {
            self.data.insert(f, at);
            at += natives::data_size(f).div_ceil(8) * 2;
        }
        let texts = natives::texts();
        self.texts = vec![0; texts.len()];
        for (i, t) in texts {
            self.texts[i as usize] = at;
            // Its head, how long it is, and the letters with a zero behind them.
            let w = 3 + (t.len() as u32 + 1).div_ceil(2);
            at += w + w % 2;
        }
        self.image_end = at;
    }

    // ------------------------------------------------------------ what is changed

    /// Which of the arguments that are lent to a function it changes: itself, or one that it lends them to.
    fn find_writes(&mut self) {
        for (f, c) in &self.r.codes {
            if c.unit.lent != 0 {
                let mut w = 0;
                for s in c.unit.blocks.iter().flat_map(|b| &b.stms) {
                    let store = match &s.op {
                        Op::Store(Place { base: Base::Var(v), .. }, _) => Some(*v),
                        _ => None,
                    };
                    for v in store.into_iter().chain(s.dst) {
                        if let VKind::Lent(i) = c.unit.vars[v as usize].kind {
                            w |= 1 << i;
                        }
                    }
                }
                self.writes.insert(*f, w);
            }
        }
        loop {
            let mut same = true;
            let all: Vec<Fun> = self.writes.keys().copied().collect();
            for f in all {
                let c = &self.r.codes[&f];
                let mut w = self.writes[&f];
                for s in c.unit.blocks.iter().flat_map(|b| &b.stms) {
                    if let Op::Call(k) = &s.op {
                        let m = self.lends(k);
                        for (i, a) in s.args.iter().enumerate() {
                            if let Arg::Lend(v, _) = a {
                                if let VKind::Lent(p) = c.unit.vars[*v as usize].kind {
                                    w |= (m >> i & 1) << p;
                                }
                            }
                        }
                    }
                }
                if self.writes[&f] != w {
                    self.writes.insert(f, w);
                    same = false;
                }
            }
            if same {
                break;
            }
        }
    }
    /// The arguments that a call lends to a function which changes them.
    pub fn lends(&self, c: &Call) -> u64 {
        if let Some(n) = natives::of(c.m) {
            return n.lent;
        }
        self.writes.get(&self.code(Fun::Code(c.m, c.lent))).copied().unwrap_or(c.lent)
    }

    // ------------------------------------------------------------ effects

    /// What a statement needs and can do, without the functions that it calls.
    pub fn own_fx(&self, s: &Stm) -> u32 {
        let all = VM | TH | OS | FAILS | GC;
        match &s.op {
            Op::Copy | Op::Bin(..) | Op::Neg(_) | Op::Not(_) | Op::Flip | Op::Cmp(..) | Op::CmpOr(..) | Op::Same(_) | Op::SameLoc(_) | Op::Conv(..) | Op::Bits(..) | Op::PtrOf | Op::LocOf | Op::Shift | Op::Between | Op::Keep => match &s.op {
                Op::Bin(crate::il::Bin::Div | crate::il::Bin::Rem, p) if !matches!(p, Prim::R4 | Prim::R8) => FAILS,
                _ => 0,
            },
            Op::ConvExact(p, q) if p.blood() == q.blood() => 0,
            Op::Exact(..) | Op::ConvExact(..) | Op::Finite | Op::There => FAILS,
            Op::Peek(s) => natives::field(*s).unwrap().fx,
            Op::Load(p, _) | Op::Store(p, _) => self.place_fx(p) | if matches!(p.base, Base::Ptr(..) | Base::Odd(..)) { FAILS } else { 0 },
            Op::Addr(p) => self.place_fx(p),
            Op::Len | Op::Elem(_) | Op::ElemAddr(_) | Op::First(_) | Op::Holds | Op::Exactly(_) | Op::MultiAddr(_) | Op::Unbox(_) | Op::Open(_) | Op::Cast(_) => VM | FAILS,
            Op::SetElem(_) => VM | FAILS,
            Op::Is(_) | Op::IsA(_) | Op::TypeOf(_) => VM,
            Op::ClassOf => VM | FAILS,
            Op::Alloc(_) | Op::NewArr(_) | Op::NewMulti(_) | Op::Box(_) | Op::Delegate(..) | Op::Room => all,
            Op::Start(_) => all,
            Op::Fill(_) => all,
            Op::Data(_) | Op::Callback(_) => 0,
            Op::Poll => VM | TH | OS | GC,
            Op::Assembly(_) => all,
            Op::Extra(n, _) => n.fx,
            Op::CopyBytes | Op::FillBytes => VM | OS | FAILS,
            Op::Call(_) | Op::New(_) | Op::Invoke(_) => 0,
        }
    }
    fn place_fx(&self, p: &Place) -> u32 {
        let mut f = if self.in_memory(p) { VM } else { 0 };
        if p.base == Base::Static && own(p.path[0].1) {
            f |= TH | VM;
        }
        f
    }
    fn in_memory(&self, p: &Place) -> bool {
        !matches!(p.base, Base::Var(_))
    }
    /// What a call can do.
    pub fn call_fx(&self, s: &Stm) -> u32 {
        match &s.op {
            Op::Call(c) if c.by_class => self.slots.get(&c.m.shape()).map_or(0, |s| s.fx) | VM | FAILS,
            Op::Call(c) => self.fun_fx(Fun::Code(c.m, c.lent)),
            Op::New(m) => self.fun_fx(Fun::New(*m)),
            Op::Invoke(m) => self.invoke_fx.get(&m.0.owner.shape()).copied().unwrap_or(0) | VM | FAILS,
            _ => 0,
        }
    }
    pub fn fun_fx(&self, f: Fun) -> u32 {
        if let Fun::Code(m, _) = f {
            if let Some(n) = natives::of(m) {
                return n.fx;
            }
        }
        // What does not exist fails.
        self.fx.get(&self.code(f)).copied().unwrap_or(if self.r.codes.contains_key(&self.code(f)) { 0 } else { VM | TH | OS | FAILS | GC })
    }
    fn effects(&mut self) {
        self.spread_effects();
        // Loops that would let the collector wait look by themselves. That changes what a function needs.
        let all: Vec<Fun> = self.r.codes.keys().copied().collect();
        let sure = self.looking(&all);
        let new = parallel(&all, |f| crate::polls::missing(&self.r.codes[f].unit, |s| self.looks_now(s, &sure)));
        for (f, l) in all.into_iter().zip(new) {
            for b in l {
                let b = &mut self.r.codes.get_mut(&f).unwrap().unit.blocks[b];
                b.stms.insert(0, Stm { dst: None, op: Op::Poll, args: vec![], at: b.at });
            }
        }
        self.spread_effects();
    }
    /// Whether a statement looks each time whether the collector waits, and not only if something else happens: the initializer of a class runs once, and a method can make an object in one of its branches.
    fn looks_now(&self, s: &Stm, sure: &HashSet<Fun>) -> bool {
        let fun = |m: Meth, f: Fun| natives::of(m).map_or_else(|| sure.contains(&self.code(f)), |n| n.fx & GC != 0);
        match &s.op {
            Op::Start(_) => false,
            Op::New(m) => sure.contains(&self.code(Fun::New(*m))),
            Op::Call(c) if c.by_class => self.slots.get(&c.m.shape()).is_some_and(|s| s.arms.iter().chain(s.exact.iter().flat_map(|e| &self.r.calls[e])).all(|(_, t)| fun(*t, Fun::Code(*t, 0)))),
            Op::Call(c) => fun(c.m, Fun::Code(c.m, c.lent)),
            Op::Invoke(_) => false,
            _ => self.own_fx(s) & GC != 0,
        }
    }
    /// The functions that look on every way through them: those with a frame do at their start, and the others if their first block does.
    fn looking(&self, all: &[Fun]) -> HashSet<Fun> {
        let framed = parallel(all, |f| {
            let u = &self.r.codes[f].unit;
            self.fun_fx(*f) & GC != 0 && (u.vars.iter().any(|v| v.framed) || u.regions.len() > 1 || crate::live::roots(self, *f, u).words > 0)
        });
        let mut sure: HashSet<Fun> = all.iter().zip(framed).filter(|x| x.1).map(|x| *x.0).collect();
        loop {
            let left: Vec<Fun> = all.iter().filter(|f| !sure.contains(f) && self.fun_fx(**f) & GC != 0).copied().collect();
            let more = parallel(&left, |f| self.r.codes[f].unit.blocks[0].stms.iter().any(|s| self.looks_now(s, &sure)));
            let n = sure.len();
            sure.extend(left.into_iter().zip(more).filter(|x| x.1).map(|x| x.0));
            if sure.len() == n {
                return sure;
            }
        }
    }
    fn spread_effects(&mut self) {
        let mut own: HashMap<Fun, u32> = HashMap::new();
        for (f, c) in &self.r.codes {
            let mut x = 0;
            for s in c.unit.blocks.iter().flat_map(|b| &b.stms) {
                x |= self.own_fx(s);
            }
            for v in &c.unit.vars {
                if v.framed {
                    x |= VM | TH | OS | FAILS;
                }
            }
            for b in &c.unit.blocks {
                match b.end {
                    End::Throw(_) | End::Again => x |= FAILS,
                    End::Fail(_) => x |= VM | TH | OS | FAILS | GC,
                    _ => {}
                }
            }
            if c.unit.regions.len() > 1 {
                x |= VM | TH | OS | FAILS | GC;
            }
            if self.context(*f) != Context::None {
                x |= VM;
            }
            own.insert(*f, x);
        }
        // Who calls whom: functions, virtual methods, and delegates. What one needs, each of its callers needs, too.
        #[derive(Clone, Copy, PartialEq, Eq, Hash)]
        enum At {
            Fun(Fun),
            Slot(Meth),
            Invoke(Ty),
        }
        let all: Vec<Fun> = own.keys().copied().collect();
        let calls = parallel(&all, |f| {
            let mut v: Vec<At> = vec![];
            let mut x = 0;
            for s in self.r.codes[f].unit.blocks.iter().flat_map(|b| &b.stms) {
                match &s.op {
                    Op::Call(c) if c.by_class => {
                        x |= VM | FAILS;
                        v.push(At::Slot(c.m.shape()));
                    }
                    Op::Call(Call { m, lent, .. }) => match natives::of(*m) {
                        Some(n) => x |= n.fx,
                        None => v.push(At::Fun(self.code(Fun::Code(*m, *lent)))),
                    },
                    Op::New(m) => v.push(At::Fun(self.code(Fun::New(*m)))),
                    Op::Invoke(m) => {
                        x |= VM | FAILS;
                        v.push(At::Invoke(m.0.owner.shape()));
                    }
                    _ => {}
                }
            }
            v.sort_by_key(|a| match a {
                At::Fun(f) => (0, f.meth().0 as *const _ as usize, matches!(f, Fun::New(_)) as u64),
                At::Slot(m) => (1, m.0 as *const _ as usize, 0),
                At::Invoke(t) => (2, t.0 as *const _ as usize, 0),
            });
            v.dedup();
            (v, x)
        });
        let mut has: HashMap<At, u32> = HashMap::new();
        let mut callers: HashMap<At, Vec<At>> = HashMap::new();
        // What does not exist fails.
        let missing = VM | TH | OS | FAILS | GC;
        let mut add = |who: At, x: u32, to: Vec<At>, has: &mut HashMap<At, u32>| {
            has.insert(who, x);
            to.into_iter().for_each(|t| callers.entry(t).or_default().push(who));
        };
        for (f, (v, x)) in all.iter().zip(calls) {
            let gone = v.iter().any(|a| matches!(a, At::Fun(g) if !self.r.codes.contains_key(g)));
            add(At::Fun(*f), own[f] | x | if gone { missing } else { 0 }, v, &mut has);
        }
        let target = |m: Meth| match natives::of(m) {
            Some(n) => (n.fx, None),
            None => {
                let g = self.code(Fun::Code(m, 0));
                if self.r.codes.contains_key(&g) { (0, Some(At::Fun(g))) } else { (missing, None) }
            }
        };
        let slots: Vec<(&Meth, &Slot)> = self.slots.iter().collect();
        for ((m, _), l) in slots.iter().zip(parallel(&slots, |(_, s)| s.arms.iter().chain(s.exact.iter().flat_map(|e| &self.r.calls[e])).map(|(_, t)| target(*t)).collect::<Vec<_>>())) {
            add(At::Slot(**m), l.iter().fold(VM | FAILS, |a, b| a | b.0), l.into_iter().filter_map(|b| b.1).collect(), &mut has);
        }
        for (t, l) in self.delegates.values() {
            let l: Vec<(u32, Option<At>)> = l.iter().map(|d| if d.virt { (0, Some(At::Slot(d.m))) } else { target(d.m) }).collect();
            add(At::Invoke(*t), l.iter().fold(VM | FAILS, |a, b| a | b.0), l.into_iter().filter_map(|b| b.1).collect(), &mut has);
        }
        let mut todo: Vec<At> = has.keys().copied().collect();
        while let Some(a) = todo.pop() {
            let mut x = has[&a];
            // Who lets the collector run keeps references in a frame.
            if x & GC != 0 && matches!(a, At::Fun(_)) {
                x |= VM | TH | OS | FAILS;
                has.insert(a, x);
            }
            for c in callers.get(&a).into_iter().flatten() {
                let y = has.get_mut(c).unwrap();
                if *y | x != *y {
                    *y |= x;
                    todo.push(*c);
                }
            }
        }
        self.fx = all.iter().map(|f| (*f, has[&At::Fun(*f)])).collect();
        let l: Vec<Meth> = self.slots.keys().copied().collect();
        for m in l {
            self.slots.get_mut(&m).unwrap().fx = has[&At::Slot(m)];
        }
        self.invoke_fx = self.delegates.values().map(|(t, _)| (*t, has[&At::Invoke(*t)])).collect();
        let by_hand = |m: Meth| natives::of(m).is_some_and(|n| n.fx & GC != 0);
        self.slots_by_hand = self.slots.iter().filter(|(_, s)| s.arms.iter().chain(s.exact.iter().flat_map(|e| &self.r.calls[e])).any(|(_, t)| by_hand(*t))).map(|(m, _)| *m).collect();
        self.invokes_by_hand = self.delegates.values().filter(|(_, l)| l.iter().any(|d| if d.virt { self.slots_by_hand.contains(&d.m) } else { by_hand(d.m) })).map(|(t, _)| *t).collect();
    }
}
