//! terminal: do two programs do the same in a terminal? Everything else here gives them files to write to, and a program can see the difference: it has colors only in a terminal.
//!
//! terminal --jobs JOBS.tsv --dir DIR --out OUT [--timeout SECS] -- FIRST -- SECOND
//!   JOBS.tsv: id <TAB> variables (`NAME=value NAME=value`, `NAME` alone takes one away, `-` for none) <TAB> columns x lines <TAB> what somebody types after two seconds (`-` for nothing, `^C` is one key)
//!             <TAB> argument <TAB> argument ...
//! Compared are all letters that they write with their colors, the exit code, and on Linux and Macs the settings of the terminal afterwards. Times are left out, and .NET's call stacks.
//! On Windows the terminal is a "pseudo console", which draws the text again as it likes. So there, only the letters and colors count, and not how it moves about.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

struct Job {
    id: String,
    vars: Vec<(String, Option<String>)>,
    size: (u16, u16),
    keys: Vec<u8>,
    args: Vec<String>,
}
#[derive(PartialEq, Clone)]
struct Answer {
    exit: i64,
    out: String,
    kept: bool,
}

#[cfg(unix)]
mod system {
    use super::*;
    use std::ffi::{c_char, c_int, c_ulong, c_void, CStr};
    use std::fs::File;
    use std::io::{Read, Write};
    use std::os::fd::{AsRawFd, FromRawFd};
    use std::os::unix::process::{CommandExt, ExitStatusExt};
    use std::process::Command;

    unsafe extern "C" {
        fn posix_openpt(flags: c_int) -> c_int;
        fn grantpt(fd: c_int) -> c_int;
        fn unlockpt(fd: c_int) -> c_int;
        fn ptsname(fd: c_int) -> *const c_char;
        fn setsid() -> c_int;
        fn ioctl(fd: c_int, what: c_ulong, ...) -> c_int;
        fn tcgetattr(fd: c_int, to: *mut c_void) -> c_int;
        fn kill(pid: c_int, signal: c_int) -> c_int;
    }
    const SIZE: c_ulong = if cfg!(target_os = "macos") { 0x80087467 } else { 0x5414 };
    const TAKE: c_ulong = if cfg!(target_os = "macos") { 0x20007461 } else { 0x540e };
    const NOCTTY: c_int = if cfg!(target_os = "macos") { 0x20000 } else { 0o400 };
    /// The settings, as the system keeps them.
    fn settings(f: &File) -> [u8; 256] {
        let mut b = [0u8; 256];
        unsafe { tcgetattr(f.as_raw_fd(), b.as_mut_ptr().cast()) };
        b
    }
    pub fn run(program: &Path, dir: &Path, j: &Job, limit: Duration) -> Answer {
        let (mut master, name) = unsafe {
            let m = posix_openpt(2 | NOCTTY);
            assert!(m >= 0 && grantpt(m) == 0 && unlockpt(m) == 0, "no terminal");
            (File::from_raw_fd(m), CStr::from_ptr(ptsname(m)).to_str().unwrap().to_string())
        };
        let open = || fs::OpenOptions::new().read(true).write(true).open(&name).unwrap();
        let slave = open();
        let size = [j.size.1, j.size.0, 0, 0];
        unsafe { ioctl(slave.as_raw_fd(), SIZE, size.as_ptr()) };
        let before = settings(&slave);
        let mut c = Command::new(program);
        c.args(&j.args).current_dir(dir).stdin(open()).stdout(open()).stderr(open());
        for (n, v) in &j.vars {
            match v {
                Some(v) => c.env(n, v),
                None => c.env_remove(n),
            };
        }
        unsafe {
            c.pre_exec(|| {
                setsid();
                ioctl(0, TAKE, 0);
                Ok(())
            })
        };
        let mut p = c.spawn().unwrap();
        drop(c);
        // Somebody has to read all the time, or the program waits.
        let mut reader = master.try_clone().unwrap();
        let (send, all) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut b = [0u8; 65536];
            while let Ok(n @ 1..) = reader.read(&mut b) {
                if send.send(b[..n].to_vec()).is_err() {
                    break;
                }
            }
        });
        let start = Instant::now();
        let (mut out, mut typed, mut exit) = (vec![], false, None);
        loop {
            if let Ok(b) = all.recv_timeout(Duration::from_millis(50)) {
                out.extend(b);
                continue;
            }
            if exit.is_some() {
                break;
            }
            if !typed && start.elapsed() > Duration::from_secs(2) {
                typed = true;
                let _ = master.write_all(&j.keys);
            }
            exit = p.try_wait().unwrap().map(|s| s.code().unwrap_or_else(|| 128 + s.signal().unwrap_or(0)) as i64);
            if exit.is_none() && start.elapsed() > limit {
                unsafe { kill(-(p.id() as c_int), 9) };
                let _ = p.wait();
                exit = Some(-999);
            }
        }
        // What it has started has the terminal, too.
        unsafe { kill(-(p.id() as c_int), 9) };
        Answer { exit: exit.unwrap(), out: String::from_utf8_lossy(&out).into_owned(), kept: settings(&slave) == before }
    }
}

