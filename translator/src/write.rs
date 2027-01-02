//! Writes the whole program: a file for each type with its methods, and files with tables for all.

use crate::ir::Op;
use crate::emit::{self, letter, paren, reference, Field};
use crate::layout::{self, HEAD};
use crate::natives::{self, FAILS, OS, TH, VM};
use crate::program::{Slot, *};
use crate::reach::*;
use crate::types::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write;
use std::path::Path;

fn head(fx: u32, ret: &str) -> String {
    let mut s = String::new();
    if ret != "()" {
        write!(s, " -> {ret}").unwrap();
    }
    if fx & OS != 0 {
        s.push_str(" needs { Os }");
    }
    if fx & FAILS != 0 {
        s.push_str(" fails { Ex }");
    }
    s
}
fn ends(fx: u32, define: bool) -> Vec<String> {
    let mut v = vec![];
    if fx & VM != 0 {
        v.push(if define { "vm: VM" } else { "vm" }.to_string());
    }
    if fx & TH != 0 {
        v.push(if define { "mut th: Th" } else { "mut th" }.to_string());
    }
    v
}
fn q(fx: u32) -> &'static str {
    if fx & FAILS != 0 { "?" } else { "" }
}
/// A table in lines of a readable length.
fn table(name: &str, ty: &str, v: impl IntoIterator<Item = String>) -> String {
    let v: Vec<String> = v.into_iter().collect();
    let mut s = format!("pub const {name}: [{ty}; {}] = [\n", v.len());
    for l in v.chunks(24) {
        writeln!(s, "    {},", l.join(", ")).unwrap();
    }
    s.push_str("]\n");
    s
}
fn numbers(name: &str, v: &[u32]) -> String {
    let v = if v.is_empty() { vec![0] } else { v.to_vec() };
    table(name, "u32", v.iter().map(|n| n.to_string()))
}
/// Bytes as a text of Blood, which is much shorter than numbers.
fn bytes(name: &str, v: &[u8]) -> String {
    let mut s = format!("pub const {name}: [u8; {}] = b\"", v.len());
    for b in v {
        match b {
            b'"' | b'\\' | b'$' => write!(s, "\\x{b:02x}").unwrap(),
            b' '..=b'~' => s.push(*b as char),
            _ => write!(s, "\\x{b:02x}").unwrap(),
        }
    }
    s + "\"\n"
}
/// Bytes that can be too many for one array of Blood, which takes 1,048,576, and a function that puts some of them at the end of others.
fn long_bytes(name: &str, function: &str, v: &[u8]) -> String {
    const MOST: usize = 1 << 20;
    let mut s = String::new();
    let mut arms = String::new();
    let n = v.len().div_ceil(MOST).max(1);
    for k in 0..n {
        s += &bytes(&format!("{name}_{k}"), &v[k * MOST..v.len().min((k + 1) * MOST)]);
        arms += &format!("{} => {{ let v: [u8] = {name}_{k}; let e = std.num.min<u64>(a + n, v.len()); put(mut to, v[a..e]); e - a }}, ", if k + 1 == n { "_".into() } else { k.to_string() });
    }
    s + &format!("/// `n` bytes from `i` on.\n@overflow(wrap) pub fn {function}(mut to: Vec<u8>, from: u64, size: u64) {{ let i = from; let n = size; while n > 0 {{ let a = i & {}; let k = match i >> {} {{ {arms}}}; i += k; n -= k }} }}\n", MOST - 1, MOST.trailing_zeros())
}
/// A table that can be too long for one array of Blood, which takes fewer than 900,000 numbers, and a function that looks into it.
fn long(name: &str, function: &str, v: &[u32]) -> String {
    const MOST: usize = 1 << 19;
    if v.len() <= MOST * 3 / 2 {
        return numbers(name, v) + &format!("@inline(always) @overflow(wrap) pub fn {function}(i: u64) -> u32 {{ let v: [u32] = {name}; v[i] }}\n");
    }
    let mut s = String::new();
    let mut arms = String::new();
    for (k, l) in v.chunks(MOST).enumerate() {
        s += &numbers(&format!("{name}_{k}"), l);
        let last = (k + 1) * MOST >= v.len();
        arms += &format!("{} => {{ let v: [u32] = {name}_{k}; v[i & {}] }}, ", if last { "_".into() } else { k.to_string() }, MOST - 1);
    }
    s + &format!("@inline(always) @overflow(wrap) pub fn {function}(i: u64) -> u32 {{ match i >> {} {{ {arms}}} }}\n", MOST.trailing_zeros())
}

pub fn program(p: &Program, starts_with: &[Vec<Meth>], one: bool, out: &Path) {
    let _ = std::fs::remove_dir_all(out);
    let texts: Vec<String> = vec![];
    let mut all: Vec<Fun> = p.r.codes.keys().copied().collect();
    all.sort_by_cached_key(|f| (p.names.fun(*f).to_string(), f.meth().exact()));
    let codes = parallel(&all, |f| {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| emit::function(p, *f, &texts))).unwrap_or_else(|e| {
            let why = e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
            natives::note_missing(&format!("a mistake in writing {}: {why}", f.meth()));
            String::new()
        })
    });
    let unmet = natives::unmet(&all.iter().map(|f| f.meth().0.def.full()).collect());
    assert!(unmet.is_empty(), "nobody makes these calls, for which the runtime has functions:\n{}", unmet.join("\n"));
    let lost = natives::lost();
    assert!(lost.is_empty(), "no assembly has these, for which there are functions:\n{}", lost.join("\n"));
    let exact = all.iter().filter(|f| matches!(f, Fun::Code(..)) && f.meth().0.def.is_static() && !f.meth().0.owner.0.any && crate::build::exact_start(f.meth().0.owner) && p.r.started.contains(&f.meth().0.owner));
    let exact: HashMap<String, String> = exact.map(|f| (p.names.fun(*f).to_string(), p.starter(f.meth().0.owner))).collect();
    let unstarted = natives::unstarted(&exact);
    assert!(unstarted.is_empty(), "calls of static methods whose class may not have been started:\n{}", unstarted.join("\n"));
    // One file for each type that stands in no other one, in the order of the original.
    let mut files: BTreeMap<String, Vec<(u32, String)>> = BTreeMap::new();
    let mut n = 0;
    for (f, c) in all.iter().zip(codes) {
        let d = f.meth().0.def;
        let mut o = d.owner();
        while let Some(x) = o.outer {
            o = x;
        }
        let mut name = format!("{}/{}", d.module.m.name, crate::names::short_name(crate::names::clean(&o.full())));
        // Files with such names have tests in them for Blood, and are not part of the program.
        if ["_test", "_tests", "_bench", "_benches"].iter().any(|e| name.ends_with(e)) {
            name.push('_');
        }
        n += 1;
        files.entry(name).or_default().push((d.row * 2 + matches!(f, Fun::New(_)) as u32, format!("// {}\n{c}\n", f.meth())));
    }
    let mut gen = |name: &str, s: String| {
        files.insert(format!("gen/{name}"), vec![(0, s)]);
    };
    gen("dispatch", dispatch(p));
    gen("delegates", delegates(p));
    gen("callbacks", callbacks(p));
    gen("reflection", reflection(p, starts_with));
    gen("members", members(p));
    gen("main", main(p, starts_with, one));
    gen("calls", calls(p) + &work());
    gen("types", types(p));
    // Most classes stand in tables alone, and so do their initializers. Blood takes time for each name, even if nobody uses it.
    let mut used: HashSet<String> = HashSet::new();
    let mut names = |s: &str| used.extend(s.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').filter(|w| w.starts_with("C_") || w.starts_with("on_")).map(String::from));
    files.values().flatten().for_each(|x| names(&x.1));
    natives::sources().iter().for_each(|t| names(t));
    files.insert("gen/starts".into(), vec![(0, starts(p, &used))]);
    files.insert("gen/tables".into(), vec![(0, tables(p, &used))]);
    for (name, mut v) in files {
        v.sort_by_key(|x| x.0);
        let mut s = String::from("namespace sdafny\n\n");
        v.iter().for_each(|x| s.push_str(x.1.strip_prefix("namespace sdafny\n\n").unwrap_or(&x.1)));
        for (i, s) in split(&s).into_iter().enumerate() {
            let path = out.join(if i == 0 { format!("{name}.blood") } else { format!("{name}_{}.blood", i + 1) });
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, s).unwrap();
        }
    }
    println!("{n} functions, {} classes, {} rows, {} virtual methods", p.classes.len() - 1, p.rows.len(), p.slots.len());
}

/// A file of Blood has at most 16 MiB. And for each method of a type Blood looks through all others in the file: 20,000 of them take 77 seconds, and in files with 500 each 0.5 seconds. So a large file becomes several, cut in front of a definition.
fn split(s: &str) -> Vec<String> {
    const MOST: usize = 1 << 20;
    const MANY: usize = 1000;
    // Where definitions begin.
    let (mut starts, mut at, mut before) = (vec![], 0, "");
    for l in s.split_inclusive('\n') {
        if ["pub ", "@", "// ", "fn ", "const "].iter().any(|b| l.starts_with(b)) && !before.starts_with("//") && !before.starts_with("@derive") {
            starts.push(at);
        }
        at += l.len();
        before = l;
    }
    starts.push(s.len());
    let mut out = vec![];
    let (mut now, mut count) = (String::from(&s[..starts[0]]), 0);
    for w in starts.windows(2) {
        // A single definition can be larger than what is usual for a file.
        if count > 0 && (now.len() + w[1] - w[0] > MOST || count == MANY) {
            out.push(std::mem::replace(&mut now, String::from("namespace sdafny\n\n")));
            count = 0;
        }
        now.push_str(&s[w[0]..w[1]]);
        count += 1;
    }
    out.push(now);
    out.iter().for_each(|f| assert!(f.len() < 16 << 20, "a definition is too large for a file"));
    out
}

// ---------------------------------------------------------------- virtual calls

