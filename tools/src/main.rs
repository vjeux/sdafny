//! dafbench: run a list of verification jobs with a tool, and record what each one cost and answered.
//!
//! dafbench run --jobs jobs.tsv --out DIR [--par N] [--timeout SECS] [--reps N] [--cpus A-B] [--slot N] -- TOOL ARGS...
//!   jobs.tsv: id <TAB> cwd <TAB> argument <TAB> argument ...
//!   `--base DIR`: where the directories of the jobs lie, if they don't begin with a slash
//!   The command that is run is TOOL ARGS... followed by the arguments of the job.
//!   `--cpus A-B --slot N`: job slot k gets the CPUs A+k*N .. A+k*N+N-1 (taskset), so that side-by-side jobs don't share.
//! dafbench sum DIR...            totals of each directory
//!   `--hashes`: the stand-in for Z3 writes the hash of each question of a job to DIR/questions/JOB (see fakez3)
//! dafbench cmp DIR_A DIR_B       jobs whose verdict is not the same, and the time of both over the common ones
//! dafbench expect DIR JOBS BASE [sorted|unstacked|timeless]
//!   one line for each job of a run with --hashes: what another program has to do the same. The last word is for texts that are
//!   not the same twice; `check` finds it in the file and does the same.
//! dafbench check DIR JOBS BASE EXPECTED.tsv   does a run do what those lines say?
//! dafbench same DIR_A DIR_B      the same exit codes, the same printed text, and the same questions to Z3?
//!
//! The processor time of the tool itself and of the children it waited for (Z3) are kept apart: the ended process is
//! looked at in /proc before it is reaped. Children that outlive the tool come to this process (subreaper).

mod sha256;

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Timeval {
    sec: i64,
    usec: i64,
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rusage {
    utime: Timeval,
    stime: Timeval,
    maxrss: i64,
    rest: [i64; 13],
}
extern "C" {
    fn waitid(idtype: i32, id: u32, info: *mut u8, options: i32) -> i32;
    fn wait4(pid: i32, status: *mut i32, options: i32, ru: *mut Rusage) -> i32;
    fn kill(pid: i32, sig: i32) -> i32;
    fn setpgid(pid: i32, pgid: i32) -> i32;
    fn sysconf(name: i32) -> i64;
    fn prctl(option: i32, a: u64, b: u64, c: u64, d: u64) -> i32;
}

const WEXITED: i32 = 4;
const WNOHANG: i32 = 1;
const WNOWAIT: i32 = 0x0100_0000;

#[derive(Clone, Default, Debug)]
struct Row {
    id: String,
    exit: i32,
    wall: f64,
    own_user: f64,
    own_sys: f64,
    kid_user: f64,
    kid_sys: f64,
    rss_mb: f64,
    verified: i64,
    errors: i64,
    timeouts: i64,
    oor: i64,
    inconclusive: i64,
    summary: String,
}

fn secs(t: Timeval) -> f64 {
    t.sec as f64 + t.usec as f64 / 1e6
}

fn stat_times(pid: i32, tck: f64) -> Option<(f64, f64, f64, f64)> {
    let s = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let rest = &s[s.rfind(')')? + 2..];
    let f: Vec<&str> = rest.split(' ').collect();
    let g = |i: usize| f.get(i).and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0) / tck;
    // fields after the name: state=0 ... utime=11 stime=12 cutime=13 cstime=14
    Some((g(11), g(12), g(13), g(14)))
}

/// "Dafny program verifier finished with 3 verified, 1 error, 2 time outs, 1 out of resource"
fn parse_summary(text: &str, r: &mut Row) {
    for line in text.lines() {
        if let Some(p) = line.find("verifier finished with ") {
            r.summary = line.trim().to_string();
            for part in line[p + "verifier finished with ".len()..].split(',') {
                let part = part.trim();
                let n: i64 = part.split(' ').next().and_then(|x| x.parse().ok()).unwrap_or(0);
                if part.contains("verified") {
                    r.verified += n
                } else if part.contains("error") {
                    r.errors += n
                } else if part.contains("time out") {
                    r.timeouts += n
                } else if part.contains("out of resource") || part.contains("resource") {
                    r.oor += n
                } else if part.contains("inconclusive") {
                    r.inconclusive += n
                }
            }
        }
    }
    if r.summary.is_empty() {
        for line in text.lines() {
            if line.contains("detected in ") || line.contains("did not attempt verification") {
                r.summary = line.trim().to_string();
            }
        }
    }
}

