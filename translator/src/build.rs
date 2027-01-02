//! Makes blocks of simple statements from the instructions of a method. What .NET's stack holds becomes variables, addresses of fields and
//! variables stay what they are as long as possible, and what is known while translating is worked out here: `typeof(T) == typeof(int)`, or
//! whether the processor has vectors (never: the library has the same in plain code).

use crate::il::{self, Bin, Clause, Cmp, Il};
use crate::ir::*;
use crate::layout;
use crate::natives;
use crate::texts;
use crate::types::*;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Mutex;

/// Something on the stack.
#[derive(Clone, Debug)]
pub enum Val {
    Op(Opd, Ty),
    /// The address of a place, and what is there.
    At(Place, Ty),
    Func(Meth, bool),
    Type(Ty),
    /// The object for a type.
    TypeObj(Ty),
    Data(&'static FDef),
    Method(Meth),
    /// A value for which nobody has needed the box yet.
    Boxed(Opd, Ty),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Key {
    Param(u32),
    Local(u32),
}
/// What is known about a method before its blocks are made.
#[derive(Default)]
struct Plan {
    framed: HashSet<Key>,
    /// The type of a value that several ways bring to a block.
    merged: HashMap<(usize, usize), Ty>,
}

pub struct Builder {
    m: Meth,
    lent: u64,
    code: Vec<il::Ins>,
    vars: Vec<Var>,
    keys: HashMap<Key, V>,
    params: Vec<V>,
    locals: Vec<V>,
    blocks: Vec<Block>,
    regions: Vec<Region>,
    /// Which block begins at a place in the code.
    starts: BTreeMap<u32, usize>,
    before: Vec<u32>,
    entry: Vec<Option<Vec<Val>>>,
    /// Variables for what several ways bring to a block.
    meets: HashMap<(usize, usize), V>,
    todo: BTreeSet<usize>,
    stack: Vec<Val>,
    cur: usize,
    at: u32,
    plan: Plan,
    changed: bool,
    /// The code depends on what the classes are, so it can't be shared.
    apart: bool,
    /// Take every address of a variable as one that can be lent, and write down where it goes.
    sketch: bool,
    readonly: bool,
    on: Vec<(u32, Meth, u32)>,
}

fn i4() -> Ty {
    Ty::prim(Prim::I4)
}
fn num(n: i64) -> Opd {
    Opd::Num(Prim::I4, n as u64)
}
fn truth(b: bool) -> Opd {
    Opd::Num(Prim::Bool, b as u64)
}
/// The type of a value on the stack: an enum is the number that it is.
fn plain(t: Ty) -> Ty {
    match t.0.k {
        Kind::Ptr(_) | Kind::Fn(_) => t,
        _ => t.number().map(Ty::prim).unwrap_or(t),
    }
}
/// The number that a constant is, extended to 64 bits as its type says.
pub fn extend(p: Prim, v: u64) -> u64 {
    match p {
        Prim::Bool => (v & 1 != 0) as u64,
        Prim::I1 => v as i8 as i64 as u64,
        Prim::U1 => v as u8 as u64,
        Prim::I2 => v as i16 as i64 as u64,
        Prim::U2 | Prim::Char => v as u16 as u64,
        Prim::I4 => v as i32 as i64 as u64,
        Prim::U4 => v as u32 as u64,
        _ => v,
    }
}
/// How .NET's stack sees a number: with 32 bits, or as it is.
fn stacked(p: Prim) -> Prim {
    match p {
        Prim::Bool | Prim::Char | Prim::I1 | Prim::U1 | Prim::I2 | Prim::U2 | Prim::I4 | Prim::U4 => Prim::I4,
        Prim::U8 | Prim::I8 | Prim::I | Prim::U => Prim::I8,
        p => p,
    }
}
fn unsigned(p: Prim) -> Prim {
    match p {
        Prim::I4 => Prim::U4,
        Prim::I8 | Prim::I => Prim::U8,
        p => p,
    }
}
fn small(p: Prim) -> bool {
    matches!(p, Prim::Char | Prim::U1 | Prim::U2 | Prim::I1 | Prim::I2)
}

impl Builder {
    fn new_var(&mut self, ty: Ty, kind: VKind, name: String) -> V {
        self.vars.push(Var { ty, kind, name, framed: false, pinned: false });
        self.vars.len() as V - 1
    }
    fn temp(&mut self, ty: Ty) -> V {
        self.new_var(ty, VKind::Temp, String::new())
    }
    fn push(&mut self, v: Opd, t: Ty) {
        self.stack.push(Val::Op(v, plain(t)));
    }
    fn pop(&mut self) -> Val {
        self.stack.pop().unwrap_or_else(|| panic!("{}: nothing on the stack at {:#x}", self.m, self.at))
    }
    fn stm(&mut self, dst: Option<V>, op: Op, args: Vec<Arg>) {
        let at = self.at;
        self.blocks[self.cur].stms.push(Stm { dst, op, args, at });
    }
    fn make(&mut self, ty: Ty, op: Op, args: Vec<Opd>) -> Opd {
        let v = self.temp(ty);
        self.stm(Some(v), op, args.into_iter().map(Arg::Val).collect());
        Opd::Var(v)
    }
    fn act(&mut self, op: Op, args: Vec<Opd>) {
        self.stm(None, op, args.into_iter().map(Arg::Val).collect());
    }

    /// The variable gets another value soon: what is on the stack keeps the old one.
    fn save(&mut self, v: V) {
        for i in 0..self.stack.len() {
            match self.stack[i].clone() {
                Val::Op(Opd::Var(x), t) if x == v => {
                    let ty = self.vars[v as usize].ty;
                    let o = self.make(ty, Op::Copy, vec![Opd::Var(v)]);
                    self.stack[i] = Val::Op(o, t);
                }
                Val::Boxed(Opd::Var(x), t) if x == v => {
                    let o = self.make(t, Op::Copy, vec![Opd::Var(v)]);
                    self.stack[i] = Val::Boxed(o, t);
                }
                Val::At(Place { base: Base::Loc(Opd::Var(x), y) | Base::Ptr(Opd::Var(x), y), path }, t) if x == v => {
                    let ty = self.vars[v as usize].ty;
                    let o = self.make(ty, Op::Copy, vec![Opd::Var(v)]);
                    let base = if let Kind::ByRef(_) = ty.0.k { Base::Loc(o, y) } else { Base::Ptr(o, y) };
                    self.stack[i] = Val::At(Place { base, path }, t);
                }
                _ => {}
            }
        }
    }

    // ------------------------------------------------------------ places

    fn load(&mut self, p: Place, ty: Ty, volatile: bool) -> Val {
        if let (Base::Ptr(o, _) | Base::Loc(o, _), [s]) = (&p.base, p.path.as_slice()) {
            if natives::field(*s).is_some() {
                let o = if matches!(p.base, Base::Ptr(..)) { o.clone() } else { self.make(Ty::prim(Prim::U), Op::PtrOf, vec![o.clone()]) };
                let v = self.make(ty, Op::Peek(*s), vec![o]);
                return Val::Op(v, plain(ty));
            }
        }
        if let (Base::Var(v), true) = (&p.base, p.path.is_empty()) {
            if !self.vars[*v as usize].framed {
                return Val::Op(Opd::Var(*v), plain(ty));
            }
        }
        let o = self.make(ty, Op::Load(p, volatile), vec![]);
        // An address that comes out of a field stays one. As a number it would lose its object, and the collector would not see that somebody needs it.
        if let Kind::ByRef(t) = ty.0.k {
            return Self::at(o, t);
        }
        Val::Op(o, plain(ty))
    }
    fn store(&mut self, p: Place, ty: Ty, v: Val, volatile: bool) {
        let o = self.to(v, ty);
        if let Base::Var(x) = p.base {
            if !self.vars[x as usize].framed {
                self.save(x);
                if p.path.is_empty() {
                    self.stm(Some(x), Op::Copy, vec![Arg::Val(o)]);
                    return;
                }
            }
        }
        self.act(Op::Store(p, volatile), vec![o]);
    }
    /// The address of a place as a value. A variable has to lie in the frame for that.
    fn addr(&mut self, p: Place, ty: Ty) -> Opd {
        if let (Base::Loc(o, _), true) = (&p.base, p.path.is_empty()) {
            return o.clone();
        }
        let mut p = p;
        if let Base::Var(v) = p.base {
            p.base = Base::Var(self.in_frame(v));
        }
        self.make(Ty::byref(ty), Op::Addr(p), vec![])
    }
    /// The variable, which has to lie in the frame. A value that is no variable of the program gets one.
    fn in_frame(&mut self, v: V) -> V {
        if self.vars[v as usize].framed {
            return v;
        }
        if let Some(k) = self.keys.iter().find(|(_, x)| **x == v).map(|k| *k.0) {
            self.changed |= self.plan.framed.insert(k);
            return v;
        }
        let ty = self.vars[v as usize].ty;
        let x = self.temp(ty);
        self.vars[x as usize].framed = true;
        self.act(Op::Store(Place { base: Base::Var(x), path: vec![] }, false), vec![Opd::Var(v)]);
        x
    }
    /// A field of the thing that is on top of the stack.
    fn field(&mut self, v: Val, s: Step) -> Place {
        // A number is its own only field.
        if s.0.number().is_some() {
            return match v {
                Val::At(p, _) => p,
                Val::Op(o, t) if t.number() == s.0.number() && !matches!(t.0.k, Kind::Ptr(_)) => match o {
                    Opd::Var(v) => Place { base: Base::Var(v), path: vec![] },
                    o => {
                        let Opd::Var(v) = self.make(s.0, Op::Copy, vec![o]) else { unreachable!() };
                        Place { base: Base::Var(v), path: vec![] }
                    }
                },
                v => {
                    let o = self.number(v, Prim::U);
                    Place { base: Base::Ptr(o, s.0), path: vec![] }
                }
            };
        }
        match v {
            Val::At(mut p, _) => {
                p.path.push(s);
                p
            }
            Val::Op(o, t) if s.0.is_ref() => {
                let o = self.there(o, t);
                Place { base: Base::Obj(o), path: vec![s] }
            }
            Val::Op(o, t) => match t.0.k {
                Kind::Ptr(_) => Place { base: Base::Ptr(o, s.0), path: vec![s] },
                _ if t.number().is_some() && t != s.0 => Place { base: Base::Ptr(o, s.0), path: vec![s] },
                _ => {
                    let v = match o {
                        Opd::Var(v) => v,
                        o => {
                            let Opd::Var(v) = self.make(s.0, Op::Copy, vec![o]) else { unreachable!() };
                            v
                        }
                    };
                    Place { base: Base::Var(v), path: vec![s] }
                }
            },
            v => {
                let o = self.to(v, s.0);
                Place { base: Base::Obj(o), path: vec![s] }
            }
        }
    }
    /// The object itself, or an exception if there is none.
    fn there(&mut self, o: Opd, t: Ty) -> Opd {
        if self.some(&o) {
            return o;
        }
        self.make(t, Op::There, vec![o])
    }
    /// Whether it cannot be null.
    fn some(&self, o: &Opd) -> bool {
        match o {
            Opd::Text(_) => true,
            Opd::Var(v) => match self.vars[*v as usize].kind {
                VKind::Param(0) => self.m.sig().this && !self.reset(0),
                VKind::Temp => self.blocks[self.cur].stms.iter().rev().find(|s| s.dst == Some(*v)).is_some_and(|s| matches!(s.op, Op::There | Op::New(_) | Op::Alloc(_) | Op::NewArr(_) | Op::Box(_) | Op::TypeOf(_) | Op::Delegate(..))),
                _ => false,
            },
            _ => false,
        }
    }
    /// Whether the method gives an argument another value.
    fn reset(&self, n: u32) -> bool {
        self.code.iter().any(|i| i.op == Il::SetArg(n) || i.op == Il::ArgAddr(n))
    }

    // ------------------------------------------------------------ values

    /// A value as another type wants it.
    fn to(&mut self, v: Val, want: Ty) -> Opd {
        if let Kind::ByRef(_) = want.0.k {
            return match v {
                Val::At(p, t) => self.addr(p, t),
                Val::Op(o, t) => match t.0.k {
                    Kind::ByRef(_) => o,
                    _ => {
                        let o = self.number(Val::Op(o, t), Prim::U);
                        self.make(want, Op::LocOf, vec![o])
                    }
                },
                v => panic!("{}: {v:?} for {want} at {:#x}", self.m, self.at),
            };
        }
        if let Some(p) = want.number() {
            return self.number(v, p);
        }
        match v {
            Val::Op(o, _) => o,
            Val::Boxed(o, t) => {
                let o = self.make(Ty::object(), Op::Box(t), vec![o]);
                self.renew(&o);
                o
            }
            Val::TypeObj(t) => self.make(Ty::runtime_type(), Op::TypeOf(t), vec![]),
            Val::Type(t) => {
                // A RuntimeTypeHandle is a struct around the object.
                let h = Ty::named("System", "RuntimeTypeHandle");
                let o = self.make(Ty::runtime_type(), Op::TypeOf(t), vec![]);
                let Opd::Var(s) = self.make(h, Op::Copy, vec![Opd::Zero(h)]) else { unreachable!() };
                let f = h.tdef().unwrap().field("m_type");
                self.act(Op::Store(Place { base: Base::Var(s), path: vec![Step(h, f)] }, false), vec![o]);
                Opd::Var(s)
            }
            v => panic!("{}: {v:?} for {want} at {:#x}", self.m, self.at),
        }
    }
    /// Nothing: a box is new each time that somebody needs it, because nobody could have seen it before.
    fn renew(&mut self, _: &Opd) {}

    /// A value as a number of some type, as .NET converts them where it says nothing.
    fn number(&mut self, v: Val, to: Prim) -> Opd {
        let (o, from) = match v {
            Val::Op(o, t) => match t.number() {
                Some(p) => (o, p),
                None => match (t.0.k, &o) {
                    (_, Opd::Null) => return Opd::Num(to, 0),
                    (Kind::ByRef(_), _) => (self.make(Ty::prim(Prim::U), Op::PtrOf, vec![o]), Prim::U),
                    _ => panic!("{}: {o:?} of {t} is no number at {:#x}", self.m, self.at),
                },
            },
            Val::At(Place { base: Base::Ptr(o, _), path }, _) if path.is_empty() => (o, Prim::U),
            Val::At(p, t) => {
                let o = self.addr(p, t);
                (self.make(Ty::prim(Prim::U), Op::PtrOf, vec![o]), Prim::U)
            }
            Val::Func(f, _) => {
                // A number that no other method has. Calls through it do not work yet.
                let h = f.to_string().bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
                return Opd::Num(to, h >> 16 << 4 | 0xf);
            }
            v => panic!("{}: {v:?} is no number at {:#x}", self.m, self.at),
        };
        self.convert(o, from, to)
    }
    /// From one type to another. Numbers with 32 bits have a sign on the stack.
    fn convert(&mut self, o: Opd, from: Prim, to: Prim) -> Opd {
        if from == to {
            return o;
        }
        let real = |p| matches!(p, Prim::R4 | Prim::R8);
        if let Opd::Num(_, v) = o {
            if !real(from) && !real(to) {
                let v = if stacked(from) == Prim::I4 { v as u32 as i32 as i64 as u64 } else { v };
                return Opd::Num(to, extend(to, if to == Prim::Bool { (v != 0) as u64 } else { v }));
            }
            if !real(from) && real(to) {
                let f = match stacked(from) {
                    Prim::I4 if from == Prim::U4 => v as u32 as f64,
                    Prim::I4 => v as i32 as f64,
                    _ if matches!(from, Prim::U8 | Prim::U) => return Opd::Num(to, if to == Prim::R4 { (v as f32).to_bits() as u64 } else { (v as f64).to_bits() }),
                    _ => return Opd::Num(to, if to == Prim::R4 { (v as i64 as f32).to_bits() as u64 } else { (v as i64 as f64).to_bits() }),
                };
                return Opd::Num(to, if to == Prim::R4 { (f as f32).to_bits() as u64 } else { f.to_bits() });
            }
            if from == Prim::R4 && to == Prim::R8 {
                return Opd::Num(to, (f32::from_bits(v as u32) as f64).to_bits());
            }
            if from == Prim::R8 && to == Prim::R4 {
                return Opd::Num(to, (f64::from_bits(v) as f32).to_bits() as u64);
            }
            if !real(from) && to == Prim::R8 && stacked(from) == Prim::I4 {
                return Opd::Num(to, (v as i32 as f64).to_bits());
            }
        }
        if to == Prim::Bool {
            let z = Opd::Num(from, 0);
            return self.make(Ty::prim(Prim::Bool), Op::Cmp(Cmp::Ne, from), vec![o, z]);
        }
        let wide = stacked(to) == Prim::I8 || real(to);
        if from == Prim::U4 && wide {
            let o = self.make(i4(), Op::Conv(Prim::U4, Prim::I4), vec![o]);
            return self.make(Ty::prim(to), Op::Conv(Prim::I4, to), vec![o]);
        }
        if real(from) && !real(to) && stacked(to) == Prim::I4 && to != Prim::I4 && to != Prim::U4 {
            let o = self.make(i4(), Op::Conv(from, Prim::I4), vec![o]);
            return self.make(Ty::prim(to), Op::Conv(Prim::I4, to), vec![o]);
        }
        self.make(Ty::prim(to), Op::Conv(from, to), vec![o])
    }
    fn prim_of(&self, v: &Val) -> Option<Prim> {
        match v {
            Val::Op(_, t) => t.number(),
            _ => None,
        }
    }
    fn is_ref(&self, v: &Val) -> bool {
        match v {
            Val::Op(Opd::Null, _) | Val::Boxed(..) | Val::TypeObj(_) => true,
            Val::Op(_, t) => t.is_ref(),
            _ => false,
        }
    }

    fn binary(&mut self, op: Bin, un: bool, exact: bool, a: Val, b: Val) -> Val {
        // Arithmetic on an address gives an address.
        if let (Val::At(p, t), Bin::Add | Bin::Sub) = (&a, op) {
            if !matches!(b, Val::At(..)) && !matches!(p.base, Base::Ptr(..)) {
                let l = self.addr(p.clone(), *t);
                let mut d = self.number(b, Prim::I);
                if op == Bin::Sub {
                    d = self.make(Ty::prim(Prim::I), Op::Neg(Prim::I), vec![d]);
                }
                let o = self.make(Ty::byref(*t), Op::Shift, vec![l, d]);
                return Val::At(Place { base: Base::Loc(o, *t), path: vec![] }, *t);
            }
        }
        if let (Val::At(p, t), Val::At(q, u), Bin::Sub) = (&a, &b, op) {
            let (x, y) = (self.addr(p.clone(), *t), self.addr(q.clone(), *u));
            return Val::Op(self.make(Ty::prim(Prim::I), Op::Between, vec![x, y]), Ty::prim(Prim::I));
        }
        let ptr = [&a, &b].iter().find_map(|v| match v {
            Val::Op(_, t) if matches!(t.0.k, Kind::Ptr(_)) => Some(*t),
            _ => None,
        });
        let (p, q) = (self.prim_of(&a).unwrap_or(Prim::U), self.prim_of(&b).unwrap_or(Prim::U));
        if p == Prim::Bool && q == Prim::Bool && matches!(op, Bin::And | Bin::Or | Bin::Xor) {
            let (x, y) = (self.number(a, p), self.number(b, q));
            return Val::Op(self.make(Ty::prim(p), Op::Bin(op, p), vec![x, y]), Ty::prim(p));
        }
        let (sp, sq) = (stacked(p), stacked(q));
        let shift = matches!(op, Bin::Shl | Bin::Shr);
        let mut k = if shift {
            sp
        } else if sp == Prim::R8 || sq == Prim::R8 {
            Prim::R8
        } else if sp == Prim::R4 || sq == Prim::R4 {
            Prim::R4
        } else if sp == Prim::I8 || sq == Prim::I8 {
            Prim::I8
        } else {
            Prim::I4
        };
        let without_sign = |x: Prim, v: &Val| matches!(x, Prim::U4 | Prim::U8 | Prim::U) || matches!(v, Val::Op(Opd::Num(..), _));
        let sign_matters = matches!(op, Bin::Div | Bin::Rem | Bin::Shr) || exact;
        let free = !sign_matters && (matches!(p, Prim::U4 | Prim::U8 | Prim::U) || matches!(q, Prim::U4 | Prim::U8 | Prim::U)) && without_sign(p, &a) && (shift || without_sign(q, &b));
        if un && sign_matters || free {
            k = unsigned(k);
        }
        if k == Prim::I8 && (p == Prim::I || q == Prim::I) {
            k = Prim::I;
        }
        if k == Prim::U8 && (p == Prim::U || q == Prim::U || p == Prim::I) {
            k = Prim::U;
        }
        if ptr.is_some() && matches!(op, Bin::Add | Bin::Sub) && stacked(k) == Prim::I8 {
            k = Prim::U;
        }
        // Arithmetic without a sign that looks at overflows is the only one where 32 bits become 64 with zeros in front.
        let (a, b) = if exact && un { (self.widen(a, k), self.widen(b, k)) } else { (a, b) };
        let (x, y) = (self.number(a, k), self.number(b, k));
        if let (Opd::Num(_, v), Opd::Num(_, w)) = (&x, &y) {
            if let Some(r) = fold(op, k, *v, *w) {
                if !exact {
                    return Val::Op(Opd::Num(k, extend(k, r)), Ty::prim(k));
                }
            }
        }
        let ty = ptr.filter(|_| !shift && matches!(op, Bin::Add | Bin::Sub) && !(op == Bin::Sub && self.both_ptr(p, q))).unwrap_or(Ty::prim(k));
        Val::Op(self.make(ty, if exact { Op::Exact(op, k) } else { Op::Bin(op, k) }, vec![x, y]), ty)
    }
    /// A number with 32 bits as one with 64, with zeros in front.
    fn widen(&mut self, v: Val, to: Prim) -> Val {
        if to.size() != 8 || matches!(to, Prim::R8) || self.prim_of(&v).is_none_or(|p| stacked(p) != Prim::I4) {
            return v;
        }
        let o = match self.number(v, Prim::U4) {
            Opd::Num(_, n) => Opd::Num(Prim::U8, n as u32 as u64),
            o => self.make(Ty::prim(Prim::U8), Op::Conv(Prim::U4, Prim::U8), vec![o]),
        };
        Val::Op(o, Ty::prim(Prim::U8))
    }
    fn both_ptr(&self, p: Prim, q: Prim) -> bool {
        p == Prim::U && q == Prim::U
    }

    fn compare(&mut self, c: Cmp, un: bool, mut a: Val, mut b: Val) -> Opd {
        let bool_ = Ty::prim(Prim::Bool);
        // Null as an address.
        let null = |v: &Val| matches!(v, Val::Op(Opd::Null, _));
        let address = Val::Op(Opd::Num(Prim::U, 0), Ty::prim(Prim::U));
        if null(&b) && !self.is_ref(&a) {
            b = address;
        } else if null(&a) && !self.is_ref(&b) {
            a = address;
        }
        if let (Val::TypeObj(x), Val::TypeObj(y)) = (&a, &b) {
            if let Some(r) = same_type(*x, *y) {
                return truth(r == (c == Cmp::Eq));
            }
        }
        if self.is_ref(&a) || self.is_ref(&b) {
            // "Greater than null, without a sign" is how the compiler asks whether something is not null.
            let same = c == Cmp::Eq;
            for (x, y) in [(&a, &b), (&b, &a)] {
                if let (Val::Boxed(o, t), Val::Op(Opd::Null, _)) = (x, y) {
                    let some = self.boxed_some(o.clone(), *t);
                    return if same { self.flip(some) } else { some };
                }
                if let (Val::TypeObj(_) | Val::Op(Opd::Text(_), _), Val::Op(Opd::Null, _)) = (x, y) {
                    return truth(!same);
                }
            }
            let (x, y) = (self.to(a, Ty::object()), self.to(b, Ty::object()));
            if x == Opd::Null && y == Opd::Null {
                return truth(same);
            }
            return self.make(bool_, Op::Same(same), vec![x, y]);
        }
        if let (Val::At(p, t), Val::At(q, u)) = (&a, &b) {
            if matches!(c, Cmp::Eq | Cmp::Ne) {
                let (x, y) = (self.addr(p.clone(), *t), self.addr(q.clone(), *u));
                return self.make(bool_, Op::SameLoc(c == Cmp::Eq), vec![x, y]);
            }
        }
        let (p, q) = (self.prim_of(&a).unwrap_or(Prim::U), self.prim_of(&b).unwrap_or(Prim::U));
        if p == Prim::Bool {
            if let Val::Op(Opd::Num(_, n @ (0 | 1)), _) = b {
                if matches!(c, Cmp::Eq | Cmp::Ne) || c == Cmp::Gt && un && n == 0 {
                    let x = self.number(a, p);
                    return if (n == 1) == (c == Cmp::Eq) { x } else { self.flip(x) };
                }
            }
            if q == Prim::Bool && matches!(c, Cmp::Eq | Cmp::Ne) {
                let (x, y) = (self.number(a, p), self.number(b, q));
                return self.make(bool_, Op::Cmp(c, p), vec![x, y]);
            }
        }
        // Two small numbers can be compared as they are, also one with a constant that fits.
        let fits = |x: Prim, v: &Val| matches!(v, Val::Op(Opd::Num(_, n), _) if extend(x, *n) == extend(Prim::I4, *n));
        let as_is = |x: Prim| small(x) && (!un || !matches!(x, Prim::I1 | Prim::I2));
        let k = if as_is(p) && (p == q || fits(p, &b)) {
            p
        } else if as_is(q) && fits(q, &a) {
            q
        } else {
            let (sp, sq) = (stacked(p), stacked(q));
            let k = if sp == Prim::R8 || sq == Prim::R8 {
                Prim::R8
            } else if sp == Prim::R4 || sq == Prim::R4 {
                Prim::R4
            } else if sp == Prim::I8 || sq == Prim::I8 {
                Prim::I8
            } else {
                Prim::I4
            };
            let equal = matches!(c, Cmp::Eq | Cmp::Ne);
            if equal && matches!(p, Prim::U4 | Prim::U8 | Prim::U) || !equal && un { unsigned(k) } else { k }
        };
        // Where one side has 32 bits and the other 64, .NET extends it with its sign.
        let (x, y) = (self.number(a, k), self.number(b, k));
        if let (Opd::Num(_, v), Opd::Num(_, w)) = (&x, &y) {
            if let Some(r) = decide(c, k, *v, *w) {
                return truth(r);
            }
        }
        let real = matches!(k, Prim::R4 | Prim::R8);
        self.make(bool_, if real && un && c != Cmp::Ne { Op::CmpOr(c, k) } else { Op::Cmp(c, k) }, vec![x, y])
    }
    fn flip(&mut self, o: Opd) -> Opd {
        match o {
            Opd::Num(_, v) => truth(v == 0),
            Opd::Var(v) => {
                // `not (a == b)` is `a != b`, but for numbers with a point.
                if let Some(s) = self.blocks[self.cur].stms.last().filter(|s| s.dst == Some(v)) {
                    let op = match &s.op {
                        Op::Cmp(c, k) if !matches!(k, Prim::R4 | Prim::R8) || matches!(c, Cmp::Eq | Cmp::Ne) => Some(Op::Cmp(c.not(), *k)),
                        Op::Same(b) => Some(Op::Same(!b)),
                        _ => None,
                    };
                    if let Some(op) = op {
                        let args = s.args.clone();
                        let t = self.temp(Ty::prim(Prim::Bool));
                        self.stm(Some(t), op, args);
                        return Opd::Var(t);
                    }
                }
                self.make(Ty::prim(Prim::Bool), Op::Flip, vec![o])
            }
            o => panic!("{o:?} is no truth value"),
        }
    }
    /// Whether a value would have a box: only that of a type that can be empty may have none.
    fn boxed_some(&mut self, o: Opd, t: Ty) -> Opd {
        if t.nullable_of().is_none() {
            return truth(true);
        }
        let f = t.tdef().unwrap().field("hasValue");
        let p = self.field(Val::Op(o, t), Step(t, f));
        let v = self.load(p, Ty::prim(Prim::Bool), false);
        self.number(v, Prim::Bool)
    }
    /// The value as a condition: not zero, not null.
    fn condition(&mut self, v: Val) -> Opd {
        match v {
            Val::Boxed(o, t) => self.boxed_some(o, t),
            Val::TypeObj(_) | Val::Op(Opd::Text(_), _) => truth(true),
            v if self.is_ref(&v) => self.compare(Cmp::Ne, false, v, Val::Op(Opd::Null, Ty::object())),
            v => self.number(v, Prim::Bool),
        }
    }
}

/// What an operation on two constants gives, if it is one on whole numbers and works.
fn fold(op: Bin, k: Prim, a: u64, b: u64) -> Option<u64> {
    let wide = stacked(k) == Prim::I8;
    if !wide && stacked(k) != Prim::I4 {
        return None;
    }
    let signed = matches!(k, Prim::I4 | Prim::I8 | Prim::I);
    let bits = if wide { 63 } else { 31 };
    Some(match op {
        Bin::Add => a.wrapping_add(b),
        Bin::Sub => a.wrapping_sub(b),
        Bin::Mul => a.wrapping_mul(b),
        Bin::And => a & b,
        Bin::Or => a | b,
        Bin::Xor => a ^ b,
        Bin::Shl => a << (b & bits),
        Bin::Shr if signed => ((extend(k, a) as i64) >> (b & bits)) as u64,
        Bin::Shr => extend(k, a) >> (b & bits),
        Bin::Div | Bin::Rem => return None,
    })
}
fn decide(c: Cmp, k: Prim, a: u64, b: u64) -> Option<bool> {
    if matches!(k, Prim::R4 | Prim::R8) {
        return None;
    }
    let (a, b) = (extend(k, a), extend(k, b));
    let o = if matches!(k, Prim::I4 | Prim::I8 | Prim::I | Prim::I1 | Prim::I2) { (a as i64).cmp(&(b as i64)) } else { a.cmp(&b) };
    Some(match c {
        Cmp::Eq => o.is_eq(),
        Cmp::Ne => o.is_ne(),
        Cmp::Lt => o.is_lt(),
        Cmp::Le => o.is_le(),
        Cmp::Gt => o.is_gt(),
        Cmp::Ge => o.is_ge(),
    })
}

// ---------------------------------------------------------------- which arguments can be lent

/// What is known about the arguments of a method that are addresses, before anybody looks at the methods that it calls.
struct Sketch {
    /// Those that have to be addresses, one bit for each.
    bad: u64,
    /// Those that it passes on: which one, to which method, and there as which one.
    on: Vec<(u32, Meth, u32)>,
}
static SKETCHES: Mutex<Option<HashMap<Meth, &'static Sketch>>> = Mutex::new(None);
static BAD: Mutex<Option<HashMap<(Meth, u32), bool>>> = Mutex::new(None);

fn addresses(m: Meth) -> u64 {
    m.takes().iter().enumerate().filter(|(i, t)| *i < 64 && matches!(t.0.k, Kind::ByRef(_))).map(|(i, _)| 1 << i).sum()
}
fn sketch(m: Meth) -> &'static Sketch {
    if let Some(s) = SKETCHES.lock().unwrap().get_or_insert_default().get(&m) {
        return s;
    }
    let all = addresses(m);
    if il::body(m.0.def).is_none() {
        return Box::leak(Box::new(Sketch { bad: !0, on: vec![] }));
    }
    let b = finished(m, all, true);
    let mut bad = !all;
    for (i, t) in m.takes().iter().enumerate().take(64) {
        if matches!(t.0.k, Kind::ByRef(x) if layout::overlaps(x)) {
            bad |= 1 << i;
        }
    }
    for k in &b.plan.framed {
        if let Key::Param(i) = k {
            bad |= 1 << i;
        }
    }
    let s = Box::leak(Box::new(Sketch { bad, on: b.on }));
    SKETCHES.lock().unwrap().get_or_insert_default().entry(m).or_insert(s)
}
/// The arguments that a method can borrow, instead of getting an address: it only reads and writes them, and so do all methods that it passes them on to.
pub fn lendable(m: Meth) -> u64 {
    if let Some(n) = natives::of(m) {
        return n.lent;
    }
    let m = m.shape();
    let mut r = 0;
    let all = addresses(m);
    for i in (0..64).filter(|i| all >> i & 1 != 0) {
        if !is_bad(m, i) {
            r |= 1 << i;
        }
    }
    r
}
fn is_bad(m: Meth, i: u32) -> bool {
    if let Some(b) = BAD.lock().unwrap().get_or_insert_default().get(&(m, i)) {
        return *b;
    }
    let mut seen = HashSet::from([(m, i)]);
    let mut todo = vec![(m, i)];
    let mut bad = false;
    while let Some((m, i)) = todo.pop() {
        let known = BAD.lock().unwrap().get_or_insert_default().get(&(m, i)).copied();
        if known == Some(false) {
            continue;
        }
        let native = natives::of(m);
        if known == Some(true) || native.as_ref().is_some_and(|n| n.lent >> i & 1 == 0) {
            bad = true;
            break;
        }
        if native.is_some() {
            continue;
        }
        let s = sketch(m);
        if s.bad >> i & 1 != 0 {
            bad = true;
            break;
        }
        for (a, n, k) in &s.on {
            let n = n.shape();
            if *a == i && seen.insert((n, *k)) {
                todo.push((n, *k));
            }
        }
    }
    let mut all = BAD.lock().unwrap();
    let all = all.get_or_insert_default();
    if bad {
        all.insert((m, i), true);
    } else {
        seen.into_iter().for_each(|k| {
            all.insert(k, false);
        });
    }
    bad
}

struct Built {
    apart: bool,
    unit: Unit,
    plan: Plan,
    on: Vec<(u32, Meth, u32)>,
}

/// The method in blocks. `lent` says which of its addresses are lent. The other answer says whether its code depends on classes that it should not know.
pub fn unit(m: Meth, lent: u64) -> (Unit, bool) {
    let b = finished(m, lent, false);
    (if m.0.def.synchronized() { synchronized(b.unit) } else { b.unit }, b.apart)
}
/// A method with the attribute `[MethodImpl(MethodImplOptions.Synchronized)]`: only one thread at a time runs it for the same object, or for the same class if it is static.
fn synchronized(mut u: Unit) -> Unit {
    let monitor = core().find("System.Threading", "Monitor").unwrap();
    let call = |name: &str, x: V| {
        let m = Meth::new(monitor.methods.iter().find(|m| m.name == name && m.sig().params.len() == 1).unwrap(), Ty::def(monitor, &[]), &[]);
        Stm { dst: None, op: Op::Call(Call { m, lent: 0, by_class: false }), args: vec![Arg::Val(Opd::Var(x))], at: 0 }
    };
    let temp = |u: &mut Unit, ty: Ty| {
        u.vars.push(Var { ty, kind: VKind::Temp, name: String::new(), framed: false, pinned: false });
        u.vars.len() as V - 1
    };
    let of = if u.m.sig().this { Ty::object() } else { Ty::runtime_type() };
    let lock = temp(&mut u, of);
    let get = if u.m.sig().this { Stm { dst: Some(lock), op: Op::Copy, args: vec![Arg::Val(Opd::Var(u.params[0]))], at: 0 } } else { Stm { dst: Some(lock), op: Op::TypeOf(u.m.0.owner), args: vec![], at: 0 } };
    let ret = u.m.sig().ret;
    let out = (!ret.is_void()).then(|| temp(&mut u, ret));
    // In front of all blocks comes the one that takes the lock.
    u.blocks.iter_mut().for_each(|b| b.end.redirect(&|t| t + 1));
    u.regions.iter_mut().for_each(|r| r.entry += 1);
    let (watched, last) = (u.regions.len(), u.blocks.len() + 1);
    u.regions.iter_mut().skip(1).filter(|r| r.parent == 0).for_each(|r| r.parent = watched);
    for b in &mut u.blocks {
        if b.region == 0 {
            b.region = watched;
        }
        if let End::Ret(v) = b.end.clone() {
            if let (Some(o), Some(v)) = (out, v) {
                b.stms.push(Stm { dst: Some(o), op: Op::Copy, args: vec![Arg::Val(v)], at: b.at });
            }
            b.end = End::Leave(last);
        }
    }
    u.regions.push(Region { part: Part::Try(vec![watched + 1]), parent: 0, entry: 1 });
    u.regions.push(Region { part: Part::Finally, parent: 0, entry: last + 1 });
    u.regions[0].entry = 0;
    u.blocks.insert(0, Block { at: 0, stms: vec![get, call("Enter", lock)], end: End::Goto(1), region: 0 });
    u.blocks.push(Block { at: 0, stms: vec![], end: End::Ret(out.map(Opd::Var)), region: 0 });
    u.blocks.push(Block { at: 0, stms: vec![call("Exit", lock)], end: End::Done, region: watched + 1 });
    u
}
/// Whether two types are the same, if that is known.
fn same_type(a: Ty, b: Ty) -> Option<bool> {
    if a == b {
        return Some(true);
    }
    if !a.0.any && !b.0.any || a.is_value() != b.is_value() {
        return Some(false);
    }
    match (a.0.k, b.0.k) {
        (Kind::Def(x, p), Kind::Def(y, q)) => {
            if x != y {
                return Some(false);
            }
            let l: Vec<_> = p.iter().zip(q).map(|(p, q)| same_type(*p, *q)).collect();
            if l.contains(&Some(false)) { Some(false) } else { None }
        }
        _ => None,
    }
}
fn finished(m: Meth, lent: u64, sketch: bool) -> Built {
    let body = il::body(m.0.def).unwrap_or_else(|| panic!("{m} has no code"));
    let mut plan = Plan::default();
    loop {
        let mut b = Builder::begin(m, lent, &body, plan);
        b.sketch = sketch;
        b.run();
        if !b.changed {
            let unit = Unit { m, lent, vars: b.vars, blocks: b.blocks, regions: b.regions, params: b.params };
            assert!(sketch || !b.plan.framed.iter().any(|k| matches!(k, Key::Param(i) if lent >> i & 1 != 0)), "{m}: an argument that is lent has to be an address");
            return Built { apart: b.apart, unit: tidy(unit, &b.entry), plan: b.plan, on: b.on };
        }
        plan = b.plan;
    }
}
/// Without the blocks that nothing leads to.
fn tidy(mut u: Unit, entry: &[Option<Vec<Val>>]) -> Unit {
    let mut to = vec![usize::MAX; u.blocks.len()];
    let mut blocks = vec![];
    for (i, b) in std::mem::take(&mut u.blocks).into_iter().enumerate() {
        if entry[i].is_some() {
            to[i] = blocks.len();
            blocks.push(b);
        }
    }
    blocks.iter_mut().for_each(|b| b.end.redirect(&|t| to[t]));
    // Nor the regions that nothing gets into.
    let mut region = vec![usize::MAX; u.regions.len()];
    let mut n = 0;
    for (i, r) in u.regions.iter().enumerate() {
        if to[r.entry] != usize::MAX {
            region[i] = n;
            n += 1;
        }
    }
    let had = std::mem::take(&mut u.regions);
    for (i, mut r) in had.into_iter().enumerate() {
        if region[i] == usize::MAX {
            continue;
        }
        r.entry = to[r.entry];
        r.parent = region[r.parent];
        match &mut r.part {
            Part::Try(v) => v.iter_mut().for_each(|h| *h = region[*h]),
            Part::Filter(_, w) => *w = region[*w],
            _ => {}
        }
        u.regions.push(r);
    }
    blocks.iter_mut().for_each(|b| b.region = region[b.region]);
    u.blocks = blocks;
    u
}

impl Builder {
    fn begin(m: Meth, lent: u64, body: &il::Body, plan: Plan) -> Builder {
        let code: Vec<il::Ins> = body.code.iter().map(|i| il::Ins { at: i.at, op: i.op.clone() }).collect();
        let mut b = Builder {
            m,
            lent,
            code,
            vars: vec![],
            keys: HashMap::new(),
            params: vec![],
            locals: vec![],
            blocks: vec![],
            regions: vec![Region { part: Part::Whole, parent: 0, entry: 0 }],
            starts: BTreeMap::new(),
            before: vec![],
            entry: vec![],
            meets: HashMap::new(),
            todo: BTreeSet::new(),
            stack: vec![],
            cur: 0,
            at: 0,
            plan,
            changed: false,
            apart: false,
            sketch: false,
            readonly: false,
            on: vec![],
        };
        let sig = m.sig();
        let names = m.0.def.param_names();
        for (i, t) in m.takes().into_iter().enumerate() {
            let i = i as u32;
            let name = if sig.this && i == 0 { "this".into() } else { names[i as usize - sig.this as usize].to_string() };
            let (ty, kind) = match t.0.k {
                Kind::ByRef(x) if lent >> i & 1 != 0 => (x, VKind::Lent(i)),
                _ => (t, VKind::Param(i)),
            };
            let v = b.new_var(ty, kind, name);
            b.params.push(v);
            b.keys.insert(Key::Param(i), v);
        }
        for (i, (t, pinned)) in body.locals.iter().enumerate() {
            let t = t.with(m.0.owner.args(), m.0.args);
            let v = b.new_var(t, VKind::Local(i as u32), String::new());
            b.vars[v as usize].pinned = *pinned;
            b.locals.push(v);
            b.keys.insert(Key::Local(i as u32), v);
        }
        for (k, v) in &b.keys {
            let x = &mut b.vars[*v as usize];
            x.framed = b.plan.framed.contains(k) || !matches!(x.kind, VKind::Lent(_)) && layout::overlaps(x.ty);
        }
        b.lay_out(body);
        b
    }