/// Calls a method for an object whose class is known: the text of the call.
fn target(p: &Program, m: Meth, this: &str, args: &[String], row: Option<String>, ret: Ty) -> (String, u32) {
    let f = Fun::Code(m, 0);
    // What the code takes, which can be shared by classes that take different ones.
    let takes = if natives::of(m).is_none() && p.r.codes.contains_key(&p.code(f)) { p.code(f).meth().takes() } else { m.takes() };
    let mut v = vec![];
    if m.sig().this {
        v.push(if m.0.owner.is_value() { format!("Loc {{ o: {this}, k: {HEAD} }}") } else { format!("{} {{ r: {this} }}", p.names.ty(takes[0])) });
    }
    for (a, t) in args.iter().zip(takes.iter().skip(m.sig().this as usize)) {
        v.push(fit(p, a, *t));
    }
    let fx;
    let e = if let Some(n) = natives::of(m) {
        fx = n.fx;
        for (x, want) in v.iter_mut().zip(&n.params) {
            if let Some((_, r)) = x.split_once(" { r: ") {
                *x = format!("{want} {{ r: {r}");
            }
        }
        v.extend(ends(fx, false));
        format!("{}({}){}", n.name, v.join(", "), q(fx))
    } else if !p.r.codes.contains_key(&p.code(f)) {
        fx = VM | TH | OS | FAILS;
        return (format!("{{ absent({}, vm, mut th)?; {} }}", emit::quote(&m.to_string()), p.zero(ret)), fx);
    } else {
        fx = p.fun_fx(f);
        if p.context(f) == Context::Given {
            v.push(row.unwrap_or_else(|| panic!("no row for {m}")));
        }
        v.extend(ends(fx, false));
        format!("{}({}){}", p.names.fun(p.code(f)), v.join(", "), q(fx))
    };
    let has = natives::of(m).map(|n| n.ret.clone()).unwrap_or_else(|| p.names.ty(p.code(f).meth().sig().ret));
    let want = p.names.ty(ret);
    let e = if has == want || ret.is_void() {
        e
    } else if ret.is_ref() {
        format!("{want} {{ r: {}.r }}", paren(&e))
    } else {
        // An array of numbers with a sign counts as one of numbers without, and the other way round.
        format!("{}.to_{want}()", paren(&e))
    };
    (e, fx)
}
/// An argument for a parameter: see [[passed]].
fn fit(p: &Program, a: &str, t: Ty) -> String {
    match a.split_once('#') {
        Some((a, from)) if t.number().is_some_and(|q| q.blood() != from) => format!("{a}.to_{}()", t.number().unwrap().blood()),
        Some((a, _)) => a.to_string(),
        None => a.replace('@', &p.names.ty(t)),
    }
}
/// The parameters of a function that only passes them on: what they are, and how to pass them. `@` stands for the type that the target wants, and behind `#` stands which number it is.
fn passed(p: &Program, l: &[Ty]) -> (Vec<String>, Vec<String>) {
    l.iter()
        .enumerate()
        .map(|(i, t)| (format!("a{i}: {}", p.names.ty(*t)), if t.is_ref() { format!("@ {{ r: a{i}.r }}") } else if let Some(k) = t.number() { format!("a{i}#{}", k.blood()) } else { format!("a{i}") }))
        .unzip()
}
/// The row that a method of an exact type gets.
fn exact_row(p: &Program, m: Meth) -> Option<String> {
    p.rows.get(&row_for(m)?).map(|r| r.to_string())
}

/// Blood goes over functions that call each other again and again, until it knows what each of them changes. One with thousands of calls is looked at nearly every time, and all of them with it: that took most of the time of a build. So a `match` with more arms than this becomes several functions, and one that chooses between them. Blood could put them together again, but then Clang takes ten times as long.
const ARMS: usize = 256;
/// The arms of a `match` on `i`, which begin with the number `first` and have no gaps, and what happens to any other number. Returns the text, and the functions for the parts. `define` and `pass` are what those take besides `i`.
fn match_on(name: &str, head: &str, tail: &str, define: &[String], pass: &[String], first: usize, arms: &[String], other: &str, pad: &str) -> (String, String) {
    let list = |from: usize, l: &[String], pad: &str| {
        let mut s = format!("{pad}match i {{\n");
        l.iter().enumerate().for_each(|(k, e)| writeln!(s, "{pad}    {} => {e},", from + k).unwrap());
        writeln!(s, "{pad}    _ => {other},\n{pad}}}").unwrap();
        s
    };
    if arms.len() <= ARMS {
        return (list(first, arms, pad), String::new());
    }
    let (mut s, mut parts) = (format!("{pad}match (i - {first}) >> {} {{\n", ARMS.trailing_zeros()), String::new());
    for (k, l) in arms.chunks(ARMS).enumerate() {
        writeln!(s, "{pad}    {k} => {name}_part{k}({}){tail},", pass.join(", ")).unwrap();
        writeln!(parts, "@overflow(wrap) pub fn {name}_part{k}({}){head} {{\n{}}}", define.join(", "), list(first + k * ARMS, l, "    ")).unwrap();
    }
    writeln!(s, "{pad}    _ => {other},\n{pad}}}").unwrap();
    (s, parts)
}

fn dispatch(p: &Program) -> String {
    let mut s = String::from("// Virtual calls: the class of the object says which method runs.\n\n");
    let mut all: Vec<(&Meth, &Slot)> = p.slots.iter().collect();
    all.sort_by_key(|x| &x.1.name);
    let tables = std::cell::RefCell::new(vec![]);
    for (m, slot) in all {
        let takes = m.takes();
        let ret = m.sig().ret;
        let (mut define, args) = passed(p, &takes[1..]);
        define.insert(0, format!("this: {}", p.names.ty(m.0.owner)));
        if slot.select {
            define.push("sel: u32".into());
        }
        // What the functions for the parts of it take, and what they get.
        let mut part = define.clone();
        let mut pass: Vec<String> = ["this".to_string()].into_iter().chain((0..takes.len() - 1).map(|i| format!("a{i}"))).collect();
        if slot.select {
            (part.pop(), part.push("row: u32".into()), pass.push("row".into()));
        }
        part.extend(["i: u32".into(), "k: u32".into()]);
        pass.extend(["i".into(), "k".into()]);
        part.extend(ends(slot.fx, true));
        pass.extend(ends(slot.fx, false));
        define.extend(ends(slot.fx, true));
        let fails = head(slot.fx, &p.names.ty(ret));
        writeln!(s, "// {m}\n@overflow(wrap) pub fn {}({}){fails} {{", slot.name, define.join(", ")).unwrap();
        writeln!(s, "    let k = vm.cls(this.r)").unwrap();
        let mut parts = String::new();
        let arms = |l: &[(Ty, Meth)], pad: &str, s: &mut String, parts: &mut String| {
            // Classes with the same method stand together.
            let mut by: Vec<(String, Vec<u32>)> = vec![];
            let mut at: HashMap<String, usize> = HashMap::new();
            for (t, r) in l {
                let row = if p.context(Fun::Code(*r, 0)) != Context::Given {
                    None
                } else if t.is_value() && r.0.args.is_empty() && r.0.owner == *t {
                    Some("vm.rowOf(this.r, 0)".to_string())
                } else {
                    exact_row(p, *r)
                };
                let (e, _) = target(p, *r, "this.r", &args, row, ret);
                let i = *at.entry(e.clone()).or_insert_with(|| {
                    by.push((e, vec![]));
                    by.len() - 1
                });
                by[i].1.push(p.id(*t));
            }
            // Many classes: a table says which of the methods runs. Blood refuses a `match` with thousands of numbers.
            const MANY: usize = 60;
            if l.len() > MANY {
                let (min, max) = l.iter().map(|x| p.id(x.0)).fold((u32::MAX, 0), |(a, b), i| (a.min(i), b.max(i)));
                let mut row = vec![0; (max - min + 1) as usize];
                for (i, b) in by.iter().enumerate() {
                    b.1.iter().for_each(|k| row[(k - min) as usize] = i + 1);
                }
                let n = tables.borrow().len();
                let ty = if by.len() < 256 { "u8" } else { "u16" };
                tables.borrow_mut().push(table(&format!("DISPATCH_{n}"), ty, row.iter().map(|i| i.to_string())));
                writeln!(s, "{pad}let to: [{ty}] = DISPATCH_{n}\n{pad}let i: u32 = if k - {min} <= {} {{ to[(k - {min}).to_u64()].to_u32() }} else {{ 0 }}", max - min).unwrap();
                let l: Vec<String> = by.into_iter().map(|b| b.0).collect();
                let (a, b) = match_on(&slot.name, &fails, q(slot.fx), &part, &pass, 1, &l, "{ if k == 0 { fail nullRef() }; fail noMethod(k) }", pad);
                s.push_str(&a);
                parts.push_str(&b);
                return;
            }
            writeln!(s, "{pad}match k {{").unwrap();
            writeln!(s, "{pad}    0 => fail nullRef(),").unwrap();
            for (e, mut ids) in by {
                ids.sort();
                let ids: Vec<String> = ids.iter().map(|i| i.to_string()).collect();
                writeln!(s, "{pad}    {} => {e},", ids.join(" | ")).unwrap();
            }
            writeln!(s, "{pad}    _ => fail noMethod(k),").unwrap();
            writeln!(s, "{pad}}}").unwrap();
        };
        if !slot.select {
            arms(&slot.arms, "    ", &mut s, &mut parts);
        } else {
            // The exact method of the call, the class, which function runs, and its row. LINQ has thousands of such pairs.
            let mut code: Vec<String> = vec![];
            let mut at: HashMap<String, u32> = HashMap::new();
            let mut lists: Vec<(u32, Vec<[u32; 3]>)> = vec![];
            for e in &slot.exact {
                let Some(sel) = p.rows.get(&Row::Meth(*e)) else { continue };
                let mut l = vec![];
                for (t, r) in &p.r.calls[e] {
                    let row = (p.context(Fun::Code(*r, 0)) == Context::Given).then(|| exact_row(p, *r).unwrap_or_else(|| panic!("no row for {r}")));
                    let (e, _) = target(p, *r, "this.r", &args, row.is_some().then(|| "row".into()), ret);
                    let i = *at.entry(e.clone()).or_insert_with(|| {
                        code.push(e);
                        code.len() as u32
                    });
                    l.push([p.id(*t), i, row.map_or(0, |r| r.parse().unwrap())]);
                }
                l.sort();
                lists.push((*sel, l));
            }
            lists.sort();
            if lists.iter().all(|l| l.1.is_empty()) {
                writeln!(s, "    if k == 0 {{ fail nullRef() }}\n    fail noMethod(k)").unwrap();
            } else {
                let n = tables.borrow().len();
                let (min, max) = (lists[0].0, lists[lists.len() - 1].0);
                let (mut starts, mut of) = (vec![0u32; (max - min + 2) as usize], vec![]);
                for (sel, l) in &lists {
                    starts[(sel - min) as usize + 1] = l.len() as u32;
                    of.extend(l.iter().flatten().copied());
                }
                for i in 1..starts.len() {
                    starts[i] += starts[i - 1];
                }
                tables.borrow_mut().push(numbers(&format!("DISPATCH_{n}"), &starts) + &numbers(&format!("DISPATCH_{n}_OF"), &of));
                writeln!(s, "    if k == 0 {{ fail nullRef() }}\n    let i = sel - {min}\n    if i > {} {{ fail noMethod(k) }}\n    let from: [u32] = DISPATCH_{n}\n    let of: [u32] = DISPATCH_{n}_OF", max - min).unwrap();
                writeln!(s, "    let a = from[i.to_u64()]\n    let z = from[i.to_u64() + 1]\n    while a < z {{ let m = (a + z) >> 1; if of[(m * 3).to_u64()] < k {{ a = m + 1 }} else {{ z = m }} }}").unwrap();
                writeln!(s, "    let e = (a * 3).to_u64()\n    if a == from[i.to_u64() + 1] || of[e] != k {{ fail noMethod(k) }}\n    let row = of[e + 2]\n    i = of[e + 1]").unwrap();
                let (a, b) = match_on(&slot.name, &fails, q(slot.fx), &part, &pass, 1, &code, "fail noMethod(k)", "    ");
                s.push_str(&a);
                parts.push_str(&b);
            }
        }
        s.push_str("}\n");
        s.push_str(&parts);
        s.push('\n');
    }
    s.push_str("// Which method runs for each class.\n");
    tables.take().iter().for_each(|t| s.push_str(t));
    s
}

