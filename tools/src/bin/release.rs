//! Puts an archive for users together: the program, what it needs beside it, and the licences.
//!
//!     release PROGRAM DAFNY OUT NAME VERSION [--z3]
//!
//! PROGRAM is sDafny with symbols or without, DAFNY the directory of the release 4.11.0 for the same system, OUT where the archive goes, and NAME its name without an ending, such as `sdafny-linux-x86_64`.
//! If `macos` stands in the name, the program stays as it is: the linker has signed it, and macOS starts nothing that has changed since. If `windows` does, the archive is a `.zip`, and all programs in it end in `.exe`.
//! With `--z3` the official Z3 of that release comes along, and the program uses that one. Without it, the one inside of the program answers.
//! Everything in the archive lies in a directory `sdafny`, all files have the same time, and the owner is nobody: the same files give the same archive.
//! It is called in the directory of this repository. `BLOOD_CC` says where Clang is, for `llvm-strip` beside it. OUT/NAME.tar.gz.sha256 or OUT/NAME.zip.sha256 has the checksum.
use std::path::{Path, PathBuf};
use std::process::{exit, Command};
use std::{env, fs};

fn die(why: &str) -> ! {
    eprintln!("release: {why}");
    exit(1)
}
fn run(c: &mut Command) -> Vec<u8> {
    match c.output() {
        Ok(o) if o.status.success() => o.stdout,
        Ok(o) => die(&format!("this did not work: {c:?}\n{}", String::from_utf8_lossy(&o.stderr))),
        Err(e) => die(&format!("{c:?}: {e}")),
    }
}
/// `llvm-strip`, which reads programs of every system, from beside Clang or from the path. Else the one of this system.
fn strip() -> String {
    let clang = env::var("BLOOD_CC").unwrap_or_else(|_| "clang".into());
    match Path::new(&clang).parent() {
        Some(d) if d.join("llvm-strip").exists() => d.join("llvm-strip").display().to_string(),
        _ if Command::new("llvm-strip").arg("--version").output().is_ok() => "llvm-strip".into(),
        _ => "strip".into(),
    }
}
fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to.parent().unwrap()).unwrap();
    fs::copy(from, to).unwrap_or_else(|e| die(&format!("{}: {e}", from.display())));
}

const README: &str = "sDafny VERSION: Dafny 4.11.0 as one native program, without .NET.

    sdafny/sdafny verify MyFile.dfy

The commands and options are those of Dafny: https://dafny.org/dafny/DafnyRef/DafnyRef
To run a program you need the compiler of the language that it is translated to, as with Dafny.

In VS Code, the Dafny extension runs with it when you set
    \"dafny.version\": \"custom\",
    \"dafny.cliPath\": \"/path/to/sdafny/sdafny\",
    \"dafny.dotnetExecutablePath\": \"/path/to/sdafny/sdafny\"
The last line is for computers without .NET.
NOTE
What is different from Dafny, the source, and where to report a problem:
https://github.com/vjeux/sdafny

The directory licenses has the licences of all that this was made from.
";

/// Only for Macs.
const NOTE: &str = "
If macOS says that it cannot check the program, your browser has marked it. This takes the mark away:
    xattr -dr com.apple.quarantine sdafny

";

fn main() {
    let a: Vec<String> = env::args().skip(1).collect();
    let (a, z3) = match a.split_last() {
        Some((l, rest)) if l == "--z3" => (rest.to_vec(), true),
        _ => (a, false),
    };
    let [program, dafny, out, name, version] = &a[..] else { die("release PROGRAM DAFNY OUT NAME VERSION [--z3]") };
    let (dafny, out) = (Path::new(dafny), Path::new(out));
    if !Path::new("licenses/Dafny.txt").exists() {
        die("this has to run in the directory of the repository");
    }
    let tree = out.join(name);
    let _ = fs::remove_dir_all(&tree);
    let to = tree.join("sdafny");
    fs::create_dir_all(&to).unwrap();
    let (mac, windows) = (name.contains("macos"), name.contains("windows"));
    let exe = if windows { ".exe" } else { "" };
    if mac || windows {
        copy(Path::new(program), &to.join(format!("sdafny{exe}")));
    } else {
        run(Command::new(strip()).args(["--strip-all", "-o"]).arg(to.join("sdafny")).arg(program));
    }
    // What the program reads from its own directory, see DafnyOptions.cs, BoogieGenerator.cs, CsharpBackend.cs and LanguageServer.cs. The standard libraries are inside of it.
    for f in ["DafnyPrelude.bpl", "DafnyRuntime.dll", "DafnyLanguageServer.appsettings.json"] {
        copy(&dafny.join(f), &to.join(f));
    }
    if z3 {
        copy(&dafny.join(format!("z3/bin/z3-4.12.1{exe}")), &to.join(format!("z3/bin/z3-4.12.1{exe}")));
    }
    let mut readme = README.replace("VERSION", version).replace("NOTE\n", if mac { NOTE } else { "\n" });
    if windows {
        // As Notepad and the shells there want it.
        readme = readme.replace("sdafny/sdafny verify", r"sdafny\sdafny verify").replace("/path/to/sdafny/sdafny", r"C:\\path\\to\\sdafny\\sdafny.exe").replace('\n', "\r\n");
    }
    fs::write(to.join("README.txt"), readme).unwrap();
    copy(Path::new("LICENSE"), &to.join("LICENSE"));
    for f in fs::read_dir("licenses").unwrap() {
        let f = f.unwrap();
        copy(&f.path(), &to.join("licenses").join(f.file_name()));
    }
    let mut all: Vec<PathBuf> = vec![];
    files(&to, &mut all);
    for f in &all {
        let runs = f.ends_with("sdafny/sdafny") || f.ends_with("z3-4.12.1");
        #[cfg(unix)]
        fs::set_permissions(f, std::os::unix::fs::PermissionsExt::from_mode(if runs { 0o755 } else { 0o644 })).unwrap();
        #[cfg(not(unix))]
        let _ = runs;
    }
    let file = format!("{name}.{}", if windows { "zip" } else { "tar.gz" });
    let archive = out.join(&file);
    let _ = fs::remove_file(&archive);
    if windows {
        let mut l: Vec<String> = all.iter().map(|f| f.strip_prefix(&tree).unwrap().display().to_string()).collect();
        l.sort();
        // `zip` takes the times of the files, in the time zone of this machine.
        run(Command::new("touch").env("TZ", "UTC").args(["-d", "2027-01-01 00:00Z"]).args(&all));
        let path = fs::canonicalize(out).unwrap().join(&file);
        run(Command::new("zip").env("TZ", "UTC").current_dir(&tree).args(["-9", "-X", "-q"]).arg(path).args(l));
    } else {
        let tar = out.join(format!("{name}.tar"));
        run(Command::new("tar").args(["--sort=name", "--owner=0", "--group=0", "--numeric-owner", "--mtime=2027-01-01 00:00Z", "--format=ustar", "-C"]).arg(&tree).arg("-cf").arg(&tar).arg("sdafny"));
        run(Command::new("gzip").args(["-9", "-n"]).arg(&tar));
    }
    let sum = String::from_utf8(run(Command::new("sha256sum").current_dir(out).arg(&file))).unwrap();
    fs::write(out.join(format!("{file}.sha256")), &sum).unwrap();
    print!("{sum}");
    println!("{} files, {} bytes, {} in the archive", all.len(), all.iter().map(|f| fs::metadata(f).unwrap().len()).sum::<u64>(), fs::metadata(&archive).unwrap().len());
}
fn files(dir: &Path, to: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            files(&p, to)
        } else {
            to.push(p)
        }
    }
}