    /// Finds the blocks and the regions.
    fn lay_out(&mut self, body: &il::Body) {
        let mut starts = BTreeSet::from([0]);
        let mut to: Vec<u32> = vec![];
        for (n, i) in self.code.iter().enumerate() {
            let next = self.code.get(n + 1).map_or(body.size, |i| i.at);
            let falls = match &i.op {
                Il::Jump(t) | Il::Leave(t) => {
                    to.push(*t);
                    false
                }
                Il::JumpIf(_, t) | Il::JumpCmp(_, _, t) => {
                    to.push(*t);
                    true
                }
                Il::Switch(v) => {
                    to.extend(v);
                    true
                }
                Il::Ret | Il::Throw | Il::Rethrow | Il::EndFinally | Il::EndFilter => false,
                _ => continue,
            };
            starts.insert(next);
            if falls {
                to.push(next);
            }
        }
        starts.extend(&to);
        for h in &body.handlers {
            starts.extend([h.body.0, h.body.1, h.code.0, h.code.1]);
            if let Clause::Filter(f) = h.what {
                starts.insert(f);
            }
        }
        starts.remove(&body.size);
        self.starts = starts.iter().enumerate().map(|(i, s)| (*s, i)).collect();
        let n = starts.len();
        self.before = vec![0; n];
        self.entry = vec![None; n];
        to.iter().for_each(|t| self.before[self.starts[t]] += 1);
        // Ways into a block from the one in front of it that ends without a jump.
        let ends: HashSet<u32> = self.code.windows(2).filter(|w| matches!(w[0].op, Il::Jump(_) | Il::Leave(_) | Il::JumpIf(..) | Il::JumpCmp(..) | Il::Switch(_) | Il::Ret | Il::Throw | Il::Rethrow | Il::EndFinally | Il::EndFilter)).map(|w| w[1].at).collect();
        for (s, i) in &self.starts {
            if *s > 0 && !ends.contains(s) {
                self.before[*i] += 1;
            }
        }
        // Regions: the ranges, from the inside to the outside.
        let mut ranges: Vec<(u32, u32, usize)> = vec![];
        let mut tries: Vec<((u32, u32), usize)> = vec![];
        for h in &body.handlers {
            let t = match tries.iter().find(|t| t.0 == h.body) {
                Some(t) => t.1,
                None => {
                    self.regions.push(Region { part: Part::Try(vec![]), parent: 0, entry: self.starts[&h.body.0] });
                    let t = self.regions.len() - 1;
                    ranges.push((h.body.0, h.body.1, t));
                    tries.push((h.body, t));
                    t
                }
            };
            let part = match h.what {
                Clause::Catch(c) => {
                    let t = self.m.0.def.module.type_token(c).with(self.m.0.owner.args(), self.m.0.args);
                    Part::Catch(t, self.new_var(t, VKind::Temp, "e".into()))
                }
                Clause::Filter(f) => {
                    let v = self.new_var(Ty::object(), VKind::Temp, "e".into());
                    self.regions.push(Region { part: Part::When, parent: 0, entry: self.starts[&f] });
                    let w = self.regions.len() - 1;
                    ranges.push((f, h.code.0, w));
                    Part::Filter(v, w)
                }
                c => c.into(),
            };
            self.regions.push(Region { part, parent: 0, entry: self.starts[&h.code.0] });
            let k = self.regions.len() - 1;
            ranges.push((h.code.0, h.code.1, k));
            if let Part::Try(v) = &mut self.regions[t].part {
                v.push(k);
            }
        }
        let innermost = |a: u32, z: u32, not: usize| ranges.iter().filter(|r| r.2 != not && r.0 <= a && z <= r.1).min_by_key(|r| (r.1 - r.0, r.2)).map_or(0, |r| r.2);
        for (a, z, r) in &ranges {
            self.regions[*r].parent = innermost(*a, *z, *r);
        }
        for s in self.starts.keys() {
            self.blocks.push(Block { at: *s, stms: vec![], end: End::None, region: innermost(*s, *s + 1, usize::MAX) });
        }
    }