fn delegates(p: &Program) -> String {
    let mut s = String::from("// Calls of delegates: the number in the object says which method runs.\n\n");
    let d = Ty::delegate();
    let base = Ty::named("System", "Delegate");
    let off = |t: Ty, n: &str| layout::offset(t, t.tdef().unwrap().field(n));
    // The upper half of `_methodPtr` is the row for the method, so that two delegates are equal if they have the same row, too.
    let (tgt, ptr) = (off(base, "_target"), off(base, "_methodPtr"));
    let (list, count) = (off(d, "_invocationList"), off(d, "_invocationCount"));
    writeln!(s, "pub const DELEGATE_TARGET: u32 = {tgt}\npub const DELEGATE_CODE: u32 = {ptr}\npub const DELEGATE_ROW: u32 = {ptr} + 4\npub const DELEGATE_LIST: u32 = {list}\npub const DELEGATE_COUNT: u32 = {count}\n").unwrap();
    // Also those that somebody calls and nobody makes.
    let mut all: BTreeMap<String, (Ty, Vec<Target>)> = p.delegates.clone();
    for m in &p.r.invoked {
        let t = m.0.owner.shape();
        all.entry(t.exact()).or_insert((t, vec![]));
    }
    for (t, l) in all.values() {
        let inv = Meth::new(t.tdef().unwrap().method("Invoke"), *t, &[]);
        let ret = inv.sig().ret;
        let fx = p.invoke_fx.get(t).copied().unwrap_or(0) | VM | FAILS;
        let (mut define, args) = passed(p, &inv.sig().params);
        let name = p.names.class(*t);
        define.insert(0, format!("this: {name}"));
        let mut all = define.clone();
        all.extend(ends(fx, true));
        let row = l.iter().any(|x| if x.virt { p.selects(x.m) } else { p.context(Fun::Code(x.m, 0)) == Context::Given });
        writeln!(s, "// {t}\n@overflow(wrap) pub fn {name}.Invoke_v({}){} {{", all.join(", "), head(fx, &p.names.ty(ret))).unwrap();
        writeln!(s, "    if this.r == 0 {{ fail nullRef() }}\n    let o = vm.getL(this.r, {tgt})").unwrap();
        if row {
            writeln!(s, "    let cx = vm.getU(this.r, {ptr} + 4)").unwrap();
        }
        writeln!(s, "    let i = vm.getU(this.r, {ptr})").unwrap();
        let mut code = vec![];
        for x in l {
            let e = if x.virt {
                let slot = &p.slots[&x.m];
                let mut v = vec![format!("{} {{ r: o }}", p.names.ty(x.m.0.owner))];
                v.extend(args.iter().zip(x.m.takes().iter().skip(1)).map(|(a, t)| fit(p, a, *t)));
                if slot.select {
                    v.push("cx".into());
                }
                v.extend(ends(slot.fx, false));
                let e = format!("{}({}){}", slot.name, v.join(", "), q(slot.fx));
                let (has, want) = (p.names.ty(x.m.sig().ret), p.names.ty(ret));
                if ret.is_ref() && has != want { format!("{want} {{ r: {}.r }}", paren(&e)) } else { e }
            } else {
                // A static method can have the first argument from the object.
                let mut a = args.clone();
                if !x.m.sig().this && x.m.sig().params.len() == a.len() + 1 {
                    a.insert(0, "@ { r: o }".into());
                }
                target(p, x.m, "o", &a, Some("cx".into()), ret).0
            };
            code.push(e);
        }
        // Several delegates in one: each gets the arguments, and the last one gives the result.
        let given: Vec<String> = (0..args.len()).map(|i| format!("a{i}")).collect();
        if fx & TH != 0 {
            let mut v = vec!["this".to_string()];
            v.extend(given.iter().cloned());
            v.extend(ends(fx, false));
            writeln!(s, "    if i == 0 {{ return {name}.Invoke_all({})? }}", v.join(", ")).unwrap();
        }
        // Delegates of one type have numbers without gaps.
        let first = l.first().map_or(1, |x| x.id) as usize;
        assert!(l.iter().enumerate().all(|(i, x)| x.id as usize == first + i));
        let (mut part, mut pass) = (vec!["o: u32".to_string()], vec!["o".to_string()]);
        if row {
            (part.push("cx: u32".into()), pass.push("cx".into()));
        }
        part.extend(define[1..].iter().cloned().chain(["i: u32".into()]).chain(ends(fx, true)));
        pass.extend(given.into_iter().chain(["i".into()]).chain(ends(fx, false)));
        let (a, b) = match_on(&format!("{name}.Invoke"), &head(fx, &p.names.ty(ret)), q(fx), &part, &pass, first, &code, "fail noMethod(0)", "    ");
        write!(s, "{a}}}\n{b}").unwrap();
        if fx & TH != 0 {
            let roots: Vec<String> = inv.sig().params.iter().enumerate().flat_map(|(i, t)| layout::refs(*t).into_iter().map(move |r| (i, *t, r))).map(|(i, t, r)| reference(p, t, &format!("a{i}"), r)).collect();
            let n = roots.len() as u32 + 2;
            writeln!(s, "@cold @overflow(wrap) fn {name}.Invoke_all({}){} {{", all.join(", "), head(fx, &p.names.ty(ret))).unwrap();
            writeln!(s, "    let sf = th.enter({}, vm)\n    let l = vm.getL(this.r, {list})\n    vm.root(sf, l)", n + n % 2).unwrap();
            for (i, r) in roots.iter().enumerate() {
                writeln!(s, "    vm.root(sf + {}, {r})", i + 1).unwrap();
            }
            let mut v = vec![format!("{name} {{ r: vm.getL(l, {} + i * 4) }}", crate::ops::DATA)];
            v.extend((0..args.len()).map(|i| format!("a{i}")));
            v.extend(ends(fx, false));
            writeln!(s, "    let n = vm.getJ(this.r, {count}).to_u32()\n    let i: u32 = 0").unwrap();
            if !ret.is_void() {
                writeln!(s, "    let r: {} = {}", p.names.ty(ret), p.zero(ret)).unwrap();
            }
            writeln!(s, "    while i < n {{ {}{name}.Invoke_v({})?; i += 1 }}", if ret.is_void() { "" } else { "r = " }, v.join(", ")).unwrap();
            writeln!(s, "    th.sp = sf{}\n}}", if ret.is_void() { "" } else { "\n    r" }).unwrap();
        }
        s.push('\n');
    }
    s
}

/// Runs the initializer of each class when it is first used. `used` has the names of the functions that somebody calls for a certain class. Code that classes share, and what finds a class by its number, have the place of its static fields instead.
fn starts(p: &Program, used: &HashSet<String>) -> String {
    let mut s = String::from("// The initializers of classes. Each one runs when the class is first used, once.\n\n");
    let mut all: Vec<Ty> = p.r.started.iter().copied().collect();
    all.sort_by_key(|t| p.statics[t].at);
    let (mut code, mut at, mut table): (Vec<String>, HashMap<String, usize>, Vec<u32>) = (vec![], HashMap::new(), vec![]);
    for t in &all {
        let m = Meth::new(t.tdef().unwrap().method(".cctor"), *t, &[]);
        let (place, n) = (p.statics[t].at, p.starter(*t));
        let (e, _) = target(p, m, "", &[], (p.context(Fun::Code(m, 0)) == Context::Given).then(|| "row".into()), Ty::prim(Prim::Void));
        let k = *at.entry(e.clone()).or_insert_with(|| {
            code.push(e);
            code.len()
        });
        let row = if p.context(Fun::Code(m, 0)) == Context::Given { exact_row(p, m).unwrap().parse().unwrap() } else { 0 };
        table.extend([place, p.id(*t), k as u32, row]);
        if used.contains(&n) {
            writeln!(s, "@inline(always) pub fn {n}(vm: VM, mut th: Th) needs {{ Os }} fails {{ Ex }} {{ if !vm.started({place}) {{ startNow({place}, vm, mut th)? }} }}").unwrap();
        }
    }
    s.push_str("/// The same for the class whose static fields begin there.\n@inline(always) pub fn startAt(at: u32, vm: VM, mut th: Th) needs { Os } fails { Ex } { if !vm.started(at) { startNow(at, vm, mut th)? } }\n");
    s.push_str("/// For each class: where its static fields begin, its number, which code, and the row for it.\n");
    s.push_str(&numbers("STARTS", &table));
    writeln!(s, "@cold @overflow(wrap) pub fn startNow(at: u32, vm: VM, mut th: Th) needs {{ Os }} fails {{ Ex }} {{\n    let l: [u32] = STARTS\n    let a: u64 = 0\n    let z: u64 = {}\n    while a < z {{ let m = (a + z) >> 1; if l[m * 4] < at {{ a = m + 1 }} else {{ z = m }} }}\n    let c = l[a * 4 + 1]", all.len()).unwrap();
    s.push_str("    assert l[a * 4] == at\n    if !initBegin(at, c, vm, mut th)? { return }\n    try { startCode(l[a * 4 + 2], l[a * 4 + 3], vm, mut th)? } catch { e => { fail initFailed(at, c, e, vm, mut th) } }\n    initEnd(at, vm)\n}\n");
    let define = ["i: u32", "row: u32", "vm: VM", "mut th: Th"].map(String::from);
    let pass = ["i", "row", "vm", "mut th"].map(String::from);
    let (a, b) = match_on("startCode", " needs { Os } fails { Ex }", "?", &define, &pass, 1, &code, "fail noMethod(0)", "    ");
    write!(s, "@overflow(wrap) fn startCode({}) needs {{ Os }} fails {{ Ex }} {{\n{a}}}\n{b}", define.join(", ")).unwrap();
    s.push_str("/// The same for a class whose static fields the program finds by their names.\npub fn startClass(c: u32, vm: VM, mut th: Th) needs { Os } fails { Ex } {\n    match c {\n");
    let read: std::collections::HashSet<Ty> = crate::reflect::members().fields.iter().filter(|f| f.1.is_static()).map(|f| f.0).collect();
    for t in all.iter().filter(|t| read.contains(t)) {
        writeln!(s, "        {} => startAt({}, vm, mut th)?,", p.id(*t), p.statics[t].at).unwrap();
    }
    s.push_str("        _ => {},\n    }\n}\n");
    s
}

// ---------------------------------------------------------------- types

