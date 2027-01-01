//! Translates a .NET program to Blood.
//!
//!     translator count RUNTIME-DIR PROGRAM.dll DIR...    what the program reaches, in numbers

mod build;
mod emit;
mod flow;
mod icu;
mod il;
mod ir;
mod layout;
mod live;
mod meta;
mod names;
mod natives;
mod ops;
mod polls;
mod program;
mod reach;
mod reflect;
mod texts;
mod types;
mod write;

use reach::{Fun, Reach};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use types::*;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if std::env::var("RUST_BACKTRACE").is_err() {
        std::panic::set_hook(Box::new(|_| {}));
    }
    if let Err(e) = std::thread::Builder::new().stack_size(4 << 30).spawn(move || run(args)).unwrap().join() {
        eprintln!("{}", e.downcast_ref::<String>().cloned().unwrap_or_else(|| e.downcast_ref::<&str>().unwrap_or(&"a mistake").to_string()));
        std::process::exit(1);
    }
}

/// The method that a program begins with.
fn entry(program: &Path) -> Meth {
    let m = assembly(program.file_stem().unwrap().to_str().unwrap()).expect("no program");
    let t = m.entry().expect("no method to begin with");
    Meth::new(t, t.owner().own(), &[])
}

/// The methods that one of .NET's tests consists of: its `Main`, or all that are marked as facts.
fn facts(program: &Path) -> Vec<Meth> {
    let m = assembly(program.file_stem().unwrap().to_str().unwrap()).unwrap_or_else(|| panic!("no {}", program.display()));
    let mut v: Vec<&'static MDef> = m.types().iter().flat_map(|t| t.methods.iter()).filter(|d| !d.attributes("FactAttribute").is_empty()).copied().collect();
    if v.is_empty() {
        v.push(m.entry().unwrap_or_else(|| panic!("{} has no entry", program.display())));
    }
    v.sort_by_key(|d| d.row);
    v.iter().map(|d| Meth::new(d, d.owner().own(), &[])).collect()
}

/// What the program uses at least: its `Main`, and all that the runtime needs.
fn roots(mains: &[Meth]) -> Vec<reach::Use> {
    let mut v = reach::runtime_uses();
    // What the program makes by its name.
    for t in natives::by_name() {
        v.push(reach::Use::Make(t));
        v.push(reach::Use::Fun(Fun::New(Meth::new(t.tdef().unwrap().empty_ctor(), t, &[]))));
    }
    for m in mains {
        v.push(reach::Use::Start(m.0.owner));
        v.push(reach::Use::Fun(Fun::Code(*m, 0)));
        // An object for a test that is no static method.
        if m.sig().this {
            let c = m.0.owner.tdef().unwrap().method(".ctor");
            v.push(reach::Use::Make(m.0.owner));
            v.push(reach::Use::Fun(Fun::New(Meth::new(c, m.0.owner, &[]))));
        }
    }
    v
}
/// Translates the programs: with more than one, the first argument on the command line says which one runs.
fn write(runtime: &str, out: &str, programs: Vec<Vec<Meth>>, one: bool) {
    let all: Vec<Meth> = programs.iter().flatten().copied().collect();
    let p = program::Program::new(Reach::go(roots(&all)));
    write::program(&p, &programs, one, Path::new(out));
    write::package(runtime, Path::new(out));
    let m = natives::missing();
    if !m.is_empty() {
        println!("{} things missing", m.len());
    }
    for (s, n) in m.iter().take(400) {
        println!("  {n} {s}");
    }
}

