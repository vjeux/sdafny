//! Follows every reference through a function. A reference that no frame of this function has is lost as soon as something runs that can collect, and must not be used after that.
//!
//! Nothing has to be said about who keeps an argument. For each function this works out which arguments it still uses behind something that can collect, without keeping them itself. Its callers have to keep those, or their callers. So all functions are looked at again until nothing changes.

use crate::parse::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};

type Par = (u8, String);
/// What is known about one reference, whatever has it. Number 0 is null, or an object of the program itself that is never freed.
#[derive(Clone, Default, PartialEq, Debug)]
struct C {
    own: bool,
    /// It was read as a number, so it may be none.
    weak: bool,
    /// It was read as a number that is no place of an object.
    num: bool,
    /// Lost: the part that this function got itself, and the arguments.
    lost: bool,
    par: BTreeSet<Par>,
    gone: BTreeSet<Par>,
    /// An address that was worked out from a number. A frame that has it does not keep the object: the collector only knows those that begin at an even word.
    loose: bool,
    /// The line of the first collection that nobody kept it through.
    since: u32,
    /// The places in frames that have it, whichever way the program came here. Null needs none.
    kept: BTreeSet<Slot>,
}
/// The variable that a frame begins at, and the word in it.
type Slot = (u32, u64);
impl C {
    /// One of the two, and nobody knows which.
    fn or(&self, b: &C) -> C {
        C {
            own: self.own || b.own,
            weak: self.weak && b.weak,
            num: self.num && b.num,
            loose: self.loose || b.loose,
            lost: self.lost || b.lost,
            par: self.par.union(&b.par).cloned().collect(),
            gone: self.gone.union(&b.gone).cloned().collect(),
            since: if self.since == 0 || b.since != 0 && b.since < self.since { b.since } else { self.since },
            kept: self.kept.intersection(&b.kept).copied().collect(),
        }
    }
}
#[derive(Clone, Default, PartialEq)]
struct St {
    loc: BTreeMap<(u32, String), u32>,
    cls: Vec<C>,
    /// What the variables `go`, `way1` and `door1` have. The translator leaves loops and blocks with them, so they say which way the program came.
    flags: BTreeMap<u32, i64>,
}
/// What a function gives back.
#[derive(Clone, PartialEq, Debug)]
pub struct Ret {
    /// Always this argument.
    arg: Option<Par>,
    /// Only a number, whether it is sure to be no place, and whether it may be the place of something that was freed.
    weak: bool,
    num: bool,
    lost: bool,
    loose: bool,
}
#[derive(Clone, Default, PartialEq)]
pub struct Sum {
    pub gc: bool,
    pub need: BTreeSet<Par>,
    /// The same for an address that no frame can keep.
    pub need2: BTreeSet<Par>,
    /// Arguments that are numbers, and used as the place of an object.
    pub deref: BTreeSet<u8>,
    pub ret: BTreeMap<String, Ret>,
    /// What lent references are afterwards: always that argument, and whether no frame can keep it.
    pub outs: BTreeMap<Par, (Option<Par>, bool)>,
    /// Lent numbers that come back as places of objects which may have been freed.
    pub spoiled: BTreeSet<Par>,
}
pub struct World {
    pub sums: HashMap<String, Sum>,
    pub structs: HashMap<String, Vec<(String, String)>>,
    /// For the functions of the system, which arguments are places in the memory of the program.
    pub system: HashMap<String, Vec<bool>>,
    /// Types of arguments, which of them are lent, and the type of the result.
    pub sigs: HashMap<String, (Vec<(String, bool)>, String)>,
}
/// All that is known of a function.
pub struct Seen {
    pub sum: Sum,
    pub errors: BTreeSet<(u32, String)>,
    pub unknown: BTreeSet<String>,
    pub calls: BTreeSet<String>,
    pub why: Vec<(Par, u32, String)>,
}
impl Seen {
    pub fn clean(&self) -> bool {
        self.errors.is_empty() && self.sum.need.is_empty() && self.sum.spoiled.is_empty() && !self.sum.ret.values().any(|r| r.lost)
    }
}
#[derive(Clone, Default)]
struct V {
    at: Vec<(String, u32)>,
    ty: String,
}

/// Numbers that can be the place of an object, or a pointer into one.
fn number(t: &str) -> bool {
    matches!(t, "u32" | "u64" | "i64")
}
/// A variable, or a part of one.
fn plain(e: &E) -> bool {
    match e {
        E::Var(_) => true,
        E::Field(o, _) => plain(o),
        _ => false,
    }
}
fn base(t: &str) -> &str {
    t.split('<').next().unwrap()
}
impl World {
    /// Where the references of a type are.
    pub fn refs(&self, t: &str) -> Vec<(String, bool)> {
        if number(t) {
            return vec![(String::new(), true)];
        }
        if t.starts_with("Vec<") || t.starts_with('[') {
            let of = t.trim_start_matches("Vec").trim_start_matches(['<', '[']).trim_end_matches(['>', ']']);
            return if number(of) || !self.refs(of).is_empty() { vec![("[]".into(), true)] } else { vec![] };
        }
        match t {
            "RuntimeType" | "VM" | "Th" | "" => return vec![],
            "Ex" => return vec![("v".into(), false)],
            "Loc" => return vec![("o".into(), false)],
            _ => {}
        }
        let Some(f) = self.structs.get(t) else { return vec![] };
        if f.len() == 1 && f[0].0 == "r" && f[0].1 == "u32" {
            return vec![("r".into(), false)];
        }
        // Numbers in other structs are only numbers.
        f.iter().filter(|x| !number(&x.1)).flat_map(|(n, t)| self.refs(t.strip_prefix('[').and_then(|t| t.strip_suffix(']')).unwrap_or(t)).into_iter().map(move |(p, w)| (format!("{n}.{p}"), w))).collect()
    }
}