fn types(p: &Program) -> String {
    for t in natives::with_fields() {
        // A class that the program never uses has no name. Then nobody can use the field, either.
        layout::layout(t).fields.iter().map(|f| crate::ir::Step(t, f.0)).filter(|s| p.names.has(crate::ir::Step(t.plain(), s.1).ty())).for_each(|s| crate::ops::accessors(p, s));
    }
    let mut s = String::from("// The types of the program. A reference is the number of the word that an object begins at.\n\n");
    let mut done: HashSet<String> = HashSet::new();
    let mut structs = vec![];
    for (n, t) in p.names.used() {
        if n == "Loc" || n == "Arr" || !done.insert(n.clone()) || t.number().is_some() {
            continue;
        }
        if t.is_ref() {
            writeln!(s, "@derive(Copy, Eq) pub struct {n} {{ pub r: u32 }}\npub const {n}.null: {n} = {n} {{ r: 0 }}").unwrap();
        } else {
            structs.push((n, t));
        }
    }
    s.push('\n');
    for (n, t) in structs {
        let f = emit::fields(t);
        let size = layout::element(t);
        let list = |g: &dyn Fn(&Field) -> String, by: &str| f.iter().map(g).collect::<Vec<_>>().join(by);
        writeln!(s, "// {t}").unwrap();
        writeln!(s, "@derive(Copy) pub struct {n} {{ {} }}", list(&|f| format!("pub {}: {}", f.name, f.blood(p)), ", ")).unwrap();
        writeln!(s, "pub const {n}.zero: {n} = {n} {{ {} }}", list(&|f| format!("{}: {}", f.name, f.zero(p)), ", ")).unwrap();
        let get = |t: Ty, k: &str, at: u32| match letter(t) {
            Some(l) if layout::odd(t, at) => format!("vm.get{l}at(Loc {{ o: o, k: k.to_i32() }}, {at})"),
            None if layout::odd(t, at) => format!("{}.at(vm, Loc {{ o: o, k: k.to_i32() }}, {at})", p.names.ty(t)),
            Some('L') => format!("{} {{ r: vm.getL(o, {k}) }}", p.names.ty(t)),
            Some(l) => format!("vm.get{l}(o, {k})"),
            None => format!("{}.get(vm, o, {k})", p.names.ty(t)),
        };
        let put = |t: Ty, k: &str, at: u32, v: &str| match letter(t) {
            Some(l) if layout::odd(t, at) => format!("vm.put{l}at(Loc {{ o: o, k: k.to_i32() }}, {at}, {v})"),
            None if layout::odd(t, at) => format!("{}.at_set(vm, Loc {{ o: o, k: k.to_i32() }}, {at}, {v})", p.names.ty(t)),
            Some('L') => format!("vm.putL(o, {k}, {v}.r)"),
            Some(l) => format!("vm.put{l}(o, {k}, {v})"),
            None => format!("{}.put(vm, o, {k}, {v})", p.names.ty(t)),
        };
        if let [Field { name, ty, times, .. }] = f.as_slice() {
            if *times > 1 {
                let one = layout::element(*ty);
                writeln!(s, "@overflow(wrap) pub fn {n}.get(vm: VM, o: u32, k: u32) -> {n} {{ let v = {n}.zero; let i: u32 = 0; while i < {times} {{ v.{name}[i.to_u64()] = {}; i += 1 }}; v }}", get(*ty, &format!("k + i * {one}"), 0)).unwrap();
                writeln!(s, "@overflow(wrap) pub fn {n}.put(vm: VM, o: u32, k: u32, v: {n}) {{ let i: u32 = 0; while i < {times} {{ {}; i += 1 }} }}", put(*ty, &format!("k + i * {one}"), 0, &format!("v.{name}[i.to_u64()]"))).unwrap();
            }
        }
        if f.iter().all(|f| f.times == 1) {
            writeln!(s, "@inline(always) @overflow(wrap) pub fn {n}.get(vm: VM, o: u32, k: u32) -> {n} {{ {n} {{ {} }} }}", list(&|f| format!("{}: {}", f.name, get(f.ty, &format!("k + {}", f.at), f.at)), ", ")).unwrap();
            // Fields that share a place hold the same bits, so the longest one is enough.
            let end = |f: &Field| f.at + layout::element(f.ty);
            let puts: Vec<String> = f.iter().filter(|a| !f.iter().any(|b| b.at <= a.at && end(a) <= end(b) && layout::element(b.ty) > layout::element(a.ty))).map(|f| put(f.ty, &format!("k + {}", f.at), f.at, &format!("v.{}", f.name))).collect();
            writeln!(s, "@inline(always) @overflow(wrap) pub fn {n}.put(vm: VM, o: u32, k: u32, v: {n}) {{ {} }}", puts.join("; ")).unwrap();
        }
        // An address can lead to any byte, if there are no references.
        let align = layout::size(t).1;
        let free = align > 1 && layout::refs(t).is_empty() && !f.is_empty();
        let odd = |then: &str| if free { format!("if ((a.o << 2) + k) & {} != 0 {{ {then} }}; ", align - 1) } else { String::new() };
        writeln!(s, "@inline(always) @overflow(wrap) pub fn {n}.at(vm: VM, a: Loc, k: u32) -> {n} {{ let k = a.k.to_u32() + k; {}{n}.get(vm, a.o, k) }}", odd(&format!("return {n}.odd(vm, a.o, k)"))).unwrap();
        writeln!(s, "@inline(always) @overflow(wrap) pub fn {n}.at_set(vm: VM, a: Loc, k: u32, v: {n}) {{ let k = a.k.to_u32() + k; {}{n}.put(vm, a.o, k, v) }}", odd(&format!("{n}.odd_set(vm, a.o, k, v); return"))).unwrap();
        if free {
            let far = |f: &Field, k: &str| match letter(f.ty) {
                Some(l) => format!("vm.get{l}at(Loc {{ o: o, k: k.to_i32() }}, {k})"),
                None => format!("{}.at(vm, Loc {{ o: o, k: k.to_i32() }}, {k})", p.names.ty(f.ty)),
            };
            let far_set = |f: &Field, k: &str, v: &str| match letter(f.ty) {
                Some(l) => format!("vm.put{l}at(Loc {{ o: o, k: k.to_i32() }}, {k}, {v})"),
                None => format!("{}.at_set(vm, Loc {{ o: o, k: k.to_i32() }}, {k}, {v})", p.names.ty(f.ty)),
            };
            let (read, write) = if let [Field { name, ty, times: times @ 2.., .. }] = f.as_slice() {
                let one = layout::element(*ty);
                (
                    format!("let v = {n}.zero; let i: u32 = 0; while i < {times} {{ v.{name}[i.to_u64()] = {}; i += 1 }}; v", far(&f[0], &format!("i * {one}"))),
                    format!("let i: u32 = 0; while i < {times} {{ {}; i += 1 }}", far_set(&f[0], &format!("i * {one}"), &format!("v.{name}[i.to_u64()]"))),
                )
            } else {
                (format!("{n} {{ {} }}", list(&|f| format!("{}: {}", f.name, far(f, &f.at.to_string())), ", ")), list(&|f| far_set(f, &f.at.to_string(), &format!("v.{}", f.name)), "; "))
            };
            writeln!(s, "@cold @overflow(wrap) fn {n}.odd(vm: VM, o: u32, k: u32) -> {n} {{ {read} }}").unwrap();
            writeln!(s, "@cold @overflow(wrap) fn {n}.odd_set(vm: VM, o: u32, k: u32, v: {n}) {{ {write} }}").unwrap();
        }
        writeln!(s, "@inline(always) @overflow(wrap) pub fn {n}.elem(vm: VM, a: u32, i: i64) -> {n} fails {{ Ex }} {{ let l = vm.elemAt(a, i, {size})?; {n}.get(vm, l.o, l.k.to_u32()) }}").unwrap();
        writeln!(s, "@inline(always) @overflow(wrap) pub fn {n}.setElem(vm: VM, a: u32, i: i64, v: {n}) fails {{ Ex }} {{ let l = vm.elemAt(a, i, {size})?; {n}.put(vm, l.o, l.k.to_u32(), v) }}").unwrap();
        if let Some(u) = t.nullable_of() {
            let (h, v) = (&f[0].name, &f[1].name);
            let of = match letter(u) {
                Some(l) => format!("box{l}(v.{v}, cls, vm, mut th)?"),
                None => format!("{}.box(v.{v}, cls, vm, mut th)?", p.names.ty(u)),
            };
            let read = match letter(u) {
                Some(l) => format!("vm.get{l}(o, {HEAD})"),
                None => format!("{}.get(vm, o, {HEAD})", p.names.ty(u)),
            };
            writeln!(s, "pub fn {n}.box(v: {n}, cls: u32, vm: VM, mut th: Th) -> Object needs {{ Os }} fails {{ Ex }} {{ if v.{h} {{ {of} }} else {{ Object.null }} }}").unwrap();
            writeln!(s, "pub fn {n}.open(vm: VM, o: u32, cls: u32, whole: u32) -> {n} fails {{ Ex }} {{ if o == 0 {{ return {n}.zero }}; if vm.cls(o) != cls {{ fail vm.badCast(o, whole) }}; {n} {{ {h}: true, {v}: {read} }} }}").unwrap();
            s.push_str(&keep_box(p, t));
        } else {
            writeln!(s, "@overflow(wrap) pub fn {n}.box(v: {n}, cls: u32, vm: VM, mut th: Th) -> Object needs {{ Os }} fails {{ Ex }} {{ let r = alloc(cls, {}, vm, mut th)?; {n}.put(vm, r, {HEAD}, v); published(); Object {{ r: r }} }}", layout::object(t)).unwrap();
            s.push_str(&keep_box(p, t));
        }
    }
    s.push_str("\n// Fields of objects.\n");
    for l in p.names.accessors() {
        s.push_str(&l);
        s.push('\n');
    }
    s
}

/// See `boxing`.
fn keep_box(p: &Program, t: Ty) -> String {
    let (n, l) = (p.names.ty(t), layout::refs(t));
    if l.is_empty() {
        return String::new();
    }
    let keep: String = l.iter().enumerate().map(|(k, at)| format!("vm.root(sf + {k}, {}); ", emit::reference(p, t, "v", *at))).collect();
    format!("@overflow(wrap) pub fn {n}.keep_box(v: {n}, cls: u32, vm: VM, mut th: Th) -> Object needs {{ Os }} fails {{ Ex }} {{ let sf = th.enter({}, vm); {keep}leave({n}.box(v, cls, vm, mut th)?, sf, mut th) }}\n", l.len().next_multiple_of(2))
}

// ---------------------------------------------------------------- tables

/// What kind of object a class has.
const PLAIN: u32 = 0;
const ARRAY: u32 = 1;
const ARRAY_OF_REFS: u32 = 2;
const ARRAY_OF_STRUCTS: u32 = 3;
const TEXT: u32 = 4;

