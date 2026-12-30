//! bprint TOOL ARGS...
//!
//! Runs `TOOL ARGS... --bprint FILE` with a file in an empty directory of its own, and writes what is in that directory to the
//! screen at the end: each file with a line `==> its name` before it, in the order of the names. Dafny makes one file for each
//! Boogie program, and `--bprint -` would only show one if there is no other. The exit code is the one of TOOL.
//!
//! With it, `dafbench` can compare Boogie programs: dafbench run ... -- bprint dotnet DAFNY/Dafny.dll verify --solver-path fakez3

use std::io::Write;
use std::process::{exit, Command};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("bprint TOOL ARGS...");
        exit(2);
    }
    let dir = std::env::temp_dir().join(format!("bprint-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("make a directory");
    let status = Command::new(&args[0]).args(&args[1..]).arg("--bprint").arg(dir.join("program.bpl")).status();
    let mut files: Vec<_> = std::fs::read_dir(&dir).expect("read the directory").flatten().map(|e| e.path()).collect();
    files.sort();
    let mut out = std::io::stdout().lock();
    for f in files {
        writeln!(out, "==> {}", f.file_name().unwrap().to_string_lossy()).unwrap();
        out.write_all(&std::fs::read(&f).unwrap()).unwrap();
    }
    out.flush().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    match status {
        Ok(s) => exit(s.code().unwrap_or_else(|| {
            // ended by a signal, like Dafny when it crashes: end in the same way
            use std::os::unix::process::ExitStatusExt;
            extern "C" {
                fn signal(n: i32, how: usize) -> usize;
                fn raise(n: i32) -> i32;
            }
            unsafe {
                signal(s.signal().unwrap(), 0);
                raise(s.signal().unwrap())
            }
        })),
        Err(e) => {
            eprintln!("{}: {e}", args[0]);
            exit(127)
        }
    }
}
