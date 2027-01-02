//! Writes a method in Blood.

use crate::flow::{self, Node};
use crate::ir::*;
use crate::layout;
use crate::live::{self, Roots};
use crate::names;
use crate::natives::{self, FAILS, GC, OS, TH, VM};
use crate::program::*;
use crate::reach::*;
use crate::types::*;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write;

/// An expression that nobody has written yet, because it can stand where its value is used.
pub struct Later {
    pub v: V,
    pub text: String,
    /// It reads or changes something, so it has to stay in its place among the others.
    pub lends: Vec<V>,
}

pub struct Emit<'a> {
    pub p: &'a Program,
    pub f: Fun,
    pub u: &'a Unit,
    pub names: Vec<String>,
    pub roots: Roots,
    /// Where the variables of the frame lie, behind the roots.
    pub boxes: HashMap<V, u32>,
    /// Words for exceptions that wait until a `finally` has run, and for memory of `stackalloc`.
    pub held: HashMap<usize, u32>,
    frame: u32,
    cx: Context,
    out: String,
    depth: usize,
    pub later: Vec<Later>,
    /// How often each variable is written and read.
    pub uses: Vec<(u32, u32)>,
    /// Where a variable gets its `let`: at its first value, or at the top.
    declared: HashSet<V>,
    pub top: BTreeSet<V>,
    loops: Vec<usize>,
    /// Labels that somebody jumps to out of an inner loop.
    far: BTreeSet<usize>,
    doors: BTreeSet<usize>,
    caught: Vec<String>,
    count: u32,
    /// Lines that have to follow the statement: a variable of one class was lent as one of another.
    pub after: Vec<String>,
    /// How many `try` the code is in.
    pub watched: u32,
}

/// The letter for the functions that read and write such a value.
pub fn letter(t: Ty) -> Option<char> {
    match t.0.k {
        Kind::ByRef(_) => Some('A'),
        _ => match t.number() {
            Some(p) => Some(match p {
                Prim::Bool => 'Z',
                Prim::Char | Prim::U2 => 'C',
                Prim::I1 => 'B',
                Prim::U1 => 'Y',
                Prim::I2 => 'S',
                Prim::I4 => 'I',
                Prim::U4 => 'U',
                Prim::I8 | Prim::I => 'J',
                Prim::U8 | Prim::U => 'Q',
                Prim::R4 => 'F',
                Prim::R8 => 'D',
                Prim::Void => panic!("a value without one"),
            }),
            None if t.is_ref() => Some('L'),
            None => None,
        },
    }
}
fn suffix(p: Prim) -> &'static str {
    p.blood()
}
/// A number as Blood writes it.
pub fn number(p: Prim, v: u64) -> String {
    let neg = |v: i64, s: &str| if v < 0 { format!("({v}{s})") } else { format!("{v}{s}") };
    match p {
        Prim::Bool => if v != 0 { "true".into() } else { "false".into() },
        Prim::I4 => if v as i32 == i32::MIN { "I32_MIN".into() } else { neg(v as i32 as i64, "") },
        Prim::I1 => if v as i8 == i8::MIN { "I8_MIN".into() } else { neg(v as i8 as i64, "i8") },
        Prim::I2 => if v as i16 == i16::MIN { "I16_MIN".into() } else { neg(v as i16 as i64, "i16") },
        Prim::I8 | Prim::I => if v as i64 == i64::MIN { "I64_MIN".into() } else { neg(v as i64, "i64") },
        Prim::Char => match v as u16 {
            c @ 32..=126 if c != b'\'' as u16 && c != b'\\' as u16 => format!("'{}'", c as u8 as char),
            c => format!("{c}u16"),
        },
        Prim::U1 | Prim::U2 | Prim::U4 | Prim::U8 | Prim::U => format!("{v}{}", suffix(p)),
        Prim::R4 => {
            let f = f32::from_bits(v as u32);
            let s = format!("{f:?}");
            if f.is_finite() && !s.contains('e') { if f.is_sign_negative() { format!("({s}f32)") } else { format!("{s}f32") } } else { format!("std.f32.from_bits({}u32)", v as u32) }
        }
        Prim::R8 => {
            let f = f64::from_bits(v);
            let s = format!("{f:?}");
            if f.is_finite() && !s.contains('e') { if f.is_sign_negative() { format!("({s}f64)") } else { format!("{s}f64") } } else { format!("std.f64.from_bits({v}u64)") }
        }
        Prim::Void => "()".into(),
    }
}
/// A text in Blood, where a dollar sign begins an expression.
pub fn quote(s: &str) -> String {
    let mut r = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => {
                r.push('\\');
                r.push(c);
            }
            '$' => r.push_str("$$"),
            '\n' => r.push_str("\\n"),
            c => r.push(c),
        }
    }
    r.push('"');
    r
}
/// The name of a text of the program.
pub fn text_name(n: u32) -> String {
    // Its first letters, and a number that comes from all of it.
    let t = natives::text_of(n);
    let s: String = String::from_utf16_lossy(t).chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).take(24).collect();
    let s = s.split('_').filter(|x| !x.is_empty()).collect::<Vec<_>>().join("_");
    let h = t.iter().fold(0xcbf29ce484222325u64, |h, c| (h ^ *c as u64).wrapping_mul(0x100000001b3));
    let h = (h ^ h >> 32) as u32;
    if s.is_empty() { format!("S_{h:x}") } else { format!("S_{s}_{h:x}") }
}
/// Words in front of a variable in the frame.
pub const BOX: u32 = 2;