fn tables(p: &Program, used: &HashSet<String>) -> String {
    let mut s = String::from("// Numbers of all classes, and what the runtime has to know of them.\n\n");
    for (i, c) in p.consts.iter().enumerate().skip(1).filter(|x| used.contains(x.1)) {
        writeln!(s, "pub const {c}: u32 = {i}").unwrap();
    }
    let n = p.classes.len();
    let mut more_facts: Vec<u32> = vec![];
    let mut attributes: Vec<u32> = vec![];
    let (mut structs, mut struct_fields): (Vec<u32>, Vec<u32>) = (vec![], vec![]);
    let id_of = |t: Option<Ty>| t.and_then(|t| p.ids.get(&t)).copied().unwrap_or(0);
    // Ranges begin at even places.
    let (mut facts, mut refs, mut rows_of, mut fits) = (vec![], vec![0u32], vec![0u32], vec![0u32, 0]);
    // All types that the program can ask about, not only those that there are objects of: `typeof(IEnumerable).IsAssignableFrom(typeof(IList<string>))`. A type without its arguments is another one.
    let made: Vec<(u32, Ty)> = p.classes.iter().enumerate().skip(1).filter(|(_, t)| !t.0.open && !t.is_void() && !matches!(t.0.k, Kind::Missing(_) | Kind::Fn(_))).map(|(i, t)| (i as u32, *t)).collect();
    let mut made_as: HashMap<&'static TDef, Vec<(u32, Ty)>> = HashMap::new();
    for (i, t) in &made {
        let mut l: Vec<&'static TDef> = t.chain().chain(t.interfaces().iter().copied()).filter_map(|t| t.tdef()).collect();
        l.sort_by_key(|d| *d as *const TDef as usize);
        l.dedup_by(|a, b| std::ptr::eq(*a, *b));
        l.into_iter().for_each(|d| made_as.entry(d).or_default().push((*i, *t)));
    }
    let ask_all: Vec<Ty> = p.classes.iter().skip(1).copied().collect();
    let arrays: Vec<(u32, Ty)> = made.iter().filter(|x| matches!(x.1.0.k, Kind::Array(_) | Kind::Multi(..))).copied().collect();
    // An array has more interfaces than it names.
    let mut having: HashMap<Ty, Vec<u32>> = HashMap::new();
    for (id, t) in &made {
        t.interfaces().iter().for_each(|i| having.entry(*i).or_default().push(*id));
    }
    for t in &ask_all {
        if let Some(d) = t.tdef().filter(|d| t.is_interface() && ["IList`1", "ICollection`1"].iter().any(|n| d.is("System.Collections.Generic", n))) {
            let of_arrays = arrays.iter().filter(|(_, m)| m.fits(*t)).map(|x| x.0).collect::<Vec<_>>();
            let l = having.entry(*t).or_default();
            l.extend(of_arrays);
            l.sort();
            l.dedup();
            assert!(d.variance.iter().all(|v| *v == 0));
        }
    }
    // Which classes fit into a type that is no plain class: as ranges of numbers.
    let ranges = parallel(&ask_all, |t| {
        if matches!(t.0.k, Kind::Def(..)) && !t.is_interface() && !t.is_delegate() && !t.is_value() {
            return vec![];
        }
        // Only those can fit that have the same definition above them. A struct only fits into itself, and into its `Nullable`.
        let mut ids: Vec<u32> = match t.0.k {
            Kind::Def(..) if t.is_value() => [Some(*t), t.nullable_of()].into_iter().flatten().filter_map(|m| p.ids.get(&m).copied()).collect(),
            Kind::Def(d, _) if t.is_interface() && d.variance.iter().all(|v| *v == 0) => having.get(t).cloned().unwrap_or_default(),
            Kind::Def(d, _) => made_as.get(d).into_iter().flatten().filter(|(_, m)| m.fits(*t)).map(|x| x.0).collect(),
            Kind::Array(_) | Kind::Multi(..) => arrays.iter().filter(|(_, m)| m.fits(*t)).map(|x| x.0).collect(),
            _ => made.iter().filter(|(_, m)| m.fits(*t)).map(|x| x.0).collect(),
        };
        ids.sort();
        let mut v: Vec<u32> = vec![];
        for i in ids {
            match v.last_mut() {
                Some(l) if *l + 1 == i => *l = i,
                _ => v.extend([i, i]),
            }
        }
        v
    });
    // Where the references of an object are: how many, and the word of each. Classes with the same ones share a list.
    let mut lists: HashMap<Vec<u32>, u32> = HashMap::from([(vec![], 0)]);
    refs.push(0);
    let mut refs_at = |l: Vec<u32>| {
        *lists.entry(l).or_insert_with_key(|l| {
            let at = refs.len() as u32;
            refs.push(l.len() as u32);
            refs.extend(l);
            at
        })
    };
    for (i, t) in p.classes.iter().enumerate() {
        let id = i as u32;
        let object = i > 0 && !t.0.open && !t.is_interface() && !matches!(t.0.k, Kind::ByRef(_) | Kind::Ptr(_) | Kind::Missing(_)) && !t.is_void() && !(t.args().is_empty() && t.tdef().is_some_and(|d| d.params > 0));
        let (mut kind, mut size, mut l) = (PLAIN, HEAD / 4, vec![]);
        if object {
            match t.0.k {
                Kind::Array(e) | Kind::Multi(e, _) => {
                    size = layout::element(e);
                    kind = if e.is_ref() { ARRAY_OF_REFS } else if layout::refs(e).is_empty() { ARRAY } else { ARRAY_OF_STRUCTS };
                    l = if kind == ARRAY_OF_STRUCTS { layout::refs(e) } else { vec![] };
                }
                _ if *t == Ty::string() => {
                    kind = TEXT;
                    size = 2;
                }
                _ => {
                    size = layout::object(*t);
                    l = if t.is_value() { layout::refs(*t).iter().map(|r| r + HEAD / 4).collect() } else { layout::layout(*t).refs.clone() };
                }
            }
        }
        let parent = t.above().and_then(|x| p.ids.get(&x)).copied().unwrap_or(0);
        let elem = match t.0.k {
            Kind::Array(e) | Kind::Multi(e, _) | Kind::ByRef(e) | Kind::Ptr(e) => p.ids.get(&e).copied().unwrap_or(0),
            _ => 0,
        };
        let class = i > 0 && matches!(t.0.k, Kind::Def(..)) && !t.is_interface() && !t.is_delegate() && !t.is_value();
        let rank = if let Kind::Multi(_, r) = t.0.k { r } else { 0 };
        let more = t.tdef().map_or(0, |d| {
            let definition = d.params > 0 && t.args().is_empty();
            let made = !t.is_value() && !t.is_interface() && !d.is_abstract() && d.methods.iter().any(|m| m.name == ".ctor" && m.sig().params.is_empty());
            (!t.args().is_empty() as u32) << 12 | (made as u32) << 13 | (definition as u32) << 14 | (t.nullable_of().is_some() as u32) << 15
        });
        if let Some(d) = t.tdef().filter(|_| i > 0) {
            for a in d.attribute_types() {
                let k = id_of(Some(a));
                if k != 0 {
                    attributes.extend([id, k, a.tdef().is_some_and(|a| a.inherited()) as u32]);
                }
            }
        }
        let more = more | (object && t.has_finalizer()) as u32 * (1 << 23 | (t.chain().any(|c| c.is_def("System.Runtime.ConstrainedExecution", "CriticalFinalizerObject")) as u32) << 22);
        let bits = t.is_value() && object && layout::plain(*t);
        if t.is_struct() && object && !bits {
            structs.extend([id, struct_fields.len() as u32 / 3]);
            for (_, f, at) in &layout::layout(*t).fields {
                struct_fields.extend([*at, if f.is_ref() { 0 } else { element_kind(*f) }, id_of(Some(*f))]);
            }
        }
        let flags = (bits as u32) << 31 | (p.r.is_made(*t) as u32) << 30 | more | (class as u32) << 8 | (t.is_value() as u32) << 9 | (t.is_interface() as u32) << 10 | (t.underlying().is_some() as u32) << 11 | element_kind(*t) << 16 | rank << 24;
        facts.extend([if i > 0 { parent } else { 0 }, p.last[i], size, if i > 0 { kind | flags } else { 0 }, refs_at(l), rows_of.len() as u32, fits.len() as u32, elem]);
        let inner = t.nullable_of().or(t.underlying().map(Ty::prim));
        let whole = match t.0.k {
            Kind::Def(d, [_, ..]) => Some(Ty::def(d, &[])),
            _ => None,
        };
        let bytes = if !object || matches!(t.0.k, Kind::Array(_) | Kind::Multi(..)) || *t == Ty::string() { 0 } else if t.is_value() { layout::size(*t).0 } else { layout::layout(*t).size - HEAD };
        more_facts.extend([bytes, if i > 0 { id_of(Some(Ty::array(*t))) } else { 0 }, id_of(inner), id_of(whole)]);
        if i > 0 {
            fits.extend(&ranges[i - 1]);
            // The rows for the generic classes above it, from the top.
            let mut up: Vec<u32> = t.chain().filter(|c| crate::program::has_row(*c)).map(|c| p.rows.get(&Row::Type(c)).copied().unwrap_or(0)).collect();
            up.reverse();
            rows_of.extend(up);
        }
    }
    facts.extend([0, 0, 0, 0, 0, rows_of.len() as u32, fits.len() as u32, 0]);
    drop(refs_at);
    for (n, at) in natives::places().into_iter().chain(natives::added_places()).chain(p.own_places.iter().cloned()) {
        writeln!(s, "pub const {n}: u32 = {at}").unwrap();
    }
    writeln!(s, "\npub const CLASS_COUNT: u32 = {n}\npub const STATICS_END: u32 = {}\npub const TYPES_AT: u32 = {}\npub const TYPE_WORDS: u32 = {}\npub const IMAGE_END: u32 = {}\npub const OWN_WORDS: u32 = {}\n", p.statics_end, p.types_at, p.type_words, p.image_end, p.local_bytes.div_ceil(8) * 2).unwrap();
    s.push_str("/// For each class: the one above it, the last one below it, words or bytes of an element, the kind, and where its references, its rows, and what fits it begin; the class of its elements.\n");
    s.push_str(&long("CLASS_FACTS", "factAt", &facts));
    s.push_str("/// For each class: bytes of its fields, the class of its arrays, that of the number which an enum is or of what a `Nullable` is of, and that of a generic type without its arguments.\n");
    s.push_str(&long("CLASS_MORE", "moreAt", &more_facts));
    structs.extend([u32::MAX, struct_fields.len() as u32 / 3]);
    struct_fields.extend([0, 0, 0]);
    s.push_str("/// Structs that are compared field by field, by the number of their class: which row of the next table begins them. There, each field has the byte where it stands, its kind, and its class.\n");
    s.push_str("/// Attributes that the program asks for: the class, that of the attribute, and whether classes below inherit it.\n");
    s.push_str(&numbers("ATTRIBUTES", &attributes));
    s.push_str(&numbers("STRUCTS", &structs));
    s.push_str(&numbers("STRUCT_FIELDS", &struct_fields));
    s.push_str(&numbers("CLASS_REFS", &refs));
    s.push_str(&numbers("CLASS_ROWS", &rows_of));
    s.push_str(&numbers("CLASS_FITS", &fits));
    s.push_str(&long("ROWS", "rowAt", &p.row_table));
    s.push_str(&numbers("STATIC_REFS", &p.static_refs));
    s.push_str(&numbers("OWN_REFS", &p.local_refs));
    s.push_str(&names(p));
    // Variables in frames that have references in them.
    writeln!(s, "\n/// A variable in a frame without references: behind this number stands how many words it has.\npub const FRAME_PLAIN: u32 = 4261412864").unwrap();
    let mut k = 0xff00_0000u32;
    let mut frames = vec![];
    writeln!(s, "\n// Structs in frames begin with one of these numbers, or with their length if they have no references.").unwrap();
    for (name, w, l) in [("FRAME_REF".to_string(), 1, vec![0]), ("FRAME_LOC".into(), 2, vec![0])].into_iter().chain(p.names.used().into_iter().filter(|(_, t)| t.is_struct() && !layout::refs(*t).is_empty()).map(|(n, t)| (format!("FRAME_{n}"), layout::words(t), layout::refs(t)))) {
        writeln!(s, "pub const {name}: u32 = {k}").unwrap();
        frames.push((w, l));
        k += 1;
    }
    let (mut heads, mut list) = (vec![], vec![]);
    for (w, l) in &frames {
        heads.extend([*w, list.len() as u32]);
        list.extend(l);
    }
    heads.extend([0, list.len() as u32]);
    s.push_str(&numbers("FRAMES", &heads));
    s.push_str(&numbers("FRAME_REFS", &list));
    // Texts and data.
    let texts = natives::texts();
    let mut named: HashMap<String, u32> = HashMap::new();
    for (i, _) in &texts {
        let n = emit::text_name(*i);
        writeln!(s, "pub const {n}: Str = Str {{ r: {} }}", p.texts[*i as usize]).unwrap();
        assert!(named.insert(n.clone(), *i).is_none(), "two texts with the name {n}");
    }
    let mut image: Vec<u32> = vec![];
    let from = p.image_at;
    let mut data: Vec<_> = p.data.iter().collect();
    data.sort_by_key(|x| x.1);
    for (f, at) in data {
        assert_eq!(from + image.len() as u32, *at);
        let b = &f.module.m.rva(f.rva.unwrap())[..natives::data_size(f) as usize];
        let mut w: Vec<u32> = b.chunks(4).map(|c| c.iter().enumerate().map(|(i, x)| (*x as u32) << (8 * i)).sum()).collect();
        if w.len() % 2 == 1 {
            w.push(0);
        }
        image.extend(w);
    }
    for (i, t) in &texts {
        assert_eq!(from + image.len() as u32, p.texts[*i as usize]);
        image.extend([p.id(Ty::string()), 0, t.len() as u32]);
        let mut l = t.to_vec();
        l.push(0);
        image.extend(l.chunks(2).map(|c| c[0] as u32 | (c.get(1).copied().unwrap_or(0) as u32) << 16));
        if image.len() % 2 == 1 {
            image.push(0);
        }
    }
    writeln!(s, "pub const IMAGE_AT: u32 = {from}").unwrap();
    s.push_str(&numbers("IMAGE", &image));
    s
}