    fn run(&mut self) {
        self.entry[0] = Some(vec![]);
        self.todo.insert(0);
        while let Some(i) = self.todo.pop_first() {
            self.cur = i;
            self.stack = self.entry[i].clone().unwrap();
            self.enter(self.blocks[i].region);
            // The callers of static methods and constructors start their class. Objects of structs can be there without a constructor.
            let t = self.m.0.owner;
            if i == 0 && self.m.sig().this && self.m.name() != ".ctor" && (t.is_value() || t.is_interface()) && exact_start(t) {
                self.start(t);
            }
            let from = self.blocks[i].at;
            let to = self.blocks.get(i + 1).map_or(u32::MAX, |b| b.at);
            let k = self.code.partition_point(|c| c.at < from);
            let mut volatile = false;
            let mut constrained = None;
            for n in k.. {
                let Some(c) = self.code.get(n) else { panic!("{}: the code ends without an end", self.m) };
                if c.at >= to {
                    self.jump(i + 1);
                    self.blocks[self.cur].end = End::Goto(i + 1);
                    break;
                }
                self.at = c.at;
                let op = c.op.clone();
                match op {
                    Il::Volatile => volatile = true,
                    Il::Constrained(t) => constrained = Some(self.ty(t)),
                    Il::ReadOnly => self.readonly = true,
                    Il::Prefix | Il::Nop => {}
                    op => {
                        let done = self.step(op, volatile, constrained.take());
                        self.readonly = false;
                        volatile = false;
                        if done {
                            break;
                        }
                    }
                }
            }
        }
    }
    /// The code of a `try` begins here, so its handlers can run too.
    fn enter(&mut self, region: usize) {
        let mut r = region;
        while r != 0 {
            if let Part::Try(v) = self.regions[r].part.clone() {
                for h in v {
                    let stack = match self.regions[h].part {
                        Part::Catch(t, v) => vec![Val::Op(Opd::Var(v), t)],
                        Part::Filter(v, w) => {
                            let e = vec![Val::Op(Opd::Var(v), Ty::object())];
                            self.reach(self.regions[w].entry, e.clone());
                            e
                        }
                        _ => vec![],
                    };
                    self.reach(self.regions[h].entry, stack);
                }
            }
            r = self.regions[r].parent;
        }
    }
    fn reach(&mut self, b: usize, stack: Vec<Val>) {
        if self.entry[b].is_none() {
            self.entry[b] = Some(stack);
            self.todo.insert(b);
        }
    }
    /// This block can go on in another one, which gets what is on the stack.
    fn jump(&mut self, to: usize) {
        if self.stack.is_empty() || self.before[to] == 1 {
            let s = self.stack.clone();
            return self.reach(to, s);
        }
        let vals = self.stack.clone();
        let mut entry = vec![];
        for (i, v) in vals.into_iter().enumerate() {
            let ty = match &v {
                Val::Op(Opd::Num(Prim::I4, 0 | 1), _) => None,
                Val::Op(Opd::Null, _) => Some(Ty::object()),
                Val::Op(_, t) => Some(*t),
                Val::At(_, t) => Some(Ty::byref(*t)),
                Val::TypeObj(_) => Some(Ty::runtime_type()),
                Val::Boxed(..) => Some(Ty::object()),
                v => panic!("{}: {v:?} on two ways at {:#x}", self.m, self.at),
            };
            let null = matches!(v, Val::Op(Opd::Null, _));
            let had = self.plan.merged.get(&(to, i)).copied();
            let t = match (had, ty) {
                (None, None) => i4(),
                (None, Some(t)) => t,
                (Some(h), None) => h,
                (Some(h), Some(_)) if null && !h.is_value() => h,
                (Some(h), Some(t)) => common(h, t),
            };
            // A 0 or a 1 counts as a truth value if one comes on another way.
            if had.is_some_and(|h| h != t) || had.is_none() {
                self.changed |= had.is_some();
                self.plan.merged.insert((to, i), t);
            }
            let x = match self.meets.get(&(to, i)) {
                Some(x) => *x,
                None => {
                    let x = self.temp(t);
                    self.meets.insert((to, i), x);
                    x
                }
            };
            let t = self.vars[x as usize].ty;
            let o = self.to(v, t);
            self.stm(Some(x), Op::Copy, vec![Arg::Val(o)]);
            entry.push(match t.0.k {
                Kind::ByRef(r) => Val::At(Place { base: Base::Loc(Opd::Var(x), r), path: vec![] }, r),
                _ => Val::Op(Opd::Var(x), plain(t)),
            });
        }
        self.reach(to, entry);
    }
    fn ty(&self, token: u32) -> Ty {
        self.m.0.def.module.type_token(token).with(self.m.0.owner.args(), self.m.0.args)
    }
}
/// The type of a value that has one type on one way and another on the other.
fn common(a: Ty, b: Ty) -> Ty {
    if a == b {
        return a;
    }
    if let (Some(p), Some(q)) = (a.number(), b.number()) {
        return if stacked(p) == Prim::I4 && stacked(q) == Prim::I4 { i4() } else if stacked(p) == Prim::I8 || stacked(q) == Prim::I8 { Ty::prim(Prim::I8) } else { Ty::prim(Prim::R8) };
    }
    if a.fits(b) {
        return b;
    }
    if b.fits(a) {
        return a;
    }
    let up: Vec<Ty> = a.chain().collect();
    b.chain().find(|t| up.contains(t)).unwrap_or(Ty::object())
}

// ---------------------------------------------------------------- the instructions

impl Builder {
    fn block(&self, at: u32) -> usize {
        self.starts[&at]
    }
    fn finish(&mut self, e: End) -> bool {
        self.blocks[self.cur].end = e;
        true
    }
    fn branch(&mut self, c: Opd, yes: u32) -> bool {
        let (yes, no) = (self.block(yes), self.cur + 1);
        match c {
            Opd::Num(_, v) => {
                let t = if v != 0 { yes } else { no };
                self.jump(t);
                self.finish(End::Goto(t))
            }
            c => {
                self.jump(yes);
                self.jump(no);
                self.finish(End::If(c, yes, no))
            }
        }
    }
    /// The address of an element of an array that is on the stack below its number.
    fn element(&mut self, t: Ty) -> Place {
        let i = self.pop();
        let i = self.number(i, Prim::I);
        let a = self.pop();
        let a = self.to(a, Ty::array(t));
        // .NET looks at the index first.
        let o = self.make(Ty::byref(t), Op::ElemAddr(t), vec![a.clone(), i]);
        if t.is_ref() && !self.readonly && !t.tdef().is_some_and(|d| d.sealed()) {
            self.act(Op::Exactly(t), vec![a]);
        }
        Place { base: Base::Loc(o, t), path: vec![] }
    }
    fn elem_type(&self, said: Option<Prim>, below: usize) -> Ty {
        match &self.stack[self.stack.len() - below] {
            Val::Op(_, t) => match t.0.k {
                Kind::Array(e) => e,
                _ => said.map_or(Ty::object(), Ty::prim),
            },
            _ => said.map_or(Ty::object(), Ty::prim),
        }
    }
    /// What an address on the stack leads to, as the instruction sees it.
    fn deref(&mut self, v: Val, want: Option<Ty>) -> (Place, Ty) {
        match v {
            Val::At(p, t) => {
                // Another type of the same size is only another way to look at it.
                let w = want.unwrap_or(t);
                if w == t || plain(w) == plain(t) || w.is_ref() && t.is_ref() {
                    return (p, t);
                }
                let o = self.addr(p, t);
                (Place { base: Base::Loc(o, w), path: vec![] }, w)
            }
            Val::Op(o, t) => {
                let w = want.unwrap_or(match t.0.k {
                    Kind::Ptr(x) => x,
                    _ => Ty::object(),
                });
                let o = self.number(Val::Op(o, t), Prim::U);
                (Place { base: Base::Ptr(o, w), path: vec![] }, w)
            }
            v => panic!("{}: {v:?} is no address at {:#x}", self.m, self.at),
        }
    }
    fn start(&mut self, t: Ty) {
        if !self.blocks[self.cur].stms.iter().any(|s| matches!(s.op, Op::Start(u) if u == t)) {
            self.act(Op::Start(t), vec![]);
        }
    }
    /// A static field is about to be used. The rules are those of `CEEInfo::initClass`: the methods of a class whose initializer runs at an exact time know that it has run.
    fn start_field(&mut self, t: Ty) {
        if starts(t) && !(self.m.0.owner == t && (self.m.name() == ".cctor" || exact_start(t) && !t.is_value() && !t.is_interface())) {
            self.start(t);
        }
    }

