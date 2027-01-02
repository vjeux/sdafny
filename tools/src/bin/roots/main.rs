//! Looks at all of a translated program, also at what is written by hand: does a function use an object that the garbage collector may have freed?
//!
//!     roots OUT [MOST]        OUT is what the translator wrote; it shows at most so many places
//!     roots OUT why NAME      why this function needs an argument behind a collection without keeping it

mod look;
mod parse;
#[cfg(test)]
mod tests;

use look::{Look, Seen, Sum, World};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

fn files(d: &Path, v: &mut Vec<PathBuf>) {
    let mut l: Vec<_> = std::fs::read_dir(d).unwrap().map(|e| e.unwrap().path()).collect();
    l.sort();
    for p in l {
        if p.is_dir() {
            files(&p, v);
        } else if p.extension().is_some_and(|e| e == "blood") && !matches!(p.file_name().and_then(|n| n.to_str()), Some("package.blood" | "workspace.blood")) {
            v.push(p);
        }
    }
}
/// Does something for all numbers below `n` with all processors.
fn parallel<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let mut all: Vec<(usize, T)> = std::thread::scope(|s| {
        let l: Vec<_> = (0..std::thread::available_parallelism().map_or(4, |n| n.get().min(48)))
            .map(|_| {
                let (f, next) = (&f, &next);
                std::thread::Builder::new()
                    .stack_size(256 << 20)
                    .spawn_scoped(s, move || {
                        let mut v = vec![];
                        loop {
                            let i = next.fetch_add(1, Ordering::Relaxed);
                            if i >= n {
                                return v;
                            }
                            v.push((i, f(i)));
                        }
                    })
                    .unwrap()
            })
            .collect();
        l.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    all.sort_by_key(|x| x.0);
    all.into_iter().map(|x| x.1).collect()
}

/// First without telling apart how the program came to a place. If that finds something, with up to so many ways, because it may only be there for a way that does not exist.
fn look(w: &World, f: &parse::Fun, most: usize) -> Seen {
    let l = Look::fun(w, f, 1, false);
    let mut l = if most == 1 || l.clean() { l } else { Look::fun(w, f, most, false) };
    l.sum.need2 = if l.sum.gc { Look::fun(w, f, 1, true).sum.need } else { l.sum.need.clone() };
    l
}
/// How many ways to a place are told apart in one round after the other. The last ones take long, so they are only for programs that have few places left.
const WAYS: [usize; 3] = [1, 24, 480];
const FEW: usize = 1000;

/// .NET's writers for XML hand pointers into their buffer from one method to the next. A writer has its buffer in a field from its beginning to its end, and each of these methods has the writer in its frame, so the buffer is there. This program only sees that nobody keeps the pointer. Dafny does not use them; Boogie does for `/xml`.
const KEEP_THEIR_BUFFER: [&str; 4] = ["XmlEncodedRawTextWriter.", "XmlUtf8RawTextWriter.", "HtmlEncodedRawTextWriter.", "HtmlUtf8RawTextWriter."];

/// All functions of a program, with the file of each, and what is known of them.
struct Found {
    funs: Vec<(String, parse::Fun)>,
    looks: Vec<Seen>,
    w: World,
    /// Files that could not be read, and anything else that makes the answer worthless.
    bad: Vec<String>,
    rounds: usize,
}
impl Found {
    fn places(&self) -> Vec<String> {
        self.funs.iter().zip(&self.looks).flat_map(|((p, f), l)| l.errors.iter().map(move |(line, s)| format!("{p}:{line}: {}: {s}", f.name))).collect()
    }
    fn unknown(&self) -> BTreeSet<&String> {
        self.looks.iter().flat_map(|l| &l.unknown).collect()
    }
}
fn check(all: Vec<(String, String)>) -> Found {
    let read = parallel(all.len(), |i| parse::file(&all[i].1));
    let mut w = World { sums: HashMap::new(), structs: HashMap::new(), sigs: HashMap::new(), system: HashMap::new() };
    let mut funs: Vec<(String, parse::Fun)> = vec![];
    let mut bad = vec![];
    for ((p, _), f) in all.into_iter().zip(read) {
        match f {
            Ok(f) => {
                w.structs.extend(f.structs);
                w.system.extend(f.system);
                funs.extend(f.funs.into_iter().map(|x| (p.clone(), x)));
            }
            Err(e) => bad.push(format!("{p}: {e}")),
        }
    }
    for (_, f) in &funs {
        w.sums.insert(f.name.clone(), Sum::default());
        if w.sigs.insert(f.name.clone(), (f.params.iter().map(|p| (p.ty.clone(), p.lent)).collect(), f.ret.clone())).is_some() {
            bad.push(format!("{} is there twice", f.name));
        }
    }
    // Each function again whenever one that it calls turned out to do more than was known.
    let (mut rounds, mut ways) = (0, 0);
    let mut looks: Vec<_> = (0..funs.len()).map(|_| None).collect();
    let mut todo: Vec<usize> = (0..funs.len()).collect();
    while !todo.is_empty() {
        rounds += 1;
        let mut changed = BTreeSet::new();
        for (i, l) in todo.iter().zip(parallel(todo.len(), |k| look(&w, &funs[todo[k]].1, WAYS[ways]))) {
            let had = w.sums.get_mut(&funs[*i].1.name).unwrap();
            // Only more is known each time, so this ends.
            let mut new = l.sum.clone();
            new.gc |= had.gc;
            new.need.extend(had.need.iter().cloned());
            new.need2.extend(had.need2.iter().cloned());
            new.deref.extend(had.deref.iter().copied());
            new.spoiled.extend(had.spoiled.iter().cloned());
            if new != *had {
                *had = new;
                changed.insert(funs[*i].1.name.clone());
            }
            looks[*i] = Some(l);
        }
        if rounds == 300 {
            bad.push(format!("{} functions still change: {:?}", changed.len(), changed.iter().take(5).collect::<Vec<_>>()));
            break;
        }
        todo = (0..funs.len()).filter(|i| looks[*i].as_ref().unwrap().calls.iter().any(|c| changed.contains(c))).collect();
        // What the rounds before did not know yet can have made some needs up. So those are worked out once more, now that it is known what collects and what comes back.
        let left: usize = looks.iter().map(|l| l.as_ref().map_or(0, |l| l.errors.len())).sum();
        if todo.is_empty() && (ways == 0 || ways + 1 < WAYS.len() && left > 0 && left < FEW) {
            ways += 1;
            for s in w.sums.values_mut() {
                s.need.clear();
                s.need2.clear();
                s.deref.clear();
                s.spoiled.clear();
            }
            todo = (0..funs.len()).collect();
        }
    }
    Found { funs, looks: looks.into_iter().map(|l| l.unwrap()).collect(), w, bad, rounds }
}

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("roots OUT [MOST]"));
    let why = std::env::args().nth(2).filter(|w| w == "why").and_then(|_| std::env::args().nth(3));
    let most = std::env::args().nth(2).filter(|_| why.is_none()).map_or(100, |n| n.parse().unwrap());
    let mut all = vec![];
    files(&out, &mut all);
    let f = check(all.iter().map(|p| (p.strip_prefix(&out).unwrap().display().to_string(), std::fs::read_to_string(p).unwrap())).collect());
    if let Some(name) = why {
        // Down to the function that is the reason.
        let mut at = name;
        let mut seen = BTreeSet::new();
        while seen.insert(at.clone()) {
            let Some(i) = f.funs.iter().position(|f| f.1.name == at) else { break };
            for ((k, q), line, by) in &f.looks[i].why {
                println!("{}:{line}: {at} needs argument {} {q}: {by}", f.funs[i].0, k + 1);
            }
            let Some(next) = f.looks[i].why.iter().find_map(|w| w.2.split_once(" of ")).map(|x| x.1.to_string()) else { break };
            at = next;
        }
        return;
    }
    let (known, places): (Vec<String>, Vec<String>) = f.places().into_iter().partition(|p| p.split(": ").nth(1).is_some_and(|f| KEEP_THEIR_BUFFER.iter().any(|w| f.starts_with(w))));
    let unknown = f.unknown();
    f.bad.iter().for_each(|b| println!("{b}"));
    places.iter().take(most).for_each(|p| println!("{p}"));
    let mut by: BTreeMap<&str, usize> = BTreeMap::new();
    places.iter().for_each(|p| *by.entry(p.split(['/', ':']).next().unwrap()).or_default() += 1);
    println!("{} files with {} functions; {} can collect, {} leave an argument to their caller; {} rounds", all.len(), f.funs.len(), f.w.sums.values().filter(|s| s.gc).count(), f.w.sums.values().filter(|s| !s.need.is_empty()).count(), f.rounds);
    if !unknown.is_empty() {
        println!("{} functions that nobody knows: {:?}", unknown.len(), unknown.iter().take(40).collect::<Vec<_>>());
    }
    if !known.is_empty() {
        println!("{} places in .NET's writers for XML, which keep their buffer themselves", known.len());
    }
    println!("{} places that use what may have been freed {by:?}", places.len());
    std::process::exit((f.bad.len() + places.len() + unknown.len() > 0) as i32);
}