pub fn function(p: &Program, f: Fun, texts: &[String]) -> String {
    let c = &p.r.codes[&f];
    let u = &c.unit;
    let mut taken: HashSet<String> = HashSet::new();
    let mut names = vec![];
    let mut temps = 0;
    for v in &u.vars {
        let mut n = match v.kind {
            VKind::Temp if v.name.is_empty() => {
                temps += 1;
                format!("t{temps}")
            }
            VKind::Local(i) if v.name.is_empty() => format!("v{i}"),
            _ if v.name.is_empty() => format!("a{}", names.len()),
            _ => names::local(&v.name),
        };
        while !taken.insert(n.clone()) {
            n.push('_');
        }
        names.push(n);
    }
    let mut uses = vec![(0, 0); u.vars.len()];
    for b in &u.blocks {
        for s in &b.stms {
            let (r, d, c) = live::touches(s);
            r.iter().for_each(|v| uses[*v as usize].1 += 1);
            d.iter().chain(&c).for_each(|v| uses[*v as usize].0 += 1);
        }
        live::end_reads(&b.end).iter().for_each(|v| uses[*v as usize].1 += 1);
    }
    let roots = live::roots(p, f, u);
    let mut e = Emit {
        p,
        f,
        u,
        names,
        roots,
        boxes: HashMap::new(),
        held: HashMap::new(),
        frame: 0,
        cx: p.context(f),
        out: String::new(),
        depth: 1,
        later: vec![],
        uses,
        declared: HashSet::new(),
        top: BTreeSet::new(),
        loops: vec![],
        far: BTreeSet::new(),
        doors: BTreeSet::new(),
        caught: vec![],
        count: 0,
        after: vec![],
        watched: 0,
    };
    let _ = texts;
    e.whole()
}

impl<'a> Emit<'a> {
    fn whole(mut self) -> String {
        let u = self.u;
        let mut words = self.roots.words;
        for (i, r) in u.regions.iter().enumerate() {
            if matches!(r.part, Part::Try(_)) {
                self.held.insert(i, words);
                words += 1;
            }
        }
        for (i, s) in u.blocks.iter().flat_map(|b| &b.stms).filter(|s| s.op == Op::Room).enumerate() {
            let _ = i;
            self.held.insert(1 << 30 | s.at as usize, words);
            words += 1;
        }
        words += words % 2;
        for (i, v) in u.vars.iter().enumerate() {
            if v.framed {
                self.boxes.insert(i as V, words);
                words += BOX + layout::words(v.ty);
                words += words % 2;
            }
        }
        self.frame = words;
        let nodes = flow::parts(flow::structure(u));
        // Variables whose first value does not stand in front of all their uses begin at the top.
        for v in 0..u.vars.len() as V {
            let x = &u.vars[v as usize];
            if x.framed || matches!(x.kind, VKind::Param(_) | VKind::Lent(_)) || self.uses[v as usize] == (0, 0) {
                continue;
            }
            if !first_is_all(&nodes, v) {
                self.top.insert(v);
            }
        }
        // Another value for an argument is no other variable.
        self.declared.extend(&u.params);
        self.list(&nodes);
        self.flush();
        let ret = u.m.sig().ret;
        let is_new = matches!(self.f, Fun::New(_));
        let void = ret.is_void() && !is_new;
        if flow::falls(&nodes) {
            // Only what never returns gets here.
            if void { self.leave(None) } else { self.line("return unreachable_()") }
        }
        let body = std::mem::take(&mut self.out);
        // The head: arguments, frame, variables.
        let fx = self.p.fun_fx(self.f);
        let mut head = String::new();
        let stms: usize = u.blocks.iter().map(|b| b.stms.len()).sum();
        // Not if it could call itself.
        let calls = u.blocks.iter().flat_map(|b| &b.stms).filter(|s| matches!(&s.op, Op::Call(c) if natives::of(c.m).is_none()) || matches!(s.op, Op::New(_) | Op::Invoke(_))).count();
        if stms <= 6 && u.blocks.len() <= 3 && self.frame == 0 && calls == 0 {
            head.push_str("@inline(always) ");
        }
        write!(head, "@overflow(wrap) pub fn {}(", self.p.names.fun(self.f)).unwrap();
        let mut first = true;
        let mut param = |s: String, head: &mut String| {
            if !first {
                head.push_str(", ");
            }
            first = false;
            head.push_str(&s);
        };
        // An argument that gets another value, or is lent to a function that gives it one, needs a variable.
        let mut changed: BTreeSet<V> = BTreeSet::new();
        for s in u.blocks.iter().flat_map(|b| &b.stms) {
            changed.extend(s.dst);
            match &s.op {
                Op::Store(Place { base: Base::Var(v), .. }, _) => {
                    changed.insert(*v);
                }
                Op::Call(c) => {
                    let l = self.p.lends(c);
                    changed.extend(s.args.iter().enumerate().filter_map(|(i, a)| match a {
                        Arg::Lend(v, _) if l >> i & 1 != 0 => Some(*v),
                        _ => None,
                    }));
                }
                _ => {}
            }
        }
        changed.retain(|v| matches!(u.vars[*v as usize], Var { kind: VKind::Param(_), framed: false, .. }));
        let writes = self.p.writes.get(&self.f).copied().unwrap_or(0);
        for v in &u.params {
            let x = &u.vars[*v as usize];
            let n = if x.framed || changed.contains(v) { format!("{}_", self.names[*v as usize]) } else { self.names[*v as usize].clone() };
            let lent = matches!(x.kind, VKind::Lent(i) if writes >> i & 1 != 0);
            param(format!("{}{n}: {}", if lent { "mut " } else { "" }, self.p.names.ty(x.ty)), &mut head);
        }
        if self.cx == Context::Given {
            param("cx: u32".into(), &mut head);
        }
        if fx & VM != 0 {
            param("vm: VM".into(), &mut head);
        }
        if fx & TH != 0 {
            param("mut th: Th".into(), &mut head);
        }
        head.push(')');
        if is_new {
            write!(head, " -> {}", self.p.names.ty(u.m.0.owner)).unwrap();
        } else if !void {
            write!(head, " -> {}", self.p.names.ty(ret)).unwrap();
        }
        if fx & OS != 0 {
            head.push_str(" needs { Os }");
        }
        if fx & FAILS != 0 {
            head.push_str(" fails { Ex }");
        }
        head.push_str(" {\n");
        self.depth = 1;
        for v in &changed {
            let n = &self.names[*v as usize];
            let l = format!("let {n}: {} = {n}_", self.p.names.ty(u.vars[*v as usize].ty));
            self.line(&l);
        }
        if let Context::This(l) = self.cx {
            self.line(&format!("let cx = vm.rowOf({}.r, {l})", self.names[u.params[0] as usize]));
        }
        if self.frame > 0 {
            self.line(&format!("let sf = th.enter({}, vm)", self.frame));
            let mut boxes: Vec<(V, u32)> = self.boxes.iter().map(|(v, k)| (*v, *k)).collect();
            boxes.sort_by_key(|b| b.1);
            for (v, k) in boxes {
                let x = &u.vars[v as usize];
                self.line(&format!("vm.box(sf + {k}, {})", frame_class(self.p, x.ty)));
                if let VKind::Param(_) = x.kind {
                    let t = self.put_text(x.ty, &format!("sf + {}", k + BOX), 0, &format!("{}_", self.names[v as usize]), false);
                    self.line(&t);
                }
            }
            for v in u.params.clone() {
                if self.roots.of.contains_key(&v) {
                    self.root(v);
                }
            }
            if fx & GC != 0 {
                self.line("th.poll(vm)");
            }
        }
        for v in self.top.clone() {
            let t = u.vars[v as usize].ty;
            let z = self.zero(t);
            self.line(&format!("let {}: {} = {z}", self.names[v as usize], self.p.names.ty(t)));
        }
        if !self.far.is_empty() {
            self.line("let go: u32 = 0");
        }
        for d in self.doors.clone() {
            self.line(&format!("let {}: u32 = 0", door(d)));
        }
        let head = head + &std::mem::take(&mut self.out);
        format!("{head}{body}}}\n")
    }