fn run_one(id: &str, cwd: &Path, cmd: &[String], out: &Path, hashes: Option<&Path>, timeout: f64, tck: f64) -> Row {
    let mut r = Row { id: id.to_string(), ..Default::default() };
    let file = File::create(out).expect("create output");
    let err = file.try_clone().unwrap();
    let start = Instant::now();
    let mut c = Command::new(&cmd[0]);
    c.args(&cmd[1..]).current_dir(cwd).stdin(Stdio::null()).stdout(file).stderr(err);
    if let Some(h) = hashes {
        File::create(h).expect("create the file for the hashes");
        c.env("FAKEZ3_HASHES", fs::canonicalize(h).unwrap());
    }
    unsafe {
        c.pre_exec(|| {
            setpgid(0, 0);
            Ok(())
        });
    }
    let child = match c.spawn() {
        Ok(c) => c,
        Err(e) => {
            r.exit = -1000;
            r.summary = format!("cannot start: {e}");
            return r;
        }
    };
    let pid = child.id() as i32;
    let mut killed = false;
    loop {
        let mut info = [0u8; 128];
        let rc = unsafe { waitid(1, pid as u32, info.as_mut_ptr(), WEXITED | WNOWAIT | WNOHANG) };
        let si_pid = i32::from_ne_bytes([info[16], info[17], info[18], info[19]]);
        // with 64-bit siginfo si_pid lies at offset 16
        if rc == 0 && si_pid == pid {
            break;
        }
        if rc != 0 {
            break;
        }
        let e = start.elapsed().as_secs_f64();
        if e > timeout && !killed {
            unsafe { kill(-pid, 9) };
            killed = true;
        }
        std::thread::sleep(Duration::from_micros(if e < 0.05 {
            200
        } else if e < 2.0 {
            1000
        } else {
            5000
        }));
    }
    r.wall = start.elapsed().as_secs_f64();
    let split = stat_times(pid, tck);
    let mut st = 0;
    let mut ru = Rusage::default();
    unsafe { wait4(pid, &mut st, 0, &mut ru) };
    let total_u = secs(ru.utime);
    let total_s = secs(ru.stime);
    if let Some((_, _, cu, cs)) = split {
        r.kid_user = cu;
        r.kid_sys = cs;
        r.own_user = (total_u - cu).max(0.0);
        r.own_sys = (total_s - cs).max(0.0);
    } else {
        r.own_user = total_u;
        r.own_sys = total_s;
    }
    r.rss_mb = ru.maxrss as f64 / 1024.0;
    // Children that the tool left behind came to this process (subreaper): wait for its process group, then end it.
    let left = Instant::now();
    loop {
        let mut st2 = 0;
        let mut ru2 = Rusage::default();
        let got = unsafe { wait4(-pid, &mut st2, WNOHANG, &mut ru2) };
        if got > 0 {
            r.kid_user += secs(ru2.utime);
            r.kid_sys += secs(ru2.stime);
            continue;
        }
        if got < 0 {
            break;
        }
        if left.elapsed().as_secs_f64() > 0.3 {
            unsafe { kill(-pid, 9) };
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    r.exit = if st & 0x7f == 0 { (st >> 8) & 0xff } else { -(st & 0x7f) };
    if killed {
        r.exit = -999;
    }
    let mut text = String::new();
    let mut raw = Vec::new();
    if File::open(out).and_then(|mut f| f.read_to_end(&mut raw)).is_ok() {
        text = String::from_utf8_lossy(&raw).into_owned();
    }
    parse_summary(&text, &mut r);
    r
}

fn write_rows(path: &Path, rows: &[Row]) {
    let mut f = File::create(path).unwrap();
    writeln!(f, "id\texit\twall\town_user\town_sys\tkid_user\tkid_sys\trss_mb\tverified\terrors\ttimeouts\toor\tinconclusive\tsummary").unwrap();
    for r in rows {
        writeln!(
            f,
            "{}\t{}\t{:.4}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.1}\t{}\t{}\t{}\t{}\t{}\t{}",
            r.id, r.exit, r.wall, r.own_user, r.own_sys, r.kid_user, r.kid_sys, r.rss_mb, r.verified, r.errors, r.timeouts, r.oor, r.inconclusive, r.summary
        )
        .unwrap();
    }
}

fn read_rows(dir: &str) -> Vec<Row> {
    let p = PathBuf::from(dir).join("rows.tsv");
    let f = File::open(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    let mut v = vec![];
    for l in BufReader::new(f).lines().skip(1) {
        let l = l.unwrap();
        let c: Vec<&str> = l.split('\t').collect();
        if c.len() < 13 {
            continue;
        }
        let n = |i: usize| c[i].parse::<f64>().unwrap_or(0.0);
        v.push(Row {
            id: c[0].into(),
            exit: c[1].parse().unwrap(),
            wall: n(2),
            own_user: n(3),
            own_sys: n(4),
            kid_user: n(5),
            kid_sys: n(6),
            rss_mb: n(7),
            verified: n(8) as i64,
            errors: n(9) as i64,
            timeouts: n(10) as i64,
            oor: n(11) as i64,
            inconclusive: n(12) as i64,
            summary: c.get(13).unwrap_or(&"").to_string(),
        });
    }
    v
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("run") => run(&args[1..]),
        Some("sum") => sum(&args[1..]),
        Some("cmp") => cmp(&args[1..]),
        Some("same") => same(&args[1..]),
        Some("expect") => print!("{}", expect(&args[1..])),
        Some("check") => check(&args[1..]),
        _ => eprintln!("run | sum | cmp | same | expect | check"),
    }
}

fn run(args: &[String]) {
    let mut jobs = String::new();
    let mut out = String::new();
    let mut par = 1usize;
    let mut timeout = 3600.0;
    let mut reps = 1usize;
    let mut cpus: Option<(usize, usize)> = None;
    let mut slot = 1usize;
    let mut hashes = false;
    let mut base = PathBuf::from(".");
    let mut tool: Vec<String> = vec![];
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--hashes" => {
                hashes = true;
                i += 1;
                continue;
            }
            "--jobs" => jobs = args[i + 1].clone(),
            "--out" => out = args[i + 1].clone(),
            "--base" => base = PathBuf::from(&args[i + 1]),
            "--par" => par = args[i + 1].parse().unwrap(),
            "--timeout" => timeout = args[i + 1].parse().unwrap(),
            "--reps" => reps = args[i + 1].parse().unwrap(),
            "--slot" => slot = args[i + 1].parse().unwrap(),
            "--cpus" => {
                let (a, b) = args[i + 1].split_once('-').unwrap();
                cpus = Some((a.parse().unwrap(), b.parse().unwrap()));
            }
            "--" => {
                tool = args[i + 1..].to_vec();
                break;
            }
            x => panic!("unknown argument {x}"),
        }
        i += 2;
    }
    let tck = unsafe { sysconf(2) } as f64;
    unsafe { prctl(36, 1, 0, 0, 0) }; // PR_SET_CHILD_SUBREAPER
    let list: Vec<Vec<String>> = BufReader::new(File::open(&jobs).unwrap())
        .lines()
        .map(|l| l.unwrap().split('\t').map(|s| s.to_string()).collect::<Vec<_>>())
        .filter(|v| v.len() >= 2)
        .collect();
    fs::create_dir_all(Path::new(&out).join("log")).unwrap();
    if hashes {
        fs::create_dir_all(Path::new(&out).join("questions")).unwrap();
    }
    let next = AtomicUsize::new(0);
    let rows: Mutex<Vec<(usize, Row)>> = Mutex::new(vec![]);
    let begin = Instant::now();
    std::thread::scope(|s| {
        for k in 0..par {
            let (next, rows, list, tool, out, base) = (&next, &rows, &list, &tool, &out, &base);
            s.spawn(move || loop {
                let n = next.fetch_add(1, Ordering::SeqCst);
                if n >= list.len() * reps {
                    break;
                }
                let (j, rep) = (n % list.len(), n / list.len());
                let job = &list[j];
                let mut cmd: Vec<String> = vec![];
                if let Some((a, b)) = cpus {
                    let lo = a + k * slot;
                    let hi = lo + slot - 1;
                    assert!(hi <= b, "not enough CPUs for --par");
                    cmd.extend(["taskset".into(), "-c".into(), format!("{lo}-{hi}")]);
                }
                cmd.extend(tool.iter().cloned());
                cmd.extend(job[2..].iter().cloned());
                let id = if reps > 1 { format!("{}#{}", job[0], rep) } else { job[0].clone() };
                let log = Path::new(out).join("log").join(id.replace('/', "~"));
                let asked = Path::new(out).join("questions").join(id.replace('/', "~"));
                let r = run_one(&id, &base.join(&job[1]), &cmd, &log, hashes.then_some(asked.as_path()), timeout, tck);
                let mut g = rows.lock().unwrap();
                g.push((n, r));
                if g.len() % 100 == 0 {
                    eprintln!("{} of {} after {:.0} s", g.len(), list.len() * reps, begin.elapsed().as_secs_f64());
                }
            });
        }
    });
    let mut v = rows.into_inner().unwrap();
    v.sort_by_key(|x| x.0);
    let v: Vec<Row> = v.into_iter().map(|x| x.1).collect();
    write_rows(&Path::new(&out).join("rows.tsv"), &v);
    println!("{} jobs in {:.1} s", v.len(), begin.elapsed().as_secs_f64());
    total(&out, &v);
}