    /// One instruction. True if it ends the block.
    fn step(&mut self, op: Il, volatile: bool, constrained: Option<Ty>) -> bool {
        match op {
            Il::Arg(n) => {
                let v = self.params[n as usize];
                self.variable(v);
            }
            Il::Loc(n) => {
                let v = self.locals[n as usize];
                self.variable(v);
            }
            Il::ArgAddr(n) => {
                let v = self.params[n as usize];
                let t = self.vars[v as usize].ty;
                self.stack.push(Val::At(Place { base: Base::Var(v), path: vec![] }, t));
            }
            Il::LocAddr(n) => {
                let v = self.locals[n as usize];
                let t = self.vars[v as usize].ty;
                self.stack.push(Val::At(Place { base: Base::Var(v), path: vec![] }, t));
            }
            Il::SetArg(n) => {
                let v = self.params[n as usize];
                if let VKind::Lent(_) = self.vars[v as usize].kind {
                    // Another address in the place of the one that was lent. So it cannot be lent, and the method is built again without that.
                    self.changed |= self.plan.framed.insert(Key::Param(n));
                    // What it gets has to be an address as well.
                    let t = self.vars[v as usize].ty;
                    let x = self.pop();
                    self.to(x, Ty::byref(t));
                    return false;
                }
                self.assign(v);
            }
            Il::SetLoc(n) => {
                let v = self.locals[n as usize];
                self.assign(v);
            }
            Il::Null => self.push(Opd::Null, Ty::object()),
            Il::I4(n) => self.push(num(n as i64), i4()),
            Il::I8(n) => self.push(Opd::Num(Prim::I8, n as u64), Ty::prim(Prim::I8)),
            Il::R4(n) => self.push(Opd::Num(Prim::R4, n as u64), Ty::prim(Prim::R4)),
            Il::R8(n) => self.push(Opd::Num(Prim::R8, n), Ty::prim(Prim::R8)),
            Il::Dup => {
                let v = self.stack.last().unwrap().clone();
                // One box that is there twice has to be the same one.
                let v = if let Val::Boxed(o, t) = v {
                    self.pop();
                    let o = self.to(Val::Boxed(o, t), Ty::object());
                    let v = Val::Op(o, Ty::object());
                    self.stack.push(v.clone());
                    v
                } else {
                    v
                };
                self.stack.push(v);
            }
            Il::Pop => {
                self.pop();
            }
            Il::Str(t) => {
                let s = natives::text(&self.m.0.def.module.m.text(t & 0xff_ffff));
                self.push(Opd::Text(s), Ty::string());
            }
            Il::Jump(t) => {
                let t = self.block(t);
                self.jump(t);
                return self.finish(End::Goto(t));
            }
            Il::JumpIf(yes, t) => {
                let v = self.pop();
                let mut c = self.condition(v);
                if !yes {
                    c = self.flip(c);
                }
                return self.branch(c, t);
            }
            Il::JumpCmp(c, un, t) => {
                let mut b = self.pop();
                let mut a = self.pop();
                // Unlike `cgt.un`, a branch without a sign puts zeros in front of the shorter number, if it is no constant.
                if un {
                    let long = |s: &Self, v: &Val| s.prim_of(v).is_some_and(|p| p.size() == 8 && p != Prim::R8);
                    let constant = |v: &Val| matches!(v, Val::Op(Opd::Num(..), _));
                    if long(self, &a) && !constant(&b) {
                        b = self.widen(b, Prim::U8);
                    } else if long(self, &b) && !constant(&a) {
                        a = self.widen(a, Prim::U8);
                    }
                }
                let c = self.compare(c, un, a, b);
                return self.branch(c, t);
            }
            Il::Switch(v) => {
                let x = self.pop();
                // A number with 64 bits is compared as a whole.
                let wide = self.prim_of(&x).is_some_and(|p| p.size() == 8);
                let x = self.number(x, if wide { Prim::U8 } else { Prim::U4 });
                let v: Vec<usize> = v.iter().map(|t| self.block(*t)).collect();
                let other = self.cur + 1;
                if let Opd::Num(_, n) = x {
                    let t = v.get(n as usize).copied().unwrap_or(other);
                    self.jump(t);
                    return self.finish(End::Goto(t));
                }
                v.iter().for_each(|t| self.jump(*t));
                self.jump(other);
                return self.finish(End::Switch(x, v, other));
            }
            Il::Ret => {
                let r = self.m.sig().ret;
                let v = if r.is_void() {
                    None
                } else {
                    let v = self.pop();
                    Some(self.to(v, r))
                };
                return self.finish(End::Ret(v));
            }
            Il::Throw => {
                let v = self.pop();
                let o = self.to(v, Ty::object());
                return self.finish(End::Throw(o));
            }
            Il::Rethrow => return self.finish(End::Again),
            Il::Leave(t) => {
                self.stack.clear();
                let t = self.block(t);
                self.reach(t, vec![]);
                return self.finish(End::Leave(t));
            }
            Il::EndFinally => return self.finish(End::Done),
            Il::EndFilter => {
                let v = self.pop();
                let c = self.condition(v);
                return self.finish(End::Filtered(c));
            }
            Il::Bin(o, un, exact) => {
                let mut b = self.pop();
                let a = self.pop();
                // `Clear` counts what it has to clear in addresses of 8 bytes. Here a reference takes four.
                let clears = || self.m.name() == "Clear" && [("System", "Array"), ("System", "Span`1")].iter().any(|(ns, n)| self.m.0.owner.is_def(ns, n));
                if let (Bin::Div, Val::Op(Opd::Num(p, 8), _)) = (o, &b) {
                    if clears() {
                        b = Val::Op(Opd::Num(*p, 4), Ty::prim(*p));
                    }
                }
                let v = self.binary(o, un, exact, a, b);
                self.stack.push(v);
            }
            Il::Neg | Il::Not => {
                let v = self.pop();
                let p = self.prim_of(&v).map_or(Prim::U, stacked);
                let o = self.number(v, p);
                let r = match (&o, p) {
                    (Opd::Num(_, n), Prim::I4 | Prim::I8) => Opd::Num(p, extend(p, if op == Il::Neg { n.wrapping_neg() } else { !n })),
                    _ => self.make(Ty::prim(p), if op == Il::Neg { Op::Neg(p) } else { Op::Not(p) }, vec![o]),
                };
                self.push(r, Ty::prim(p));
            }
            Il::Cmp(c, un) => {
                let b = self.pop();
                let a = self.pop();
                let o = self.compare(c, un, a, b);
                self.push(o, Ty::prim(Prim::Bool));
            }
            Il::Conv(to, exact, un) => {
                let v = self.pop();
                let from = self.prim_of(&v).unwrap_or(Prim::U);
                let real = matches!(from, Prim::R4 | Prim::R8);
                let mut o = self.number(v, from);
                let mut from = from;
                if !real {
                    // What the stack has: 32 bits, which count as a number without a sign if they get longer without one.
                    let no_sign = if exact { un } else { matches!(to, Prim::U8 | Prim::U) };
                    let s = if no_sign { unsigned(stacked(from)) } else { stacked(from) };
                    // `conv.r4` and `conv.r8` see a number with a sign, whatever it was before: only `conv.r.un` takes it as one without.
                    if exact || stacked(from) == Prim::I4 && stacked(to) == Prim::I8 || matches!(to, Prim::R4 | Prim::R8) && matches!(from, Prim::U8 | Prim::U) {
                        o = self.convert(o, from, s);
                        from = s;
                    }
                }
                if exact {
                    let o = match &o {
                        Opd::Num(p, n) if *p != Prim::R4 && *p != Prim::R8 && within(*p, *n, to) => Opd::Num(to, *n),
                        _ if from == to => o,
                        _ => self.make(Ty::prim(to), Op::ConvExact(from, to), vec![o]),
                    };
                    self.push(o, Ty::prim(to));
                } else if from == Prim::U4 && stacked(to) == Prim::I8 {
                    let o = match o {
                        Opd::Num(_, n) => Opd::Num(to, n),
                        o => self.make(Ty::prim(to), Op::Conv(from, to), vec![o]),
                    };
                    self.push(o, Ty::prim(to));
                } else {
                    let o = self.convert(o, from, to);
                    self.push(o, Ty::prim(to));
                }
            }
            Il::ConvReal => {
                let v = self.pop();
                let from = self.prim_of(&v).unwrap();
                let s = unsigned(stacked(from));
                let o = self.number(v, s);
                // Not through `convert`: for all other instructions 32 bits have a sign.
                let o = if matches!(o, Opd::Num(..)) { self.convert(o, s, Prim::R8) } else { self.make(Ty::prim(Prim::R8), Op::Conv(s, Prim::R8), vec![o]) };
                self.push(o, Ty::prim(Prim::R8));
            }
            Il::Finite => {
                let v = self.pop();
                let p = self.prim_of(&v).unwrap();
                let o = self.number(v, p);
                let o = self.make(Ty::prim(p), Op::Finite, vec![o]);
                self.push(o, Ty::prim(p));
            }
            Il::Load(p) => {
                let v = self.pop();
                let (p, t) = self.deref(v, p.map(Ty::prim));
                let v = self.load(p, t, volatile);
                self.stack.push(v);
            }
            Il::LoadObj(t) => {
                let v = self.pop();
                let t = self.ty(t);
                let (p, t) = self.deref(v, Some(t));
                let v = self.load(p, t, volatile);
                self.stack.push(v);
            }
            Il::Store(p) => {
                let x = self.pop();
                let v = self.pop();
                let want = p.map(Ty::prim);
                let (p, t) = self.deref(v, want);
                self.store(p, t, x, volatile);
            }
            Il::StoreObj(t) => {
                let x = self.pop();
                let v = self.pop();
                let t = self.ty(t);
                let (p, t) = self.deref(v, Some(t));
                self.store(p, t, x, volatile);
            }
            Il::CopyObj(t) => {
                let from = self.pop();
                let to = self.pop();
                let t = self.ty(t);
                let (p, u) = self.deref(from, Some(t));
                let v = self.load(p, u, false);
                let (p, u) = self.deref(to, Some(t));
                self.store(p, u, v, false);
            }
            Il::InitObj(t) => {
                let v = self.pop();
                let t = self.ty(t);
                let (p, u) = self.deref(v, Some(t));
                self.store(p, u, zero(u), false);
            }
            Il::Field(t) | Il::FieldAddr(t) if self.step_of(t).1.is_static() => {
                self.pop();
                return self.step(if matches!(op, Il::Field(_)) { Il::Static(t) } else { Il::StaticAddr(t) }, volatile, None);
            }
            Il::SetField(t) if self.step_of(t).1.is_static() => {
                let x = self.pop();
                self.pop();
                self.stack.push(x);
                return self.step(Il::SetStatic(t), volatile, None);
            }
            Il::Field(t) => {
                let s = self.step_of(t);
                let v = self.pop();
                if let Val::Op(Opd::Zero(_), _) = v {
                    self.stack.push(zero(s.ty()));
                } else {
                    let p = self.field(v, s);
                    let v = self.load(p, s.ty(), volatile);
                    self.stack.push(v);
                }
            }
            Il::FieldAddr(t) => {
                let s = self.step_of(t);
                let v = self.pop();
                let p = self.field(v, s);
                self.stack.push(Val::At(p, s.ty()));
            }
            Il::SetField(t) => {
                let s = self.step_of(t);
                let x = self.pop();
                let v = self.pop();
                let p = self.field(v, s);
                self.store(p, s.ty(), x, volatile);
            }
            Il::Static(t) => {
                let s = self.step_of(t);
                match natives::constant_field(s) {
                    Some(o) => self.push(o, s.ty()),
                    None if s.1.rva.is_some() => {
                        self.start_field(s.0);
                        let o = self.make(Ty::byref(s.ty()), Op::Data(s.1), vec![]);
                        let v = self.load(Place { base: Base::Loc(o, s.ty()), path: vec![] }, s.ty(), volatile);
                        self.stack.push(v);
                    }
                    None => {
                        self.start_field(s.0);
                        let v = self.load(Place { base: Base::Static, path: vec![s] }, s.ty(), volatile);
                        self.stack.push(v);
                    }
                }
            }
            Il::StaticAddr(t) => {
                let s = self.step_of(t);
                if s.1.rva.is_some() {
                    self.start_field(s.0);
                    let o = self.make(Ty::byref(s.ty()), Op::Data(s.1), vec![]);
                    self.stack.push(Val::At(Place { base: Base::Loc(o, s.ty()), path: vec![] }, s.ty()));
                } else {
                    self.start_field(s.0);
                    self.stack.push(Val::At(Place { base: Base::Static, path: vec![s] }, s.ty()));
                }
            }
            Il::SetStatic(t) => {
                let s = self.step_of(t);
                let v = self.pop();
                self.start_field(s.0);
                let base = if s.1.rva.is_some() { Base::Loc(self.make(Ty::byref(s.ty()), Op::Data(s.1), vec![]), s.ty()) } else { Base::Static };
                self.store(Place { path: if base == Base::Static { vec![s] } else { vec![] }, base }, s.ty(), v, volatile);
            }
            Il::NewArr(t) => {
                let t = self.ty(t);
                let n = self.pop();
                let n = self.number(n, Prim::I);
                let o = self.make(Ty::array(t), Op::NewArr(t), vec![n]);
                self.push(o, Ty::array(t));
            }
            Il::Len => {
                let a = self.pop();
                let a = self.to(a, Ty::object());
                let o = self.make(i4(), Op::Len, vec![a]);
                self.push(o, i4());
            }
            Il::Elem(p) => {
                let t = self.elem_type(p, 2);
                self.get_elem(t);
            }
            Il::ElemOf(t) => {
                let t = self.ty(t);
                self.get_elem(t);
            }
            Il::SetElem(p) => {
                let t = self.elem_type(p, 3);
                self.set_elem(t);
            }
            Il::SetElemOf(t) => {
                let t = self.ty(t);
                self.set_elem(t);
            }
            Il::ElemAddr(t) => {
                let t = self.ty(t);
                let p = self.element(t);
                self.stack.push(Val::At(p, t));
            }
            Il::Box(t) => {
                let t = self.ty(t);
                if t.is_value() {
                    let v = self.pop();
                    let o = self.to(v, t);
                    self.stack.push(Val::Boxed(o, t));
                }
            }
            Il::Unbox(t) => {
                let t = self.ty(t);
                let v = self.pop();
                let o = self.to(v, Ty::object());
                let o = self.make(Ty::byref(t), Op::Unbox(t), vec![o]);
                self.stack.push(Val::At(Place { base: Base::Loc(o, t), path: vec![] }, t));
            }
            Il::UnboxAny(t) => {
                let t = self.ty(t);
                if t.is_ref() {
                    self.cast(t);
                } else {
                    match self.pop() {
                        Val::Boxed(o, u) if u == t => self.push(o, t),
                        v => {
                            let o = self.to(v, Ty::object());
                            let o = self.make(t, Op::Open(t), vec![o]);
                            self.push(o, t);
                        }
                    }
                }
            }
            Il::Cast(t) => {
                let t = self.ty(t);
                self.cast(t);
            }
            Il::IsInst(t) => {
                let t = self.ty(t);
                let t = t.nullable_of().unwrap_or(t);
                match self.pop() {
                    Val::Boxed(o, u) if u.nullable_of().is_none() && (u.fits(t) || !u.0.any && !t.0.any) => self.stack.push(if u.fits(t) { Val::Boxed(o, u) } else { Val::Op(Opd::Null, Ty::object()) }),
                    Val::Op(Opd::Null, _) => self.push(Opd::Null, Ty::object()),
                    Val::Op(o, u) if u.is_ref() && t.is_ref() && u.fits(t) => self.push(o, t),
                    v => {
                        let o = self.to(v, Ty::object());
                        let r = if t.is_value() { Ty::object() } else { t };
                        let o = self.make(r, Op::Is(t), vec![o]);
                        self.push(o, r);
                    }
                }
            }
            Il::SizeOf(t) => {
                let t = self.ty(t);
                self.push(num(layout::element(t) as i64), i4());
            }
            Il::Token(t) => {
                let module = self.m.0.def.module;
                let v = match t >> 24 {
                    1 | 2 | 0x1b => Val::Type(self.ty(t)),
                    _ if module.is_field(t) => Val::Data(module.field_token(t).1),
                    _ => match self.method(t) {
                        Called::Method(m) => Val::Method(m),
                        _ => panic!("{}: a token of an array's method", self.m),
                    },
                };
                self.stack.push(v);
            }
            Il::Func(t) => match self.method(t) {
                Called::Method(m) => self.stack.push(Val::Func(m, false)),
                _ => panic!("{}: a delegate for an array's method", self.m),
            },
            Il::VirtFunc(t) => match self.method(t) {
                Called::Method(m) => {
                    self.pop();
                    self.stack.push(Val::Func(m, true));
                }
                _ => panic!("{}: a delegate for an array's method", self.m),
            },
            Il::Call(t) => {
                let c = self.method(t);
                self.call(c, false, constrained);
            }
            Il::CallVirt(t) => {
                let c = self.method(t);
                self.call(c, true, constrained);
            }
            Il::New(t) => {
                let c = self.method(t);
                self.create(c);
            }
            Il::LocAlloc => {
                let n = self.pop();
                let n = self.number(n, Prim::U);
                let o = self.make(Ty::prim(Prim::U), Op::Room, vec![n]);
                self.push(o, Ty::prim(Prim::U));
            }
            Il::CopyBlock | Il::InitBlock => {
                let n = self.pop();
                let n = self.number(n, Prim::U4);
                let b = self.pop();
                let b = self.number(b, if op == Il::CopyBlock { Prim::U } else { Prim::U1 });
                let a = self.pop();
                let a = self.number(a, Prim::U);
                self.act(if op == Il::CopyBlock { Op::CopyBytes } else { Op::FillBytes }, vec![a, b, n]);
            }
            Il::CallPtr(_) => self.missing("a call through a pointer"),
            Il::Other(s) => self.missing(s),
            Il::Volatile | Il::Constrained(_) | Il::ReadOnly | Il::Prefix | Il::Nop => unreachable!(),
        }
        matches!(self.blocks[self.cur].end, End::Fail(_))
    }
    /// Something that this translator does not know. The program says so if it ever gets here.
    fn missing(&mut self, what: &'static str) {
        natives::note_missing(&format!("{what} in {}", self.m));
        self.finish(End::Fail(what));
    }