    // ------------------------------------------------------------ lines

    /// A number that no other name has.
    pub fn next(&mut self) -> u32 {
        self.count += 1;
        self.count
    }
    pub fn line(&mut self, s: &str) {
        for _ in 0..self.depth {
            self.out.push_str("    ");
        }
        self.out.push_str(s);
        self.out.push('\n');
    }
    /// Writes what was put off.
    pub fn flush(&mut self) {
        for l in std::mem::take(&mut self.later) {
            self.give(l.v, &l.text);
        }
    }
    /// Gives a variable its value.
    pub fn give(&mut self, v: V, text: &str) {
        let n = self.names[v as usize].clone();
        // What is lent is read by the caller.
        if self.uses[v as usize].1 == 0 && self.uses[v as usize].0 == 1 && !self.top.contains(&v) && !matches!(self.u.vars[v as usize].kind, VKind::Lent(_)) {
            let t = self.p.names.ty(self.u.vars[v as usize].ty);
            self.line(&format!("let _: {t} = {text}"));
            return;
        }
        if self.top.contains(&v) || self.declared.contains(&v) {
            self.line(&format!("{n} = {text}"));
        } else {
            self.declared.insert(v);
            let t = self.p.names.ty(self.u.vars[v as usize].ty);
            self.line(&format!("let {n}: {t} = {text}"));
        }
        self.root(v);
    }
    /// Copies the references of a variable to the frame, if they have to survive something.
    pub fn root(&mut self, v: V) {
        let Some(l) = self.roots.of.get(&v).cloned() else { return };
        let n = self.names[v as usize].clone();
        let t = self.u.vars[v as usize].ty;
        for (off, k) in l {
            let r = reference(self.p, t, &n, off);
            self.line(&format!("vm.root(sf + {k}, {r})"));
        }
    }
    fn leave(&mut self, v: Option<String>) {
        self.flush();
        match (v, self.frame > 0) {
            (None, false) => self.line("return"),
            (None, true) => {
                self.line("th.sp = sf");
                self.line("return");
            }
            (Some(v), false) => self.line(&format!("return {v}")),
            (Some(v), true) => self.line(&format!("return leave({v}, sf, mut th)")),
        }
    }

    // ------------------------------------------------------------ structure