fn join(a: &St, b: &St) -> St {
    let flags = a.flags.iter().filter(|(k, v)| b.flags.get(k) == Some(v)).map(|(k, v)| (*k, *v)).collect();
    let mut r = St { cls: vec![C::default()], flags, ..Default::default() };
    let mut ids: HashMap<(u32, u32), u32> = HashMap::from([((0, 0), 0)]);
    let mut pair = |x: u32, y: u32, cls: &mut Vec<C>| {
        *ids.entry((x, y)).or_insert_with(|| {
            let (p, q) = (&a.cls[x as usize], &b.cls[y as usize]);
            // Null needs nobody to keep it.
            cls.push(if x == 0 { q.clone() } else if y == 0 { p.clone() } else { p.or(q) });
            cls.len() as u32 - 1
        })
    };
    for k in a.loc.keys().chain(b.loc.keys()).collect::<BTreeSet<_>>() {
        let i = pair(a.loc.get(k).copied().unwrap_or(0), b.loc.get(k).copied().unwrap_or(0), &mut r.cls);
        r.loc.insert(k.clone(), i);
    }
    r
}
/// One more way to come to a place. Ways with the same flags are one. If there are too many, all of them are one: then the answer is true.
fn add(to: &mut Vec<St>, s: &St, most: usize) -> bool {
    match to.iter_mut().find(|t| t.flags == s.flags) {
        Some(t) => *t = join(t, s),
        None => to.push(join(s, s)),
    }
    if to.len() <= most {
        return false;
    }
    let one = to.iter().skip(1).fold(to[0].clone(), |a, b| join(&a, b));
    *to = vec![one];
    true
}
/// Arguments that are never the place of an object: how much memory somebody wants, and how far behind the beginning of an object something lies.
const NUMBERS: [(&str, usize); 13] = [("alloc", 1), ("allocFinal", 1), ("allocAny", 1), ("allocSlow", 1), ("allocLarge", 1), ("Th.collectFor", 1), ("Th.place", 1), ("elsewhere", 0), ("elsewhere", 1), ("newArr", 1), ("newString", 0), ("room", 0), ("ptrTo", 1)];
fn no_place(f: &str, i: usize) -> bool {
    // Which element of an array: `VM.elemU`, `VM.setU`.
    let element = |p: &str| f.strip_prefix(p).is_some_and(|l| l.len() == 1 && l.bytes().all(|b| b.is_ascii_uppercase()));
    NUMBERS.contains(&(f, i)) || i == 2 && (element("VM.elem") || element("VM.set"))
}
/// The type of a view of the whole heap.
const MEMORY: &str = "(the heap)";

struct Loop {
    depth: usize,
    temps: u32,
    out: Vec<St>,
    next: Vec<St>,
}
pub struct Look<'a> {
    w: &'a World,
    /// How many ways to a place are told apart.
    most: usize,
    st: St,
    dead: bool,
    /// Variables in scope, with their types. The place in this list is their number.
    env: Vec<(String, String)>,
    temps: u32,
    loops: Vec<Loop>,
    /// For each `try` around: how many variables and waiting values it knows, and what is known where something in it fails.
    tries: Vec<(usize, u32, Vec<St>)>,
    line: u32,
    me: Sum,
    lent: Vec<u32>,
    pub errors: BTreeSet<(u32, String)>,
    pub unknown: BTreeSet<String>,
    frames: HashMap<u32, u64>,
    /// Places that `stackalloc` has for itself.
    rooms: BTreeSet<Slot>,
    /// Words of a frame that the collector does not look at: numbers that others have the address of.
    plain: Vec<(u32, u64, u64)>,
    ret: String,
    /// Whom it calls.
    pub calls: BTreeSet<String>,
    /// Why it needs an argument behind a collection: the line, and what for.
    pub why: Vec<(Par, u32, String)>,
}
const TEMP: u32 = 1 << 30;