    fn variable(&mut self, v: V) {
        let x = &self.vars[v as usize];
        let t = x.ty;
        if let VKind::Lent(_) = x.kind {
            // Its type here is that of what is lent.
            self.stack.push(Val::At(Place { base: Base::Var(v), path: vec![] }, t));
            return;
        }
        let framed = x.framed;
        if let Kind::ByRef(r) = t.0.k {
            let o = if framed { self.make(t, Op::Load(Place { base: Base::Var(v), path: vec![] }, false), vec![]) } else { Opd::Var(v) };
            self.stack.push(Val::At(Place { base: Base::Loc(o, r), path: vec![] }, r));
            return;
        }
        let v = self.load(Place { base: Base::Var(v), path: vec![] }, t, false);
        self.stack.push(v);
    }
    fn assign(&mut self, v: V) {
        let x = self.pop();
        let t = self.vars[v as usize].ty;
        self.store(Place { base: Base::Var(v), path: vec![] }, t, x, false);
    }
    fn step_of(&self, t: u32) -> Step {
        let (o, f) = self.m.0.def.module.field_token(t);
        Step(o.with(self.m.0.owner.args(), self.m.0.args), f)
    }
    fn method(&self, t: u32) -> Called {
        let (c, a) = (self.m.0.owner.args(), self.m.0.args);
        match self.m.0.def.module.method_token(t) {
            Called::Method(m) => Called::Method(m.with(c, a)),
            Called::Array(t, n, s) => Called::Array(t.with(c, a), n, Sig { params: s.params.iter().map(|t| t.with(c, a)).collect(), ret: s.ret.with(c, a), ..s }),
        }
    }
    fn get_elem(&mut self, t: Ty) {
        let i = self.pop();
        let i = self.number(i, Prim::I);
        let a = self.pop();
        let a = self.to(a, Ty::array(t));
        let o = self.make(t, Op::Elem(t), vec![a, i]);
        self.push(o, t);
    }
    fn set_elem(&mut self, t: Ty) {
        let x = self.pop();
        let x = self.to(x, t);
        let i = self.pop();
        let i = self.number(i, Prim::I);
        let a = self.pop();
        let a = self.to(a, Ty::array(t));
        self.act(Op::SetElem(t), vec![a, i, x]);
    }
    fn cast(&mut self, t: Ty) {
        match self.pop() {
            Val::Boxed(o, u) if u.nullable_of().is_none() && u.fits(t) => self.stack.push(Val::Boxed(o, u)),
            Val::Op(Opd::Null, _) => self.push(Opd::Null, t),
            Val::Op(o, u) if u.is_ref() && u.fits(t) => self.push(o, t),
            Val::TypeObj(u) if Ty::runtime_type().fits(t) => self.stack.push(Val::TypeObj(u)),
            v => {
                let o = self.to(v, Ty::object());
                let o = self.make(t, Op::Cast(t), vec![o]);
                self.push(o, t);
            }
        }
    }
}
/// Whether something has to run before a class is used, and code outside of it has to see to that.
pub fn starts(t: Ty) -> bool {
    t.tdef().is_some_and(|d| d.methods.iter().any(|m| m.name == ".cctor"))
}
/// Whether it runs when the first static method or constructor is called, and not just before a static field is used.
pub fn exact_start(t: Ty) -> bool {
    starts(t) && !t.tdef().unwrap().before_field_init()
}
pub fn zero(t: Ty) -> Val {
    match t.number() {
        Some(p) => Val::Op(Opd::Num(p, 0), plain(t)),
        None if t.is_ref() => Val::Op(Opd::Null, t),
        None => Val::Op(Opd::Zero(t), t),
    }
}
/// Whether a constant can be converted without a loss.
fn within(from: Prim, v: u64, to: Prim) -> bool {
    let signed = matches!(from, Prim::I4 | Prim::I8 | Prim::I | Prim::I1 | Prim::I2);
    let v = if signed { v as i64 as i128 } else { v as i128 };
    let (lo, hi): (i128, i128) = match to {
        Prim::I1 => (i8::MIN as i128, i8::MAX as i128),
        Prim::U1 | Prim::Bool => (0, u8::MAX as i128),
        Prim::I2 => (i16::MIN as i128, i16::MAX as i128),
        Prim::U2 | Prim::Char => (0, u16::MAX as i128),
        Prim::I4 => (i32::MIN as i128, i32::MAX as i128),
        Prim::U4 => (0, u32::MAX as i128),
        Prim::I8 | Prim::I => (i64::MIN as i128, i64::MAX as i128),
        _ => (0, u64::MAX as i128),
    };
    lo <= v && v <= hi
}

// ---------------------------------------------------------------- calls

impl Builder {
    fn call(&mut self, c: Called, virt: bool, constrained: Option<Ty>) {
        let mut m = match c {
            Called::Method(m) => m,
            Called::Array(t, name, sig) => return self.call_array(t, name, &sig),
        };
        let sig = m.sig();
        let mut args = self.stack.split_off(self.stack.len() - sig.params.len());
        let mut this = sig.this.then(|| self.pop());
        let mut by_class = virt && m.0.def.is_virtual();
        if let Some(t) = constrained {
            if m.0.def.is_static() {
                self.apart |= t.0.any || m.any();
                match t.runs_static(m) {
                    Some(r) => m = r,
                    None => return self.missing("a static method of an interface that a type does not have"),
                }
            } else {
                let v = this.take().unwrap();
                let (p, _) = self.deref(v, Some(t));
                if t.is_ref() {
                    this = Some(self.load(p, t, false));
                } else {
                    by_class = false;
                    // Whether it has the very interface can depend on what the classes are.
                    self.apart |= t.0.any && m.0.owner.0.any;
                    m = match t.runs(m) {
                        Some(r) => r,
                        // Only the exact types say that it has the interface.
                        None if t.0.any || m.any() => {
                            self.apart = true;
                            return self.missing("a method of an interface that only exact types have");
                        }
                        None => panic!("{}: {t} has no {m}", self.m),
                    };
                    if m.0.owner == t {
                        this = Some(Val::At(p, t));
                    } else {
                        let v = self.load(p, t, false);
                        let o = self.to(v, t);
                        this = Some(Val::Boxed(o, t));
                    }
                }
            }
        }
        if let Some(v) = &this {
            args.insert(0, v.clone());
        }
        // What the class of an object says is known where the object was made here.
        if by_class {
            if let Val::Boxed(_, t) = &args[0] {
                if t.nullable_of().is_none() {
                    m = t.runs(m).unwrap_or_else(|| panic!("{}: {t} has no {m}", self.m));
                    by_class = false;
                    if m.0.owner == *t {
                        // The method of the struct itself: it gets the address of a copy.
                        let Val::Boxed(o, t) = args[0].clone() else { unreachable!() };
                        let v = match o {
                            Opd::Var(v) => v,
                            o => {
                                let Opd::Var(v) = self.make(t, Op::Copy, vec![o]) else { unreachable!() };
                                v
                            }
                        };
                        let Opd::Var(c) = self.make(t, Op::Copy, vec![Opd::Var(v)]) else { unreachable!() };
                        args[0] = Val::At(Place { base: Base::Var(c), path: vec![] }, t);
                    }
                }
            } else if m.0.def.is_final() || m.0.owner.tdef().is_some_and(|d| d.sealed()) {
                by_class = false;
            }
        }
        if natives::nothing(m) {
            return;
        }
        if m.0.def.pinvoke() {
            // The system calls back: it gets a number for the function.
            for a in &mut args {
                if let Val::Func(f, _) = a {
                    let u = Ty::prim(Prim::U);
                    *a = Val::Op(self.make(u, Op::Callback(*f), vec![]), u);
                }
            }
        }
        if let Some(n) = natives::inside(self.m, m) {
            let args: Vec<Opd> = args.into_iter().zip(m.takes()).map(|(v, t)| self.to(v, t)).collect();
            let t = m.sig().ret;
            if t.is_void() {
                return self.act(Op::Extra(n, m), args);
            }
            let o = self.make(t, Op::Extra(n, m), args);
            return self.push(o, t);
        }
        if self.intrinsic(m, &args) {
            return;
        }
        if m.0.owner.is_delegate() && m.name() == "Invoke" {
            return self.finish_call(m, args, false, true);
        }
        if (m.0.def.is_static() || m.name() == ".ctor") && self.m.0.owner != m.0.owner && exact_start(m.0.owner) {
            self.start(m.0.owner);
        }
        // A call through an object that is not there fails, whatever the method does.
        if virt && !by_class && sig.this && !matches!(args[0], Val::At(..) | Val::Boxed(..)) {
            let v = args[0].clone();
            let t = m.0.owner;
            let o = self.to(v, t);
            args[0] = Val::Op(self.there(o, t), t);
        }
        self.finish_call(m, args, by_class, false)
    }