    fn list(&mut self, v: &[Node]) {
        for n in v {
            self.node(n);
            // If its code cannot fail, a `try` is written without its handlers. They were the only way to what stands behind it, if its code ends elsewhere.
            if let Node::Try(_, b, hs) = n {
                if !flow::falls(b) && !self.can_fail(b) && hs.iter().all(|h| self.u.regions[h.0].part != Part::Finally) {
                    break;
                }
            }
        }
    }
    fn inner(&mut self, v: &[Node]) {
        let had = self.declared.clone();
        self.depth += 1;
        self.list(v);
        self.flush();
        self.depth -= 1;
        self.declared = had;
    }
    fn node(&mut self, n: &Node) {
        match n {
            Node::Stm(s) => self.statement(s),
            Node::If(c, a, b) => {
                // An expression that was put off, so a call can stand in it.
                let more = matches!(c, Opd::Var(v) if self.later.iter().any(|l| l.v == *v));
                let mut c = self.condition(c);
                let (mut a, mut b) = (a, b);
                self.flush();
                // Both ways go on at the same place. What the condition does happens all the same.
                if a.is_empty() && b.is_empty() {
                    if more {
                        self.line(&format!("let _ = {c}"));
                    }
                    return;
                }
                if a.is_empty() {
                    std::mem::swap(&mut a, &mut b);
                    c = not(&c);
                }
                self.line(&format!("if {c} {{"));
                self.inner(a);
                // What stands behind a branch that never ends there needs no `else`.
                if b.is_empty() {
                    self.line("}");
                } else if !flow::falls(a) {
                    self.line("}");
                    self.list(b);
                    self.flush();
                } else {
                    self.line("} else {");
                    self.inner(b);
                    self.line("}");
                }
            }
            Node::Switch(c, arms, d) => {
                let c = self.opd(c, None);
                self.flush();
                self.line(&format!("match {c} {{"));
                self.depth += 1;
                for (k, v) in arms {
                    let k: Vec<String> = k.iter().map(|k| k.to_string()).collect();
                    self.line(&format!("{} => {{", k.join(" | ")));
                    self.inner(v);
                    self.line("},");
                }
                self.line("_ => {");
                self.inner(d);
                self.line("},");
                self.depth -= 1;
                self.line("}");
            }
            Node::Loop(l, b) => {
                self.flush();
                let leaves = flow::jumps(b, *l) || leaves(b, *l);
                // For Blood, one that nothing leaves has a type only if the method returns from there.
                let endless = !leaves && !flow::returns(b);
                self.line(if leaves || endless { "while true {" } else { "loop {" });
                self.loops.push(*l);
                self.inner(b);
                self.loops.pop();
                self.line("}");
                if endless && (!self.u.m.sig().ret.is_void() || matches!(self.f, Fun::New(_))) {
                    self.line("return unreachable_()");
                }
                self.beyond(b, *l);
            }
            Node::Block(l, b) => {
                self.flush();
                self.line("while true {");
                self.loops.push(*l);
                self.inner(b);
                if flow::falls(b) {
                    self.depth += 1;
                    self.line("break");
                    self.depth -= 1;
                }
                self.loops.pop();
                self.line("}");
                self.beyond(b, *l);
            }
            Node::Part(b) => {
                self.flush();
                self.line("{");
                self.inner(b);
                self.line("}");
            }
            Node::Exit(l) => {
                self.flush();
                if self.loops.last() != Some(l) {
                    self.far.insert(*l);
                    self.line(&format!("go = {}", l + 1));
                }
                self.line("break");
            }
            Node::Next(l) => {
                self.flush();
                if self.loops.last() == Some(l) {
                    self.line("continue");
                } else {
                    self.far.insert(*l);
                    self.line(&format!("go = {}", NEXT + l));
                    self.line("break");
                }
            }
            Node::Ret(v) => {
                let v = match v {
                    Some(o) if matches!(self.f, Fun::New(_)) => Some(self.opd(o, Some(self.u.m.0.owner))),
                    Some(o) => Some(self.opd(o, Some(self.u.m.sig().ret))),
                    None => None,
                };
                self.leave(v);
            }
            Node::Throw(o) => {
                let o = self.opd(o, None);
                self.flush();
                self.line(&format!("fail thrown({o}.r)"));
            }
            Node::Again => {
                self.flush();
                let e = self.caught.last().expect("rethrow outside of a handler").clone();
                self.line(&format!("fail {e}"));
            }
            Node::Fail(s) => {
                self.flush();
                self.line(&format!("fail notThere({}, vm, mut th)", quote(&format!("{s} in {}", self.u.m))));
            }
            Node::Filtered(o) => {
                let o = self.condition(o);
                self.flush();
                self.line(&format!("ok = {o}"));
            }
            Node::Go(d, k) => {
                self.flush();
                self.doors.insert(*d);
                self.line(&format!("{} = {k}", door(*d)));
            }
            Node::Where(d, arms) => {
                self.flush();
                self.doors.insert(*d);
                self.line(&format!("match {} {{", door(*d)));
                self.depth += 1;
                for (i, (k, v)) in arms.iter().enumerate() {
                    if i + 1 == arms.len() { self.line("_ => {") } else { self.line(&format!("{k} => {{")) }
                    self.inner(v);
                    self.line("},");
                }
                self.depth -= 1;
                self.line("}");
            }
            Node::Try(t, b, hs) => self.watch(*t, b, hs),
        }
    }
    /// Behind a loop: jumps that go further than to its end.
    fn beyond(&mut self, b: &[Node], own: usize) {
        let mut all = BTreeSet::new();
        targets(b, &mut all);
        for k in all {
            let l = if k >= NEXT { k - NEXT } else { k - 1 };
            if l == own || !self.loops.contains(&l) {
                continue;
            }
            if self.loops.last() == Some(&l) {
                self.far.insert(l);
                self.line(&format!("if go == {k} {{"));
                self.line("    go = 0");
                self.line(if k >= NEXT { "    continue" } else { "    break" });
                self.line("}");
            } else {
                self.line(&format!("if go == {k} {{ break }}"));
            }
        }
    }