fn total(name: &str, v: &[Row]) {
    let f = |g: fn(&Row) -> f64| v.iter().map(g).sum::<f64>();
    let mut exits: BTreeMap<i32, usize> = BTreeMap::new();
    for r in v {
        *exits.entry(r.exit).or_default() += 1;
    }
    let own = f(|r| r.own_user + r.own_sys);
    let kid = f(|r| r.kid_user + r.kid_sys);
    let mut walls: Vec<f64> = v.iter().map(|r| r.wall).collect();
    walls.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!(
        "{name}: {} jobs, wall {:.1} s (median {:.3}, max {:.1}), CPU own {:.1} s + children {:.1} s ({:.0} % children), max RSS {:.0} MB, verified {} errors {} timeouts {} oor {} inconclusive {}, exits {:?}",
        v.len(),
        f(|r| r.wall),
        walls.get(walls.len() / 2).copied().unwrap_or(0.0),
        walls.last().copied().unwrap_or(0.0),
        own,
        kid,
        100.0 * kid / (own + kid).max(1e-9),
        v.iter().map(|r| r.rss_mb).fold(0.0, f64::max),
        v.iter().map(|r| r.verified).sum::<i64>(),
        v.iter().map(|r| r.errors).sum::<i64>(),
        v.iter().map(|r| r.timeouts).sum::<i64>(),
        v.iter().map(|r| r.oor).sum::<i64>(),
        v.iter().map(|r| r.inconclusive).sum::<i64>(),
        exits
    );
}