    /// Passes the arguments, and puts the result on the stack.
    fn finish_call(&mut self, m: Meth, vals: Vec<Val>, by_class: bool, invoke: bool) {
        let takes = m.takes();
        let can = if by_class || invoke { 0 } else if self.sketch && natives::of(m).is_none() { addresses(m) } else { lendable(m) };
        let mut lent = 0u64;
        let mut args: Vec<Arg> = vec![];
        let mut out: Vec<V> = vec![];
        for (i, (v, t)) in vals.into_iter().zip(&takes).enumerate() {
            if let (Val::At(Place { base: Base::Var(x), path }, _), true) = (&v, can >> i.min(63) & 1 != 0) {
                let x = *x;
                // A number under the name of another type cannot be lent: Blood has two types for them.
                let has = path.last().map_or(self.vars[x as usize].ty, |s| s.ty());
                let same = match t.0.k {
                    Kind::ByRef(w) => w.number() == has.number(),
                    _ => true,
                };
                if same && !self.vars[x as usize].framed && !out.contains(&x) {
                    if let VKind::Lent(p) = self.vars[x as usize].kind {
                        self.on.push((p, m, i as u32));
                    }
                    out.push(x);
                    lent |= 1 << i;
                    args.push(Arg::Lend(x, path.clone()));
                    continue;
                }
            }
            let o = self.to(v, *t);
            args.push(Arg::Val(o));
        }
        // An argument that is read from a variable which is lent to the same call has the value from before.
        for a in &mut args {
            if let Arg::Val(Opd::Var(v)) = a {
                if out.contains(v) {
                    let ty = self.vars[*v as usize].ty;
                    let o = self.make(ty, Op::Copy, vec![Opd::Var(*v)]);
                    *a = Arg::Val(o);
                }
            }
        }
        out.iter().for_each(|v| self.save(*v));
        let ret = m.sig().ret;
        let dst = (!ret.is_void()).then(|| self.temp(ret));
        self.stm(dst, if invoke { Op::Invoke(m) } else { Op::Call(Call { m, lent, by_class }) }, args);
        if let Some(d) = dst {
            self.result(Opd::Var(d), ret);
        }
    }
    fn result(&mut self, o: Opd, t: Ty) {
        match t.0.k {
            Kind::ByRef(r) => self.stack.push(Val::At(Place { base: Base::Loc(o, r), path: vec![] }, r)),
            _ => self.push(o, t),
        }
    }