/// The number of a method that the system can call.
pub fn callback(m: Meth) -> u32 {
    m.to_string().bytes().fold(0x811c9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x01000193)) | 1
}
/// What the system calls, by its number. It passes up to two numbers.
fn callbacks(p: &Program) -> String {
    let mut all: Vec<Meth> = p.r.codes.values().flat_map(|c| c.unit.blocks.iter().flat_map(|b| &b.stms)).filter_map(|s| if let Op::Callback(m) = &s.op { Some(*m) } else { None }).collect();
    all.sort_by_cached_key(|m| m.exact());
    all.dedup();
    let mut s = String::from("namespace sdafny\n\n// Methods that the system calls, each by its number.\npub fn callBack(id: u32, a0: i32, a1: i32, vm: VM, mut th: Th) -> i32 needs { Os } fails { Ex } {\n    match id {\n");
    for m in all {
        let sig = m.sig();
        let fits = sig.params.len() <= 2 && sig.params.iter().all(|t| t.number() == Some(Prim::I4)) && (sig.ret.is_void() || sig.ret.number() == Some(Prim::I4));
        if !fits {
            natives::note_missing(&format!("the system cannot call {m}"));
            continue;
        }
        let args: Vec<String> = (0..sig.params.len()).map(|i| format!("a{i}#i32")).collect();
        let (e, _) = target(p, m, "", &args, None, sig.ret);
        let start = if p.r.started.contains(&m.0.owner) { format!("{}(vm, mut th)?; ", p.starter(m.0.owner)) } else { String::new() };
        writeln!(s, "        {} => {{ {start}{e}{} }},", callback(m), if sig.ret.is_void() { "; 0" } else { "" }).unwrap();
    }
    s.push_str("        _ => { missing(\"a function that the system calls\"); 0 },\n    }\n}\n");
    s
}

/// Assemblies, their files, and classes that the program makes by their names.
fn reflection(p: &Program, starts_with: &[Vec<Meth>]) -> String {
    let mut s = String::from("namespace sdafny\n\n// Assemblies, their files, and classes that the program makes by their names.\n\n");
    writeln!(s, "/// The assembly that the program begins in.\npub const MAIN_ASSEMBLY: u32 = {}", p.module(&starts_with[0][0].0.def.module.m.name)).unwrap();
    let (mut rows, mut data): (Vec<u32>, Vec<u8>) = (vec![], vec![]);
    for (a, n, d) in natives::resources() {
        rows.extend([p.module(&a) as u32, data.len() as u32, n.len() as u32, (data.len() + n.len()) as u32, d.len() as u32]);
        data.extend(n.as_bytes());
        data.extend(d);
    }
    // Of the others, only the names.
    let known = natives::resources();
    for (k, m) in p.modules.iter().enumerate() {
        for (n, _) in assembly(m).unwrap().m.embedded() {
            if !known.iter().any(|x| x.0 == *m && x.1 == n) {
                rows.extend([k as u32, data.len() as u32, n.len() as u32, u32::MAX, 0]);
                data.extend(n.as_bytes());
            }
        }
    }
    writeln!(s, "\n/// Files in assemblies: for each one its assembly, place and length of its name, and place and length of what is in it.\npub const FILES: u64 = {}", rows.len() / 5).unwrap();
    s.push_str(&numbers("FILE_FACTS", &rows));
    data.push(0);
    s.push_str(&long_bytes("FILE_DATA", "fileData", &data));
    // What the files say about their versions.
    let mut versions: Vec<u32> = vec![];
    let mut text: Vec<u8> = vec![];
    for m in &p.modules {
        let v = assembly(m).unwrap().attributes(0x2000_0001, "AssemblyFileVersionAttribute").first().map_or(vec![], |v| v[3..3 + v[2] as usize].to_vec());
        versions.extend([text.len() as u32, v.len() as u32]);
        text.extend(v);
    }
    s.push_str("/// The version of the file of each assembly: place and length of the text.\n");
    s.push_str(&numbers("FILE_VERSIONS", &versions));
    text.push(0);
    s.push_str(&bytes("VERSION_TEXT", &text));
    let (mut versions, mut text): (Vec<u32>, Vec<u8>) = (vec![], vec![]);
    for m in &p.modules {
        let v = assembly(m).unwrap().attributes(0x2000_0001, "AssemblyInformationalVersionAttribute").first().map_or(vec![], |v| v[3..3 + v[2] as usize].to_vec());
        versions.extend([text.len() as u32, v.len() as u32]);
        text.extend(v);
    }
    s.push_str("/// What `[AssemblyInformationalVersion]` says for each assembly: place and length of the text.\n");
    s.push_str(&numbers("WHOLE_VERSIONS", &versions));
    text.push(0);
    s.push_str(&bytes("WHOLE_VERSION_TEXT", &text));
    s.push_str("\n/// A new object of the class with that number.\npub fn makeByClass(c: u32, vm: VM, mut th: Th) -> Object needs { Os } fails { Ex } {\n    match c {\n");
    let mut all = natives::by_name();
    all.sort_by_key(|t| p.id(*t));
    for t in all {
        let f = Fun::New(Meth::new(t.tdef().unwrap().empty_ctor(), t, &[]));
        let fx = p.fun_fx(f);
        let start = if p.r.started.contains(&t) && crate::build::exact_start(t) { format!("{}(vm, mut th)?; ", p.starter(t)) } else { String::new() };
        let mut v: Vec<String> = if p.context(f) == Context::Given { exact_row(p, f.meth()).into_iter().collect() } else { vec![] };
        v.extend(ends(fx, false));
        writeln!(s, "        {} => {{ {start}Object {{ r: {}({}){}.r }} }},", p.id(t), p.names.fun(p.code(f)), v.join(", "), q(fx)).unwrap();
    }
    s.push_str("        _ => { missingClass(\"to make an object by the name of its class: \", c); Object.null },\n    }\n}\n");
    let all: Vec<String> = natives::by_name().iter().map(|t| format!("c == {}", p.id(*t))).collect();
    writeln!(s, "/// Whether that function has the class.\npub fn canMake(c: u32) -> bool {{ {} }}", if all.is_empty() { "false".into() } else { all.join(" || ") }).unwrap();
    s.push_str(&by_type(p));
    s
}
/// A box around what a method gives, or the object that it gives.
fn boxed(p: &Program, m: Meth, e: String) -> String {
    let t = m.sig().ret;
    if t.is_void() {
        return format!("{e}; Object.null");
    }
    if t.is_ref() {
        return format!("Object {{ r: {}.r }}", paren(&e));
    }
    match (t.nullable_of(), emit::letter(t)) {
        (Some(u), _) => format!("{}.{}({e}, {}, vm, mut th)?", p.names.ty(t), boxing(t), p.id(u)),
        (None, Some(l)) => format!("box{l}({e}, {}, vm, mut th)?", p.id(t)),
        _ => format!("{}.{}({e}, {}, vm, mut th)?", p.names.ty(t), boxing(t), p.id(t)),
    }
}
/// The function that puts a struct into a box. To make the box can collect, and then the objects in the struct have to be kept: the code of a method does so for its own variables, but nobody does for what a method has just given.
fn boxing(t: Ty) -> &'static str {
    if layout::refs(t).is_empty() { "box" } else { "keep_box" }
}
/// Generic methods for a type that only the running program knows: the number of its class says which one is called.
fn by_type(p: &Program) -> String {
    let mut by: BTreeMap<String, Vec<Meth>> = BTreeMap::new();
    for m in natives::generic() {
        by.entry(emit_name(&m.0.def.full())).or_default().push(m);
    }
    let mut s = String::new();
    for (n, l) in by {
        writeln!(s, "\n/// {}, for the type of the class `c`. An answer that is no object is in a box.", l[0].0.def.full()).unwrap();
        let params = l[0].takes().len() - 1;
        let extra: String = (0..params).map(|i| format!("a{i}: u32, ")).collect();
        writeln!(s, "pub fn call_{n}(c: u32, o: u32, {extra}vm: VM, mut th: Th) -> Object needs {{ Os }} fails {{ Ex }} {{\n    match c {{").unwrap();
        for m in l {
            let args: Vec<String> = (0..params).map(|i| format!("@ {{ r: a{i} }}")).collect();
            let (e, _) = target(p, m, "o", &args, if p.context(Fun::Code(m, 0)) == Context::Given { exact_row(p, m) } else { None }, m.sig().ret);
            writeln!(s, "        {} => {{ {} }},", p.id(m.0.args[0]), boxed(p, m, e)).unwrap();
        }
        writeln!(s, "        _ => {{ missingClass(\"a generic method for the type \", c); Object.null }},\n    }}\n}}").unwrap();
    }
    s
}
fn emit_name(n: &str) -> String {
    crate::names::clean(n)
}
/// The tables of assemblies that the program looks into, and all members that it can call while it runs: see `reflect.rs`.
fn members(p: &Program) -> String {
    use crate::reflect;
    let t = reflect::tables(p);
    let mut s = String::from("namespace sdafny\n\n// What the program knows about its own types, methods, properties and attributes: see runtime/net/members.blood.\n\n");
    writeln!(s, "pub const MORE_TYPES: u32 = {}\npub const MEMBER_HEAD: u64 = {}\npub const MEMBER_TABLE: u64 = {}", reflect::more_types(), reflect::HEAD, reflect::TABLE).unwrap();
    s.push_str("/// For each assembly of the program, which of those with tables it is, or the highest number.\n");
    s.push_str(&numbers("MEMBERS_OF", &t.of));
    s.push_str("/// For each one with tables: where its names and its blobs begin, and the number of the assembly; then for each table its place, its rows, their length, and place and length of the columns.\n");
    s.push_str(&numbers("MEMBER_SHAPE", &t.shape));
    s.push_str("/// For each one where its types, those of others, the constructors of attributes, its methods, and the virtual methods of its types begin in the next table.\n");
    s.push_str(&numbers("MEMBER_STARTS", &t.starts));
    s.push_str(&long("MEMBER_REFS", "memberRef", &t.refs));
    s.push_str(&long("MEMBER_VIRTUALS", "memberVirtual", &t.virtuals));
    s.push_str("/// Arguments of generic methods: how many, and the classes.\n");
    s.push_str(&numbers("MEMBER_LISTS", &t.lists));
    s.push_str("/// Members that the program can call, sorted: the class, the row of the method, and the arguments.\n");
    s.push_str(&long("MEMBER_CALLS", "memberCall", &t.calls.iter().flat_map(|c| c.0).collect::<Vec<_>>()));
    writeln!(s, "pub const MEMBER_COUNT: u32 = {}", t.calls.len()).unwrap();
    s.push_str("/// Fields of objects, sorted: the class, the row of the field, its place in bytes, and the class of what it holds.\n");
    s.push_str(&long("MEMBER_FIELDS", "memberField", &t.fields.concat()));
    writeln!(s, "pub const FIELD_COUNT: u32 = {}", t.fields.len()).unwrap();
    s.push_str("/// Each generic type without its arguments, and a class that is made of it: sorted.\n");
    s.push_str(&long("INSTANCES", "instanceAt", &t.instances));
    writeln!(s, "pub const INSTANCE_COUNT: u32 = {}", t.instances.len() / 2).unwrap();
    s.push_str(&numbers("MEMBER_WORDS", &t.data.iter().map(|d| d.len() as u32).collect::<Vec<_>>()));
    let mut arms = String::new();
    for (k, d) in t.data.iter().enumerate() {
        write!(arms, "        {k} => {{ ").unwrap();
        for (i, c) in d.chunks(1 << 19).enumerate() {
            s.push_str(&numbers(&format!("MEMBER_DATA_{k}_{i}"), c));
            write!(arms, "vm.place(at + {}, MEMBER_DATA_{k}_{i}); ", i << 19).unwrap();
        }
        arms.push_str("},\n");
    }
    writeln!(s, "/// Copies the tables of an assembly to the word `at`.\n@overflow(wrap) pub fn memberData(k: u32, at: u32, vm: VM) needs {{ Os }} {{\n    match k {{\n{arms}        _ => {{ let _ = at }},\n    }}\n}}").unwrap();
    // The arguments lie where .NET puts them: an address for each, and there the number, the struct, or the reference.
    const MANY: usize = 256;
    let mut groups = String::new();
    for (g, l) in t.calls.chunks(MANY).enumerate() {
        writeln!(groups, "        {g} => invoke_{g}(k, o, a, vm, mut th)?,").unwrap();
        writeln!(s, "fn invoke_{g}(k: u32, o: u32, a: u64, vm: VM, mut th: Th) -> Object needs {{ Os }} fails {{ Ex }} {{\n    let l = locOf(a)\n    match k {{").unwrap();
        for (i, (_, m)) in l.iter().enumerate() {
            let m = *m;
            let args: Vec<String> = m.sig().params.iter().enumerate().map(|(i, t)| {
                let at = format!("vm.getAat(l, {})", i * 8);
                match (t.is_ref(), letter(*t)) {
                    (true, _) => format!("@ {{ r: vm.getLat({at}, 0) }}"),
                    (_, Some(c)) => format!("vm.get{c}at({at}, 0)#{}", t.number().unwrap().blood()),
                    _ => format!("{}.at(vm, {at}, 0)", p.names.ty(*t)),
                }
            }).collect();
            let call = if reflect::virt(m) {
                let Some(slot) = p.slots.get(&m.shape()) else {
                    writeln!(s, "        {} => {{ fail noMethod(vm.cls(o)) }},", g * MANY + i).unwrap();
                    continue;
                };
                let mut v = vec![format!("{} {{ r: o }}", p.names.ty(m.shape().0.owner))];
                v.extend(args.iter().zip(m.shape().takes().iter().skip(1)).map(|(a, t)| fit(p, a, *t)));
                if slot.select {
                    v.push(p.rows.get(&Row::Meth(m)).copied().unwrap_or(0).to_string());
                }
                v.extend(ends(slot.fx, false));
                format!("{}({}){}", slot.name, v.join(", "), q(slot.fx))
            } else {
                let row = if p.context(Fun::Code(m, 0)) == Context::Given { exact_row(p, m) } else { None };
                target(p, m, "o", &args, row, m.sig().ret).0
            };
            let start = if p.r.started.contains(&m.0.owner) && (m.0.def.is_static() || m.name() == ".ctor") { format!("{}(vm, mut th)?; ", p.starter(m.0.owner)) } else { String::new() };
            writeln!(s, "        {} => {{ {start}{} }}, // {}", g * MANY + i, boxed(p, m, call), m.to_string().chars().take(160).collect::<String>()).unwrap();
        }
        s.push_str("        _ => Object.null,\n    }\n}\n");
    }
    writeln!(s, "/// Calls a member: `a` is the address of a list with the address of each argument. What it gives is in a box if it is no object.\npub fn invoke(k: u32, o: u32, a: u64, vm: VM, mut th: Th) -> Object needs {{ Os }} fails {{ Ex }} {{\n    match k / {MANY} {{\n{groups}        _ => {{ missing(\"a member by its name\"); Object.null }},\n    }}\n}}").unwrap();
    s
}

