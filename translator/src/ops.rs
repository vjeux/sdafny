//! One statement in Blood.

use crate::emit::{letter, number, paren, Emit, Later};
use crate::il::{Bin, Cmp};
use crate::ir::*;
use crate::layout::{self, HEAD};
use crate::emit::BOX;
use crate::live;
use crate::natives::{self, FAILS, TH, VM};
use crate::program::*;
use crate::reach::*;
use crate::types::*;

/// The byte where the elements of an array begin. In front of them, behind the head, stands how many there are, and an empty word, so that numbers with 64 bits
/// begin at multiples of 8.
pub const DATA: u32 = 16;

impl Emit<'_> {
    pub fn statement(&mut self, s: &Stm) {
        // What was put off can stand in this statement if it is all that comes last, in the same order. Everything else is written first.
        let (reads, dst, changes) = live::touches(s);
        let order: Vec<V> = reads.clone();
        let used: Vec<usize> = order.iter().filter_map(|v| self.later.iter().position(|l| l.v == *v)).collect();
        let n = self.later.len();
        let fits = !used.is_empty() && used.windows(2).all(|w| w[0] + 1 == w[1]) && *used.last().unwrap() + 1 == n;
        // A variable that stands in front of an expression which changes it has to be read first.
        let clash = fits && order.iter().enumerate().any(|(i, v)| self.later.iter().any(|l| l.lends.contains(v) && order[i + 1..].contains(&l.v)));
        let split = matches!(s.op, Op::Store(..) | Op::Fill(_)) || clash || used.len() > 1 && self.later.iter().map(|l| l.text.len()).sum::<usize>() > 100;
        // What an expression changes that becomes a part of this one, this one changes as well.
        let within: Vec<V> = if !fits || split && used.len() > 1 || clash {
            self.flush();
            vec![]
        } else {
            used.iter().flat_map(|i| self.later[*i].lends.iter().copied()).collect()
        };
        let single = dst.is_some_and(|d| self.uses[d as usize] == (1, 1) && matches!(self.u.vars[d as usize].kind, VKind::Temp) && !self.roots.of.contains_key(&d) && !self.top.contains(&d))
            // What it changes has to be in the frame right behind it, not behind the statement that takes its result.
            && !changes.iter().any(|v| self.roots.of.contains_key(v));
        // Nobody reads it, and nothing else happens.
        if dst.is_some_and(|d| self.uses[d as usize] == (1, 0) && matches!(self.u.vars[d as usize].kind, VKind::Temp | VKind::Local(_)) && !self.roots.of.contains_key(&d)) && !matches!(s.op, Op::Call(_) | Op::New(_) | Op::Invoke(_)) && self.p.own_fx(s) & !VM == 0 {
            return;
        }
        // Arguments are taken from the end of what was put off, so the text is made in reverse.
        let mut args: Vec<Arg> = s.args.clone();
        let text = self.expression(s, &mut args);
        let Some(text) = text else { return };
        let after = std::mem::take(&mut self.after);
        let single = single && after.is_empty();
        // If the call fails, the variable has to have what was written to the other one, too: a handler can read it, here or where it was lent from.
        let seen = self.watched > 0 || self.u.vars.iter().any(|v| matches!(v.kind, VKind::Lent(_)));
        let text = if !after.is_empty() && seen && (self.p.own_fx(s) | self.p.call_fx(s)) & FAILS != 0 {
            let n = self.next();
            format!("try {{ {text} }} catch {{ f{n} => {{ {}; fail f{n} }} }}", after.join("; "))
        } else {
            text
        };
        match dst {
            Some(d) if single && text.len() < 140 && self.next_uses(d) => {
                self.later.push(Later { v: d, text, lends: changes.iter().copied().chain(within).collect() });
            }
            Some(d) => {
                self.flush();
                self.give(d, &text);
            }
            None => {
                self.flush();
                self.line(&text);
            }
        }
        if after.is_empty() && dst.is_some() && self.later.last().is_some_and(|l| Some(l.v) == dst) {
            return;
        }
        after.iter().for_each(|l| self.line(l));
        for v in changes {
            self.root(v);
        }
    }
    /// Whether the value is used in the same block, before a jump.
    fn next_uses(&self, d: V) -> bool {
        self.u.blocks.iter().any(|b| {
            let w = b.stms.iter().position(|s| s.dst == Some(d));
            w.is_some_and(|w| b.stms[w + 1..].iter().any(|s| live::touches(s).0.contains(&d)) || matches!(b.end, End::If(..) | End::Ret(_) | End::Throw(_)) && live::end_reads(&b.end).contains(&d))
        })
    }

    /// Texts for all operands. They come from the end of the list, because the last one was put off last.
    fn texts(&mut self, args: &[Arg], want: &[Option<Ty>]) -> Vec<String> {
        self.texts_of(args, want, 0, false)
    }
    /// The same for a call that changes the variables which `lent` says.
    fn texts_of(&mut self, args: &[Arg], want: &[Option<Ty>], lent: u64, native: bool) -> Vec<String> {
        let mut before: Vec<String> = vec![];
        let mut v: Vec<String> = args
            .iter()
            .enumerate()
            .rev()
            .map(|(i, a)| match a {
                Arg::Val(o) if native && lent >> i & 1 != 0 => {
                    // The runtime wants a variable, and there is only an address: it gets one, and what it writes goes back.
                    let Some(Kind::ByRef(t)) = want.get(i).copied().flatten().map(|t| t.0.k) else { panic!("something lent that has no address") };
                    let (n, k) = (format!("l{}", self.next()), self.next());
                    let a = self.opd(o, None);
                    before.push(format!("let a{k}: Loc = {a}"));
                    let p = Place { base: Base::Loc(Opd::Null, t), path: vec![] };
                    let _ = p;
                    let (get, set) = match letter(t) {
                        Some('L') => (format!("{} {{ r: vm.getLat(a{k}, 0) }}", self.ty(t)), format!("vm.putLat(a{k}, 0, {n}.r)")),
                        Some(l) => (format!("vm.get{l}at(a{k}, 0)"), format!("vm.put{l}at(a{k}, 0, {n})")),
                        None => (format!("{}.at(vm, a{k}, 0)", self.ty(t)), format!("{}.at_set(vm, a{k}, 0, {n})", self.ty(t))),
                    };
                    before.push(format!("let {n}: {} = {get}", self.ty(t)));
                    self.after.push(set);
                    format!("mut {n}")
                }
                Arg::Val(o) => self.opd(o, want.get(i).copied().flatten()),
                Arg::Lend(x, path) => {
                    let place = format!("{}{}", self.names[*x as usize], self.steps(path));
                    let mutable = lent >> i & 1 != 0;
                    let has = path.last().map_or(self.u.vars[*x as usize].ty, |s| Self::held(*s));
                    // Shared code has another type for it: it gets a variable of that one.
                    let wants = want.get(i).copied().flatten().and_then(|t| match t.0.k {
                        Kind::ByRef(t) if t.is_ref() && has.is_ref() && self.ty(t) != self.ty(has) => Some(self.ty(t)),
                        _ => None,
                    });
                    match wants {
                        Some(w) if mutable => {
                            let n = format!("l{}", self.next());
                            before.push(format!("let {n}: {w} = {w} {{ r: {place}.r }}"));
                            self.after.push(format!("{place} = {} {{ r: {n}.r }}", self.ty(has)));
                            format!("mut {n}")
                        }
                        Some(w) => format!("{w} {{ r: {place}.r }}"),
                        None => format!("{}{place}", if mutable { "mut " } else { "" }),
                    }
                }
            })
            .collect();
        v.reverse();
        // What is lent to be changed cannot stand among the other arguments, too: they get what it was before.
        for (i, a) in args.iter().enumerate() {
            let Arg::Lend(x, _) = a else { continue };
            if lent >> i & 1 == 0 {
                continue;
            }
            let name = self.names[*x as usize].clone();
            for j in 0..args.len() {
                let same = v[j].strip_prefix(name.as_str()).is_some_and(|r| r.is_empty() || r.starts_with('.'));
                if same && i != j {
                    let n = format!("l{}", self.next());
                    before.push(format!("let {n} = {}", v[j]));
                    v[j] = n;
                }
            }
        }
        if !before.is_empty() {
            self.flush();
            before.iter().for_each(|l| self.line(l));
        }
        v
    }
    fn steps(&self, path: &[Step]) -> String {
        path.iter().map(|s| format!(".{}", self.field_name(*s))).collect()
    }
    /// The type of a struct's field in Blood, where classes among the arguments make no difference.
    fn held(s: Step) -> Ty {
        Step(s.0.plain(), s.1).ty()
    }
    fn field_name(&self, s: Step) -> String {
        let at = layout::offset(s.0, s.1);
        let f = crate::emit::fields(s.0).into_iter().find(|f| f.at == at && f.ty == s.ty()).unwrap_or_else(|| panic!("{} has no field {}", s.0, s.1.name));
        if f.times > 1 { format!("{}[0]", f.name) } else { f.name }
    }
    fn ty(&self, t: Ty) -> String {
        self.p.names.ty(t)
    }

    // ------------------------------------------------------------ places

    pub fn get_text(&self, t: Ty, base: &str, off: u32, volatile: bool) -> String {
        get_text(self.p, t, base, off, volatile)
    }
    pub fn put_text(&self, t: Ty, base: &str, off: u32, v: &str, volatile: bool) -> String {
        put_text(self.p, t, base, off, v, volatile)
    }
    /// Bytes from the beginning of a place to the end of its path.
    fn off(path: &[Step]) -> u32 {
        path.iter().map(|s| layout::offset(s.0, s.1)).sum()
    }
    /// The word that a place begins at, and how many bytes behind that. Only for places that have one: not for addresses.
    fn word(&mut self, p: &Place) -> (String, u32) {
        match &p.base {
            Base::Var(v) => (format!("sf + {}", self.boxes[v] + BOX), Self::off(&p.path)),
            Base::Obj(o) => {
                let r = self.r(o);
                (r, Self::off(&p.path))
            }
            Base::Static => {
                let s = p.path[0];
                let t = &self.p.statics;
                let at = if s.0 .0.any {
                    // All types with this shape have the field at the same place.
                    t.iter().find(|(x, _)| x.shape() == s.0.shape() && x.tdef() == s.0.tdef()).map(|x| x.1.fields[s.1]).unwrap_or(0)
                } else {
                    t[&s.0].fields[s.1]
                };
                let rest = Self::off(&p.path[1..]);
                if crate::program::own(s.1) {
                    let begin = if s.0 .0.any { self.row(Look::Own(s.0)) } else { t[&s.0].own.to_string() };
                    return (format!("th.own + {begin}"), at + rest);
                }
                (self.statics(s.0), at + rest)
            }
            Base::Loc(..) | Base::Ptr(..) | Base::Odd(..) => unreachable!(),
        }
    }
    fn place_ty(&self, p: &Place) -> Ty {
        match (p.path.last(), &p.base) {
            (Some(s), _) => s.ty(),
            (None, Base::Var(v)) => self.u.vars[*v as usize].ty,
            (None, Base::Loc(_, t) | Base::Ptr(_, t) | Base::Odd(_, t)) => *t,
            _ => panic!("a place without a type"),
        }
    }
    /// A number as a pointer. The code can have it as one with a sign, or as a shorter one.
    fn pointer(&mut self, o: &Opd) -> String {
        let p = match o {
            Opd::Var(v) => self.u.vars[*v as usize].ty.number(),
            Opd::Num(p, _) => Some(*p),
            _ => None,
        };
        let a = self.opd(o, None);
        match p.map(|p| p.blood()) {
            None | Some("u64") => a,
            Some("i64" | "u8" | "u16" | "u32") => format!("{}.to_u64()", paren(&a)),
            _ => format!("{}.to_i64().to_u64()", paren(&a)),
        }
    }
    /// The function for a place that an address leads to, and the address: a managed one, or a number.
    fn through(&mut self, p: &Place, t: Ty, volatile: bool) -> Option<(String, String)> {
        if !matches!(p.base, Base::Loc(..) | Base::Ptr(..) | Base::Odd(..)) {
            return None;
        }
        let off = Self::off(&p.path);
        let v = if volatile { "v" } else { "" };
        let l = letter(t);
        Some(match &p.base {
            Base::Loc(o, _) => {
                let a = self.opd(o, None);
                (l.map_or("at".into(), |l| format!("{l}at{v}")), format!("{a}, {off}"))
            }
            Base::Ptr(o, _) | Base::Odd(o, _) => {
                let a = self.pointer(o);
                let a = if off > 0 { format!("{} + {off}", paren(&a)) } else { a };
                match l {
                    Some(l) if l != 'L' && l != 'A' && !volatile => (format!("{l}odd"), a),
                    l => (l.map_or("at".into(), |l| format!("{l}at{v}")), format!("placeOf({a})?, 0")),
                }
            }
            _ => unreachable!(),
        })
    }
    fn load_text(&mut self, p: &Place, volatile: bool) -> String {
        let t = self.place_ty(p);
        if let Base::Var(v) = p.base {
            if !self.u.vars[v as usize].framed {
                let e = format!("{}{}", self.names[v as usize], self.steps(&p.path));
                return self.as_type(e, p.path.last().map_or(t, |s| Self::held(*s)), Some(t));
            }
        }
        if let Some((f, a)) = self.through(p, t, volatile) {
            return match letter(t) {
                Some('L') => format!("{} {{ r: vm.get{f}({a}) }}", self.ty(t)),
                Some(_) => format!("vm.get{f}({a}){}", if f.ends_with("odd") { "?" } else { "" }),
                None => format!("{}.{f}(vm, {a})", self.ty(t)),
            };
        }
        if let (Base::Obj(o), [s], false) = (&p.base, p.path.as_slice(), volatile) {
            let o = self.opd(o, Some(s.0));
            let (c, f, k) = (self.ty(s.0), self.p.names.field(s.1), layout::offset(s.0, s.1));
            // Classes share it whose arguments are references.
            let h = Self::held(*s);
            self.p.names.accessor(format!("@inline(always) @overflow(wrap) pub fn {c}.{f}_(this: {c}, vm: VM) -> {} {{ {} }}", self.ty(h), self.get_text(h, "this.r", k, false)));
            return self.as_type(format!("{}.{f}_(vm)", paren(&o)), h, Some(t));
        }
        let (b, k) = self.word(p);
        self.get_text(t, &b, k, volatile)
    }
    fn store_text(&mut self, p: &Place, v: &str, volatile: bool) -> String {
        let t = self.place_ty(p);
        if let Base::Var(x) = p.base {
            if !self.u.vars[x as usize].framed {
                return format!("{}{} = {v}", self.names[x as usize], self.steps(&p.path));
            }
        }
        if let Some((f, a)) = self.through(p, t, volatile) {
            return match letter(t) {
                Some('L') => format!("vm.put{f}({a}, {}.r)", paren(v)),
                Some(_) => format!("vm.put{f}({a}, {v}){}", if f.ends_with("odd") { "?" } else { "" }),
                None => format!("{}.{f}_set(vm, {a}, {v})", self.ty(t)),
            };
        }
        if let (Base::Obj(o), [s], false) = (&p.base, p.path.as_slice(), volatile) {
            let o = self.opd(o, Some(s.0));
            let (c, f, k) = (self.ty(s.0), self.p.names.field(s.1), layout::offset(s.0, s.1));
            let h = Self::held(*s);
            self.p.names.accessor(format!("@inline(always) @overflow(wrap) pub fn {c}.{f}_set(this: {c}, v: {}, vm: VM) {{ {} }}", self.ty(h), self.put_text(h, "this.r", k, "v", false)));
            return format!("{}.{f}_set({}, vm)", paren(&o), self.as_type(v.to_string(), t, Some(h)));
        }
        let (b, k) = self.word(p);
        self.put_text(t, &b, k, v, volatile)
    }

    // ------------------------------------------------------------ operations

    fn args_end(&self, fx: u32, v: &mut Vec<String>) {
        if fx & VM != 0 {
            v.push("vm".into());
        }
        if fx & TH != 0 {
            v.push("mut th".into());
        }
    }
    fn q(fx: u32) -> &'static str {
        if fx & FAILS != 0 { "?" } else { "" }
    }

    /// The statement as an expression, or as a whole line if it has no value. None if there is nothing to do.
    fn expression(&mut self, s: &Stm, args: &mut [Arg]) -> Option<String> {
        let ret = s.dst.map(|d| self.u.vars[d as usize].ty);
        let val = |a: &Arg| match a {
            Arg::Val(o) => o.clone(),
            Arg::Lend(..) => panic!("something lent to an operation"),
        };
        Some(match &s.op {
            Op::Copy => self.opd(&val(&args[0]), ret),
            Op::Bin(op, k) => {
                let v = self.texts(args, &[]);
                let (a, b) = (paren(&v[0]), paren(&v[1]));
                let real = matches!(k, Prim::R4 | Prim::R8);
                match op {
                    Bin::Div | Bin::Rem if !real => format!("{}_{}({}, {})?", if *op == Bin::Div { "div" } else { "rem" }, k.blood(), v[0], v[1]),
                    Bin::Rem => format!("fmod_{}({}, {})", k.blood(), v[0], v[1]),
                    Bin::And | Bin::Or if *k == Prim::Bool => format!("{}({}, {})", if *op == Bin::And { "band" } else { "bor" }, v[0], v[1]),
                    Bin::Xor if *k == Prim::Bool => format!("{a} != {b}"),
                    _ => {
                        let o = match op {
                            Bin::Add => "+",
                            Bin::Sub => "-",
                            Bin::Mul => "*",
                            Bin::Div => "/",
                            Bin::And => "&",
                            Bin::Or => "|",
                            Bin::Xor => "^",
                            Bin::Shl => "<<",
                            Bin::Shr => ">>",
                            Bin::Rem => unreachable!(),
                        };
                        format!("{a} {o} {b}")
                    }
                }
            }
            Op::Exact(op, k) => {
                let v = self.texts(args, &[]);
                let n = match op {
                    Bin::Add => "add",
                    Bin::Sub => "sub",
                    _ => "mul",
                };
                format!("{n}x_{}({}, {})?", k.blood(), v[0], v[1])
            }
            Op::Neg(_) => format!("-{}", paren(&self.opd(&val(&args[0]), None))),
            Op::Not(_) => format!("~{}", paren(&self.opd(&val(&args[0]), None))),
            Op::Flip => format!("!{}", paren(&self.opd(&val(&args[0]), None))),
            Op::Cmp(c, _) => {
                let v = self.texts(args, &[]);
                format!("{} {} {}", paren(&v[0]), c.text(), paren(&v[1]))
            }
            Op::CmpOr(c, _) => {
                let v = self.texts(args, &[]);
                let back = match c {
                    Cmp::Lt => ">=",
                    Cmp::Le => ">",
                    Cmp::Gt => "<=",
                    Cmp::Ge => "<",
                    c => c.not().text(),
                };
                format!("!({} {back} {})", paren(&v[0]), paren(&v[1]))
            }
            Op::Same(yes) => {
                let b = self.r(&val(&args[1]));
                let a = self.r(&val(&args[0]));
                format!("{a} {} {b}", if *yes { "==" } else { "!=" })
            }
            Op::SameLoc(yes) => {
                let v = self.texts(args, &[]);
                format!("{}.b() {} {}.b()", paren(&v[0]), if *yes { "==" } else { "!=" }, paren(&v[1]))
            }
            Op::Conv(from, to) => {
                let a = self.opd(&val(&args[0]), None);
                self.conv(&a, *from, *to)
            }
            Op::ConvExact(from, to) => {
                let a = self.opd(&val(&args[0]), None);
                if from.blood() == to.blood() { a } else { format!("fit_{}_{}({a})?", from.blood(), to.blood()) }
            }
            Op::Bits(p, q) if *p == *q => self.opd(&val(&args[0]), None),
            Op::Bits(Prim::Bool, q) => {
                let a = self.opd(&val(&args[0]), None);
                self.conv(&a, Prim::Bool, *q)
            }
            Op::Bits(_, Prim::Bool) => format!("{} != 0", paren(&self.opd(&val(&args[0]), None))),
            Op::Bits(p, q) => {
                let a = paren(&self.opd(&val(&args[0]), None));
                let real = |p: &Prim| matches!(p, Prim::R4 | Prim::R8);
                let whole = if real(p) { format!("{a}.to_bits()") } else { a.clone() };
                let bits = if p.size() == 8 { "u64" } else { "u32" };
                if real(p) && !real(q) && q.blood() == bits {
                    return Some(whole);
                }
                if real(q) {
                    let u = if q.size() == 8 { "u64" } else { "u32" };
                    let whole = if real(p) || p.blood() == u { whole } else { format!("{a}.to_{u}()") };
                    format!("std.{}.from_bits({whole})", q.blood())
                } else if whole == a && p.blood() == q.blood() {
                    a
                } else {
                    format!("{whole}.to_{}()", q.blood())
                }
            }
            Op::Finite => {
                let k = self.u.vars[s.dst.unwrap() as usize].ty.number().unwrap().blood();
                format!("finite_{k}({})?", self.opd(&val(&args[0]), None))
            }
            Op::Load(p, volatile) => self.load_text(p, *volatile),
            Op::Store(p, volatile) => {
                // A struct with a class among its arguments is one for all classes.
                let t = match (&p.base, p.path.last()) {
                    (Base::Var(v), Some(s)) if !self.u.vars[*v as usize].framed => Self::held(*s),
                    _ => self.place_ty(p),
                };
                let v = self.opd(&val(&args[0]), Some(t));
                self.store_text(p, &v, *volatile)
            }
            Op::Addr(p) => match &p.base {
                Base::Loc(o, _) => {
                    let a = self.opd(o, None);
                    format!("{}.by({})", paren(&a), Self::off(&p.path))
                }
                Base::Ptr(o, _) | Base::Odd(o, _) => {
                    let a = self.pointer(o);
                    format!("locOf({} + {})", paren(&a), Self::off(&p.path))
                }
                _ => {
                    let (b, k) = self.word(p);
                    format!("Loc {{ o: {b}, k: {k} }}")
                }
            },
            Op::Peek(s) => {
                let n = natives::field(*s).unwrap();
                let mut v = self.texts(args, &[]);
                self.args_end(n.fx, &mut v);
                format!("{}({})", n.name, v.join(", "))
            }
            Op::PtrOf => format!("{}.ptr()", paren(&self.opd(&val(&args[0]), None))),
            Op::LocOf => format!("locOf({})", self.pointer(&val(&args[0]))),
            Op::Shift => {
                let v = self.texts(args, &[]);
                format!("{}.by({}.to_i32())", paren(&v[0]), paren(&v[1]))
            }
            Op::Between => {
                let v = self.texts(args, &[]);
                format!("({}.b() - {}.b()).to_i64()", paren(&v[0]), paren(&v[1]))
            }
            Op::There => {
                let t = ret.unwrap();
                let r = self.r(&val(&args[0]));
                format!("{} {{ r: there({r})? }}", self.ty(t))
            }
            Op::Len => format!("vm.len({})?", self.r(&val(&args[0]))),
            Op::Elem(t) => {
                let i = self.opd(&val(&args[1]), None);
                let a = self.r(&val(&args[0]));
                match letter(*t) {
                    Some('L') => format!("{} {{ r: vm.elemL({a}, {i})? }}", self.ty(*t)),
                    Some(l) => format!("vm.elem{l}({a}, {i})?"),
                    None => format!("{}.elem(vm, {a}, {i})?", self.ty(*t)),
                }
            }
            Op::SetElem(t) => {
                let v = self.opd(&val(&args[2]), Some(*t));
                let i = self.opd(&val(&args[1]), None);
                let a = self.r(&val(&args[0]));
                match letter(*t) {
                    // An array can have been made for a narrower class than the code knows.
                    Some('L') => {
                        let known = t.tdef().is_some_and(|d| d.sealed()) && !matches!(t.0.k, Kind::Any(_)) || args[2] == Arg::Val(Opd::Null);
                        format!("vm.set{}({a}, {i}, {}.r)?", if known { "L" } else { "R" }, paren(&v))
                    }
                    Some(l) => format!("vm.set{l}({a}, {i}, {v})?"),
                    None => format!("{}.setElem(vm, {a}, {i}, {v})?", self.ty(*t)),
                }
            }
            Op::ElemAddr(t) => {
                let i = self.opd(&val(&args[1]), None);
                let a = self.r(&val(&args[0]));
                format!("vm.elemAt({a}, {i}, {})?", layout::element(*t))
            }
            Op::Holds => format!("vm.holds({}, {})?", self.r(&val(&args[0])), self.r(&val(&args[1]))),
            Op::Exactly(t) => format!("vm.exactly({}, {})?", self.r(&val(&args[0])), self.class(*t)),
            Op::First(_) => format!("vm.first({})?", self.r(&val(&args[0]))),
            Op::Alloc(t) => {
                format!("{} {{ r: {}({}, {}, vm, mut th)? }}", self.ty(*t), if t.has_finalizer() { "allocFinal" } else { "alloc" }, self.class(*t), layout::object(*t))
            }
            Op::New(m) => {
                let f = Fun::New(*m);
                let fx = self.p.fun_fx(f);
                if !self.p.r.codes.contains_key(&self.p.code(f)) {
                    return Some(self.absent(&m.to_string(), ret));
                }
                let want: Vec<Option<Ty>> = self.p.code(f).meth().sig().params.iter().map(|t| Some(*t)).collect();
                let mut v = self.texts(args, &want);
                v.extend(self.given(f));
                self.args_end(fx, &mut v);
                format!("{}({}){}", self.p.names.fun(self.p.code(f)), v.join(", "), Self::q(fx))
            }
            Op::NewArr(t) => {
                let n = self.opd(&val(&args[0]), None);
                format!("Arr {{ r: newArr({}, {n}, {}, vm, mut th)? }}", self.class(Ty::array(*t)), layout::element(*t))
            }
            Op::NewMulti(t) => {
                let Kind::Multi(e, _) = t.0.k else { unreachable!() };
                let v = self.texts(args, &[]);
                format!("Arr {{ r: newMulti({}, [{}], {}, vm, mut th)? }}", self.class(*t), v.join(", "), layout::element(e))
            }
            Op::MultiAddr(t) => {
                let Kind::Multi(e, _) = t.0.k else { unreachable!() };
                let v = self.texts(&args[1..], &[]);
                let a = self.r(&val(&args[0]));
                format!("vm.multiAt({a}, [{}], {})?", v.join(", "), layout::element(e))
            }
            Op::Box(t) => {
                let v = self.opd(&val(&args[0]), Some(*t));
                match (t.nullable_of(), letter(*t)) {
                    (Some(u), _) => format!("{}.box({v}, {}, vm, mut th)?", self.ty(*t), self.class(u)),
                    (None, Some(l)) => format!("box{l}({v}, {}, vm, mut th)?", self.class(*t)),
                    (None, None) => format!("{}.box({v}, {}, vm, mut th)?", self.ty(*t), self.class(*t)),
                }
            }
            Op::Unbox(t) => format!("vm.unbox({}, {})?", self.r(&val(&args[0])), self.class(*t)),
            Op::Open(t) => {
                let r = self.r(&val(&args[0]));
                match t.nullable_of() {
                    // Unlike a plain number, it has to be of exactly that type: no enum for its number.
                    Some(u) => format!("{}.open(vm, {r}, {}, {})?", self.ty(*t), self.class(u), self.class(*t)),
                    None => match letter(*t) {
                        Some(l) => format!("vm.getUnboxed{l}({r}, {})?", self.class(*t)),
                        None => format!("{}.get(vm, vm.unbox({r}, {})?.o, {HEAD})", self.ty(*t), self.class(*t)),
                    },
                }
            }
            Op::Cast(t) => {
                let r = self.r(&val(&args[0]));
                format!("{} {{ r: {} }}", self.ty(*t), self.test("cast", &r, *t))
            }
            Op::Is(t) => {
                let r = self.r(&val(&args[0]));
                format!("{} {{ r: {} }}", self.ty(ret.unwrap()), self.test("as", &r, *t))
            }
            Op::IsA(t) => {
                let r = self.r(&val(&args[0]));
                self.is(&r, *t)
            }
            Op::TypeOf(t) => format!("typeOf({})", self.class(*t)),
            Op::ClassOf => format!("vm.classOf({})?", self.r(&val(&args[0]))),
            Op::Delegate(t, m, virt) => {
                let virt = *virt && m.0.def.is_virtual();
                let f = Fun::Code(*m, 0);
                let (code, row) = if virt {
                    let row = if !self.p.selects(*m) { None } else if m.any() { Some(self.row(Look::Row(Row::Meth(*m)))) } else { Some(self.p.rows.get(&Row::Meth(*m)).copied().unwrap_or(0).to_string()) };
                    (Fun::Code(m.shape(), 0), row)
                } else {
                    (self.p.code(f), self.given(f))
                };
                let id = self.p.target_ids[&(code, virt, t.shape())];
                let r = self.r(&val(&args[0]));
                // A method of an object needs one: `ldvirtftn` looks for it, and otherwise the constructor of the delegate.
                let r = if m.0.def.is_static() { r } else if virt { format!("there({r})?") } else { format!("hasTarget({r}, vm, mut th)?") };
                format!("{} {{ r: newDelegate({}, {r}, {id}, {}, vm, mut th)? }}", self.ty(*t), self.class(*t), row.unwrap_or("0".into()))
            }
            Op::Call(c) => return Some(self.call_text(c, args, ret)),
            Op::Invoke(m) => {
                let t = m.0.owner.shape();
                let have = Meth::new(m.0.def, t, &[]);
                let want: Vec<Option<Ty>> = have.takes().iter().map(|t| Some(*t)).collect();
                let mut v = self.texts(args, &want);
                let fx = self.p.call_fx(s);
                self.args_end(fx, &mut v);
                let e = format!("{}.Invoke_v({}){}", self.p.names.class(t), v.join(", "), Self::q(fx));
                self.as_type(e, have.sig().ret, ret)
            }
            Op::Extra(n, m) => return Some(self.native_text(n, &m.takes(), m.0.owner, args, ret)),
            Op::Start(t) => {
                if t.0.any {
                    format!("startAt({}, vm, mut th)?", self.statics(*t))
                } else {
                    format!("{}(vm, mut th)?", self.p.starter(*t))
                }
            }
            Op::Fill(f) => format!("vm.fill({}, {}, {}, mut th)?", self.r(&val(&args[0])), self.p.data_at(f), natives::data_size(f)),
            Op::Data(f) => format!("Loc {{ o: {}, k: 0 }}", self.p.data_at(f)),
            Op::Callback(m) => format!("{}u64", crate::write::callback(*m)),
            Op::Room => {
                let n = self.opd(&val(&args[0]), None);
                let k = self.held[&(1 << 30 | s.at as usize)];
                format!("room({n}, sf + {k}, vm, mut th)?")
            }
            Op::Poll => "th.poll(vm)".into(),
            Op::Assembly(n) => format!("assemblyObject({}, vm, mut th)?", self.p.module(n)),
            Op::CopyBytes => {
                let v = self.texts(args, &[]);
                format!("vm.copyBytes({})?", v.join(", "))
            }
            Op::FillBytes => {
                let v = self.texts(args, &[]);
                format!("vm.fillBytes({})?", v.join(", "))
            }
            Op::Keep => return None,
        })
    }
    /// `cast` fails if an object is not of a type, `as` gives null.
    fn test(&self, how: &str, r: &str, t: Ty) -> String {
        let q = if how == "cast" { "?" } else { "" };
        let plain = matches!(t.0.k, Kind::Def(..)) && !t.is_interface() && !t.is_delegate() && !t.0.any && t != Ty::array_class();
        if t == Ty::object() {
            return r.to_string();
        }
        if plain {
            let id = self.p.id(t);
            return format!("vm.{how}Under({r}, {}, {}){q}", self.class(t), self.p.last[id as usize]);
        }
        format!("vm.{how}To({r}, {}){q}", self.class(t))
    }

    pub fn conv(&self, a: &str, from: Prim, to: Prim) -> String {
        if from.blood() == to.blood() {
            return a.to_string();
        }
        let real = |p: Prim| matches!(p, Prim::R4 | Prim::R8);
        let mut a = paren(a);
        // A number alone has no type.
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        if digits(&a) {
            a.push_str(from.blood());
        } else if let Some(n) = a.strip_prefix("(-").and_then(|n| n.strip_suffix(')')).filter(|n| digits(n)) {
            a = format!("(-{n}{})", from.blood());
        }
        if from == Prim::Bool {
            let a = format!("b2i({a})");
            return if to == Prim::I4 { a } else { format!("{a}.to_{}()", to.blood()) };
        }
        if real(from) && !real(to) {
            return format!("{}_{}({a})", from.blood(), to.blood());
        }
        // What is lost at the end of a smaller number does not come back: signs go through the number with 32 bits.
        format!("{a}.to_{}()", to.blood())
    }

    fn call_text(&mut self, c: &Call, args: &[Arg], ret: Option<Ty>) -> String {
        let takes = c.m.takes();
        if c.by_class {
            let s = c.m.shape();
            let Some(slot) = self.p.slots.get(&s) else { return self.absent(&c.m.to_string(), ret) };
            let (name, fx, select) = (slot.name.clone(), slot.fx, slot.select);
            let want: Vec<Option<Ty>> = s.takes().iter().map(|t| Some(*t)).collect();
            let mut v = self.texts(args, &want);
            if select {
                v.push(if c.m.any() { self.row(Look::Row(Row::Meth(c.m))) } else { self.p.rows.get(&Row::Meth(c.m)).copied().unwrap_or(0).to_string() });
            }
            self.args_end(fx, &mut v);
            return self.as_type(format!("{name}({}){}", v.join(", "), Self::q(fx)), s.sig().ret, ret);
        }
        let f = Fun::Code(c.m, c.lent);
        if let Some(n) = natives::of(c.m) {
            let class = c.m.0.args.first().copied().unwrap_or(c.m.0.owner);
            return self.native_text(n, &takes, class, args, ret);
        }
        if !self.p.r.codes.contains_key(&self.p.code(f)) {
            return self.absent(&c.m.to_string(), ret);
        }
        let code = self.p.code(f).meth();
        let want: Vec<Option<Ty>> = code.takes().iter().map(|t| Some(*t)).collect();
        let lent = self.p.lends(c);
        let mut v = self.texts_of(args, &want, lent, false);
        v.extend(self.given(f));
        let fx = self.p.fun_fx(f);
        self.args_end(fx, &mut v);
        let e = format!("{}({}){}", self.p.names.fun(self.p.code(f)), v.join(", "), Self::q(fx));
        self.as_type(e, code.sig().ret, ret)
    }
    /// A call of a function of the runtime. One that takes more than the method gets a class, too.
    fn native_text(&mut self, n: &natives::Native, takes: &[Ty], class: Ty, args: &[Arg], ret: Option<Ty>) -> String {
        let mut v = self.texts_of(args, &takes.iter().map(|t| Some(*t)).collect::<Vec<_>>(), n.lent, true);
        for (i, x) in v.iter_mut().enumerate() {
            // The runtime may take a reference as another type than the method has.
            if n.lent >> i & 1 != 0 {
                continue;
            }
            let have = self.ty(takes[i]);
            let want = &n.params[i];
            if have != *want && takes[i].is_ref() {
                *x = format!("{want} {{ r: {}.r }}", paren(x));
            }
        }
        if n.params.len() > v.len() {
            v.push(self.class(class));
        }
        self.args_end(n.fx, &mut v);
        let e = format!("{}({}){}", n.name, v.join(", "), Self::q(n.fx));
        match ret {
            Some(t) if t.is_ref() && self.ty(t) != n.ret => format!("{} {{ r: {}.r }}", self.ty(t), paren(&e)),
            _ => e,
        }
    }
    /// Shared code gives back what it knows, which can be less than what the caller knows.
    fn as_type(&self, e: String, has: Ty, want: Option<Ty>) -> String {
        match want {
            Some(t) if t.is_ref() && self.ty(has) != self.ty(t) => format!("{} {{ r: {}.r }}", self.ty(t), paren(&e)),
            _ => e,
        }
    }
    /// A call of something that does not exist here.
    fn absent(&mut self, what: &str, ret: Option<Ty>) -> String {
        self.flush();
        let z = ret.map(|t| if t.number() == Some(Prim::I4) { "0i32".into() } else { self.zero(t) }).unwrap_or("()".into());
        format!("{{ absent({}, vm, mut th)?; {z} }}", crate::emit::quote(what))
    }
    #[allow(dead_code)]
    fn n(&self, p: Prim, v: u64) -> String {
        number(p, v)
    }
}