#[cfg(windows)]
mod system {
    use super::*;
    use std::collections::BTreeMap;
    use std::ffi::{c_void, OsStr};
    use std::fs::File;
    use std::io::{Read, Write};
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::FromRawHandle;

    type Handle = *mut c_void;
    #[repr(C)]
    struct Startup {
        size: u32,
        a: [*mut u16; 3],
        b: [u32; 8],
        c: [u16; 2],
        d: *mut u8,
        std: [Handle; 3],
        list: *mut c_void,
    }
    #[repr(C)]
    struct Process {
        process: Handle,
        thread: Handle,
        ids: [u32; 2],
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreatePipe(read: *mut Handle, write: *mut Handle, a: *const c_void, size: u32) -> i32;
        fn CreatePseudoConsole(size: u32, input: Handle, output: Handle, flags: u32, to: *mut Handle) -> i32;
        fn ClosePseudoConsole(c: Handle);
        fn InitializeProcThreadAttributeList(l: *mut c_void, n: u32, flags: u32, size: *mut usize) -> i32;
        fn UpdateProcThreadAttribute(l: *mut c_void, flags: u32, what: usize, v: *mut c_void, size: usize, old: *mut c_void, back: *mut usize) -> i32;
        fn CreateProcessW(a: *const u16, line: *mut u16, p: *const c_void, t: *const c_void, inherit: i32, flags: u32, env: *const c_void, dir: *const u16, s: *mut Startup, i: *mut Process) -> i32;
        fn WaitForSingleObject(h: Handle, ms: u32) -> u32;
        fn GetExitCodeProcess(h: Handle, c: *mut u32) -> i32;
        fn TerminateProcess(h: Handle, c: u32) -> i32;
        fn CloseHandle(h: Handle) -> i32;
        fn GetLastError() -> u32;
    }
    fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
        s.as_ref().encode_wide().chain([0]).collect()
    }
    pub fn run(program: &Path, dir: &Path, j: &Job, limit: Duration) -> Answer {
        unsafe {
            let none = std::ptr::null_mut();
            let (mut ir, mut iw, mut or, mut ow, mut console) = (none, none, none, none, none);
            assert!(CreatePipe(&mut ir, &mut iw, none, 0) != 0 && CreatePipe(&mut or, &mut ow, none, 0) != 0);
            assert!(CreatePseudoConsole(j.size.0 as u32 | (j.size.1 as u32) << 16, ir, ow, 0, &mut console) >= 0, "no pseudo console");
            CloseHandle(ir);
            CloseHandle(ow);
            let mut size = 0;
            InitializeProcThreadAttributeList(none, 1, 0, &mut size);
            let mut list = vec![0u64; size / 8 + 1];
            assert!(InitializeProcThreadAttributeList(list.as_mut_ptr().cast(), 1, 0, &mut size) != 0);
            assert!(UpdateProcThreadAttribute(list.as_mut_ptr().cast(), 0, 0x20016, console, std::mem::size_of::<Handle>(), none, std::ptr::null_mut()) != 0);
            let mut s: Startup = std::mem::zeroed();
            s.size = std::mem::size_of::<Startup>() as u32;
            // Without this, the program would get the files of this one.
            s.b[7] = 0x100;
            s.list = list.as_mut_ptr().cast();
            let mut line = format!("\"{}\"", program.display());
            for a in &j.args {
                line += &if a.contains(' ') || a.is_empty() { format!(" \"{a}\"") } else { format!(" {a}") };
            }
            let mut env: BTreeMap<String, String> = std::env::vars().collect();
            for (n, v) in &j.vars {
                env.retain(|k, _| !k.eq_ignore_ascii_case(n));
                if let Some(v) = v {
                    env.insert(n.clone(), v.clone());
                }
            }
            let mut block: Vec<u16> = vec![];
            env.iter().for_each(|(n, v)| block.extend(wide(format!("{n}={v}"))));
            block.push(0);
            let (mut line, dir) = (wide(line), wide(dir));
            let mut p: Process = std::mem::zeroed();
            let r = CreateProcessW(std::ptr::null(), line.as_mut_ptr(), none, none, 0, 0x80000 | 0x400, block.as_ptr().cast(), dir.as_ptr(), &mut s, &mut p);
            assert!(r != 0, "{} does not start: {}", program.display(), GetLastError());
            let mut input = File::from_raw_handle(iw);
            let mut output = File::from_raw_handle(or);
            let reader = std::thread::spawn(move || {
                let mut all = vec![];
                let _ = output.read_to_end(&mut all);
                all
            });
            let start = Instant::now();
            if WaitForSingleObject(p.process, 2000) != 0 {
                let _ = input.write_all(&j.keys);
            }
            let mut exit = 0u32;
            let left = limit.saturating_sub(start.elapsed()).as_millis() as u32;
            let late = WaitForSingleObject(p.process, left) != 0;
            if late {
                TerminateProcess(p.process, 1);
                WaitForSingleObject(p.process, 5000);
            }
            GetExitCodeProcess(p.process, &mut exit);
            // It draws a moment later.
            std::thread::sleep(Duration::from_millis(300));
            ClosePseudoConsole(console);
            CloseHandle(p.process);
            CloseHandle(p.thread);
            let out = reader.join().unwrap();
            Answer { exit: if late { -999 } else { exit as i64 }, out: String::from_utf8_lossy(&out).into_owned(), kept: true }
        }
    }
}

