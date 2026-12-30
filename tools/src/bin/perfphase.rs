//! perfphase: sums up the stacks of `perf script` by what the program was doing.
//!
//!     perf script -F comm,ip,sym,dso | perfphase [--phases FILE] [--top N]
//!
//! The same samples in four ways:
//! - which phase of the program they were in,
//! - what kind of work it was: garbage collector, just-in-time compiler, the rest of the runtime, or the program's own code,
//! - whose code the processor was in, and which classes of .NET's library,
//! - with --top N, the N functions that the processor was in most often.
//!
//! FILE has one phase in a line: its name, and behind it parts of names of functions, all separated by tabs. `A&B` wants
//! both. A sample belongs to the first line that fits the functions in its stack. Only the names of the functions count,
//! not the types of their parameters or results.

use std::collections::HashMap;
use std::io::{self, BufRead};
use std::{env, fs};

/// The name of a function, without the type of its result, its parameters, and the assemblies in brackets.
fn name(sym: &str) -> String {
    let sym = sym.replace("(anonymous namespace)", "{anonymous}");
    let (mut plain, mut depth) = (String::new(), 0);
    for c in sym.chars() {
        match c {
            '[' => depth += 1,
            ']' => depth -= 1,
            _ if depth == 0 => plain.push(c),
            _ => {}
        }
    }
    let end = plain.find('(').unwrap_or(plain.len());
    let start = plain[..end].rfind(' ').map_or(0, |i| i + 1);
    plain[start..end].to_string()
}

struct Sample {
    comm: String,
    /// From the function that the processor was in to the outermost one: name, symbol, and file.
    stack: Vec<(String, String, String)>,
}

fn kind(s: &Sample) -> &'static str {
    if s.comm.starts_with("z3") || s.comm.starts_with("fakez3") {
        return "Z3 or its stand-in";
    }
    for (_, sym, dso) in s.stack.iter().take(40) {
        if ["WKS::", "SVR::", "GCHeap", "GarbageCollect", "gc_heap"].iter().any(|x| sym.contains(x)) {
            return "garbage collector";
        }
        if dso.contains("libclrjit") || sym.contains("CILJit::") || sym.contains("UnsafeJitFunction") {
            return "just-in-time compiler";
        }
    }
    let (_, sym, dso) = &s.stack[0];
    if sym.contains("JIT_ClassProfile") || sym.contains("JIT_CountProfile") {
        return "counting for the just-in-time compiler";
    }
    if ["libcoreclr", "ld-linux", "libc.so", "libhost", "libstdc++"].iter().any(|x| dso.contains(x)) {
        return "the rest of the runtime";
    }
    "the program and its libraries"
}

/// Whose code the processor was in, and the class if it is one of .NET's library.
fn owner(s: &Sample) -> (&'static str, Option<String>) {
    if s.comm.starts_with("z3") || s.comm.starts_with("fakez3") {
        return ("Z3 or its stand-in", None);
    }
    let (name, sym, _) = &s.stack[0];
    // only names of compiled C# have the assembly in brackets
    let Some(class) = name.split("::").next().filter(|c| sym.contains('[') && !c.is_empty()) else { return ("the runtime: memory, collector, compiler", None) };
    let starts = |v: &[&str]| v.iter().any(|x| class.starts_with(x));
    if starts(&["Microsoft.Dafny", "Dafny"]) {
        ("Dafny", None)
    } else if starts(&["Microsoft.Boogie", "VC.", "VCGeneration", "SMTLib", "Core."]) {
        ("Boogie", None)
    } else if starts(&["System.Runtime.CompilerServices"]) {
        ("the runtime: casts, virtual calls, await", None)
    } else {
        (".NET's library", Some(class.to_string()))
    }
}

type Phases = Vec<(String, Vec<Vec<String>>)>;

fn phase<'a>(phases: &'a Phases, s: &Sample) -> &'a str {
    let anywhere = |part: &String| s.stack.iter().any(|(name, _, _)| name.contains(part.as_str()));
    phases.iter().find(|(_, parts)| parts.iter().any(|all| all.iter().all(anywhere))).map_or("everything else", |(n, _)| n)
}