/// What threads do that were made for other objects than those of the class `Thread`.
fn work() -> String {
    let mut s = String::from("\n/// What a thread does that was made for this object.\npub fn threadWork(o: u32, vm: VM, mut th: Th) needs { Os } fails { Ex } {\n    match vm.cls(o) {\n");
    for (c, f) in natives::work() {
        writeln!(s, "        C_{c} => {f}({c} {{ r: o }}, vm, mut th)?,").unwrap();
    }
    s.push_str("        _ => {},\n    }\n}\n");
    s
}
/// The functions of the system that the program calls. Their pointers are numbers of bytes in the heap, and the collector need not wait for the thread meanwhile.
fn calls(p: &Program) -> String {
    let _ = p;
    let mut s = String::from("// Functions of the system. Pointers are places in the heap, and while such a function runs, the collector need not wait for the thread.\n\n");
    for e in natives::externs() {
        let sig = e.m.sig();
        let n = &e.native;
        let define: Vec<String> = n.params.iter().enumerate().map(|(i, t)| format!("a{i}: {t}")).chain(["vm: VM".into(), "mut th: Th".into()]).collect();
        let args: Vec<String> = sig.params.iter().enumerate().map(|(i, _)| if n.params[i] == "Loc" { format!("a{i}.ptr()") } else { format!("a{i}") }).collect();
        let call = format!("Os.{}({})", e.call, args.join(", "));
        // Other threads can collect meanwhile. What the function says in `errno` is kept: later calls of the runtime can change it.
        let (get, r) = if n.ret == "()" { ("", "") } else { ("let r = ", "; r") };
        writeln!(s, "pub fn {}({}){} {{ Os.errno_set(vm.t(th.id, T_ERRNO).to_i32()); th.outside(vm); {get}{call}; let e = Os.errno(); th.inside(vm); vm.setT(th.id, T_ERRNO, e.to_u32()){r} }}", n.name, define.join(", "), head(OS, &n.ret)).unwrap();
    }
    s
}
/// The package for Blood: the runtime beside the program, with the functions of the system that it calls.
pub fn package(dirs: &str, out: &Path) {
    let mut symbols: Vec<String> = vec![];
    // What the C sources call of the program.
    let mut exports: Vec<String> = vec![];
    let mut sources = vec![];
    let first = Path::new(dirs.split(',').next().unwrap());
    std::fs::write(out.join("gen/icu.blood"), crate::icu::tables(first, |n, t, v| table(n, t, v))).unwrap();
    for (i, f) in dirs.split(',').enumerate().flat_map(|(i, d)| natives::files(Path::new(d)).into_iter().map(move |f| ((i, d), f))) {
        // Data that only the translator reads.
        if f.extension().is_some_and(|e| ["icu", "txt"].iter().any(|x| e == *x)) && f.file_name().unwrap() != "LICENSE.TXT" {
            continue;
        }
        let dir = if i.0 == 0 { "runtime" } else { Path::new(i.1).file_name().unwrap().to_str().unwrap() };
        let to = Path::new(dir).join(f.strip_prefix(i.1).unwrap());
        std::fs::create_dir_all(out.join(&to).parent().unwrap()).unwrap();
        let mut b = std::fs::read(&f).unwrap();
        if to.ends_with("native/os.blood") {
            let t = String::from_utf8(b).unwrap();
            symbols = t.lines().filter_map(|l| l.trim().strip_prefix("fn ")?.split('"').nth(1)).map(|s| s.to_string()).collect();
            let mut more = String::new();
            for e in natives::externs() {
                let sig = e.m.sig();
                let ps: Vec<String> = sig.params.iter().enumerate().map(|(i, _)| format!("a{i}: {}", if e.native.params[i] == "Loc" { "u64" } else { &e.native.params[i] })).collect();
                writeln!(more, "    fn {}({}) -> {} = \"{}\";", e.call, ps.join(", "), e.native.ret, e.symbol()).unwrap();
                if !symbols.contains(&e.symbol()) {
                    symbols.push(e.symbol());
                }
            }
            for f in natives::system() {
                writeln!(more, "    {f}").unwrap();
                symbols.push(f.split('"').nth(1).unwrap().to_string());
            }
            b = t.replace("    // more\n", &more).into_bytes();
        }
        let c = to.extension().is_some_and(|e| e == "c");
        if to.extension().is_some_and(|e| e == "blood") {
            exports.extend(std::str::from_utf8(&b).unwrap().lines().filter_map(|l| l.strip_prefix("@export(\"")?.split('"').next()).map(|s| s.to_string()));
        }
        if c && to.starts_with("runtime/native/dotnet") && natives::target() == natives::System::Mac {
            b.splice(0..0, *b"#include \"names.h\"\n#line 1\n");
        }
        std::fs::write(out.join(&to), b).unwrap();
        if c {
            sources.push(format!("{:?}", to.display().to_string()));
        }
    }
    let symbols: Vec<String> = symbols.iter().chain(&exports).map(|s| format!("{s:?}")).collect();
    // As .NET's own build sets them for each system.
    let system: &[&str] = match natives::target() {
        natives::System::Windows => &["-DUNICODE", "-D_UNICODE"],
        natives::System::Mac => &["-D_DARWIN_C_SOURCE", "-D__APPLE_USE_RFC_3542", "-DTARGET_OSX=1", "-DTARGET_APPLE=1"],
        _ => &["-D_GNU_SOURCE", "-DTARGET_LINUX=1"],
    };
    let windows = natives::target() == natives::System::Windows;
    let unix: &[&str] = if windows { &[] } else { &["-DTARGET_UNIX=1", "-DHOST_UNIX=1", "-DTARGET_64BIT=1", "-DHAS_CONSOLE_SIGNALS"] };
    let mut flags: Vec<String> = system.iter().chain(unix).map(|f| f.to_string()).collect();
    // What these functions answer has to lie in the block that the program knows: see memory.c. Apple's headers give some of them other names, so there names.h does it, after them.
    if natives::target() == natives::System::Linux {
        flags.extend(["malloc", "calloc", "realloc", "free", "strdup", "realpath", "strerror_r", "opendir", "readdir", "closedir", "aligned_alloc"].map(|f| format!("-D{f}=sd_{f}")));
        flags.push("-Dmalloc_usable_size=sd_malloc_size".into());
    }
    let flags: Vec<String> = flags.iter().map(|s| format!("{s:?}")).collect();
    // The functions of other C sources come with a package of their own, which lies beside this one: Z3.
    let deps = if !natives::system().iter().any(|f| f.contains("\"sdz_")) { "" } else { "    deps: [Dep { name: \"z3\", source: .Path { path: \"z3\" }, allow_ffi: true }]\n" };
    if !deps.is_empty() {
        std::fs::write(out.join("workspace.blood"), "Workspace { members: [\".\", \"z3\"] }\n").unwrap();
    }
    let text = format!(
        "Package {{\n    name: \"sdafny\"\n    entry: \"sdafny.main\"\n{deps}    ffi: Ffi {{\n        symbols: [{}]\n        {}: Link {{ c_sources: [{}], {}c_flags: [{}] }}\n    }}\n}}\n",
        symbols.join(", "),
        natives::system_name(),
        sources.join(", "),
        if windows { format!("libs: [{}], ", natives::DLLS.iter().filter(|l| **l != "ucrtbase").map(|l| format!("{l:?}")).collect::<Vec<_>>().join(", ")) } else { format!("include_dirs: [\"runtime/native/dotnet\", \"runtime/native/dotnet/{}\"], ", natives::system_name()) },
        flags.join(", ")
    );
    std::fs::write(out.join("package.blood"), text).unwrap();
}