/// Without numbers that are times, call stacks, and the program's own place. On Windows also without how the text is moved about.
fn calm(s: &str, program: &Path) -> String {
    let place = program.parent().unwrap().display().to_string();
    let mut s = s.replace(&place, "@");
    // When a program writes faster than somebody reads, macOS turns the end of a line into one letter too many, whoever wrote it.
    while cfg!(target_os = "macos") && s.contains("\r\r") {
        s = s.replace("\r\r", "\r");
    }
    if cfg!(windows) {
        let mut t = String::new();
        // The color that is set, and the one that the last letter had. It draws one picture after the other and sets the color again each time.
        let (mut color, mut had) = (String::new(), String::new());
        let c: Vec<char> = s.chars().collect();
        let mut i = 0;
        while i < c.len() {
            if c[i] == '\u{1b}' && c.get(i + 1) == Some(&'[') {
                let mut k = i + 2;
                while k < c.len() && !('@'..='~').contains(&c[k]) {
                    k += 1;
                }
                // Only colors stay.
                if c.get(k) == Some(&'m') {
                    let what: String = c[i + 2..k].iter().collect();
                    if what.is_empty() || what == "0" {
                        color.clear();
                    } else {
                        color += &format!("\u{1b}[{what}m");
                    }
                }
                i = k + 1;
            } else if c[i] == '\u{1b}' && c.get(i + 1) == Some(&']') {
                while i < c.len() && c[i] != '\u{7}' {
                    i += 1;
                }
                i += 1;
            } else {
                if !c[i].is_whitespace() {
                    if color != had {
                        t += if color.is_empty() { "\u{1b}[m" } else { &color };
                        had = color.clone();
                    }
                    t.push(c[i]);
                }
                i += 1;
            }
        }
        s = t;
    }
    let mut r = String::new();
    for l in s.split('\n') {
        if l.trim_start().starts_with("at ") || l.starts_with("--- End of stack trace") {
            continue;
        }
        let mut number = false;
        for c in l.chars() {
            // `0:00:01.25`, `1.3 s`: each row of digits with points and colons between them.
            if c.is_ascii_digit() || number && (c == '.' || c == ':') {
                if !number {
                    r.push('0');
                }
                number = true;
            } else {
                number = false;
                r.push(c);
            }
        }
        r.push('\n');
    }
    r
}