    /// Get, Set and Address of arrays with several dimensions.
    fn call_array(&mut self, t: Ty, name: &str, sig: &Sig) {
        let Kind::Multi(e, rank) = t.0.k else { return self.missing("a method of an array") };
        let x = (name == "Set").then(|| self.pop());
        let mut v: Vec<Opd> = (0..rank)
            .map(|_| {
                let i = self.pop();
                self.number(i, Prim::I4)
            })
            .collect();
        let a = self.pop();
        let a = self.to(a, t);
        v.push(a.clone());
        v.reverse();
        let mut x = x;
        if e.is_ref() {
            // .NET looks at that before the indexes.
            if let Some(y) = x.take() {
                let y = self.to(y, e);
                if y != Opd::Null {
                    self.act(Op::Holds, vec![a.clone(), y.clone()]);
                }
                x = Some(Val::Op(y, e));
            } else if name == "Address" && !self.readonly {
                self.act(Op::Exactly(e), vec![a.clone()]);
            }
        }
        let o = self.make(Ty::byref(e), Op::MultiAddr(t), v);
        let p = Place { base: Base::Loc(o, e), path: vec![] };
        match (name, x) {
            ("Set", Some(x)) => self.store(p, e, x, false),
            ("Get", _) => {
                let v = self.load(p, e, false);
                self.stack.push(v);
            }
            ("Address", _) => self.stack.push(Val::At(p, e)),
            _ => panic!("{}: {name} of an array {sig}", self.m),
        }
    }

    /// `new`.
    fn create(&mut self, c: Called) {
        let m = match c {
            Called::Method(m) => m,
            Called::Array(t, _, sig) => {
                let mut v: Vec<Opd> = sig
                    .params
                    .iter()
                    .map(|_| {
                        let n = self.pop();
                        self.number(n, Prim::I4)
                    })
                    .collect();
                v.reverse();
                let o = self.make(t, Op::NewMulti(t), v);
                return self.push(o, t);
            }
        };
        let t = m.0.owner;
        let takes = &m.sig().params;
        let vals = self.stack.split_off(self.stack.len() - takes.len());
        if t.is_delegate() {
            let Val::Func(f, virt) = vals[1] else { return self.missing("a delegate for an unknown method") };
            // Who calls a delegate does not know what it stands for. So the class has to be there before, as for a call.
            if f.0.def.is_static() && self.m.0.owner != f.0.owner && exact_start(f.0.owner) {
                self.start(f.0.owner);
            }
            let o = self.to(vals[0].clone(), Ty::object());
            // Nobody overrides a method of a struct.
            let o = self.make(t, Op::Delegate(t, f, virt && !f.0.owner.is_value()), vec![o]);
            return self.push(o, t);
        }
        if t == Ty::string() {
            // The methods named Ctor make the strings.
            let want = m.sig();
            let d = t.tdef().unwrap().methods.iter().find(|x| x.name == "Ctor" && x.sig().params == want.params).unwrap_or_else(|| panic!("no {m}"));
            let mut args = vals;
            if d.sig().this {
                args.insert(0, Val::Op(Opd::Null, t));
            }
            return self.finish_call(Meth::new(d, t, &[]), args, false, false);
        }
        if t.is_value() {
            let Val::Op(z, _) = zero(t) else { unreachable!() };
            let Opd::Var(s) = self.make(t, Op::Copy, vec![z]) else { unreachable!() };
            let mut args = vals;
            args.insert(0, Val::At(Place { base: Base::Var(s), path: vec![] }, t));
            if self.intrinsic(m, &args) {
                return self.push(Opd::Var(s), t);
            }
            // The place for the value is known to nobody else, so the constructor writes right into it.
            let framed = !(self.sketch && natives::of(m).is_none()) && lendable(m) & 1 == 0;
            if framed {
                let x = self.in_frame(s);
                args[0] = Val::At(Place { base: Base::Var(x), path: vec![] }, t);
                self.finish_call(m, args, false, false);
                let v = self.load(Place { base: Base::Var(x), path: vec![] }, t, false);
                self.stack.push(v);
            } else {
                self.finish_call(m, args, false, false);
                self.push(Opd::Var(s), t);
            }
            return;
        }
        let args: Vec<Opd> = vals.into_iter().zip(takes).map(|(v, t)| self.to(v, *t)).collect();
        let o = self.make(t, Op::New(m), args);
        self.push(o, t);
    }

    fn construct(&mut self, t: Ty) {
        let Some(d) = t.tdef().filter(|d| !d.is_abstract()).and_then(|d| d.methods.iter().find(|m| m.name == ".ctor" && m.sig().params.is_empty())) else {
            // As in .NET, that is a mistake of who asks for it, when the program gets there.
            self.missing("a type without a constructor that takes no arguments");
            return self.push(Opd::Null, t);
        };
        let o = self.make(t, Op::New(Meth::new(d, t, &[])), vec![]);
        self.push(o, t);
    }

    // ------------------------------------------------------------ what the translator does itself

    fn at(o: Opd, t: Ty) -> Val {
        Val::At(Place { base: Base::Loc(o, t), path: vec![] }, t)
    }