fn show(title: &str, counts: &HashMap<String, u64>, total: u64, most: usize) {
    println!("{title}");
    let mut v: Vec<_> = counts.iter().collect();
    v.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    for (k, n) in v.into_iter().take(most) {
        println!("  {:5.1} %  {k}", 100.0 * *n as f64 / total as f64);
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let (mut phases, mut top): (Phases, usize) = (vec![], 0);
    for pair in args.chunks(2) {
        match (pair[0].as_str(), pair.get(1)) {
            ("--phases", Some(f)) => {
                for l in fs::read_to_string(f).expect("read the phases").lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
                    let mut c = l.split('\t');
                    let name = c.next().unwrap().to_string();
                    phases.push((name, c.map(|p| p.split('&').map(String::from).collect()).collect()));
                }
            }
            ("--top", Some(n)) => top = n.parse().expect("--top wants a number"),
            _ => panic!("perfphase [--phases FILE] [--top N]"),
        }
    }
    let mut total = 0;
    let (mut in_phase, mut kinds, mut owners, mut classes, mut functions) = (HashMap::new(), HashMap::new(), HashMap::new(), HashMap::new(), HashMap::new());
    let mut finish = |s: &mut Sample| {
        if s.stack.is_empty() {
            return;
        }
        total += 1;
        let add = |m: &mut HashMap<String, u64>, k: &str| *m.entry(k.to_string()).or_default() += 1;
        add(&mut in_phase, phase(&phases, s));
        add(&mut kinds, kind(s));
        let (o, class) = owner(s);
        add(&mut owners, o);
        if let Some(c) = class {
            add(&mut classes, &c);
        }
        add(&mut functions, if s.stack[0].0.is_empty() { "no name" } else { &s.stack[0].0 });
        s.stack.clear();
    };
    let mut s = Sample { comm: String::new(), stack: vec![] };
    for line in io::stdin().lock().lines() {
        let Ok(line) = line else { continue };
        if line.trim().is_empty() {
            finish(&mut s);
        } else if !line.starts_with([' ', '\t']) {
            finish(&mut s);
            s.comm = line.trim().to_string();
        } else {
            // "   7f12 symbol+0x12 (file)"
            let rest = line.trim().split_once(' ').map_or("", |x| x.1);
            let (sym, dso) = match rest.rfind(" (") {
                Some(p) if rest.ends_with(')') && !rest[p..].contains(',') => (&rest[..p], rest[p + 2..].trim_end_matches(')')),
                _ => (rest, ""),
            };
            s.stack.push((name(sym), sym.to_string(), dso.to_string()));
        }
    }
    finish(&mut s);
    println!("{total} samples");
    if !phases.is_empty() {
        show("phase", &in_phase, total, usize::MAX);
    }
    show("kind of work", &kinds, total, usize::MAX);
    show("whose code", &owners, total, usize::MAX);
    if !classes.is_empty() {
        show("classes of .NET's library", &classes, total, 12);
    }
    if top > 0 {
        show("functions", &functions, total, top);
    }
}

#[cfg(test)]
mod tests {
    use super::name;

    #[test]
    fn only_the_name_of_the_function() {
        assert_eq!(name("instance class [System.Runtime]System.Collections.Generic.IList`1<class Microsoft.Boogie.Expr> [Boogie.Core] Microsoft.Boogie.ReadOnlyVisitor::VisitExprSeq(class [X]Microsoft.Dafny.Y)[OptimizedTier1]"), "Microsoft.Boogie.ReadOnlyVisitor::VisitExprSeq");
        assert_eq!(name("smt2::parser::parse_expr()"), "smt2::parser::parse_expr");
        assert_eq!(name("(anonymous namespace)::mam_impl::match(smt::enode*)"), "{anonymous}::mam_impl::match");
        assert_eq!(name("[unknown]"), "");
    }
}