impl<'a> Look<'a> {
    pub fn fun(w: &'a World, f: &Fun, most: usize, loose: bool) -> Seen {
        let st = St { cls: vec![C::default()], ..Default::default() };
        let mut l = Look { w, most, st, dead: false, env: vec![], temps: 0, loops: vec![], tries: vec![], line: f.line, me: Sum::default(), lent: vec![], errors: BTreeSet::new(), unknown: BTreeSet::new(), frames: HashMap::new(), rooms: BTreeSet::new(), plain: vec![], ret: f.ret.clone(), calls: BTreeSet::new(), why: vec![] };
        // While a thread is outside, others can collect.
        l.me.gc = matches!(f.name.as_str(), "Th.outside" | "Th.inside" | "Th.collectFor");
        for (i, p) in f.params.iter().enumerate() {
            let num = no_place(&f.name, i);
            let at = w.refs(&p.ty).into_iter().map(|(q, weak)| (q.clone(), l.new(C { weak, num, loose, par: BTreeSet::from([(i as u8, q)]), ..Default::default() }))).collect();
            l.declare(&p.name, V { at, ty: p.ty.clone() });
            if p.lent && p.ty != "Th" {
                l.lent.push(i as u32);
            }
        }
        let st = std::mem::take(&mut l.st);
        if f.ret.is_empty() {
            for s in l.run(&f.body, vec![st]) {
                l.st = s;
                l.dead = false;
                l.back(V::default());
            }
        } else if let Some((last, init)) = f.body.split_last() {
            let all = l.steps(init, vec![st]);
            let n = l.env.len();
            for s in all {
                l.env.truncate(n);
                l.st = s;
                l.dead = false;
                l.line = last.line;
                let v = l.stm(&last.k);
                if !l.dead {
                    l.back(v);
                }
            }
        }
        // Nobody comes back from there: the program ends.
        l.me.gc &= f.name != "Th.overflown";
        Seen { sum: l.me, errors: l.errors, unknown: l.unknown, calls: l.calls, why: l.why }
    }
    fn new(&mut self, c: C) -> u32 {
        self.st.cls.push(c);
        self.st.cls.len() as u32 - 1
    }
    fn own(&mut self, ty: &str) -> V {
        let at = self.w.refs(ty).into_iter().map(|(p, weak)| (p, self.new(C { own: true, weak, ..Default::default() }))).collect();
        V { at, ty: ty.into() }
    }
    fn put(&mut self, k: u32, v: &V) {
        let old: Vec<_> = self.st.loc.range((k, String::new())..(k + 1, String::new())).map(|x| x.0.clone()).collect();
        old.iter().for_each(|o| { self.st.loc.remove(o); });
        for (p, c) in &v.at {
            self.st.loc.insert((k, p.clone()), *c);
        }
    }
    fn get(&self, k: u32) -> Vec<(String, u32)> {
        self.st.loc.range((k, String::new())..(k + 1, String::new())).map(|((_, p), c)| (p.clone(), *c)).collect()
    }
    fn declare(&mut self, n: &str, v: V) {
        let k = self.env.len() as u32;
        self.put(k, &v);
        self.env.push((n.into(), v.ty));
    }
    fn var(&self, n: &str) -> Option<usize> {
        self.env.iter().rposition(|e| e.0 == n)
    }
    /// Values that wait while something else is worked out.
    fn hold(&mut self, v: &V) -> u32 {
        self.temps += 1;
        self.put(TEMP + self.temps, v);
        TEMP + self.temps
    }
    fn cut(s: &mut St, n: usize, t: u32) {
        s.loc.retain(|k, _| (k.0 as usize) < n || k.0 >= TEMP && k.0 <= TEMP + t);
        s.cls.iter_mut().for_each(|c| c.kept.retain(|k| (k.0 as usize) < n));
        s.flags.retain(|k, _| (*k as usize) < n);
    }
    fn leave(&mut self, n: usize) {
        self.env.truncate(n);
        Self::cut(&mut self.st, n, self.temps);
    }
    /// Forgets the values that waited since then.
    fn drop(&mut self, t: u32) {
        self.temps = t;
        self.st.loc.retain(|k, _| k.0 <= TEMP + t);
    }
    fn say(&mut self, s: String) {
        self.errors.insert((self.line, s));
    }
    /// A reference is needed here.
    fn used(&mut self, c: u32, what: &str) {
        if self.dead {
            return;
        }
        let c = self.st.cls[c as usize].clone();
        if c.lost {
            self.say(format!("{what} is used, but may have been freed in line {}", c.since));
        }
        self.needs(c.gone, what);
    }
    fn used_as_place(&mut self, v: &V, what: &str) {
        for (p, c) in &v.at {
            if p.is_empty() {
                if self.st.cls[*c as usize].num {
                    self.say(format!("{what} was read as a number"));
                }
                for (i, q) in self.st.cls[*c as usize].par.clone() {
                    if q.is_empty() {
                        self.me.deref.insert(i);
                    }
                }
                self.used(*c, what);
            }
        }
    }
    fn collect(&mut self) {
        self.me.gc = true;
        for c in self.st.cls.iter_mut().skip(1).filter(|c| c.kept.is_empty()) {
            c.lost |= c.own;
            c.gone = c.par.clone();
            if c.since == 0 {
                c.since = self.line;
            }
        }
    }
    /// Another object at this place of the frame.
    fn keep(&mut self, k: Slot, c: u32) {
        if self.rooms.contains(&k) {
            self.say(format!("place {} is the one of a `stackalloc`", k.1));
        }
        // It is there already. Then all that is known to be there stays.
        let loose = self.st.cls[c as usize].loose;
        if !loose && self.st.cls[c as usize].kept.contains(&k) {
            return;
        }
        self.st.cls.iter_mut().for_each(|c| { c.kept.remove(&k); });
        if c != 0 && !loose {
            self.st.cls[c as usize].kept.insert(k);
        }
    }
    fn unframe(&mut self, v: u32) {
        self.st.cls.iter_mut().for_each(|c| c.kept.retain(|k| k.0 != v));
    }
    fn needs(&mut self, l: BTreeSet<Par>, by: &str) {
        for p in l {
            if self.me.need.insert(p.clone()) {
                self.why.push((p, self.line, by.to_string()));
            }
        }
    }
    fn fails(&mut self) {
        if self.dead {
            return;
        }
        if let Some((n, k, t)) = self.tries.last_mut() {
            let mut s = self.st.clone();
            Self::cut(&mut s, *n, *k);
            add(t, &s, self.most);
        }
    }
    /// The function gives its result back.
    fn back(&mut self, mut v: V) {
        let known = self.w.refs(&self.ret);
        v.at.retain(|p| known.iter().any(|k| k.0 == p.0));
        for (p, c) in &v.at {
            let k = self.st.cls[*c as usize].clone();
            if !k.weak {
                self.used(*c, "the result");
            }
            if *c == 0 {
                continue;
            }
            let arg = if !k.own && k.par.len() == 1 { k.par.first().cloned() } else { None };
            let mut r = Ret { arg, weak: k.weak, num: k.num, loose: k.loose, lost: k.weak && !k.num && (k.lost || !k.gone.is_empty()) };
            if let Some(h) = self.me.ret.get(p) {
                r = Ret { arg: r.arg.filter(|a| h.arg.as_ref() == Some(a)), weak: r.weak && h.weak, num: r.num && h.num, lost: r.lost || h.lost, loose: r.loose || h.loose };
            }
            self.me.ret.insert(p.clone(), r);
        }
        for k in self.lent.clone() {
            for (p, c) in self.get(k) {
                if c != 0 {
                    let x = &self.st.cls[c as usize];
                    let arg = if !x.own && x.par.len() == 1 { x.par.first().cloned() } else { None };
                    let new = match self.me.outs.get(&(k as u8, p.clone())) { Some(h) => (arg.filter(|a| h.0.as_ref() == Some(a)), x.loose || h.1), None => (arg, x.loose) };
                    self.me.outs.insert((k as u8, p.clone()), new);
                }
                let x = &self.st.cls[c as usize];
                if !x.weak {
                    self.used(c, "an argument that goes back");
                } else if x.lost || !x.gone.is_empty() {
                    self.me.spoiled.insert((k as u8, p));
                }
            }
        }
        self.dead = true;
    }