fn sum(dirs: &[String]) {
    for d in dirs {
        total(d, &read_rows(d));
    }
}

fn cmp(args: &[String]) {
    let a = read_rows(&args[0]);
    let b: BTreeMap<String, Row> = read_rows(&args[1]).into_iter().map(|r| (r.id.clone(), r)).collect();
    let show = args.get(2).and_then(|x| x.parse().ok()).unwrap_or(40usize);
    let (mut same, mut n) = (0, 0);
    let (mut wa, mut wb, mut ca, mut cb) = (0.0, 0.0, 0.0, 0.0);
    let mut diff = vec![];
    let mut ratios = vec![];
    for r in &a {
        let Some(q) = b.get(&r.id) else { continue };
        n += 1;
        let key = |r: &Row| (r.exit, r.verified, r.errors, r.timeouts, r.oor, r.inconclusive);
        if key(r) == key(q) {
            same += 1;
            wa += r.wall;
            wb += q.wall;
            ca += r.own_user + r.own_sys + r.kid_user + r.kid_sys;
            cb += q.own_user + q.own_sys + q.kid_user + q.kid_sys;
            ratios.push(r.wall / q.wall.max(1e-6));
        } else {
            diff.push((r, q));
        }
    }
    ratios.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!("{n} jobs in both, {same} the same (exit code and counts), {} different", diff.len());
    if !ratios.is_empty() {
        println!(
            "over the same ones: wall {wa:.1} s against {wb:.1} s ({:.2}x), CPU {ca:.1} against {cb:.1} ({:.2}x); per job wall ratio: median {:.1}x, 10th {:.1}x, 90th {:.1}x, min {:.2}x",
            wa / wb,
            ca / cb,
            ratios[ratios.len() / 2],
            ratios[ratios.len() / 10],
            ratios[ratios.len() * 9 / 10],
            ratios[0]
        );
    }
    let mut kinds: BTreeMap<(i32, i32), usize> = BTreeMap::new();
    for (r, q) in &diff {
        *kinds.entry((r.exit, q.exit)).or_default() += 1;
    }
    println!("exit codes of the different ones (A, B): {kinds:?}");
    for (r, q) in diff.iter().take(show) {
        println!("  {}: exit {} v{} e{} t{} r{} | exit {} v{} e{} t{} r{}   [{:.1} s | {:.1} s]", r.id, r.exit, r.verified, r.errors, r.timeouts, r.oor, q.exit, q.verified, q.errors, q.timeouts, q.oor, r.wall, q.wall);
    }
}

