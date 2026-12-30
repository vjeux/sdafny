//! How much of what goes to Z3 is new, and how much was there before.
//!
//!     pieces DIR...
//!
//! Each DIR holds recorded questions (`fakez3` with FAKEZ3_DIR writes them), one file for each. A question is a list of
//! commands. For the part up to `(push 1)`, the beginning, and for the rest this counts:
//! - all commands and their bytes,
//! - the different ones: what is left if the text of each command is made once,
//! - the different ways to a command, that is the command with all before it: what is left if a solver that has read
//!   something is copied wherever two questions go different ways.
use std::collections::hash_map::DefaultHasher;
use std::collections::HashSet;
use std::hash::Hasher;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::{env, fs, thread};

const SHARDS: usize = 256;

#[derive(Default, Clone, Copy)]
struct Count {
    commands: u64,
    bytes: u64,
}

impl Count {
    fn add(&mut self, bytes: usize) {
        self.commands += 1;
        self.bytes += bytes as u64;
    }
    fn plus(&mut self, o: &Count) {
        self.commands += o.commands;
        self.bytes += o.bytes;
    }
}

#[derive(Default, Clone, Copy)]
struct Part {
    all: Count,
    different: Count,
    ways: Count,
}

fn hash(before: u128, text: &str) -> u128 {
    let (mut a, mut b) = (DefaultHasher::new(), DefaultHasher::new());
    a.write_u128(before);
    b.write_u128(!before);
    a.write(text.as_bytes());
    b.write(text.as_bytes());
    u128::from(a.finish()) << 64 | u128::from(b.finish())
}

/// The commands of a question, without the white space and the comments between them.
fn commands(t: &str) -> Vec<&str> {
    let (mut out, mut depth, mut start) = (vec![], 0i32, 0usize);
    let (mut string, mut bar, mut comment) = (false, false, false);
    for (i, c) in t.bytes().enumerate() {
        if comment {
            comment = c != b'\n';
            continue;
        }
        match c {
            b'"' if !bar => string = !string,
            b'|' if !string => bar = !bar,
            b';' if !string && !bar => comment = true,
            b'(' if !string && !bar => {
                if depth == 0 {
                    start = i;
                }
                depth += 1;
            }
            b')' if !string && !bar => {
                depth -= 1;
                if depth == 0 {
                    out.push(&t[start..=i]);
                }
            }
            _ => {}
        }
    }
    out
}

struct Seen(Vec<Mutex<HashSet<u128>>>);

impl Seen {
    fn new() -> Seen {
        Seen((0..SHARDS).map(|_| Mutex::new(HashSet::new())).collect())
    }
    fn first(&self, h: u128) -> bool {
        self.0[(h % SHARDS as u128) as usize].lock().unwrap().insert(h)
    }
}

fn main() {
    for dir in env::args().skip(1) {
        let files: Vec<_> = fs::read_dir(&dir).unwrap().filter_map(|e| Some(e.ok()?.path())).filter(|p| p.extension().is_some_and(|x| x == "smt2")).collect();
        let (texts, ways, next, total) = (Seen::new(), Seen::new(), AtomicUsize::new(0), Mutex::new([Part::default(); 2]));
        thread::scope(|s| {
            for _ in 0..24 {
                s.spawn(|| {
                    let mut mine = [Part::default(); 2];
                    while let Some(f) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                        let text = fs::read_to_string(f).unwrap();
                        let (mut way, mut part) = (0u128, 0);
                        for c in commands(&text) {
                            let p = &mut mine[part];
                            p.all.add(c.len());
                            if texts.first(hash(1, c)) {
                                p.different.add(c.len());
                            }
                            way = hash(way, c);
                            if ways.first(way) {
                                p.ways.add(c.len());
                            }
                            if c == "(push 1)" {
                                part = 1;
                            }
                        }
                    }
                    let mut t = total.lock().unwrap();
                    for (a, b) in t.iter_mut().zip(&mine) {
                        a.all.plus(&b.all);
                        a.different.plus(&b.different);
                        a.ways.plus(&b.ways);
                    }
                });
            }
        });
        println!("{dir}: {} questions", files.len());
        for (name, p) in ["beginnings", "the rest"].iter().zip(total.lock().unwrap().iter()) {
            let show = |c: &Count| format!("{} commands, {:.1} MB", c.commands, c.bytes as f64 / 1e6);
            println!("  {name}: {}; different: {} ({:.0}x less); ways: {} ({:.1}x less)", show(&p.all), show(&p.different), p.all.bytes as f64 / p.different.bytes.max(1) as f64, show(&p.ways), p.all.bytes as f64 / p.ways.bytes.max(1) as f64);
        }
    }
}