    /// Runs a block, from each way to come to it.
    fn run(&mut self, b: &[S], from: Vec<St>) -> Vec<St> {
        let most = self.most;
        let (n, temps) = (self.env.len(), self.temps);
        let mut out = vec![];
        for mut s in self.steps(b, from) {
            Self::cut(&mut s, n, temps);
            add(&mut out, &s, most);
        }
        self.env.truncate(n);
        self.temps = temps;
        out
    }
    /// The same, and the variables of the block stay.
    fn steps(&mut self, b: &[S], from: Vec<St>) -> Vec<St> {
        let most = self.most;
        let temps = self.temps;
        let mut now = from;
        for s in b {
            if now.is_empty() {
                break;
            }
            self.temps = temps;
            self.line = s.line;
            let mut next = vec![];
            for mut o in self.many(&s.k, now) {
                o.loc.retain(|k, _| k.0 <= TEMP + temps);
                add(&mut next, &o, most);
            }
            now = next;
        }
        self.temps = temps;
        now
    }
    /// Does something for each way that leads here. What it declares stays.
    fn each(&mut self, from: Vec<St>, mut f: impl FnMut(&mut Self)) -> Vec<St> {
        let most = self.most;
        let (n, temps, line) = (self.env.len(), self.temps, self.line);
        let mut out = vec![];
        for s in from {
            self.env.truncate(n);
            self.temps = temps;
            self.line = line;
            self.st = s;
            self.dead = false;
            f(self);
            if !self.dead {
                add(&mut out, &self.st, most);
            }
        }
        out
    }
    /// All ways that lead behind a statement. The ways to it stay together, so that a loop inside of another one is not looked at once for each of them.
    fn many(&mut self, k: &K, from: Vec<St>) -> Vec<St> {
        let most = self.most;
        let mut out = vec![];
        match k {
            K::Do(E::If(c, a, b)) => {
                let mut to = [vec![], vec![]];
                self.each(from, |l| {
                    l.expr(c);
                    if !l.dead {
                        let way = l.decide(c);
                        for i in [0, 1] {
                            if way != Some(i == 1) {
                                add(&mut to[i], &l.st, most);
                            }
                        }
                    }
                });
                for (b, l) in [a, b].into_iter().zip(to) {
                    self.run(b, l).iter().for_each(|s| { add(&mut out, s, most); });
                }
            }
            K::Do(E::Match(c, arms)) => {
                let mut to: Vec<Vec<St>> = arms.iter().map(|_| vec![]).collect();
                self.each(from, |l| {
                    l.expr(c);
                    if !l.dead {
                        for i in l.arms(c, arms) {
                            add(&mut to[i], &l.st, most);
                        }
                    }
                });
                for (a, l) in arms.iter().zip(to) {
                    self.run(&a.1, l).iter().for_each(|s| { add(&mut out, s, most); });
                }
            }
            K::Do(E::Block(b)) => out = self.run(b, from),
            K::Do(E::Try(a, n, b)) => {
                let d = self.env.len();
                self.tries.push((d, self.temps, vec![]));
                out = self.run(a, from);
                let l = self.tries.pop().unwrap().2;
                let l = self.each(l, |l| {
                    let x = l.own("Ex");
                    l.declare(n, x);
                });
                for mut s in self.run(b, l) {
                    Self::cut(&mut s, d, self.temps);
                    add(&mut out, &s, most);
                }
                self.env.truncate(d);
            }
            K::While(c, b) => out = self.repeat(Some(c), b, from),
            K::Loop(b) => out = self.repeat(None, b, from),
            K::For(n, e, b) => {
                let d = self.env.len();
                let l = self.each(from, |l| {
                    let v = l.expr(e);
                    let k: Vec<_> = v.at.iter().filter(|p| p.0 == "[]").map(|p| (String::new(), p.1)).collect();
                    l.declare("(all)", V { at: k, ty: "u32".into() });
                });
                let mut inner = vec![S { line: self.line, k: K::Let(n.clone(), "u32".into(), E::Var("(all)".into())) }];
                inner.extend(b.iter().cloned());
                // A condition that can be false.
                out = self.repeat(Some(&E::Plain), &inner, l);
                out.iter_mut().for_each(|s| Self::cut(s, d, self.temps));
                self.env.truncate(d);
            }
            _ => out = self.each(from, |l| { l.stm(k); }),
        }
        out
    }
    /// What a condition is, if the flags say so.
    fn decide(&self, c: &E) -> Option<bool> {
        let E::Eq(a, b) = c else { return None };
        let (E::Var(n), E::Num(k)) = (&**a, &**b) else { return None };
        Some(*self.st.flags.get(&(self.var(n)? as u32))? == k.parse::<i64>().ok()?)
    }
    /// Which arms can run.
    fn arms(&mut self, c: &E, l: &[(Pat, Vec<S>)]) -> Vec<usize> {
        if let E::Var(n) = c {
            if let Some(k) = self.var(n) {
                // `way1` says once where a `finally` goes on, and gets a new value before the next time.
                let v = if n.starts_with("way") { self.st.flags.remove(&(k as u32)) } else { self.st.flags.get(&(k as u32)).copied() };
                if let Some(v) = v {
                    if let Some(i) = l.iter().position(|a| a.0.nums.contains(&v)) {
                        return vec![i];
                    }
                    return (0..l.len()).filter(|i| l[*i].0.other).collect();
                }
            }
        }
        (0..l.len()).collect()
    }
    /// From here on it does not matter any more which way the program came.
    fn merge(&mut self, l: Vec<St>) {
        self.dead = l.is_empty();
        if let Some(s) = l.into_iter().reduce(|a, b| join(&a, &b)) {
            self.st = s;
        }
    }
    /// A block whose last expression is a value.
    fn block(&mut self, b: &[S]) -> V {
        let most = self.most;
        let Some((last, init)) = b.split_last() else { return V::default() };
        let (n, temps) = (self.env.len(), self.temps);
        let st = std::mem::take(&mut self.st);
        let all = self.steps(init, vec![st]);
        let m = self.env.len();
        let t = TEMP + temps + 1;
        let mut out = vec![];
        let mut ty = String::new();
        for s in all {
            self.env.truncate(m);
            self.temps = temps + 1;
            self.st = s;
            self.dead = false;
            self.line = last.line;
            let v = self.stm(&last.k);
            if !self.dead {
                self.put(t, &v);
                if !v.ty.is_empty() {
                    ty = v.ty;
                }
                Self::cut(&mut self.st, n, temps + 1);
                add(&mut out, &self.st, most);
            }
        }
        self.env.truncate(n);
        self.merge(out);
        let at = if self.dead { vec![] } else { self.get(t) };
        self.drop(temps);
        V { at, ty }
    }
    fn stm(&mut self, k: &K) -> V {
        match k {
            K::Let(n, t, e) => {
                let mut v = self.expr(e);
                if let [n] = n.as_slice() {
                    if !t.is_empty() && v.ty != MEMORY {
                        v.ty = t.clone();
                        let known = self.w.refs(t);
                        v.at.retain(|p| known.iter().any(|k| k.0 == p.0));
                    }
                    // A number that the frame begins at.
                    if let E::Call(c, a, _) = e {
                        if c == "th.enter" {
                            if let Some((_, E::Num(x))) = a.first() {
                                self.frames.insert(self.env.len() as u32, x.parse().unwrap_or(0));
                            }
                        }
                    }
                    self.flag(self.env.len() as u32, n, e);
                    if v.at.is_empty() {
                        v.at = self.w.refs(&v.ty).into_iter().map(|p| (p.0, 0)).collect();
                    }
                    self.declare(n, v);
                } else {
                    n.iter().for_each(|n| self.declare(n, V::default()));
                }
            }
            K::Set(to, op, e) => {
                let v = self.expr(e);
                if let E::Field(o, f) = to {
                    if f == "sp" && matches!(&**o, E::Var(x) if x == "th") {
                        if let E::Var(sf) = e {
                            if let Some(k) = self.var(sf) {
                                self.unframe(k as u32);
                            }
                        }
                        return V::default();
                    }
                }
                if *op {
                    return V::default();
                }
                let mut path = vec![];
                let mut at = to;
                loop {
                    match at {
                        E::Field(o, f) => { path.push(f.clone()); at = o }
                        E::Index(o, i) => {
                            let t = self.hold(&v);
                            self.expr(i);
                            let v = V { at: self.get(t), ty: String::new() };
                            if let E::Var(n) = &**o {
                                if let Some(k) = self.var(n) {
                                    self.add(k as u32, &v);
                                }
                            }
                            return V::default();
                        }
                        E::Var(n) => {
                            let Some(k) = self.var(n) else { break };
                            path.reverse();
                            let p = path.join(".");
                            if p.is_empty() {
                                self.flag(k as u32, n, e);
                                let ty = self.env[k].1.clone();
                                if !ty.is_empty() {
                                    let known = self.w.refs(&ty);
                                    let at = known.iter().map(|x| (x.0.clone(), v.at.iter().find(|p| p.0 == x.0).map_or(0, |p| p.1))).collect();
                                    self.put(k as u32, &V { at, ty });
                                    break;
                                }
                                self.put(k as u32, &v);
                                if v.at.is_empty() {
                                    for (q, _) in self.w.refs(&self.env[k].1.clone()) {
                                        self.st.loc.insert((k as u32, q), 0);
                                    }
                                }
                            } else {
                                for (q, _) in self.get(k as u32) {
                                    if q.starts_with(&p) {
                                        self.st.loc.insert((k as u32, q), 0);
                                    }
                                }
                                for (q, c) in &v.at {
                                    self.st.loc.insert((k as u32, if q.is_empty() { p.clone() } else { format!("{p}.{q}") }), *c);
                                }
                            }
                            break;
                        }
                        _ => break,
                    }
                }
            }
            K::Do(e) => return self.expr(e),
            K::While(..) | K::Loop(_) | K::For(..) => {
                let st = std::mem::take(&mut self.st);
                let l = self.many(k, vec![st]);
                self.merge(l);
            }
        }
        V::default()
    }
    fn flag(&mut self, k: u32, n: &str, e: &E) {
        let is = n == "go" || ["way", "door"].iter().any(|p| n.strip_prefix(p).is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())));
        match e {
            E::Num(v) if is && v.parse::<i64>().is_ok() => { self.st.flags.insert(k, v.parse().unwrap()); }
            _ => { self.st.flags.remove(&k); }
        }
    }
    /// Puts something into a list. What is known of the list holds for all that is in it.
    fn add(&mut self, k: u32, v: &V) {
        let Some((_, c)) = v.at.iter().find(|p| p.0.is_empty() || p.0 == "[]") else { return };
        let key = (k, "[]".to_string());
        let had = self.st.loc.get(&key).copied().unwrap_or(0);
        let (a, b) = (self.st.cls[had as usize].clone(), self.st.cls[*c as usize].clone());
        let n = self.new(C { weak: true, ..if had == 0 { b } else if *c == 0 { a } else { a.or(&b) } });
        self.st.loc.insert(key, n);
    }
    fn repeat(&mut self, c: Option<&E>, b: &[S], from: Vec<St>) -> Vec<St> {
        let most = self.most;
        let (depth, temps) = (self.env.len(), self.temps);
        let mut head = vec![];
        from.iter().for_each(|s| { add(&mut head, s, most); });
        let mut todo = head.clone();
        let mut out = vec![];
        let mut few = most;
        while !todo.is_empty() {
            let mut l = Loop { depth, temps, out: vec![], next: vec![] };
            let inside = self.each(todo, |x| {
                if let Some(c) = c {
                    x.expr(c);
                    x.drop(temps);
                    if !matches!(c, E::Var(x) if x == "true") && !x.dead {
                        add(&mut l.out, &x.st, most);
                    }
                }
            });
            self.temps = temps;
            self.loops.push(l);
            let ends = self.run(b, inside);
            let l = self.loops.pop().unwrap();
            l.out.iter().for_each(|s| { add(&mut out, s, most); });
            let mut new = head.clone();
            for s in l.next.iter().chain(&ends) {
                // Once there were too many ways, it stays at one. So this ends.
                if add(&mut new, s, few) {
                    few = 1;
                }
            }
            todo = new.iter().filter(|s| !head.contains(s)).cloned().collect();
            head = new;
        }
        out
    }
    /// Two ways, and what each of them gives.
    fn ways(&mut self, l: Vec<&dyn Fn(&mut Self) -> V>) -> V {
        let most = self.most;
        let from = self.st.clone();
        self.temps += 1;
        let t = TEMP + self.temps;
        let mut out = vec![];
        let mut ty = String::new();
        for f in l {
            self.st = from.clone();
            self.dead = false;
            let v = f(self);
            self.drop(t - TEMP);
            if !self.dead {
                self.put(t, &v);
                if !v.ty.is_empty() {
                    ty = v.ty;
                }
                add(&mut out, &self.st, most);
            }
        }
        self.st = from;
        self.merge(out);
        V { at: if self.dead { vec![] } else { self.get(t) }, ty }
    }

    fn expr(&mut self, e: &E) -> V {
        let most = self.most;
        if self.dead {
            return V::default();
        }
        match e {
            E::Plain | E::Num(_) => V::default(),
            E::Var(n) => match self.var(n) {
                Some(k) => V { at: self.get(k as u32), ty: self.env[k].1.clone() },
                None => V::default(),
            },
            E::Field(o, f) => {
                let v = self.expr(o);
                // The memory that a thread has for its next objects, and its frames.
                if v.ty == "Th" {
                    return V { at: vec![(String::new(), self.new(C::default()))], ty: "u32".into() };
                }
                let ty = self.w.structs.get(base(&v.ty)).and_then(|s| s.iter().find(|x| x.0 == *f)).map(|x| x.1.clone()).unwrap_or_default();
                let at = v.at.iter().filter_map(|(p, c)| if p == f { Some((String::new(), *c)) } else { p.strip_prefix(f.as_str())?.strip_prefix('.').map(|p| (p.to_string(), *c)) }).collect();
                V { at, ty }
            }
            E::Make(n, f) => {
                let l: Vec<(String, u32)> = f.iter().map(|(k, e)| { let v = self.expr(e); (k.clone(), self.hold(&v)) }).collect();
                let mut at = vec![];
                for (k, t) in l {
                    for (p, c) in self.get(t) {
                        if p.is_empty() && !matches!(k.as_str(), "r" | "o" | "v") {
                            continue;
                        }
                        // As the place of an object it is a reference.
                        if p.is_empty() && k == "r" && self.st.cls[c as usize].weak && n != "RuntimeType" {
                            self.used_as_place(&V { at: vec![(String::new(), c)], ty: String::new() }, "an object");
                        }
                        at.push((if p.is_empty() { k.clone() } else { format!("{k}.{p}") }, c));
                    }
                }
                V { at, ty: n.clone() }
            }
            E::List(l) => {
                let t: Vec<u32> = l.iter().map(|e| { let v = self.expr(e); self.hold(&v) }).collect();
                let mut at = vec![];
                for t in t {
                    at.extend(self.get(t).into_iter().map(|(p, c)| (if p.is_empty() { "[]".into() } else { p }, c)));
                }
                V { at, ty: String::new() }
            }
            E::Minus(a, b) => {
                let l = [&**a, &**b].map(|e| { let v = self.expr(e); self.hold(&v) });
                let [a, b] = l.map(|t| self.get(t).into_iter().find(|p| p.0.is_empty()).map_or(0, |p| p.1));
                let place = |c: u32| c != 0 && !self.st.cls[c as usize].num;
                let sure = |c: u32| place(c) && !self.st.cls[c as usize].weak;
                // The distance between two places of an object is a number. If only one of them is sure to be a place, the other one is the number.
                let c = if place(a) && place(b) && sure(a) == sure(b) { 0 } else if place(a) && !sure(b) { a } else { b };
                V { at: vec![(String::new(), c)], ty: "u32".into() }
            }
            E::Times(l) => {
                l.iter().for_each(|e| { self.expr(e); });
                V { at: vec![(String::new(), 0)], ty: "u32".into() }
            }
            E::Op(l) => {
                let t: Vec<u32> = l.iter().map(|e| { let v = self.expr(e); self.hold(&v) }).collect();
                // A place in an object: behind its beginning.
                let all: Vec<u32> = t.into_iter().filter_map(|t| self.get(t).into_iter().find(|p| p.0.is_empty() && p.1 != 0)).map(|p| p.1).collect();
                let places: Vec<u32> = all.iter().copied().filter(|c| !self.st.cls[*c as usize].num).collect();
                let sure: Vec<u32> = places.iter().copied().filter(|c| !self.st.cls[*c as usize].weak).collect();
                let c = match (sure.as_slice(), places.as_slice()) {
                    ([c], _) | ([], [c]) => *c,
                    // Each of the numbers can be the one that an object begins at.
                    ([], [_, ..]) => {
                        let l: Vec<C> = places.iter().map(|c| self.st.cls[*c as usize].clone()).collect();
                        self.new(l.into_iter().reduce(|a, b| a.or(&b)).unwrap())
                    }
                    // With numbers only, it stays one.
                    ([], []) => all.first().copied().unwrap_or(0),
                    _ => 0,
                };
                V { at: vec![(String::new(), c)], ty: "u32".into() }
            }
            E::Eq(a, b) => {
                self.compare(&[a, b]);
                V { at: vec![], ty: "bool".into() }
            }
            E::Test(l) => {
                self.compare(&l.iter().collect::<Vec<_>>());
                V::default()
            }
            E::Index(a, i) => {
                let v = self.expr(a);
                let t = self.hold(&v);
                let k = self.expr(i);
                if v.ty == MEMORY {
                    self.used_as_place(&k, "the place of an object");
                }
                let at = self.get(t).into_iter().filter_map(|(p, c)| if p == "[]" { Some((String::new(), c)) } else { None }).collect::<Vec<_>>();
                // Each element is one of many, so it is not the same as another one.
                let at = at.into_iter().map(|(p, c)| { let k = self.st.cls[c as usize].clone(); let c = if c == 0 { 0 } else { self.new(k) }; (p, c) }).collect();
                V { at, ty: "u32".into() }
            }
            E::Short(a, b) => {
                self.expr(a);
                self.ways(vec![&|_: &mut Self| V::default(), &|s: &mut Self| { s.expr(b); V::default() }])
            }
            E::Else(a, b) => {
                let v = self.expr(a);
                let t = self.hold(&v);
                self.ways(vec![&|s: &mut Self| V { at: s.get(t), ty: v.ty.clone() }, &|s: &mut Self| s.expr(b)])
            }
            E::Up(a) => {
                let v = self.expr(a);
                self.fails();
                v
            }
            E::If(c, a, b) => {
                self.expr(c);
                match self.decide(c) {
                    Some(true) => self.block(a),
                    Some(false) => self.block(b),
                    None => self.ways(vec![&|s: &mut Self| s.block(a), &|s: &mut Self| s.block(b)]),
                }
            }
            E::Match(c, l) => {
                self.expr(c);
                if self.dead {
                    return V::default();
                }
                let f: Vec<Box<dyn Fn(&mut Self) -> V>> = self.arms(c, l).into_iter().map(|i| Box::new(move |s: &mut Self| s.block(&l[i].1)) as Box<dyn Fn(&mut Self) -> V>).collect();
                self.ways(f.iter().map(|f| &**f).collect())
            }
            E::Block(b) => self.block(b),
            E::Try(a, n, b) => {
                let d = self.env.len();
                self.tries.push((d, self.temps, vec![]));
                let v = self.block(a);
                let t = self.tries.pop().unwrap().2;
                self.temps += 1;
                let k = TEMP + self.temps;
                let mut out = vec![];
                let mut ty = v.ty.clone();
                if !self.dead {
                    self.put(k, &v);
                    out.push(self.st.clone());
                }
                for s in t {
                    self.st = s;
                    self.dead = false;
                    let x = self.own("Ex");
                    self.declare(n, x);
                    let v = self.block(b);
                    if !self.dead {
                        self.put(k, &v);
                        if ty.is_empty() {
                            ty = v.ty;
                        }
                        Self::cut(&mut self.st, d, self.temps);
                        add(&mut out, &self.st, most);
                    }
                    self.env.truncate(d);
                }
                self.merge(out);
                V { at: if self.dead { vec![] } else { self.get(k) }, ty }
            }
            E::Return(v) => {
                let v = v.as_ref().map(|v| self.expr(v)).unwrap_or_default();
                if !self.dead {
                    self.back(v);
                }
                V::default()
            }
            E::Fail(v) => {
                let v = self.expr(v);
                v.at.iter().for_each(|(_, c)| self.used(*c, "the exception"));
                self.fails();
                self.dead = true;
                V::default()
            }
            E::Break | E::Continue => {
                if let Some(l) = self.loops.last_mut() {
                    let mut s = self.st.clone();
                    Self::cut(&mut s, l.depth, l.temps);
                    add(if matches!(e, E::Break) { &mut l.out } else { &mut l.next }, &s, most);
                }
                self.dead = true;
                V::default()
            }
            E::Call(n, a, line) => {
                let mut p = n.split('.');
                let first = p.next().unwrap();
                if self.var(first).is_some() {
                    let mut o = E::Var(first.to_string());
                    let mut l: Vec<&str> = p.collect();
                    let Some(m) = l.pop() else { return V::default() };
                    l.iter().for_each(|f| o = E::Field(Box::new(o.clone()), f.to_string()));
                    return self.expr(&E::Method(Box::new(o), m.into(), a.clone(), *line));
                }
                self.call(n.clone(), a.iter().collect(), *line)
            }
            E::Method(o, m, a, line) => {
                // Lists of numbers.
                if let (E::Var(n), "push") = (&**o, m.as_str()) {
                    let v = self.expr(&a[0].1);
                    if let Some(k) = self.var(n) {
                        self.add(k as u32, &v);
                    }
                    return V::default();
                }
                if let (E::Field(x, f), "view_of") = (&**o, m.as_str()) {
                    if matches!(&**x, E::Var(n) if n == "vm") && matches!(f.as_str(), "mem" | "wide" | "half" | "byte") {
                        return V { at: vec![], ty: MEMORY.into() };
                    }
                }
                let v = self.expr(o);
                let name = format!("{}.{m}", base(&v.ty));
                if self.w.sums.contains_key(&name) {
                    let path = plain(o);
                    let n = self.env.len();
                    let me = if path { (false, (**o).clone()) } else { self.declare("(me)", v); (false, E::Var("(me)".into())) };
                    let mut l = vec![&me];
                    l.extend(a.iter());
                    let v = self.call(name, l, *line);
                    if path || self.dead {
                        return v;
                    }
                    let t = self.hold(&v);
                    self.leave(n);
                    return V { at: self.get(t), ty: v.ty };
                }
                let t = self.hold(&v);
                a.iter().for_each(|x| { self.expr(&x.1); });
                let at = self.get(t);
                if m == "ref" {
                    return V { at: at.into_iter().map(|p| (String::new(), p.1)).collect(), ty: "u32".into() };
                }
                if matches!(m.as_str(), "to_u32" | "to_u64" | "to_i64" | "view_of" | "to_vec") {
                    return V { at, ty: if m.ends_with("32") || m.ends_with("64") { "u32".into() } else { v.ty } };
                }
                if m.starts_with("to_") {
                    return V::default();
                }
                if !v.ty.is_empty() && self.w.structs.contains_key(base(&v.ty)) && !matches!(base(&v.ty), "Park" | "Mem" | "Gates") {
                    self.unknown.insert(name);
                }
                V::default()
            }
        }
    }
    /// Where an object was, another one can be now. So it has to be there for a comparison, too, except with a number such as 0.
    fn compare(&mut self, l: &[&E]) {
        let t: Vec<u32> = l.iter().map(|e| { let v = self.expr(e); self.hold(&v) }).collect();
        if l.len() > 1 && !l.iter().any(|e| matches!(e, E::Num(_))) {
            for (_, c) in t.into_iter().flat_map(|t| self.get(t)).collect::<Vec<_>>() {
                if !self.st.cls[c as usize].weak {
                    self.used(c, "what is compared");
                }
            }
        }
    }
    fn slot(&self, e: &E) -> Option<(u32, u64)> {
        match e {
            E::Var(n) => Some((self.var(n)? as u32, 0)),
            E::Op(l) => match l.as_slice() {
                [E::Var(n), E::Num(k)] => Some((self.var(n)? as u32, k.parse().ok()?)),
                _ => None,
            },
            _ => None,
        }
    }
    fn call(&mut self, n: String, a: Vec<&(bool, E)>, line: u32) -> V {
        self.line = line;
        let t: Vec<(u32, String)> = a.iter().map(|x| { let v = self.expr(&x.1); (self.hold(&v), v.ty) }).collect();
        if self.dead {
            return V::default();
        }
        self.line = line;
        let args: Vec<V> = t.iter().map(|t| V { at: self.get(t.0), ty: t.1.clone() }).collect();
        if n == "leave" {
            if let E::Var(sf) = &a[1].1 {
                if let Some(k) = self.var(sf) {
                    self.unframe(k as u32);
                }
            }
            return args[0].clone();
        }
        if n == "VM.root" || n == "VM.st" {
            if let Some(k) = self.slot(&a[1].1).filter(|k| n == "VM.root" || self.frames.contains_key(&k.0)) {
                if self.plain.iter().any(|p| p.0 == k.0 && k.1 >= p.1 && k.1 < p.2) {
                    self.say(format!("the collector does not look at place {}", k.1));
                }
                if self.frames.get(&k.0).is_some_and(|n| k.1 >= *n) {
                    self.say(format!("place {} is not in the frame", k.1));
                }
                let c = args[2].at.iter().find(|p| p.0.is_empty()).map_or(0, |p| p.1);
                if c != 0 {
                    self.used(c, "what the frame shall keep");
                }
                self.keep(k, c);
                return V::default();
            }
            if n == "VM.root" {
                self.say("a place in a frame that is not a number".into());
                return V::default();
            }
        }
        // Numbers in the frame: a word that says how many there are, an empty one, and then they come.
        if n == "VM.box" {
            if let (Some(k), E::Op(l)) = (self.slot(&a[1].1), &a[2].1) {
                if let [E::Var(p), E::Num(n)] = l.as_slice() {
                    if p == "FRAME_PLAIN" {
                        self.plain.push((k.0, k.1 + 2, k.1 + 2 + n.parse::<u64>().unwrap_or(0)));
                    }
                }
            }
            return V::default();
        }
        // The system reads and writes where a pointer says.
        if n.starts_with("Os.") {
            let Some(l) = self.w.system.get(&n) else {
                self.unknown.insert(n);
                return V::default();
            };
            for (i, v) in args.iter().enumerate().filter(|a| l.get(a.0) == Some(&true)) {
                self.used_as_place(v, &format!("argument {} of {n}", i + 1));
            }
            return V::default();
        }
        let Some(sum) = self.w.sums.get(&n) else {
            // `NAME.to_u64()`, and `C_Class.to_u64()` with the number of a class
            let of_number = n.starts_with("C_") && n.contains(".to_") || n.split('.').next().unwrap().bytes().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_') && n.contains('.');
            if !of_number && !n.starts_with("std.") && !n.starts_with("Vec.") {
                self.unknown.insert(n);
            }
            return V::default();
        };
        let sum = sum.clone();
        self.calls.insert(n.clone());
        let (params, ret) = self.w.sigs[&n].clone();
        // So has a number that goes into an object, because it can be the place of another one.
        if matches!(n.as_str(), "VM.st" | "VM.stv" | "VM.putL" | "VM.putLv" | "VM.putLat" | "VM.putLatv" | "VM.setL") {
            if let Some((_, c)) = args.last().and_then(|v| v.at.iter().find(|p| p.0.is_empty())) {
                let c = self.st.cls[*c as usize].clone();
                if c.weak && !c.num {
                    if c.lost {
                        self.say(format!("a number from before a collection in line {} goes into an object. If it is no place of another object, `getU` and `putU` are for it", c.since));
                    }
                    self.needs(c.gone, "what goes into an object");
                }
            }
        }
        // What is handed over has to be there.
        for (i, v) in args.iter().enumerate() {
            for (p, c) in &v.at {
                if *c == 0 {
                    continue;
                }
                let k = self.st.cls[*c as usize].clone();
                if p.is_empty() && no_place(&n, i) {
                    continue;
                }
                let place = sum.deref.contains(&(i as u8)) && p.is_empty();
                if place {
                    self.used_as_place(&V { at: vec![(p.clone(), *c)], ty: String::new() }, &format!("argument {} of {n}", i + 1));
                } else if !k.weak {
                    self.used(*c, &format!("argument {} of {n}", i + 1));
                }
                if (if k.loose { &sum.need2 } else { &sum.need }).contains(&(i as u8, p.clone())) && k.kept.is_empty() {
                    if k.own {
                        self.say(format!("argument {} of {n} is needed behind a collection, and nobody keeps it", i + 1));
                    }
                    self.needs(k.par, &format!("argument {} of {n}", i + 1));
                }
            }
        }
        if sum.gc {
            self.collect();
        }
        // These put what they make into the frame. What `room` gives stays there until the function ends, whatever happens meanwhile, if nothing else comes to its place.
        if n == "room" {
            match self.slot(&a[1].1) {
                Some(k) => { self.rooms.insert(k); }
                None => self.say("memory without a place in the frame".into()),
            }
            return V { at: vec![(String::new(), 0)], ty: "u64".into() };
        }
        if n == "VM.hold" {
            let v = self.own("Ex");
            if let Some(k) = self.slot(&a[2].1) {
                self.keep(k, v.at[0].1);
            }
            return v;
        }
        // What is lent has another value now.
        for (i, x) in a.iter().enumerate() {
            if x.0 && params.get(i).is_some_and(|p| p.1 && p.0 != "Th") {
                let new = self.own(&params[i].0);
                let mut path = vec![];
                let mut at = &x.1;
                while let E::Field(o, f) = at {
                    path.push(f.clone());
                    at = o;
                }
                path.reverse();
                if let E::Var(v) = at {
                    if let Some(k) = self.var(v) {
                        for (q, mut c) in new.at {
                            if let Some((arg, loose)) = sum.outs.get(&(i as u8, q.clone())).filter(|_| !q.ends_with("[]")) {
                                // What came in comes back. Whoever gives it back had it to the end.
                                if let Some((j, q2)) = arg {
                                    c = self.get(t[*j as usize].0).into_iter().find(|x| x.0 == *q2).map_or(0, |x| x.1);
                                    if c != 0 {
                                        let k = &mut self.st.cls[c as usize];
                                        (k.lost, k.since) = (false, 0);
                                        k.gone.clear();
                                    }
                                }
                                if *loose && c != 0 && !self.st.cls[c as usize].loose {
                                    let k = self.st.cls[c as usize].clone();
                                    c = self.new(C { loose: true, ..k });
                                }
                            }
                            let p = path.iter().cloned().chain((!q.is_empty()).then_some(q.clone())).collect::<Vec<_>>().join(".");
                            // What was in a list is still there.
                            if q.is_empty() && sum.spoiled.contains(&(i as u8, q.clone())) {
                                let x = &mut self.st.cls[c as usize];
                                (x.lost, x.since) = (true, line);
                            }
                            if q == "[]" {
                                let had = self.st.loc.get(&(k as u32, p.clone())).copied().unwrap_or(0);
                                let had = self.st.cls[had as usize].clone();
                                let x = &mut self.st.cls[c as usize];
                                x.lost |= had.lost || sum.spoiled.contains(&(i as u8, q));
                                x.par = had.par;
                                x.gone = had.gone;
                            }
                            self.st.loc.insert((k as u32, p), c);
                        }
                    }
                }
            }
        }
        let strong = n.starts_with("VM.getL") || n.starts_with("VM.elemL") || matches!(n.as_str(), "alloc" | "allocFinal" | "allocAny" | "allocSlow" | "allocLarge");
        let mut at = vec![];
        for (p, weak) in self.w.refs(&ret) {
            let c = match sum.ret.get(&p) {
                _ if strong => self.new(C { own: true, ..Default::default() }),
                // The same object as an argument. Who gives it back had it to the end.
                Some(Ret { num: true, .. }) => self.new(C { weak: true, num: true, ..Default::default() }),
                Some(Ret { arg: Some((i, q)), lost, .. }) => {
                    let c = self.get(t[*i as usize].0).into_iter().find(|x| x.0 == *q).map_or(0, |x| x.1);
                    if !lost && c != 0 {
                        let k = &mut self.st.cls[c as usize];
                        k.lost = false;
                        k.gone.clear();
                        k.since = 0;
                    }
                    c
                }
                Some(Ret { weak: w, lost, .. }) => { let (weak, since) = (*w && weak, if *lost { line } else { 0 }); self.new(C { own: true, weak, lost: *lost, since, ..Default::default() }) }
                // Nothing yet, or null.
                None if weak => 0,
                None => { self.new(C { own: true, weak, ..Default::default() }) },
            };
            at.push((p, c));
        }
        // An address from a number lies somewhere in an object, and nobody knows where that one begins.
        for (p, c) in at.iter_mut().filter(|x| x.1 != 0) {
            if matches!(n.as_str(), "locOf" | "placeAt" | "placeOf") || n != "Loc.by" && sum.ret.get(p).is_some_and(|r| r.loose) {
                let k = self.st.cls[*c as usize].clone();
                *c = self.new(C { loose: true, ..k });
            }
        }
        // A number from memory, or an address that was worked out from a reference.
        // Nor is the object of a thread lost while it runs: the collector finds it in the table of threads.
        if n == "VM.getU" {
            at = vec![(String::new(), self.new(C { weak: true, num: true, ..Default::default() }))];
        }
        if n == "Th.enter" || n == "Th.look" || n == "VM.t" {
            at = vec![(String::new(), 0)];
        }
        if n.starts_with("VM.ld") && !n.contains("64") {
            // What a frame keeps, read back.
            let kept = self.slot(&a[1].1).filter(|k| n == "VM.ld" && self.frames.contains_key(&k.0)).into_iter().collect();
            at = vec![(String::new(), self.new(C { own: true, weak: true, kept, ..Default::default() }))];
        }
        V { at, ty: ret }
    }
}