/// Calls `Main` with the arguments of the program, and answers its exit code.
pub fn main(p: &Program, all: &[Vec<Meth>], one: bool) -> String {
    let array = Ty::array(Ty::string());
    let args = p.ids.get(&array).copied().unwrap_or(0);
    let call = |m: Meth, pad: &str, s: &mut String| {
        let f = Fun::Code(m, 0);
        if !p.r.codes.contains_key(&p.code(f)) {
            return format!("{{ absent({}, vm, mut th)?; {} }}", emit::quote(&m.to_string()), p.zero(m.sig().ret));
        }
        let fx = p.fun_fx(f);
        let mut v = vec![];
        if m.sig().this {
            let n = Fun::New(Meth::new(m.0.owner.tdef().unwrap().method(".ctor"), m.0.owner, &[]));
            let nx = p.fun_fx(n);
            v.push(format!("{}({}){}", p.names.fun(p.code(n)), ends(nx, false).join(", "), q(nx)));
        }
        if !m.sig().params.is_empty() {
            v.push("args".to_string());
        }
        v.extend(ends(fx, false));
        if p.r.started.contains(&m.0.owner) {
            writeln!(s, "{pad}{}(vm, mut th)?", p.starter(m.0.owner)).unwrap();
        }
        format!("{}({}){}", p.names.fun(p.code(f)), v.join(", "), q(fx))
    };
    let mut s = format!("namespace sdafny\n\npub const ARGUMENTS: u32 = {args}\n");
    if one {
        s.push_str("/// The method that the program begins with.\npub fn programMain(args: Arr, vm: VM, mut th: Th) -> i32 needs { Os } fails { Ex } {\n");
        let m = all[0][0];
        let e = call(m, "    ", &mut s);
        s.push_str(&if m.sig().ret.is_void() { format!("    {e}\n    exitCode(vm)\n}}\n") } else { format!("    {e}\n}}\n") });
        return s;
    }
    // Tests: each one is a method that gives a number, or several that give 100 or nothing.
    s.push_str("/// The first argument says which program runs.\npub fn programMain(args: Arr, vm: VM, mut th: Th) -> i32 needs { Os } fails { Ex } {\n    let which: u32 = 0\n    for t in vm.args { for b in t { which = which * 10 + (b - 48).to_u32() } }\n    let none = Arr { r: newArr(ARGUMENTS, 0, 4, vm, mut th)? }\n    match which {\n");
    for (i, _) in all.iter().enumerate() {
        writeln!(s, "        {i} => program{i}(none, vm, mut th)?,").unwrap();
    }
    s.push_str("        _ => 1,\n    }\n}\n");
    for (i, l) in all.iter().enumerate() {
        writeln!(s, "// {}\nfn program{i}(args: Arr, vm: VM, mut th: Th) -> i32 needs {{ Os }} fails {{ Ex }} {{", l[0].0.def.module.m.name).unwrap();
        for m in l {
            let e = call(*m, "    ", &mut s);
            if l.len() == 1 && m.0.def.attributes("FactAttribute").is_empty() {
                writeln!(s, "    {}", if m.sig().ret.is_void() { format!("{e}\n    exitCode(vm)") } else { e }).unwrap();
            } else if m.sig().ret == Ty::prim(Prim::I4) {
                writeln!(s, "    let r: i32 = {e}\n    if r != 100 {{ return r }}").unwrap();
            } else {
                writeln!(s, "    {}{e}", if m.sig().ret.is_void() { String::new() } else { format!("let _: {} = ", p.names.ty(m.sig().ret)) }).unwrap();
            }
        }
        writeln!(s, "{}}}", if l.len() == 1 && l[0].0.def.attributes("FactAttribute").is_empty() { "" } else { "    100\n" }).unwrap();
    }
    s
}

/// The number that .NET's files have for a kind of type.
fn element_kind(t: Ty) -> u32 {
    if let Some(p) = t.as_prim().or(t.underlying()) {
        return match p {
            Prim::Void => 1,
            Prim::Bool => 2,
            Prim::Char => 3,
            Prim::I1 => 4,
            Prim::U1 => 5,
            Prim::I2 => 6,
            Prim::U2 => 7,
            Prim::I4 => 8,
            Prim::U4 => 9,
            Prim::I8 => 10,
            Prim::U8 => 11,
            Prim::R4 => 12,
            Prim::R8 => 13,
            Prim::I => 24,
            Prim::U => 25,
        };
    }
    match t.0.k {
        Kind::Array(_) => 29,
        Kind::Multi(..) => 20,
        Kind::ByRef(_) => 16,
        Kind::Ptr(_) => 15,
        Kind::Fn(_) => 27,
        _ if t.is_value() => 17,
        _ => 18,
    }
}
/// What types are called: for each class its definition and its arguments, and for each definition its name, that of its namespace, the one that it stands in, and where it comes from.
fn names(p: &Program) -> String {
    let mut defs: Vec<&'static TDef> = vec![];
    let mut at: HashMap<&'static TDef, u32> = HashMap::new();
    fn number(d: &'static TDef, defs: &mut Vec<&'static TDef>, at: &mut HashMap<&'static TDef, u32>) -> u32 {
        if let Some(o) = d.outer {
            number(o, defs, at);
        }
        *at.entry(d).or_insert_with(|| {
            defs.push(d);
            defs.len() as u32 - 1
        })
    }
    let (mut classes, mut args) = (vec![], vec![0]);
    for (i, t) in p.classes.iter().enumerate() {
        let k = match t.0.k {
            _ if i == 0 => 0,
            Kind::Def(d, _) => number(d, &mut defs, &mut at),
            Kind::Array(_) => 0xffff_ff00,
            Kind::Multi(_, r) => 0xffff_ff00 | r,
            Kind::ByRef(_) => 0xffff_fffe,
            _ => 0xffff_ffff,
        };
        classes.extend([k, args.len() as u32]);
        if i > 0 {
            args.extend(t.args().iter().map(|t| p.ids.get(t).copied().unwrap_or(0)));
        }
    }
    classes.extend([0, args.len() as u32]);
    let mut text: Vec<u8> = vec![];
    let mut place: HashMap<&str, u32> = HashMap::new();
    let mut put = |s: &'static str| {
        let n = *place.entry(s).or_insert_with(|| {
            text.extend(s.as_bytes());
            (text.len() - s.len()) as u32
        });
        [n, s.len() as u32]
    };
    let mut facts = vec![];
    let identities: Vec<u32> = p.modules.iter().flat_map(|m| put(Box::leak(assembly(m).unwrap().m.identity().into_boxed_str()))).collect();
    for d in &defs {
        let k = p.module(&d.module.m.name);
        facts.extend(put(d.name));
        facts.extend(put(d.ns));
        // The highest bit, which .NET has no use for: a struct with a constructor of its own that takes nothing.
        let own = d.own().is_value() && d.methods.iter().any(|m| m.name == ".ctor" && m.sig().params.is_empty());
        facts.extend([d.outer.map_or(0, |o| at[o] + 1), d.flags | (own as u32) << 31, k as u32, d.row]);
    }
    let mut s = String::from("\n/// For each class: its definition, and where its arguments begin. For each definition: place and length of its name and of its namespace, the one around it, flags, its assembly and its row there.\n");
    s.push_str("/// Those of which some arguments are `object` for all references: see `types.rs`.\n");
    s.push_str(&numbers("BLURRED_DEFS", &defs.iter().enumerate().filter(|(_, d)| d.blurs() != 0).map(|(i, _)| i as u32).chain([0xfffffffe]).collect::<Vec<_>>()));
    s.push_str(&numbers("CLASS_DEFS", &classes));
    s.push_str(&numbers("CLASS_ARGS", &args));
    s.push_str(&numbers("DEF_FACTS", &facts));
    s.push_str("/// For each assembly, place and length of its whole name.\n");
    s.push_str(&numbers("ASSEMBLIES", &identities));
    if text.is_empty() {
        text.push(0);
    }
    // The names and values of enums, for each class that is one: its number, where they begin, and how many there are.
    let (mut enums, mut enum_names, mut enum_values) = (vec![], vec![], vec![]);
    for (i, t) in p.classes.iter().enumerate() {
        if t.underlying().is_none() {
            continue;
        }
        let from = enum_values.len() as u32;
        for f in t.tdef().unwrap().fields.iter().filter(|f| f.is_static()) {
            let Some((_, v)) = f.constant() else { continue };
            enum_names.extend({
                let n = *place.entry(f.name).or_insert_with(|| {
                    text.extend(f.name.as_bytes());
                    (text.len() - f.name.len()) as u32
                });
                [n, f.name.len() as u32]
            });
            enum_values.push(v.iter().enumerate().map(|(i, b)| (*b as u64) << (8 * i)).sum::<u64>());
        }
        enums.extend([i as u32, from, enum_values.len() as u32 - from]);
    }
    enums.extend([u32::MAX, 0, 0]);
    s.push_str(&numbers("ENUMS", &enums));
    s.push_str(&numbers("ENUM_NAMES", &enum_names));
    s.push_str(&table("ENUM_VALUES", "u64", enum_values.iter().chain([&0]).map(|b| b.to_string())));
    s.push_str(&bytes("DEF_TEXT", &text));
    // Streams with the old way of reading (1) or writing (2) in the background as their own.
    let stream = Ty::named("System.IO", "Stream");
    let old = p.classes.iter().enumerate().skip(1).filter(|(_, t)| matches!(t.0.k, Kind::Def(..)) && !t.is_interface() && t.fits(stream)).flat_map(|(i, t)| {
        let own = |names: [&str; 2]| t.slots().iter().any(|s| s.decl.0.owner == stream && names.contains(&s.decl.name()) && s.runs.0.owner != stream);
        [i as u32, own(["BeginRead", "EndRead"]) as u32 | (own(["BeginWrite", "EndWrite"]) as u32) << 1]
    }).collect::<Vec<u32>>();
    s.push_str(&numbers("OLD_STREAMS", &old.chunks(2).filter(|x| x[1] != 0).flatten().copied().chain([0, 0]).collect::<Vec<_>>()));
    for (n, l) in natives::texts_on() {
        let w = l.iter().map(|x| x.len()).max().unwrap_or(0);
        let all = l.iter().flat_map(|x| (0..w).map(move |i| x.get(i).cloned().flatten()));
        // Null is a text that no attribute has.
        writeln!(s, "/// Texts of an attribute on the values of an enum, {w} for each. A single zero stands for null.\npub const {n}: [str; {}] = [{}]", l.len() * w, all.map(|t| t.map_or("\"\\0\"".into(), |t| format!("{t:?}"))).collect::<Vec<_>>().join(", ")).unwrap();
    }
    writeln!(s, "pub const MODULES: [str; {}] = [{}]\n/// A word for the object of each one.\npub const ASSEMBLIES_AT: u32 = {}", p.modules.len(), p.modules.iter().map(|m| format!("{m:?}")).collect::<Vec<_>>().join(", "), p.assemblies_at).unwrap();
    s
}
