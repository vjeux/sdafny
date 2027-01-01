//! servertests: Dafny's own tests of its language server, with a server that runs as a program of its own. See tests/server.
//!
//! servertests TESTS RUNNER LIST OUT SERVER [--par N] [--timeout SECS] [--times N] [WORD...]
//!   TESTS: `DafnyLanguageServer.Test.dll`, built with the change in tests/server. RUNNER: `xunit.console.dll`.
//!   LIST: the methods, one in each line, with what has to come out: `Pass`, `Fail`, `Skip`, or `varies`.
//!   Each method runs in a process of its own, so many at once (30). With WORDs only those with one of them in the name.
//!   `--times`: all of them so many times. `dotnet` has to be in the path, and Z3 as `z3`.
//!
//! OUT/results.tsv: test, what came out, seconds, the message, what it printed.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

struct Ran {
    method: String,
    name: String,
    result: String,
    secs: f64,
    message: String,
    output: String,
}

/// The text between two marks.
fn between<'a>(s: &'a str, a: &str, b: &str) -> Option<&'a str> {
    let i = s.find(a)? + a.len();
    Some(&s[i..i + s[i..].find(b)?])
}
/// What XML writes as `&lt;` and the like, and `\x0a` for a line.
fn unquote(s: &str) -> String {
    let s = s.strip_prefix("<![CDATA[").and_then(|s| s.strip_suffix("]]>")).unwrap_or(s);
    s.replace("&#xD;", "\r").replace("&#xA;", "\n").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}
fn line(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "\\r").replace('\t', "\\t")
}

fn one(tests: &Path, runner: &str, server: &str, method: &str, xml: &Path, wait: Duration) -> Vec<Ran> {
    let t = Instant::now();
    let mut c = Command::new("dotnet").args(["exec", runner]).arg(tests).args(["-nologo", "-nocolor", "-xml"]).arg(xml).args(["-method", method]).current_dir(tests.parent().unwrap()).env("SERVER", server).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().expect("dotnet");
    let ended = loop {
        if c.try_wait().unwrap().is_some() {
            break true;
        }
        if t.elapsed() > wait {
            let _ = c.kill();
            let _ = c.wait();
            break false;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let s = fs::read_to_string(xml).unwrap_or_default();
    let _ = fs::remove_file(xml);
    let v: Vec<Ran> = s
        .split("<test ")
        .skip(1)
        .map(|x| {
            let head = x.split('>').next().unwrap();
            let of = |k: &str| between(head, &format!("{k}=\""), "\"").map(unquote).unwrap_or_default();
            Ran {
                method: method.into(),
                name: of("name"),
                result: of("result"),
                secs: of("time").parse().unwrap_or(0.0),
                message: between(x, "<message>", "</message>").map(unquote).unwrap_or_default(),
                output: between(x, "<output>", "</output>").map(unquote).unwrap_or_default(),
            }
        })
        .collect();
    if v.is_empty() {
        let why = if ended { "the tests stopped" } else { "too long" };
        return vec![Ran { method: method.into(), name: method.into(), result: "None".into(), secs: t.elapsed().as_secs_f64(), message: why.into(), output: String::new() }];
    }
    v
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut next = || args.next().expect("servertests TESTS RUNNER LIST OUT SERVER");
    let (tests, runner, list, out, server) = (fs::canonicalize(next()).unwrap(), fs::canonicalize(next()).unwrap(), next(), PathBuf::from(next()), next());
    let (mut par, mut wait, mut times, mut words) = (30, 300, 1, vec![]);
    while let Some(a) = args.next() {
        let mut n = || args.next().unwrap().parse::<usize>().unwrap();
        match a.as_str() {
            "--par" => par = n(),
            "--timeout" => wait = n(),
            "--times" => times = n(),
            _ => words.push(a),
        }
    }
    fs::create_dir_all(&out).unwrap();
    let out = fs::canonicalize(out).unwrap();
    // A method with several tests in it has a line for each.
    let want: Vec<(String, String)> = fs::read_to_string(&list).unwrap().lines().filter_map(|l| l.split_once('\t')).map(|(m, r)| (m.to_string(), r.to_string())).filter(|m| words.is_empty() || words.iter().any(|w| m.0.contains(w.as_str()))).collect();
    let mut methods: Vec<&String> = want.iter().map(|m| &m.0).collect();
    methods.dedup();
    let (n, at, all) = (methods.len(), AtomicUsize::new(0), Mutex::new(vec![]));
    let t = Instant::now();
    std::thread::scope(|s| {
        for _ in 0..par {
            s.spawn(|| loop {
                let i = at.fetch_add(1, Ordering::Relaxed);
                if i >= n * times {
                    return;
                }
                let r = one(&tests, runner.to_str().unwrap(), &server, methods[i % n], &out.join(format!("{i}.xml")), Duration::from_secs(wait as u64));
                all.lock().unwrap().extend(r);
            });
        }
    });
    let mut all = all.into_inner().unwrap();
    all.sort_by(|a, b| a.name.cmp(&b.name));
    fs::write(out.join("results.tsv"), all.iter().map(|r| format!("{}\t{}\t{:.3}\t{}\t{}\n", line(&r.name), r.result, r.secs, line(&r.message), line(&r.output))).collect::<String>()).unwrap();
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    all.iter().for_each(|r| *count.entry(&r.result).or_default() += 1);
    println!("{} tests in {:.0} s: {count:?}", all.len(), t.elapsed().as_secs_f64());
    // As many of each kind as the list has for the method.
    let mut bad = 0;
    for m in &methods {
        fn of(mut l: Vec<&str>) -> Vec<&str> {
            l.sort();
            l
        }
        let wanted: Vec<&str> = want.iter().filter(|w| w.0 == **m).map(|w| w.1.as_str()).collect();
        let has: Vec<&Ran> = all.iter().filter(|r| r.method == **m).collect();
        let whole: Vec<&str> = (0..times).flat_map(|_| wanted.iter().copied()).collect();
        if !wanted.contains(&"varies") && of(whole) != of(has.iter().map(|r| r.result.as_str()).collect()) {
            bad += 1;
            println!("{m}: {:?}", has.iter().map(|r| r.result.as_str()).collect::<Vec<_>>());
            if let Some(r) = has.iter().find(|r| r.result != "Pass" && r.result != "Skip") {
                println!("    {}", r.message.lines().take(3).collect::<Vec<_>>().join("\n    "));
            }
        }
    }
    println!("{} methods, {bad} with something else than what the list says", n);
    std::process::exit((bad > 0) as i32);
}