    /// Methods that .NET's compiler for machine code knows, too. True if this was one.
    fn intrinsic(&mut self, m: Meth, a: &[Val]) -> bool {
        let Some(d) = m.0.owner.tdef() else { return false };
        let (name, targs) = (m.0.def.name, m.0.args);
        if texts::asks(d) {
            let key = match (name, a) {
                ("GetResourceString", [Val::Op(Opd::Text(t), _), ..]) => String::from_utf16_lossy(natives::text_of(*t)),
                _ => name.strip_prefix("get_").unwrap_or("").to_string(),
            };
            if let Some(t) = texts::of(d.module, &key) {
                let t = natives::text(&t.encode_utf16().collect::<Vec<_>>());
                self.push(Opd::Text(t), Ty::string());
                return true;
            }
            if name == "UsingResourceKeys" {
                self.push(truth(false), Ty::prim(Prim::Bool));
                return true;
            }
        }
        // The same for classes with the name of such a file, which ask a `ResourceManager`. There is only the file for all languages.
        let me = self.m.0.def.owner();
        if texts::named(me) {
            if name == "get_ResourceManager" && std::ptr::eq(d, me) {
                self.push(Opd::Null, m.sig().ret);
                return true;
            }
            if let ("ResourceManager", "GetString", Some(Val::Op(Opd::Text(t), _))) = (d.name, name, a.get(1)) {
                let key = String::from_utf16_lossy(natives::text_of(*t));
                if let Some(t) = texts::in_class(me, &key) {
                    let t = natives::text(&t.encode_utf16().collect::<Vec<_>>());
                    self.push(Opd::Text(t), Ty::string());
                    return true;
                }
            }
        }
        if d.module.m.name != "System.Private.CoreLib" {
            return false;
        }
        let mut outer = d;
        while let Some(o) = outer.outer {
            outer = o;
        }
        // Special instructions of the processor. `Vector128<T>.IsSupported` only asks which type it is, though.
        if name == "get_IsSupported" && (outer.ns.starts_with("System.Runtime.Intrinsics.") || d.name == "MetadataUpdater") || name == "get_IsHardwareAccelerated" {
            self.push(truth(false), Ty::prim(Prim::Bool));
            return true;
        }
        let class = d.name;
        match (d.ns, class) {
            ("System.Runtime.CompilerServices", "Unsafe") => return self.unsafe_(name, targs, a),
            ("System.Runtime.CompilerServices", "RuntimeHelpers") => match name {
                "IsReferenceOrContainsReferences" => {
                    let r = targs[0].is_ref() || !layout::refs(targs[0]).is_empty();
                    self.push(truth(r), Ty::prim(Prim::Bool));
                }
                "IsBitwiseEquatable" => {
                    let r = targs[0].number().is_some_and(|p| !matches!(p, Prim::R4 | Prim::R8));
                    self.push(truth(r), Ty::prim(Prim::Bool));
                }
                "IsKnownConstant" => self.push(truth(false), Ty::prim(Prim::Bool)),
                "RunClassConstructor" => {
                    let [Val::Type(t)] = a else { return false };
                    if t.tdef().is_some_and(|d| d.methods.iter().any(|m| m.name == ".cctor")) {
                        self.act(Op::Start(*t), vec![]);
                    }
                }
                "InitializeArray" => {
                    let (Val::Data(f), v) = (&a[1], a[0].clone()) else { return false };
                    let o = self.to(v, Ty::array_class());
                    self.act(Op::Fill(f), vec![o]);
                }
                "CreateSpan" => {
                    let Val::Data(f) = &a[0] else { return false };
                    let t = targs[0];
                    let s = m.sig().ret;
                    let o = self.make(Ty::byref(t), Op::Data(f), vec![]);
                    let n = natives::data_size(f) / layout::element(t);
                    self.span(s, o, num(n as i64));
                }
                _ => return false,
            },
            ("System", "Type") => match (name, a) {
                ("GetTypeFromHandle", [Val::Type(t)]) => self.stack.push(Val::TypeObj(*t)),
                ("op_Equality" | "op_Inequality", [Val::TypeObj(_), Val::TypeObj(_)]) => {
                    let o = self.compare(if name == "op_Equality" { Cmp::Eq } else { Cmp::Ne }, false, a[0].clone(), a[1].clone());
                    self.push(o, Ty::prim(Prim::Bool));
                }
                ("get_IsValueType", [Val::TypeObj(t)]) => self.push(truth(t.is_value()), Ty::prim(Prim::Bool)),
                ("get_IsEnum", [Val::TypeObj(t)]) => self.push(truth(t.underlying().is_some()), Ty::prim(Prim::Bool)),
                ("get_TypeHandle", [Val::TypeObj(t)]) => self.stack.push(Val::Type(*t)),
                ("IsAssignableFrom" | "IsAssignableTo", [Val::TypeObj(x), Val::TypeObj(y)]) => {
                    let (to, from) = if name == "IsAssignableFrom" { (*x, *y) } else { (*y, *x) };
                    if to.0.any || from.0.any {
                        self.apart = true;
                    }
                    if !matches!(to.0.k, Kind::Def(..)) || !matches!(from.0.k, Kind::Def(..)) {
                        return false;
                    }
                    self.push(truth(from.fits(to)), Ty::prim(Prim::Bool));
                }
                _ => return false,
            },
            // Which assembly the code is in, only the translator knows. Nobody in another one calls a private method.
            ("System.Reflection", "Assembly") if name == "GetExecutingAssembly" || name == "GetCallingAssembly" && self.m.0.def.private() => {
                let t = m.sig().ret;
                let o = self.make(t, Op::Assembly(&self.m.0.def.module.m.name), vec![]);
                self.push(o, t);
            }
            // The library makes an object of a generic class for other arguments than those that it names.
            ("System", "RuntimeTypeHandle") if name == "CreateInstanceForAnotherGenericParameter" => {
                let mut l = vec![];
                for v in a {
                    let Val::TypeObj(t) = v else { return false };
                    l.push(*t);
                }
                if l.iter().any(|t| t.0.any) {
                    self.apart = true;
                }
                let Kind::Def(d, _) = l[0].0.k else { return false };
                self.construct(Ty::def(d, &l[1..]));
            }
            ("System", "Object") if name == "GetType" => {
                let v = a[0].clone();
                if let Val::Boxed(_, t) = &v {
                    if t.nullable_of().is_none() {
                        self.stack.push(Val::TypeObj(*t));
                        return true;
                    }
                }
                let o = self.to(v, Ty::object());
                let o = self.make(Ty::runtime_type(), Op::ClassOf, vec![o]);
                self.push(o, Ty::runtime_type());
            }
            ("System", "Array") if name == "get_Length" => {
                let o = self.to(a[0].clone(), Ty::object());
                let o = self.make(i4(), Op::Len, vec![o]);
                self.push(o, i4());
            }
            ("System", "IntPtr" | "UIntPtr") if name == "get_Size" => self.push(num(8), i4()),
            ("System", "GC") if name == "KeepAlive" => {
                let o = self.to(a[0].clone(), Ty::object());
                self.act(Op::Keep, vec![o]);
            }
            ("System", "Activator") if name == "CreateInstance" && targs.len() == 1 => {
                let t = targs[0];
                if t.0.any && t.is_ref() {
                    self.apart = true;
                    self.push(Opd::Null, t);
                } else if t.is_ref() {
                    self.construct(t);
                } else if let Some(d) = t.tdef().and_then(|d| d.methods.iter().find(|m| m.name == ".ctor" && m.sig().params.is_empty())) {
                    // C# lets a struct have one, too.
                    self.create(Called::Method(Meth::new(d, t, &[])));
                } else {
                    self.stack.push(zero(t));
                }
            }
            ("System.Runtime.InteropServices", "MemoryMarshal") if name == "GetArrayDataReference" && targs.len() == 1 => {
                let o = self.to(a[0].clone(), Ty::array(targs[0]));
                let o = self.make(Ty::byref(targs[0]), Op::First(targs[0]), vec![o]);
                self.stack.push(Self::at(o, targs[0]));
            }
            // Finalizers do not run, and the library learns from one when it is time to drop arrays that it keeps. As if that was arranged already.
            ("System.Threading", "Interlocked") if name == "Exchange" && matches!(&a[0], Val::At(p, _) if p.path.last().is_some_and(|s| s.1.name == "_trimCallbackCreated")) => self.push(num(1), i4()),
            ("System.Threading", "Volatile") => match name {
                "Read" => {
                    let want = m.sig().ret;
                    let (p, t) = self.deref(a[0].clone(), Some(want));
                    let v = self.load(p, t, true);
                    self.stack.push(v);
                }
                "Write" => {
                    let want = m.sig().params[1];
                    let (p, t) = self.deref(a[0].clone(), Some(want));
                    self.store(p, t, a[1].clone(), true);
                }
                _ => return false,
            },
            ("System.Collections.Generic", "ComparerHelpers") => {
                let Some(Val::TypeObj(t)) = a.first() else { return false };
                if t.0.any {
                    self.apart = true;
                    return false;
                }
                let c = match name {
                    "CreateDefaultEqualityComparer" => equality(*t),
                    "CreateDefaultComparer" => ordering(*t),
                    _ => return false,
                };
                self.construct(c);
            }
            _ => match natives::constant(m) {
                Some(o) => self.push(o, m.sig().ret),
                None => return false,
            },
        }
        true
    }
    fn span(&mut self, s: Ty, at: Opd, n: Opd) {
        let d = s.tdef().unwrap();
        let Opd::Var(v) = self.make(s, Op::Copy, vec![Opd::Zero(s)]) else { unreachable!() };
        for (f, o) in [("_reference", at), ("_length", n)] {
            self.act(Op::Store(Place { base: Base::Var(v), path: vec![Step(s, d.field(f))] }, false), vec![o]);
        }
        self.push(Opd::Var(v), s);
    }

    /// System.Runtime.CompilerServices.Unsafe: other ways to look at the same memory.
    fn unsafe_(&mut self, name: &str, t: &[Ty], a: &[Val]) -> bool {
        let bool_ = Ty::prim(Prim::Bool);
        let byte = Ty::prim(Prim::U1);
        match (name, a.len()) {
            ("As", 1) if t.len() == 1 => {
                let o = self.to(a[0].clone(), Ty::object());
                self.push(o, t[0]);
            }
            ("As", 1) => {
                let (p, u) = self.deref(a[0].clone(), None);
                if plain(u) == plain(t[1]) || u.is_ref() && t[1].is_ref() {
                    self.stack.push(Val::At(p, t[1]));
                } else {
                    let o = self.addr(p, u);
                    self.stack.push(Self::at(o, t[1]));
                }
            }
            ("AsRef", 1) => {
                let v = a[0].clone();
                if let Val::At(p, u) = v {
                    self.stack.push(Val::At(p, u));
                } else {
                    let o = self.to(v, Ty::byref(t[0]));
                    self.stack.push(Self::at(o, t[0]));
                }
            }
            ("AsPointer", 1) => {
                let o = self.number(a[0].clone(), Prim::U);
                self.push(o, Ty::ptr(Ty::prim(Prim::Void)));
            }
            ("SizeOf", 0) => self.push(num(layout::element(t[0]) as i64), i4()),
            ("NullRef", 0) => {
                let o = self.make(Ty::byref(t[0]), Op::LocOf, vec![Opd::Num(Prim::U, 0)]);
                self.stack.push(Self::at(o, t[0]));
            }
            ("IsNullRef", 1) => {
                let o = self.number(a[0].clone(), Prim::U);
                let o = self.make(bool_, Op::Cmp(Cmp::Eq, Prim::U), vec![o, Opd::Num(Prim::U, 0)]);
                self.push(o, bool_);
            }
            ("AreSame", 2) => {
                let o = self.compare(Cmp::Eq, false, a[0].clone(), a[1].clone());
                self.push(o, bool_);
            }
            ("IsAddressLessThan" | "IsAddressGreaterThan", 2) => {
                let (x, y) = (self.number(a[0].clone(), Prim::U), self.number(a[1].clone(), Prim::U));
                let o = self.make(bool_, Op::Cmp(if name == "IsAddressLessThan" { Cmp::Lt } else { Cmp::Gt }, Prim::U), vec![x, y]);
                self.push(o, bool_);
            }
            ("Add" | "Subtract" | "AddByteOffset" | "SubtractByteOffset", 2) => {
                let bytes = name.ends_with("ByteOffset");
                let back = name.starts_with("Sub");
                let mut n = self.number(a[1].clone(), Prim::I);
                if !bytes {
                    let size = layout::element(t[0]) as u64;
                    let v = self.binary(Bin::Mul, false, false, Val::Op(n, Ty::prim(Prim::I)), Val::Op(Opd::Num(Prim::I, size), Ty::prim(Prim::I)));
                    n = self.number(v, Prim::I);
                }
                if let Val::At(p, u) = a[0].clone() {
                    let o = self.addr(p, u);
                    if back {
                        let v = self.binary(Bin::Sub, false, false, Val::Op(Opd::Num(Prim::I, 0), Ty::prim(Prim::I)), Val::Op(n, Ty::prim(Prim::I)));
                        n = self.number(v, Prim::I);
                    }
                    let o = self.make(Ty::byref(t[0]), Op::Shift, vec![o, n]);
                    self.stack.push(Self::at(o, t[0]));
                } else {
                    let v = self.binary(if back { Bin::Sub } else { Bin::Add }, false, false, a[0].clone(), Val::Op(n, Ty::prim(Prim::I)));
                    self.stack.push(v);
                }
            }
            ("ByteOffset", 2) => {
                let (x, y) = (self.to(a[1].clone(), Ty::byref(t[0])), self.to(a[0].clone(), Ty::byref(t[0])));
                let o = self.make(Ty::prim(Prim::I), Op::Between, vec![x, y]);
                self.push(o, Ty::prim(Prim::I));
            }
            ("ReadUnaligned" | "Read", 1) => {
                let (p, u) = self.anywhere(a[0].clone(), t[0]);
                let v = self.load(p, u, false);
                self.stack.push(v);
            }
            ("WriteUnaligned" | "Write", 2) => {
                let (p, u) = self.anywhere(a[0].clone(), t[0]);
                self.store(p, u, a[1].clone(), false);
            }
            ("BitCast", 1) => {
                let o = self.to(a[0].clone(), t[0]);
                let (p, q) = (t[0].number(), t[1].number());
                match (p, q) {
                    (Some(p), Some(q)) if p.size() == q.size() => {
                        let o = self.make(t[1], Op::Bits(p, q), vec![o]);
                        self.push(o, t[1]);
                    }
                    _ => return false,
                }
            }
            ("SkipInit", 1) => {}
            ("Unbox", 1) => {
                let o = self.to(a[0].clone(), Ty::object());
                let o = self.make(Ty::byref(t[0]), Op::Unbox(t[0]), vec![o]);
                self.stack.push(Self::at(o, t[0]));
            }
            ("CopyBlockUnaligned" | "CopyBlock", 3) => {
                let n = self.number(a[2].clone(), Prim::U4);
                let (x, y) = (self.number(a[0].clone(), Prim::U), self.number(a[1].clone(), Prim::U));
                self.act(Op::CopyBytes, vec![x, y, n]);
            }
            ("InitBlockUnaligned" | "InitBlock", 3) => {
                let n = self.number(a[2].clone(), Prim::U4);
                let (x, y) = (self.number(a[0].clone(), Prim::U), self.number(a[1].clone(), Prim::U1));
                self.act(Op::FillBytes, vec![x, y, n]);
            }
            _ => {
                let _ = byte;
                return false;
            }
        }
        true
    }
    /// A place that need not lie at a multiple of its size.
    fn anywhere(&mut self, v: Val, t: Ty) -> (Place, Ty) {
        let known = matches!(&v, Val::At(p, u) if plain(*u) == plain(t) && !matches!(p.base, Base::Loc(..) | Base::Ptr(..)));
        if known || layout::element(t) == 1 {
            return self.deref(v, Some(t));
        }
        let o = self.number(v, Prim::U);
        (Place { base: Base::Odd(o, t), path: vec![] }, t)
    }
}

/// The class of `EqualityComparer<T>.Default`, as .NET chooses it.
pub fn equality(t: Ty) -> Ty {
    let g = |n: &str, a: &[Ty]| Ty::def(core().find("System.Collections.Generic", n).unwrap(), a);
    let has = |t: Ty| t.fits(Ty::def(core().find("System", "IEquatable`1").unwrap(), &[t]));
    if t == Ty::prim(Prim::U1) {
        g("ByteEqualityComparer", &[])
    } else if t == Ty::string() || has(t) {
        g("GenericEqualityComparer`1", &[t])
    } else if let Some(u) = t.nullable_of().filter(|u| has(*u)) {
        g("NullableEqualityComparer`1", &[u])
    } else if t.underlying().is_some() {
        g("EnumEqualityComparer`1", &[t])
    } else {
        g("ObjectEqualityComparer`1", &[t])
    }
}
/// The same for `Comparer<T>.Default`.
pub fn ordering(t: Ty) -> Ty {
    let g = |n: &str, a: &[Ty]| Ty::def(core().find("System.Collections.Generic", n).unwrap(), a);
    let has = |t: Ty| t.fits(Ty::def(core().find("System", "IComparable`1").unwrap(), &[t]));
    if has(t) {
        g("GenericComparer`1", &[t])
    } else if let Some(u) = t.nullable_of().filter(|u| has(*u)) {
        g("NullableComparer`1", &[u])
    } else if t.underlying().is_some() {
        g("EnumComparer`1", &[t])
    } else {
        g("ObjectComparer`1", &[t])
    }
}