fn main() {
    let mut a = std::env::args().skip(1).peekable();
    let (mut jobs, mut dir, mut out, mut limit) = (String::new(), PathBuf::new(), PathBuf::new(), 60);
    while let Some(x) = a.next() {
        match &x[..] {
            "--jobs" => jobs = fs::read_to_string(a.next().unwrap()).unwrap(),
            "--dir" => dir = a.next().unwrap().into(),
            "--out" => out = a.next().unwrap().into(),
            "--timeout" => limit = a.next().unwrap().parse().unwrap(),
            "--" => break,
            _ => panic!("what is {x}?"),
        }
    }
    let rest: Vec<String> = a.collect();
    let [first, _, second] = &rest[..] else { panic!("see the first lines of terminal.rs") };
    let programs = [first, second].map(|p| fs::canonicalize(p).unwrap_or_else(|_| panic!("no {p}")).display().to_string().trim_start_matches(r"\\?\").to_string()).map(PathBuf::from);
    let dir = PathBuf::from(fs::canonicalize(dir).unwrap().display().to_string().trim_start_matches(r"\\?\"));
    fs::create_dir_all(&out).unwrap();
    let (mut n, mut bad) = (0, 0);
    for l in jobs.lines().filter(|l| !l.is_empty()) {
        let f: Vec<&str> = l.split('\t').collect();
        let (c, r) = f[2].split_once('x').unwrap();
        let mut keys = vec![];
        let mut up = false;
        for b in f[3].bytes().filter(|_| f[3] != "-") {
            match (up, b) {
                (false, b'^') => up = true,
                (true, b) => {
                    keys.push(b & 31);
                    up = false;
                }
                _ => keys.push(b),
            }
        }
        let j = Job { id: f[0].into(), vars: f[1].split(' ').filter(|v| *v != "-").map(|v| v.split_once('=').map_or((v.into(), None), |(n, v)| (n.into(), Some(v.into())))).collect(), size: (c.parse().unwrap(), r.parse().unwrap()), keys, args: f[4..].iter().map(|s| s.to_string()).collect() };
        let [mut x, mut y] = [0, 1].map(|k| system::run(&programs[k], &dir, &j, Duration::from_secs(limit)));
        x.out = calm(&x.out, &programs[0]);
        y.out = calm(&y.out, &programs[1]);
        n += 1;
        if x != y {
            bad += 1;
            println!("DIFFERENT {}: exit codes {} and {}{}", j.id, x.exit, y.exit, if x.kept == y.kept { "" } else { ", the terminal is not left the same" });
            fs::write(out.join(format!("{}.first", j.id)), &x.out).unwrap();
            fs::write(out.join(format!("{}.second", j.id)), &y.out).unwrap();
        }
    }
    println!("{n} runs in a terminal, {} the same", n - bad);
    std::process::exit((bad > 0) as i32);
}
