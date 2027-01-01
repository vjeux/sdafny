//! vscode: does VS Code with its extension for Dafny show the same with sDafny as with Dafny? See `tests/vscode`.
//!
//! vscode CODE EXTENSIONS SDAFNY DAFNY OUT
//!   CODE: VS Code's program. EXTENSIONS: the directory with the extension for Dafny in it (`code --extensions-dir EXTENSIONS
//!   --install-extension dafny-lang.ide-vscode`). SDAFNY and DAFNY: the two programs.
//!
//! sDafny also stands for .NET there, and nothing in the path is called `dotnet`. What both show is in OUT.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use std::{env, fs};

fn text(p: &Path) -> String {
    format!("\"{}\"", p.display().to_string().replace('\\', "\\\\"))
}

fn main() {
    let a: Vec<PathBuf> = env::args_os().skip(1).map(PathBuf::from).collect();
    let [code, extensions, sdafny, dafny, out] = &a[..] else { panic!("vscode CODE EXTENSIONS SDAFNY DAFNY OUT") };
    fs::create_dir_all(out).unwrap();
    let whole = |p: &Path| {
        let p = fs::canonicalize(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        p.to_str().and_then(|s| s.strip_prefix(r"\\?\")).map_or(p.clone(), PathBuf::from)
    };
    let (code, extensions, out, tests) = (whole(code), whole(extensions), whole(out), whole(Path::new("tests/vscode")));
    // The path without .NET.
    let path = env::var_os("PATH").unwrap_or_default();
    let bare = env::join_paths(env::split_paths(&path).filter(|p| !p.join(if cfg!(windows) { "dotnet.exe" } else { "dotnet" }).exists())).unwrap();
    let mut seen = vec![];
    for (name, own) in [("sdafny", whole(sdafny)), ("dafny", whole(dafny))] {
        let d = out.join(name);
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("user/User")).unwrap();
        fs::create_dir_all(d.join("work")).unwrap();
        fs::copy(tests.join("work/try.dfy"), d.join("work/try.dfy")).unwrap();
        let net = if name == "sdafny" { format!(r#","dafny.dotnetExecutablePath":{}"#, text(&own)) } else { String::new() };
        fs::write(d.join("user/User/settings.json"), format!(r#"{{"dafny.version":"custom","dafny.cliPath":{}{net},"telemetry.telemetryLevel":"off","update.mode":"none","security.workspace.trust.enabled":false}}"#, text(&own))).unwrap();
        let said = d.join("said.txt");
        fs::write(&said, "").unwrap();
        let flag = |n: &str, p: &Path| format!("--{n}={}", p.display());
        let t = Instant::now();
        let mut c = Command::new(&code);
        c.args(["--no-sandbox", "--disable-gpu", "--disable-updates", "--skip-welcome", "--skip-release-notes"]);
        c.args([flag("user-data-dir", &d.join("user")), flag("extensions-dir", &extensions), flag("extensionDevelopmentPath", &tests.join("probe")), flag("extensionTestsPath", &tests.join("probe/probe.js"))]);
        c.arg(d.join("work")).env("PROBE_OUT", &said).env("PROBE_DIR", d.join("work")).stdin(Stdio::null());
        c.stdout(fs::File::create(d.join("out.txt")).unwrap()).stderr(fs::File::create(d.join("err.txt")).unwrap());
        if name == "sdafny" {
            c.env("PATH", &bare).env_remove("DOTNET_ROOT");
        }
        let mut c = c.spawn().unwrap();
        let end = loop {
            match c.try_wait().unwrap() {
                Some(s) => break s.to_string(),
                None if t.elapsed() > Duration::from_secs(400) => {
                    let _ = c.kill();
                    break "stopped after 400 seconds".into();
                }
                None => std::thread::sleep(Duration::from_millis(50)),
            }
        };
        let s = fs::read_to_string(&said).unwrap();
        println!("== {name}: {end}, {:.1} s\n{s}", t.elapsed().as_secs_f64());
        if !s.contains("the end") {
            let last = |f: &str| String::from_utf8_lossy(&fs::read(d.join(f)).unwrap()).lines().rev().take(40).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n");
            println!("{}\n{}", last("out.txt"), last("err.txt"));
        }
        let _ = fs::remove_dir_all(d.join("user"));
        seen.push(s);
    }
    let same = seen[0] == seen[1] && seen[0].contains("the end");
    println!("{}", if same { "the same" } else { "NOT the same" });
    std::process::exit(!same as i32);
}