/// Everything that two directories know about the same jobs: the exit code, each byte that was printed, and the text of
/// each question to Z3. The questions come in the order in which the solvers get them, so only their number and texts count.
fn same(args: &[String]) {
    let (a, b) = (&args[0], &args[1]);
    let other: BTreeMap<String, Row> = read_rows(b).into_iter().map(|r| (r.id.clone(), r)).collect();
    let read = |dir: &str, part: &str, id: &str| fs::read(Path::new(dir).join(part).join(id.replace('/', "~"))).unwrap_or_default();
    let lines = |v: Vec<u8>| {
        let mut l: Vec<String> = String::from_utf8_lossy(&v).lines().map(String::from).collect();
        l.sort();
        l
    };
    let (mut jobs, mut exits, mut printed, mut asked, mut questions, mut found) = (0, 0, 0, 0, 0, 0);
    let mut different = vec![];
    for r in read_rows(a) {
        let Some(q) = other.get(&r.id) else { continue };
        jobs += 1;
        let exit = r.exit == q.exit;
        let text = read(a, "log", &r.id) == read(b, "log", &r.id);
        let (x, y) = (lines(read(a, "questions", &r.id)), lines(read(b, "questions", &r.id)));
        // how many of the questions of A are in B, each one as often as it was asked
        let (mut i, mut k, mut n) = (0, 0, 0);
        while i < x.len() && k < y.len() {
            match x[i].cmp(&y[k]) {
                std::cmp::Ordering::Equal => (i, k, n) = (i + 1, k + 1, n + 1),
                std::cmp::Ordering::Less => i += 1,
                std::cmp::Ordering::Greater => k += 1,
            }
        }
        exits += usize::from(exit);
        printed += usize::from(text);
        asked += usize::from(x == y);
        questions += x.len();
        found += n;
        if !exit || !text || x != y {
            different.push(format!("  {}: exit {} | {}; printed text {}; questions {} | {}, {n} the same", r.id, r.exit, q.exit, if text { "the same" } else { "DIFFERENT" }, x.len(), y.len()));
        }
    }
    println!("{jobs} jobs in both: the same exit code {exits}, the same printed text {printed}, the same questions {asked}; {found} of {questions} questions the same");
    for d in different.iter().take(args.get(2).and_then(|x| x.parse().ok()).unwrap_or(40)) {
        println!("{d}");
    }
}

/// Some texts are not the same twice, except for what this leaves of them. `sorted`: the lines in the order of the alphabet, for
/// warnings that come in the order in which proofs end. `unstacked`: without call stacks, which depend on the order of threads.
/// `timeless`: without times.
fn plain(text: &str, how: &str) -> String {
    let text = &if how == "timeless" { timeless(text) } else { text.to_string() };
    let mut l: Vec<&str> = text.lines().map(|l| l.trim_end()).filter(|l| !l.is_empty()).collect();
    if how == "unstacked" {
        l.retain(|l| !l.trim_start().starts_with("at ") && !l.contains("--- End of stack trace from previous location ---") && !(l.starts_with("Repeat ") && l.ends_with(" times:")) && !l.bytes().all(|b| b == b'-'));
    }
    l.sort_unstable();
    l.join("\n")
}

/// Times become `T`: `00:00:01`, `0:00:00.0989365`, `[0.0259655 s]`. A list in JSON becomes one line for each thing in it, because
/// they come in the order in which proofs end.
fn timeless(text: &str) -> String {
    let mut out = String::new();
    for l in text.lines() {
        let json = l.starts_with('{');
        let mut rest = l;
        while let Some(at) = rest.find(|c: char| c.is_ascii_digit()) {
            let end = rest[at..].find(|c: char| !c.is_ascii_digit() && c != ':' && c != '.').map_or(rest.len(), |n| at + n);
            let number = &rest[at..end];
            let clock = number.split(':').count() == 3 && number.split(':').all(|p| !p.is_empty());
            out.push_str(&rest[..at]);
            out.push_str(if clock || number.contains('.') && rest[end..].starts_with(" s]") { "T" } else { number });
            rest = &rest[end..];
        }
        out.push_str(rest);
        if json {
            let from = out.len() - out.lines().last().unwrap().len();
            let list: Vec<String> = out[from..].split('{').map(|p| p.trim_end_matches([',', ']', '}']).to_string()).collect();
            out.truncate(from);
            out.push_str(&list.join("\n"));
        }
        out.push('\n');
    }
    out
}