    /// Whether an exception can come out of the code.
    fn can_fail(&self, v: &[Node]) -> bool {
        v.iter().any(|n| match n {
            Node::Stm(s) => (self.p.own_fx(s) | self.p.call_fx(s)) & FAILS != 0,
            Node::If(_, a, b) => self.can_fail(a) || self.can_fail(b),
            Node::Switch(_, arms, d) => arms.iter().any(|a| self.can_fail(&a.1)) || self.can_fail(d),
            Node::Where(_, arms) => arms.iter().any(|a| self.can_fail(&a.1)),
            Node::Loop(_, b) | Node::Block(_, b) | Node::Part(b) => self.can_fail(b),
            Node::Throw(_) | Node::Again | Node::Fail(_) => true,
            Node::Try(_, b, hs) => {
                let all = hs.iter().any(|h| matches!(self.u.regions[h.0].part, Part::Catch(t, _) if t == Ty::object() || t == Ty::exception()));
                self.can_fail(b) && !all || hs.iter().any(|h| (self.can_fail(b) || self.u.regions[h.0].part == Part::Finally) && (self.can_fail(&h.1) || self.can_fail(&h.2)))
            }
            _ => false,
        })
    }
    fn watch(&mut self, t: usize, b: &[Node], hs: &[(usize, Vec<Node>, Vec<Node>)]) {
        self.flush();
        if !self.can_fail(b) {
            // Nothing gets to the handlers, but `finally` runs in any case.
            self.list(b);
            self.flush();
            if let [(h, _, code)] = hs {
                if self.u.regions[*h].part == Part::Finally {
                    self.list(code);
                    self.flush();
                }
            }
            return;
        }
        self.count += 1;
        let n = self.count;
        let e = format!("e{n}");
        let k = self.held[&t];
        let regions = &self.u.regions;
        if let [(h, _, code)] = hs {
            if regions[*h].part == Part::Finally {
                self.line(&format!("let x{n}: Ex = NO_EX"));
                self.line("try {");
                self.watched += 1;
                self.inner(b);
                self.watched -= 1;
                self.line(&format!("}} catch {{ {e} => {{"));
                self.depth += 1;
                self.line(&format!("th.sp = sf + {}", self.frame));
                self.again(t, b);
                self.line(&format!("x{n} = vm.hold({e}, sf + {k}, mut th)"));
                self.depth -= 1;
                self.line("} }");
                self.list(code);
                self.flush();
                if flow::falls(code) {
                    self.line(&format!("if x{n}.v != 0 {{ fail x{n} }}"));
                }
                return;
            }
        }
        self.line("try {");
        self.watched += 1;
        self.inner(b);
        self.watched -= 1;
        self.line(&format!("}} catch {{ {e} => {{"));
        self.depth += 1;
        self.line(&format!("th.sp = sf + {}", self.frame));
        self.again(t, b);
        self.line(&format!("let x{n} = vm.hold({e}, sf + {k}, mut th)"));
        self.caught.push(format!("x{n}"));
        let filters = hs.iter().any(|h| matches!(regions[h.0].part, Part::Filter(..)));
        if filters {
            self.line("let which: u32 = 0");
            self.line("let ok = false");
        }
        let mut ends = false;
        for (i, (h, when, code)) in hs.iter().enumerate() {
            let o = format!("x{n}.ref()");
            match self.u.regions[*h].part.clone() {
                Part::Fault => {
                    self.list(code);
                    self.flush();
                    self.line(&format!("fail x{n}"));
                    ends = true;
                }
                Part::Catch(ty, v) => {
                    let test = self.is(&o, ty);
                    if filters {
                        self.line(&format!("if which == 0 && {test} {{ which = {} }}", i + 1));
                        self.line(&format!("if which == {} {{", i + 1));
                    } else if test == "true" {
                        self.line("{");
                    } else {
                        self.line(&format!("if {test} {{"));
                    }
                    self.handler(v, &o, code);
                    self.line("}");
                    if test == "true" && !filters {
                        ends = true;
                        break;
                    }
                    if !filters && flow::falls(code) {
                        // The clauses behind it do not run any more.
                        self.out.truncate(self.out.trim_end().len() - 1);
                        self.out.push_str("} else {\n");
                        self.depth += 1;
                        self.rest(&hs[i + 1..], n);
                        self.depth -= 1;
                        self.line("}");
                        ends = true;
                        break;
                    }
                }
                Part::Filter(v, _) => {
                    self.line("if which == 0 {");
                    // An exception in the condition of a handler ends there, and counts as "no".
                    let fails = self.can_fail(when);
                    if fails {
                        self.depth += 1;
                        self.line("try {");
                    }
                    self.handler(v, &o, when);
                    if fails {
                        self.line(&format!("}} catch {{ _ => {{ ok = false; th.sp = sf + {} }} }}", self.frame));
                        self.depth -= 1;
                    }
                    self.line(&format!("    if ok {{ which = {} }}", i + 1));
                    self.line("}");
                    self.line(&format!("if which == {} {{", i + 1));
                    self.handler(v, &o, code);
                    self.line("}");
                }
                p => panic!("a handler {p:?}"),
            }
        }
        if !ends {
            self.line(&if filters { format!("if which == 0 {{ fail x{n} }}") } else { format!("fail x{n}") });
        }
        self.caught.pop();
        self.depth -= 1;
        self.line("} }");
    }
    /// A call that fails can have changed the variables that it was lent. So the frame gets them again, before the making of the exception's object can collect.
    fn again(&mut self, t: usize, b: &[Node]) {
        let mut all = BTreeSet::new();
        changed_in(b, &mut all);
        for v in all {
            if self.roots.handled.get(&t).is_some_and(|h| h.contains(&v)) {
                self.root(v);
            }
        }
    }
    /// More clauses for the same exception.
    fn rest(&mut self, hs: &[(usize, Vec<Node>, Vec<Node>)], n: u32) {
        let o = format!("x{n}.ref()");
        let Some(((h, _, code), more)) = hs.split_first() else { return self.line(&format!("fail x{n}")) };
        let Part::Catch(ty, v) = self.u.regions[*h].part else { panic!("a handler behind a catch clause") };
        let test = self.is(&o, ty);
        if test == "true" {
            self.depth -= 1;
            self.handler(v, &o, code);
            self.depth += 1;
            return;
        }
        self.line(&format!("if {test} {{"));
        self.handler(v, &o, code);
        self.line("} else {");
        self.depth += 1;
        self.rest(more, n);
        self.depth -= 1;
        self.line("}");
    }
    fn handler(&mut self, v: V, o: &str, code: &[Node]) {
        let had = self.declared.clone();
        self.depth += 1;
        if self.uses[v as usize].1 > 0 {
            let t = self.p.names.ty(self.u.vars[v as usize].ty);
            self.uses[v as usize].0 += 1;
            self.give(v, &format!("{t} {{ r: {o} }}"));
        }
        self.list(code);
        self.flush();
        self.depth -= 1;
        self.declared = had;
    }