/// Reads a value of a type: `base` is the number of a word, and it begins `off` bytes behind that.
pub fn get_text(p: &Program, t: Ty, base: &str, off: u32, volatile: bool) -> String {
    let v = if volatile { "v" } else { "" };
    match letter(t) {
        Some(l) if layout::odd(t, off) => format!("vm.get{l}at{v}(Loc {{ o: {base}, k: {off} }}, 0)"),
        None if layout::odd(t, off) => format!("{}.at(vm, Loc {{ o: {base}, k: {off} }}, 0)", p.names.ty(t)),
        Some('L') => format!("{} {{ r: vm.getL{v}({base}, {off}) }}", p.names.ty(t)),
        Some(l) => format!("vm.get{l}{v}({base}, {off})"),
        None => format!("{}.get(vm, {base}, {off})", p.names.ty(t)),
    }
}
fn put_text(p: &Program, t: Ty, base: &str, off: u32, v: &str, volatile: bool) -> String {
    let s = if volatile { "v" } else { "" };
    match letter(t) {
        Some(l) if layout::odd(t, off) => format!("vm.put{l}at{s}(Loc {{ o: {base}, k: {off} }}, 0, {v})"),
        None if layout::odd(t, off) => format!("{}.at_set(vm, Loc {{ o: {base}, k: {off} }}, 0, {v})", p.names.ty(t)),
        Some('L') => format!("vm.putL{s}({base}, {off}, {}.r)", paren(v)),
        Some(l) => format!("vm.put{l}{s}({base}, {off}, {v})"),
        None => format!("{}.put(vm, {base}, {off}, {v})", p.names.ty(t)),
    }
}
/// The functions that read and write a field of an object. Classes share them whose arguments are references.
pub fn accessors(p: &Program, s: Step) {
    let h = Step(s.0.plain(), s.1).ty();
    let (c, f, k) = (p.names.ty(s.0), p.names.field(s.1), layout::offset(s.0, s.1));
    let v = p.names.ty(h);
    p.names.accessor(format!("@inline(always) @overflow(wrap) pub fn {c}.{f}_(this: {c}, vm: VM) -> {v} {{ {} }}", get_text(p, h, "this.r", k, false)));
    p.names.accessor(format!("@inline(always) @overflow(wrap) pub fn {c}.{f}_set(this: {c}, v: {v}, vm: VM) {{ {} }}", put_text(p, h, "this.r", k, "v", false)));
}