/// The exit code of each job, the SHA-256 of what it printed, how many questions it asked, and the SHA-256 of the sorted
/// list of their hashes. Where the projects lie on this machine is taken out of the printed text. With `sorted`, `unstacked` or
/// `timeless` behind the arguments, that word and the hash of what [`plain`] leaves are the text.
fn expect(args: &[String]) -> String {
    let how: BTreeMap<String, String> = read_rows(&args[0]).iter().filter_map(|r| Some((r.id.clone(), args.get(3)?.clone()))).collect();
    expect_as(args, &how)
}
fn expect_as(args: &[String], how: &BTreeMap<String, String>) -> String {
    let (dir, jobs, base) = (&args[0], &args[1], Path::new(&args[2]));
    let part = |p: &str, id: &str| fs::read(Path::new(dir).join(p).join(id.replace('/', "~"))).unwrap_or_default();
    let place: BTreeMap<String, String> = fs::read_to_string(jobs)
        .expect("read the jobs")
        .lines()
        .filter_map(|l| {
            let mut c = l.split('\t');
            Some((c.next()?.to_string(), c.next()?.split('/').next()?.to_string()))
        })
        .collect();
    let mut out = String::from("job\texit\tprinted\tquestions\ttheir texts\n");
    for r in read_rows(dir) {
        let mut text = String::from_utf8_lossy(&part("log", &r.id)).into_owned();
        if let Some(p) = place.get(&r.id) {
            if let Ok(real) = fs::canonicalize(base.join(p)) {
                text = text.replace(&*real.to_string_lossy(), p);
            }
        }
        let asked = String::from_utf8_lossy(&part("questions", &r.id)).into_owned();
        let mut lines: Vec<&str> = asked.lines().collect();
        lines.sort_unstable();
        let printed = match how.get(&r.id) {
            Some(h) => format!("{h} {}", sha256::hex(plain(&text, h).as_bytes())),
            None => sha256::hex(text.as_bytes()),
        };
        out.push_str(&format!("{}\t{}\t{printed}\t{}\t{}\n", r.id, r.exit, lines.len(), sha256::hex(lines.join("\n").as_bytes())));
    }
    out
}

fn check(args: &[String]) {
    let expected = fs::read_to_string(&args[3]).expect("read what is expected");
    let how = expected.lines().filter_map(|l| { let mut c = l.split('\t'); Some((c.next()?.to_string(), c.nth(1)?.split_once(' ')?.0.to_string())) }).collect();
    let got = expect_as(&args[..3], &how);
    let got: BTreeMap<&str, Vec<&str>> = got.lines().skip(1).map(|l| (l.split('\t').next().unwrap(), l.split('\t').collect())).collect();
    let (mut jobs, mut same, mut missing, mut open) = (0, 0, 0, 0);
    let mut different = vec![];
    for l in expected.lines().skip(1) {
        let e: Vec<&str> = l.split('\t').collect();
        jobs += 1;
        match got.get(e[0]) {
            None => missing += 1,
            // `varies`: not the same twice with Dafny either.
            Some(g) if e.len() == g.len() && e.iter().zip(g).all(|(a, b)| a == b || *a == "varies") => {
                same += 1;
                open += e.contains(&"varies") as usize;
            }
            Some(g) => {
                let what: Vec<String> = ["", "exit code", "printed text", "number of questions", "texts of the questions"].iter().zip(e.iter().zip(g)).filter(|(_, (a, b))| a != b && **a != "varies").map(|(n, (a, b))| if a.len() > 20 { (*n).to_string() } else { format!("{n} {b} for {a}") }).collect();
                different.push(format!("  {}: {}", e[0], what.join(", ")));
            }
        }
    }
    let open = if open > 0 { format!(" ({open} of them but for a text that varies)") } else { String::new() };
    println!("{jobs} jobs expected: the same {same}{open}, different {}, not run {missing}", different.len());
    for d in different.iter().take(40) {
        println!("{d}");
    }
    if same < jobs {
        std::process::exit(1);
    }
}