    // ------------------------------------------------------------ values

    pub fn zero(&self, t: Ty) -> String {
        self.p.zero(t)
    }
    /// An operand as text. `want` is the type that its place has.
    pub fn opd(&mut self, o: &Opd, want: Option<Ty>) -> String {
        match o {
            Opd::Var(v) => {
                let mut text = None;
                if let Some(i) = self.later.iter().position(|l| l.v == *v) {
                    assert!(i + 1 == self.later.len(), "an expression out of its order");
                    text = Some(self.later.pop().unwrap().text);
                }
                let s = text.unwrap_or_else(|| self.names[*v as usize].clone());
                let t = self.u.vars[*v as usize].ty;
                match want {
                    Some(w) if w.is_ref() && t.is_ref() => {
                        let (a, b) = (self.p.names.ty(t), self.p.names.ty(w));
                        if a == b { s } else { format!("{b} {{ r: {}.r }}", paren(&s)) }
                    }
                    _ => s,
                }
            }
            Opd::Num(p, v) => number(*p, *v),
            Opd::Null => match want {
                Some(w) if w.is_ref() => format!("{}.null", self.p.names.ty(w)),
                _ => "Object.null".into(),
            },
            Opd::Text(n) => {
                let s = text_name(*n);
                match want {
                    Some(w) if w.is_ref() && self.p.names.ty(w) != "Str" => format!("{} {{ r: {s}.r }}", self.p.names.ty(w)),
                    _ => s,
                }
            }
            Opd::Zero(t) => self.zero(*t),
        }
    }
    fn condition(&mut self, o: &Opd) -> String {
        self.opd(o, None)
    }
    /// The reference in an operand as a number.
    pub fn r(&mut self, o: &Opd) -> String {
        match o {
            Opd::Null => "0".into(),
            o => {
                let s = self.opd(o, None);
                match s.strip_suffix(" }").and_then(|s| s.rsplit_once(" { r: ")) {
                    Some((_, r)) if s.starts_with(|c: char| c.is_ascii_uppercase()) && s.matches(" { r: ").count() == 1 => r.to_string(),
                    _ => format!("{}.r", paren(&s)),
                }
            }
        }
    }

    // ------------------------------------------------------------ classes

    /// Something from the row of exact types.
    pub fn row(&self, l: Look) -> String {
        format!("vm.look(cx + {})", self.p.place(self.f, l))
    }
    pub fn class(&self, t: Ty) -> String {
        if t.0.any { self.row(Look::Class(t)) } else { self.p.consts[self.p.id(t) as usize].clone() }
    }
    /// Whether an object is of a type.
    pub fn is(&self, o: &str, t: Ty) -> String {
        if t == Ty::object() || t == Ty::exception() && o.ends_with(".ref()") {
            return "true".into();
        }
        if t.0.any {
            return format!("vm.isA({o}, {})", self.class(t));
        }
        if let (Kind::Def(..), false) = (t.0.k, t.is_interface() || t.is_delegate() || t == Ty::array_class()) {
            let id = self.p.id(t);
            let last = self.p.last[id as usize];
            let c = self.class(t);
            return if last == id { format!("vm.is({o}, {c})") } else { format!("vm.under({o}, {c}, {last})") };
        }
        format!("vm.isA({o}, {})", self.class(t))
    }
    /// The row that a function gets.
    pub fn given(&self, f: Fun) -> Option<String> {
        if self.p.context(f) != Context::Given {
            return None;
        }
        let m = f.meth();
        let r = row_for(m).unwrap();
        if m.any() {
            return Some(self.row(Look::Row(r)));
        }
        Some(self.p.rows.get(&r).unwrap_or_else(|| panic!("no row for {r:?}")).to_string())
    }
    /// Where the static fields of a type begin.
    pub fn statics(&self, t: Ty) -> String {
        if t.0.any { self.row(Look::Statics(t)) } else { self.p.statics[&t].at.to_string() }
    }
}