fn run(args: Vec<String>) {
    let at: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    match at.as_slice() {
        ["count", runtime, program, dirs @ ..] => {
            let program = PathBuf::from(program);
            look_in([program.parent().unwrap().to_path_buf()].into_iter().chain(dirs.iter().map(PathBuf::from)).collect());
            natives::read(runtime);
            let start = std::time::Instant::now();
            let r = Reach::go(roots(&[entry(&program)]));
            println!("{} functions with {} codes, {} apart, {} types made, {} asked for, {} virtual methods called, {} delegates; {:?}", r.seen.len(), r.codes.len(), r.apart.len(), r.made.len(), r.named.len(), r.calls.len(), r.delegates.len(), start.elapsed());
            let mut by: BTreeMap<&str, (HashSet<&'static MDef>, usize, usize, usize)> = BTreeMap::new();
            for (f, c) in &r.codes {
                let e = by.entry(&f.meth().0.def.module.m.name).or_default();
                e.0.insert(f.meth().0.def);
                e.1 += 1;
                e.2 += c.of.len();
                e.3 += c.unit.blocks.iter().map(|b| b.stms.len()).sum::<usize>();
            }
            for (n, (d, k, e, s)) in by {
                println!("  {n}: {} methods, {k} codes, {e} functions, {s} statements", d.len());
            }
            for f in &r.apart {
                println!("  apart: {f:?}");
            }
            let mut deep: BTreeMap<u32, (usize, String)> = BTreeMap::new();
            for f in r.seen.keys() {
                let m = f.meth();
                let e = deep.entry(m.0.owner.0.deep.max(m.0.args.iter().map(|t| t.0.deep).max().unwrap_or(0))).or_default();
                e.0 += 1;
                e.1 = m.to_string();
            }
            for (d, (n, m)) in deep {
                println!("  types {d} deep: {n} functions, such as {}", m.chars().take(300).collect::<String>());
            }
            let mut callers = 0;
            for (f, c) in &r.codes {
                for u in &c.varied {
                    if let reach::Use::Fun(g) = u {
                        if r.apart.contains(&g.shape()) {
                            callers += 1;
                            println!("  {f:?} calls {g:?}, which has to know its classes");
                        }
                    }
                }
            }
            println!("{callers} calls of such functions from shared code");
            // Classes that have two different methods for what is one call in shared code.
            let mut by: std::collections::HashMap<(Meth, Ty), HashSet<Meth>> = Default::default();
            let mut gvm = BTreeMap::<String, usize>::new();
            for (m, l) in &r.calls {
                if !m.0.args.is_empty() {
                    *gvm.entry(m.shape().to_string()).or_default() += 1;
                }
                for (t, x) in l {
                    by.entry((m.shape(), *t)).or_default().insert(*x);
                }
            }
            for ((m, t), l) in &by {
                if l.len() > 1 && m.0.args.is_empty() {
                    println!("  two: {t} for {m}: {:?}", l.iter().take(2).collect::<Vec<_>>());
                }
            }
            for (m, n) in gvm {
                println!("  generic and virtual: {m} for {n} classes");
            }
            let m = natives::missing();
            println!("{} things missing", m.len());
            for (s, n) in m.iter() {
                println!("  {n} {s}");
            }
            println!("{} methods in gaps", r.left_out.len());
            for m in &r.left_out {
                println!("  gap: {m}");
            }
        }
        // The files in an assembly.
        ["files", dll] => {
            let m = crate::meta::Module::assembly(Path::new(dll)).unwrap();
            m.embedded().iter().for_each(|(n, d)| println!("{n} {}", d.len()));
        }
        // How the program gets to a method: who uses it, who uses that one, and so on.
        ["why", runtime, name, program, dirs @ ..] => {
            let program = PathBuf::from(program);
            look_in([program.parent().unwrap().to_path_buf()].into_iter().chain(dirs.iter().map(PathBuf::from)).collect());
            natives::read(runtime);
            let r = Reach::go(roots(&[entry(&program)]));
            println!("{} functions", r.codes.len());
            if *name == "-" {
                // Which classes have the most of them.
                let mut by: BTreeMap<String, usize> = BTreeMap::new();
                r.codes.keys().for_each(|f| *by.entry(f.meth().0.def.owner().full()).or_default() += 1);
                let mut l: Vec<_> = by.into_iter().collect();
                l.sort_by_key(|x| std::cmp::Reverse(x.1));
                l.iter().take(45).for_each(|(n, k)| println!("  {k} {n}"));
                return;
            }
            let mut l: Vec<Fun> = r.seen.keys().filter(|f| f.meth().to_string().contains(name)).copied().collect();
            l.sort_by_cached_key(|f| f.meth().to_string());
            for f in l.into_iter().take(1) {
                let mut at = Some(f);
                while let Some(f) = at {
                    println!("  {}", f.meth());
                    at = r.seen[&f];
                }
                println!();
            }
        }
        // Where the program gets into a part: which methods outside of it use which ones inside.
        ["into", runtime, part, program, dirs @ ..] => {
            let program = PathBuf::from(program);
            look_in([program.parent().unwrap().to_path_buf()].into_iter().chain(dirs.iter().map(PathBuf::from)).collect());
            natives::read(runtime);
            let r = Reach::go(roots(&[entry(&program)]));
            let parts: Vec<&str> = part.split(',').collect();
            let inside = |s: &str| parts.iter().any(|p| s.starts_with(p));
            let (mut from, mut all) = (BTreeMap::<String, HashSet<String>>::new(), 0);
            for (f, c) in &r.codes {
                let me = f.meth().0.def.full();
                if inside(&me) {
                    all += 1;
                    continue;
                }
                for u in c.fixed.iter().chain(&c.varied) {
                    let to = match u {
                        reach::Use::Fun(f) => f.meth().0.def.full(),
                        reach::Use::Virtual(m) | reach::Use::Delegate(_, m, _) => m.0.def.full(),
                        reach::Use::Start(t) => t.to_string(),
                        _ => continue,
                    };
                    if inside(&to) {
                        from.entry(me.clone()).or_default().insert(to);
                    }
                }
            }
            println!("{all} of {} functions are inside", r.codes.len());
            for (m, l) in from {
                let mut l: Vec<String> = l.into_iter().collect();
                l.sort();
                println!("  {m}: {}", l.join(", "));
            }
        }
        // How many exact functions and classes there are of each generic one: where a program gets large.
        ["many", runtime, program, dirs @ ..] => {
            let program = PathBuf::from(program);
            look_in([program.parent().unwrap().to_path_buf()].into_iter().chain(dirs.iter().map(PathBuf::from)).collect());
            natives::read(runtime);
            let r = Reach::go(roots(&[entry(&program)]));
            let mut by: BTreeMap<String, usize> = BTreeMap::new();
            r.seen.keys().for_each(|f| *by.entry(f.meth().0.def.full()).or_default() += 1);
            r.made.iter().filter_map(|t| t.tdef()).for_each(|d| *by.entry(format!("class {}", d.full())).or_default() += 1);
            r.calls.keys().for_each(|m| *by.entry(format!("call {}", m.0.def.full())).or_default() += 1);
            let mut l: Vec<(usize, String)> = by.into_iter().map(|(n, k)| (k, n)).collect();
            l.sort_by(|a, b| b.0.cmp(&a.0));
            println!("{} functions, {} classes", r.seen.len(), r.made.len());
            l.iter().take(80).for_each(|(k, n)| println!("  {k} {n}"));
        }
        ["write", runtime, out, program, dirs @ ..] => {
            let program = PathBuf::from(program);
            look_in([program.parent().unwrap().to_path_buf()].into_iter().chain(dirs.iter().map(PathBuf::from)).collect());
            natives::read(runtime);
            write(runtime, out, vec![vec![entry(&program)]], true);
        }
        // .NET's own tests, many in one program.
        ["tests", runtime, out, list, dirs @ ..] => {
            let l: Vec<PathBuf> = std::fs::read_to_string(list).expect("no list").lines().map(PathBuf::from).collect();
            look_in(dirs.iter().map(PathBuf::from).chain(l.iter().map(|p| p.parent().unwrap().to_path_buf())).collect());
            natives::read(runtime);
            write(runtime, out, l.iter().map(|p| facts(p)).collect(), false);
        }
        _ => eprintln!("translator count RUNTIME-DIR PROGRAM.dll DIR...\ntranslator write RUNTIME-DIR[,DIR...] OUT-DIR PROGRAM.dll DIR...\ntranslator why RUNTIME-DIR NAME PROGRAM.dll DIR...\ntranslator into RUNTIME-DIR PREFIX,... PROGRAM.dll DIR..."),
    }
}