const NEXT: usize = 1 << 24;
fn door(d: usize) -> String {
    if d >= 1 << 20 { format!("door{}", d - (1 << 20)) } else { format!("way{d}") }
}
/// The labels that code jumps to, as numbers for `go`.
fn targets(v: &[Node], all: &mut BTreeSet<usize>) {
    for n in v {
        match n {
            Node::Exit(l) => {
                all.insert(l + 1);
            }
            Node::Next(l) => {
                all.insert(NEXT + l);
            }
            Node::If(_, a, b) => {
                targets(a, all);
                targets(b, all);
            }
            Node::Switch(_, arms, d) => {
                arms.iter().for_each(|a| targets(&a.1, all));
                targets(d, all);
            }
            Node::Where(_, arms) => arms.iter().for_each(|a| targets(&a.1, all)),
            Node::Loop(_, b) | Node::Block(_, b) | Node::Part(b) => targets(b, all),
            Node::Try(_, b, hs) => {
                targets(b, all);
                hs.iter().for_each(|h| {
                    targets(&h.1, all);
                    targets(&h.2, all);
                });
            }
            _ => {}
        }
    }
}
/// Whether code jumps to a label outside of the loop `own`, so that Blood sees a `break` in it.
fn leaves(v: &[Node], own: usize) -> bool {
    let mut inside = BTreeSet::new();
    fn labels(v: &[Node], all: &mut BTreeSet<usize>) {
        for n in v {
            match n {
                Node::Loop(l, b) | Node::Block(l, b) => {
                    all.insert(*l);
                    labels(b, all);
                }
                Node::Part(b) => labels(b, all),
                Node::If(_, a, b) => {
                    labels(a, all);
                    labels(b, all);
                }
                Node::Switch(_, arms, d) => {
                    arms.iter().for_each(|a| labels(&a.1, all));
                    labels(d, all);
                }
                Node::Where(_, arms) => arms.iter().for_each(|a| labels(&a.1, all)),
                Node::Try(_, b, hs) => {
                    labels(b, all);
                    hs.iter().for_each(|h| {
                        labels(&h.1, all);
                        labels(&h.2, all);
                    });
                }
                _ => {}
            }
        }
    }
    labels(v, &mut inside);
    inside.insert(own);
    let mut all = BTreeSet::new();
    targets(v, &mut all);
    all.iter().any(|k| !inside.contains(&if *k >= NEXT { k - NEXT } else { k - 1 }))
}
/// Whether the first place where a variable occurs gives it a whole value, and all others stand behind that in the same list or inside of it.
fn first_is_all(v: &[Node], x: V) -> bool {
    let mut hit = v.iter().enumerate().filter(|(_, n)| occurs(n, x));
    let Some((_, first)) = hit.next() else { return true };
    if hit.next().is_none() {
        // All of it is in one place: look there.
        return match first {
            Node::Stm(s) => gives(s, x),
            Node::If(c, a, b) => *c != Opd::Var(x) && one(&[a, b], x),
            Node::Switch(c, arms, d) => *c != Opd::Var(x) && one(&arms.iter().map(|a| &a.1).chain([d]).collect::<Vec<_>>(), x),
            Node::Where(_, arms) => one(&arms.iter().map(|a| &a.1).collect::<Vec<_>>(), x),
            Node::Loop(_, b) | Node::Block(_, b) | Node::Part(b) => first_is_all(b, x),
            Node::Try(_, b, hs) => one(&[b].into_iter().chain(hs.iter().flat_map(|h| [&h.1, &h.2])).collect::<Vec<_>>(), x),
            _ => false,
        };
    }
    matches!(first, Node::Stm(s) if gives(s, x))
}
fn one(l: &[&Vec<Node>], x: V) -> bool {
    let mut hit = l.iter().filter(|v| v.iter().any(|n| occurs(n, x)));
    let first = hit.next();
    first.is_none_or(|v| hit.next().is_none() && first_is_all(v, x))
}
fn gives(s: &Stm, x: V) -> bool {
    let (r, d, _) = live::touches(s);
    d == Some(x) && !r.contains(&x)
}
fn occurs(n: &Node, x: V) -> bool {
    let is = |o: &Opd| *o == Opd::Var(x);
    match n {
        Node::Stm(s) => {
            let (r, d, c) = live::touches(s);
            r.contains(&x) || d == Some(x) || c.contains(&x)
        }
        Node::If(c, a, b) => is(c) || a.iter().chain(b).any(|n| occurs(n, x)),
        Node::Switch(c, arms, d) => is(c) || arms.iter().any(|a| a.1.iter().any(|n| occurs(n, x))) || d.iter().any(|n| occurs(n, x)),
        Node::Where(_, arms) => arms.iter().any(|a| a.1.iter().any(|n| occurs(n, x))),
        Node::Loop(_, b) | Node::Block(_, b) | Node::Part(b) => b.iter().any(|n| occurs(n, x)),
        Node::Try(_, b, hs) => b.iter().any(|n| occurs(n, x)) || hs.iter().any(|h| h.1.iter().chain(&h.2).any(|n| occurs(n, x))),
        Node::Ret(Some(o)) | Node::Throw(o) | Node::Filtered(o) => is(o),
        _ => false,
    }
}
/// The variables that calls in this code are lent, and can change.
fn changed_in(v: &[Node], all: &mut BTreeSet<V>) {
    for n in v {
        match n {
            Node::Stm(s) if matches!(s.op, Op::Call(_)) => all.extend(live::touches(s).2),
            Node::If(_, a, b) => { changed_in(a, all); changed_in(b, all) }
            Node::Switch(_, arms, d) => { arms.iter().for_each(|a| changed_in(&a.1, all)); changed_in(d, all) }
            Node::Where(_, arms) => arms.iter().for_each(|a| changed_in(&a.1, all)),
            Node::Loop(_, b) | Node::Block(_, b) | Node::Part(b) => changed_in(b, all),
            Node::Try(_, b, hs) => { changed_in(b, all); hs.iter().for_each(|h| { changed_in(&h.1, all); changed_in(&h.2, all) }) }
            _ => {}
        }
    }
}
/// Puts parentheses around an expression that something is done with.
pub fn paren(s: &str) -> String {
    let simple = s.chars().all(|c| c.is_ascii_alphanumeric() || "_.".contains(c));
    let call = s.ends_with(')') || s.ends_with(")?");
    if simple || call && !s.starts_with(['-', '!', '~', '(']) && balanced(s) { s.to_string() } else { format!("({s})") }
}
/// Whether an expression is one call, and not an operation between two.
fn balanced(s: &str) -> bool {
    let mut d = 0;
    for c in s.chars() {
        match c {
            '(' | '[' | '{' => d += 1,
            ')' | ']' | '}' if d == 0 => return false,
            ')' | ']' | '}' => d -= 1,
            ' ' if d == 0 => return false,
            _ => {}
        }
    }
    d == 0
}
/// The opposite of a condition. An `==` can also stand inside of a call: both sides have to be whole.
fn not(c: &str) -> String {
    for (a, b) in [(" == ", " != "), (" != ", " == ")] {
        if let Some((x, y)) = c.split_once(a) {
            if balanced(x) && balanced(y) && !x.starts_with('!') {
                return format!("{x}{b}{y}");
            }
        }
    }
    match c.strip_prefix('!') {
        Some(x) if balanced(x) => x.to_string(),
        _ => format!("!{}", paren(c)),
    }
}
/// The part of a value that is its reference at a place.
pub fn reference(p: &Program, t: Ty, n: &str, off: u32) -> String {
    match t.0.k {
        Kind::ByRef(_) => format!("{n}.o"),
        _ if t.is_ref() => format!("{n}.r"),
        _ => {
            for f in fields(t) {
                let (at, one) = (f.at / 4, layout::words(f.ty));
                if at <= off && off < at + one * f.times && !layout::refs(f.ty).is_empty() {
                    let i = (off - at) / one;
                    let e = if f.times > 1 { format!("{n}.{}[{i}]", f.name) } else { format!("{n}.{}", f.name) };
                    return reference(p, f.ty, &e, off - at - i * one);
                }
            }
            panic!("{t} has no reference at {off}")
        }
    }
}
/// A field of a struct in Blood.
pub struct Field {
    pub name: String,
    pub ty: Ty,
    /// The byte that it begins at.
    pub at: u32,
    /// It is an array of so many, if that is more than one.
    pub times: u32,
}
impl Field {
    /// The type in Blood, and the value that has only zeros.
    pub fn blood(&self, p: &Program) -> String {
        let t = p.names.ty(self.ty);
        if self.times > 1 { format!("[{t}; {}]", self.times) } else { t }
    }
    pub fn zero(&self, p: &Program) -> String {
        let z = p.zero(self.ty);
        if self.times > 1 { format!("[{z}; {}]", self.times) } else { z }
    }
}
/// The fields of a struct.
pub fn fields(t: Ty) -> Vec<Field> {
    let l = layout::layout(t);
    let mut taken = HashSet::new();
    let mut v = vec![];
    for (f, ft, at) in &l.fields {
        let mut n = names::local(f.name.strip_prefix('<').and_then(|n| n.split_once(">k__BackingField").map(|x| x.0)).unwrap_or(f.name));
        while !taken.insert(n.clone()) {
            n.push('_');
        }
        v.push(Field { name: n, ty: *ft, at: *at, times: l.times });
    }
    for (at, n) in &l.gaps {
        let p = match n {
            8 => Prim::U8,
            4 => Prim::U4,
            2 => Prim::U2,
            _ => Prim::U1,
        };
        v.push(Field { name: format!("gap{at}"), ty: Ty::prim(p), at: *at, times: 1 });
    }
    v
}
/// The class that says where the references of a variable in the frame are.
fn frame_class(p: &Program, t: Ty) -> String {
    if layout::refs(t).is_empty() {
        return format!("FRAME_PLAIN + {}", layout::words(t));
    }
    match t.0.k {
        Kind::ByRef(_) => "FRAME_LOC".into(),
        _ if t.is_ref() => "FRAME_REF".into(),
        _ => format!("FRAME_{}", p.names.ty(t)),
    }
}
