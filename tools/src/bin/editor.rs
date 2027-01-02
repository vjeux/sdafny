//! editor: do two language servers say the same to an editor? It opens each file, asks everything that Dafny's server knows at
//! places all over the file, changes it, and asks again.
//!
//! editor --files LIST --out DIR [--par N] [--asks N] [--timeout SECS] [--project] [--again] -- FIRST ARGS... -- SECOND ARGS...
//!   LIST: one path to a `.dfy` file in each line.
//!   `--asks`: at so many places of the file, 12 if nothing is said. `--timeout`: how long a server may take for one step, 120.
//!   `--project`: the file is copied into a directory of its own, with a project file beside it. Only then can things be renamed.
//!   `--again`: when they differ, the first one is asked once more. What it does not say the same twice is counted apart.
//!
//! Compared are all answers, letter for letter, and what the server has said last about each file (messages, what is verified, what
//! is ghost, the marks at the lines) whenever it has come to rest. What it says on the way there depends on the time. Random names
//! are left out, and so are .NET's call stacks.
//!
//! editor --messages LIST --files LIST --out DIR [--par N] [--timeout SECS] -- FIRST ARGS... -- SECOND ARGS...
//!   Sends each message of a list to both servers, with the first file open, and compares what comes back. LIST has a line of JSON for
//!   each: `method`, `asks` if it wants an answer, and `params` if there are any. `URI` in it is the file, and `ROOT` its directory.
//!
//! editor --type ROUNDS --files LIST --out DIR [--par N] [--timeout SECS] -- FIRST ARGS... -- SECOND ARGS...
//!   Somebody types in each file: names go away letter by letter and come back, with questions in between, and nobody waits for anything.
//!   After every tenth name the text is what it was, and so has to be what the server says about it once it has come to rest. Of a file
//!   with errors that is only asked with `--slowly`: there the server also says what it knew about the last version without any, and
//!   which one that is depends on how fast it is. `--slowly` waits after each letter, and compares what both say about each version.
//!   OUT/typed.tsv has for each file and server how that went, how many questions got no answer, and the megabytes of the server after
//!   the first ten names and at the end.
//!
//! OUT/results.tsv: file, what differs (`same`, `answers`, `refused`, `ended`, `late`, `twice`), how many answers, and for both servers
//! the milliseconds until the first answer, until the file is resolved, until it is verified, and for all questions together.
//! OUT/N.txt: how they differ.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// ---------------------------------------------------------------- JSON

#[derive(Clone, Debug, PartialEq)]
enum J {
    Null,
    Bool(bool),
    Num(String),
    Str(String),
    List(Vec<J>),
    Obj(Vec<(String, J)>),
}
impl J {
    fn get(&self, k: &str) -> &J {
        match self {
            J::Obj(l) => l.iter().find(|p| p.0 == k).map_or(&J::Null, |p| &p.1),
            _ => &J::Null,
        }
    }
    fn str(&self) -> &str {
        if let J::Str(s) = self { s } else { "" }
    }
    fn num(&self) -> i64 {
        if let J::Num(s) = self { s.parse().unwrap_or(-1) } else { -1 }
    }
    fn list(&self) -> &[J] {
        if let J::List(l) = self { l } else { &[] }
    }
    fn text(&self) -> String {
        match self {
            J::Null => "null".into(),
            J::Bool(b) => b.to_string(),
            J::Num(n) => n.clone(),
            J::Str(s) => quoted(s),
            J::List(l) => format!("[{}]", l.iter().map(J::text).collect::<Vec<_>>().join(",")),
            J::Obj(l) => format!("{{{}}}", l.iter().map(|(k, v)| format!("{}:{}", quoted(k), v.text())).collect::<Vec<_>>().join(",")),
        }
    }
}
fn quoted(s: &str) -> String {
    let mut r = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => r.push_str("\\\""),
            '\\' => r.push_str("\\\\"),
            '\n' => r.push_str("\\n"),
            '\r' => r.push_str("\\r"),
            '\t' => r.push_str("\\t"),
            c if (c as u32) < 32 => r.push_str(&format!("\\u{:04x}", c as u32)),
            c => r.push(c),
        }
    }
    r + "\""
}
struct Parse<'a>(&'a [u8], usize);
impl Parse<'_> {
    fn space(&mut self) {
        while self.0.get(self.1).is_some_and(|c| c.is_ascii_whitespace()) {
            self.1 += 1;
        }
    }
    fn is(&mut self, c: u8) -> bool {
        self.space();
        let y = self.0.get(self.1) == Some(&c);
        self.1 += y as usize;
        y
    }
    fn value(&mut self) -> Option<J> {
        self.space();
        Some(match *self.0.get(self.1)? {
            b'{' => {
                self.1 += 1;
                let mut l = vec![];
                while !self.is(b'}') {
                    self.is(b',');
                    self.space();
                    let J::Str(k) = self.value()? else { return None };
                    self.is(b':').then_some(())?;
                    l.push((k, self.value()?));
                }
                J::Obj(l)
            }
            b'[' => {
                self.1 += 1;
                let mut l = vec![];
                while !self.is(b']') {
                    self.is(b',');
                    l.push(self.value()?);
                }
                J::List(l)
            }
            b'"' => {
                self.1 += 1;
                let mut s: Vec<u16> = vec![];
                let mut plain = vec![];
                fn flush(plain: &mut Vec<u8>, s: &mut Vec<u16>) {
                    s.extend(String::from_utf8_lossy(plain).encode_utf16());
                    plain.clear();
                }
                loop {
                    let c = *self.0.get(self.1)?;
                    self.1 += 1;
                    match c {
                        b'"' => break,
                        b'\\' => {
                            flush(&mut plain, &mut s);
                            let c = *self.0.get(self.1)?;
                            self.1 += 1;
                            s.push(match c {
                                b'n' => 10,
                                b'r' => 13,
                                b't' => 9,
                                b'b' => 8,
                                b'f' => 12,
                                b'u' => {
                                    let x = u16::from_str_radix(std::str::from_utf8(self.0.get(self.1..self.1 + 4)?).ok()?, 16).ok()?;
                                    self.1 += 4;
                                    x
                                }
                                c => c as u16,
                            });
                        }
                        c => plain.push(c),
                    }
                }
                flush(&mut plain, &mut s);
                J::Str(String::from_utf16_lossy(&s))
            }
            _ => {
                let at = self.1;
                while self.0.get(self.1).is_some_and(|c| !b",]}".contains(c) && !c.is_ascii_whitespace()) {
                    self.1 += 1;
                }
                match std::str::from_utf8(&self.0[at..self.1]).ok()? {
                    "null" => J::Null,
                    "true" => J::Bool(true),
                    "false" => J::Bool(false),
                    "" => return None,
                    n => J::Num(n.into()),
                }
            }
        })
    }
}

// ---------------------------------------------------------------- a server

struct Said {
    at: Instant,
    raw: String,
    j: J,
}
struct Server {
    child: Child,
    to: Option<ChildStdin>,
    from: Receiver<Said>,
    all: Vec<Said>,
    err: Arc<Mutex<Vec<u8>>>,
    asked: i64,
    wait: Duration,
}
/// Why a session could not go on.
enum Stop {
    /// The server has ended.
    Ended,
    /// It took too long.
    Late(String),
}
type R<X> = Result<X, Stop>;
impl Server {
    fn start(cmd: &[String], dir: &Path, wait: Duration) -> Server {
        let mut child = Command::new(&cmd[0]).args(&cmd[1..]).current_dir(dir).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().expect(&cmd[0]);
        let (tell, from) = channel();
        let mut out = BufReader::new(child.stdout.take().unwrap());
        std::thread::spawn(move || loop {
            let (mut l, mut n) = (String::new(), 0);
            while out.read_line(&mut l).is_ok_and(|n| n > 0) && !l.trim().is_empty() {
                if let Some(k) = l.to_ascii_lowercase().strip_prefix("content-length:") {
                    n = k.trim().parse().unwrap_or(0);
                }
                l.clear();
            }
            let mut b = vec![0; n];
            if n == 0 || out.read_exact(&mut b).is_err() {
                return;
            }
            let at = Instant::now();
            let j = Parse(&b, 0).value().unwrap_or(J::Null);
            if tell.send(Said { at, raw: String::from_utf8_lossy(&b).into_owned(), j }).is_err() {
                return;
            }
        });
        let err = Arc::new(Mutex::new(vec![]));
        let (mut e, keep) = (child.stderr.take().unwrap(), err.clone());
        std::thread::spawn(move || {
            let mut b = [0; 4096];
            while let Ok(n) = e.read(&mut b) {
                if n == 0 {
                    return;
                }
                keep.lock().unwrap().extend_from_slice(&b[..n]);
            }
        });
        let to = child.stdin.take();
        Server { child, to, from, all: vec![], err, asked: 0, wait }
    }
    fn send(&mut self, m: String) {
        if let Some(to) = &mut self.to {
            let _ = write!(to, "Content-Length: {}\r\n\r\n{m}", m.len()).and_then(|_| to.flush());
        }
    }
    fn tell(&mut self, method: &str, params: &str) {
        self.send(format!("{{\"jsonrpc\":\"2.0\",\"method\":{},\"params\":{params}}}", quoted(method)));
    }
    /// Takes the next message. `Ok(false)` if none came in that time.
    fn next(&mut self, t: Duration) -> R<bool> {
        match self.from.recv_timeout(t) {
            Ok(m) => {
                // What the server asks: VS Code has no settings for it, and says yes to everything else.
                if let (J::Num(id), J::Str(method)) = (m.j.get("id"), m.j.get("method")) {
                    let none = vec!["null"; m.j.get("params").get("items").list().len()].join(",");
                    self.send(format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":{}}}", if method == "workspace/configuration" { format!("[{none}]") } else { "null".into() }));
                }
                self.all.push(m);
                Ok(true)
            }
            Err(RecvTimeoutError::Timeout) => Ok(false),
            Err(RecvTimeoutError::Disconnected) => Err(Stop::Ended),
        }
    }
    /// Asks, and waits for the answer: its place in `all`.
    fn ask(&mut self, method: &str, params: &str) -> R<usize> {
        self.ask_as(method, &format!(",\"params\":{params}"))
    }
    /// The same with the whole rest of the message, which can have no `params`.
    fn ask_as(&mut self, method: &str, rest: &str) -> R<usize> {
        self.asked += 1;
        let id = self.asked;
        self.send(format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"method\":{}{rest}}}", quoted(method)));
        let (end, mut k) = (Instant::now() + self.wait, self.all.len());
        loop {
            while k < self.all.len() {
                if self.all[k].j.get("id").num() == id && self.all[k].j.get("method") == &J::Null {
                    return Ok(k);
                }
                k += 1;
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(Stop::Late(format!("{method}: no answer")));
            }
            self.next(left)?;
        }
    }
    /// The last message of this kind about a file, or the last one of its project.
    fn last(&self, method: &str, uri: &str) -> Option<&Said> {
        self.all.iter().rev().find(|m| m.j.get("method").str() == method && spelled(m.j.get("params").get("uri").str()) == spelled(uri))
    }
    /// Waits until a version of a file is resolved and verified and nothing more comes: when it was resolved, and when verified.
    fn rest(&mut self, uri: &str, version: i64) -> R<(Instant, Instant)> {
        let end = Instant::now() + self.wait;
        let mut resolved = None;
        loop {
            let about = |m: Option<&Said>| m.filter(|m| m.j.get("params").get("version").num() == version).map(|m| (m.at, m.j.get("params").clone()));
            let quiet = match about(self.last("dafny/compilation/status", uri)) {
                Some((at, p)) => match p.get("status").str() {
                    "ParsingFailed" | "ResolutionFailed" | "InternalException" => Some((at, at, 400)),
                    "ResolutionSucceeded" => match about(self.last("dafny/textDocument/symbolStatus", uri)) {
                        Some((v, p)) if !p.get("namedVerifiables").list().is_empty() => p.get("namedVerifiables").list().iter().all(|x| x.get("status").num() > 2).then_some((at, v.max(at), 400)),
                        _ => Some((at, at, 1000)),
                    },
                    _ => None,
                },
                None => None,
            };
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(Stop::Late(format!("version {version} does not come to rest")));
            }
            if let Some((r, v, ms)) = quiet {
                resolved.get_or_insert(r);
                if !self.next(Duration::from_millis(ms))? {
                    return Ok((resolved.unwrap(), v));
                }
            } else {
                self.next(left.min(Duration::from_secs(1)))?;
            }
        }
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

// ---------------------------------------------------------------- a session

/// A text and where in it an editor would ask. A place is a line and a column, in units of UTF-16.
struct Text {
    lines: Vec<String>,
}
fn wide(s: &str) -> usize {
    s.encode_utf16().count()
}
impl Text {
    fn new(s: &str) -> Text {
        Text { lines: s.split('\n').map(|l| l.to_string()).collect() }
    }
    /// The beginnings of all names, with the letter in front of each.
    fn names(&self) -> Vec<(usize, usize, char)> {
        let mut r = vec![];
        for (k, l) in self.lines.iter().enumerate() {
            let mut before = ' ';
            let mut col = 0;
            for c in l.chars() {
                if (c.is_ascii_alphabetic() || c == '_') && !(before.is_ascii_alphanumeric() || before == '_' || before == '\'') {
                    r.push((k, col, before));
                }
                before = c;
                col += c.len_utf16();
            }
        }
        r
    }
    fn places_of(&self, c: char) -> Vec<(usize, usize)> {
        self.lines.iter().enumerate().flat_map(|(k, l)| l.char_indices().filter(|x| x.1 == c).map(move |(i, _)| (k, wide(&l[..i]) + 1)).collect::<Vec<_>>()).collect()
    }
}
/// Up to so many of them, from the first to the last.
fn some<T: Clone>(l: &[T], n: usize) -> Vec<T> {
    if l.len() <= n { l.to_vec() } else { (0..n).map(|k| l[k * (l.len() - 1) / (n - 1).max(1)].clone()).collect() }
}
fn place(l: usize, c: usize) -> String {
    format!("{{\"line\":{l},\"character\":{c}}}")
}

/// What is the same for both servers if they do the same.
#[derive(Default)]
struct Heard {
    said: Vec<(String, String)>,
    /// Milliseconds until the first answer, until the file was resolved, until it was verified, and for all questions.
    ms: [u128; 4],
    answers: usize,
    end: &'static str,
    err: String,
}
/// Without random names and call stacks.
fn plain(raw: &str) -> String {
    let b = raw.as_bytes();
    let mut r = String::with_capacity(raw.len());
    let mut i = 0;
    let hex = |k: usize, n: usize| b.len() >= k + n && b[k..k + n].iter().all(|c| c.is_ascii_hexdigit());
    while i < b.len() {
        if hex(i, 8) && b.get(i + 8) == Some(&b'-') && hex(i + 9, 4) && b.get(i + 13) == Some(&b'-') && hex(i + 14, 4) && b.get(i + 18) == Some(&b'-') && hex(i + 19, 4) && b.get(i + 23) == Some(&b'-') && hex(i + 24, 12) {
            r.push_str("NAME");
            i += 36;
        } else if raw[i..].starts_with("\\n   at ") {
            while i < b.len() && b[i] != b'"' {
                i += if b[i] == b'\\' { 2 } else { 1 };
            }
            r.push_str("\\n");
        } else {
            let c = raw[i..].chars().next().unwrap();
            r.push(c);
            i += c.len_utf8();
        }
    }
    r
}

/// What a server says about a file. Two messages for the same place come in any order, with .NET as well.
fn in_order(m: &J) -> String {
    let mut p = m.get("params").clone();
    if let J::Obj(l) = &mut p {
        for (k, v) in l {
            if let (true, J::List(d)) = (k == "diagnostics", v) {
                d.sort_by_key(|d| {
                    let p = d.get("range").get("start");
                    (p.get("line").num(), p.get("character").num(), d.text())
                });
            }
        }
    }
    plain(&p.text())
}

const LAST: [&str; 5] = ["textDocument/publishDiagnostics", "dafny/textDocument/symbolStatus", "dafny/compilation/status", "dafny/ghost/diagnostics", "dafny/verification/status/gutter"];
/// What an editor says that it can do: word for word what VS Code 1.151 says with the extension for Dafny.
const CAN: &str = r#"{"workspace":{"applyEdit":true,"workspaceEdit":{"documentChanges":true,"resourceOperations":["create","rename","delete"],"failureHandling":"textOnlyTransactional","normalizesLineEndings":true,"changeAnnotationSupport":{"groupsOnLabel":true}},"configuration":true,"didChangeWatchedFiles":{"dynamicRegistration":true,"relativePatternSupport":true},"symbol":{"dynamicRegistration":true,"symbolKind":{"valueSet":[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26]},"tagSupport":{"valueSet":[1]},"resolveSupport":{"properties":["location.range"]}},"codeLens":{"refreshSupport":true},"executeCommand":{"dynamicRegistration":true},"didChangeConfiguration":{"dynamicRegistration":true},"workspaceFolders":true,"foldingRange":{"refreshSupport":true},"semanticTokens":{"refreshSupport":true},"fileOperations":{"dynamicRegistration":true,"didCreate":true,"didRename":true,"didDelete":true,"willCreate":true,"willRename":true,"willDelete":true},"inlineValue":{"refreshSupport":true},"inlayHint":{"refreshSupport":true},"diagnostics":{"refreshSupport":true}},"textDocument":{"publishDiagnostics":{"relatedInformation":true,"versionSupport":false,"tagSupport":{"valueSet":[1,2]},"codeDescriptionSupport":true,"dataSupport":true},"synchronization":{"dynamicRegistration":true,"willSave":true,"willSaveWaitUntil":true,"didSave":true},"completion":{"dynamicRegistration":true,"contextSupport":true,"completionItem":{"snippetSupport":true,"commitCharactersSupport":true,"documentationFormat":["markdown","plaintext"],"deprecatedSupport":true,"preselectSupport":true,"tagSupport":{"valueSet":[1]},"insertReplaceSupport":true,"resolveSupport":{"properties":["documentation","detail","additionalTextEdits"]},"insertTextModeSupport":{"valueSet":[1,2]},"labelDetailsSupport":true},"insertTextMode":2,"completionItemKind":{"valueSet":[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25]},"completionList":{"itemDefaults":["commitCharacters","editRange","insertTextFormat","insertTextMode","data"]}},"hover":{"dynamicRegistration":true,"contentFormat":["markdown","plaintext"]},"signatureHelp":{"dynamicRegistration":true,"signatureInformation":{"documentationFormat":["markdown","plaintext"],"parameterInformation":{"labelOffsetSupport":true},"activeParameterSupport":true},"contextSupport":true},"definition":{"dynamicRegistration":true,"linkSupport":true},"references":{"dynamicRegistration":true},"documentHighlight":{"dynamicRegistration":true},"documentSymbol":{"dynamicRegistration":true,"symbolKind":{"valueSet":[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26]},"hierarchicalDocumentSymbolSupport":true,"tagSupport":{"valueSet":[1]},"labelSupport":true},"codeAction":{"dynamicRegistration":true,"isPreferredSupport":true,"disabledSupport":true,"dataSupport":true,"resolveSupport":{"properties":["edit"]},"codeActionLiteralSupport":{"codeActionKind":{"valueSet":["","quickfix","refactor","refactor.extract","refactor.inline","refactor.rewrite","source","source.organizeImports"]}},"honorsChangeAnnotations":true},"codeLens":{"dynamicRegistration":true},"formatting":{"dynamicRegistration":true},"rangeFormatting":{"dynamicRegistration":true,"rangesSupport":true},"onTypeFormatting":{"dynamicRegistration":true},"rename":{"dynamicRegistration":true,"prepareSupport":true,"prepareSupportDefaultBehavior":1,"honorsChangeAnnotations":true},"documentLink":{"dynamicRegistration":true,"tooltipSupport":true},"typeDefinition":{"dynamicRegistration":true,"linkSupport":true},"implementation":{"dynamicRegistration":true,"linkSupport":true},"colorProvider":{"dynamicRegistration":true},"foldingRange":{"dynamicRegistration":true,"rangeLimit":5000,"lineFoldingOnly":true,"foldingRangeKind":{"valueSet":["comment","imports","region"]},"foldingRange":{"collapsedText":false}},"declaration":{"dynamicRegistration":true,"linkSupport":true},"selectionRange":{"dynamicRegistration":true},"callHierarchy":{"dynamicRegistration":true},"semanticTokens":{"dynamicRegistration":true,"tokenTypes":["namespace","type","class","enum","interface","struct","typeParameter","parameter","variable","property","enumMember","event","function","method","macro","keyword","modifier","comment","string","number","regexp","operator","decorator"],"tokenModifiers":["declaration","definition","readonly","static","deprecated","abstract","async","modification","documentation","defaultLibrary"],"formats":["relative"],"requests":{"range":true,"full":{"delta":true}},"multilineTokenSupport":false,"overlappingTokenSupport":false,"serverCancelSupport":true,"augmentsSyntaxTokens":true},"linkedEditingRange":{"dynamicRegistration":true},"typeHierarchy":{"dynamicRegistration":true},"inlineValue":{"dynamicRegistration":true},"inlayHint":{"dynamicRegistration":true,"resolveSupport":{"properties":["tooltip","textEdits","label.tooltip","label.location","label.command"]}},"diagnostic":{"dynamicRegistration":true,"relatedDocumentSupport":false}},"window":{"showMessage":{"messageActionItem":{"additionalPropertiesSupport":true}},"showDocument":{"support":true},"workDoneProgress":true},"general":{"staleRequestSupport":{"cancel":true,"retryOnContentModified":["textDocument/semanticTokens/full","textDocument/semanticTokens/range","textDocument/semanticTokens/full/delta"]},"regularExpressions":{"engine":"ECMAScript","version":"ES2020"},"markdown":{"parser":"marked","version":"1.1.0"},"positionEncodings":["utf-16"]},"notebookDocument":{"synchronization":{"dynamicRegistration":true,"executionSummarySupport":true}}}"#;

struct Session<'a> {
    s: Server,
    h: &'a mut Heard,
    uri: String,
    doc: String,
    project: bool,
    step: &'static str,
}
impl Session<'_> {
    fn ask(&mut self, method: &str, params: String) -> R<J> {
        let t = Instant::now();
        let k = self.s.ask(method, &params)?;
        self.h.ms[3] += t.elapsed().as_micros();
        self.h.answers += 1;
        let m = &self.s.all[k];
        let short: String = if params.len() > 300 { String::new() } else { params };
        self.h.said.push((format!("{}, question {}: {method} {short}", self.step, self.h.answers), plain(&m.raw)));
        Ok(m.j.get("result").clone())
    }
    /// Waits, and notes what the server has said last.
    fn rest(&mut self, version: i64) -> R<(Instant, Instant)> {
        let t = self.s.rest(&self.uri, version)?;
        let mut of = vec![self.uri.clone()];
        if self.project {
            of.push(format!("{}/dfyconfig.toml", self.uri.rsplit_once('/').unwrap().0));
        }
        for (m, u) in LAST.iter().flat_map(|m| of.iter().map(move |u| (m, u))) {
            let said = self.s.last(m, u).map_or("nothing".to_string(), |x| in_order(&x.j));
            self.h.said.push((format!("{}: the last {m} about {}", self.step, u.rsplit('/').next().unwrap()), said));
        }
        Ok(t)
    }
    fn questions(&mut self, text: &Text, n: usize) -> R<()> {
        let doc = self.doc.clone();
        self.ask("textDocument/documentSymbol", format!("{{\"textDocument\":{doc}}}"))?;
        let names = text.names();
        for (k, (l, c, before)) in some(&names, n).into_iter().enumerate() {
            let at = format!("\"textDocument\":{doc},\"position\":{}", place(l, c + (k & 1)));
            self.ask("textDocument/hover", format!("{{{at}}}"))?;
            self.ask("textDocument/definition", format!("{{{at}}}"))?;
            self.ask("textDocument/references", format!("{{\"context\":{{\"includeDeclaration\":true}},{at}}}"))?;
            if before == '.' {
                self.ask("textDocument/completion", format!("{{\"context\":{{\"triggerKind\":2,\"triggerCharacter\":\".\"}},\"textDocument\":{doc},\"position\":{}}}", place(l, c)))?;
            }
            if k % 4 == 1 {
                self.ask("textDocument/rename", format!("{{\"newName\":\"renamed\",{at}}}"))?;
            }
        }
        for (l, c) in some(&text.places_of('.'), n / 3) {
            self.ask("textDocument/completion", format!("{{\"context\":{{\"triggerKind\":2,\"triggerCharacter\":\".\"}},\"textDocument\":{doc},\"position\":{}}}", place(l, c)))?;
        }
        for (l, c) in some(&text.places_of('('), n / 3) {
            self.ask("textDocument/signatureHelp", format!("{{\"textDocument\":{doc},\"position\":{}}}", place(l, c)))?;
        }
        self.ask("workspace/symbol", "{\"query\":\"a\"}".into())?;
        // What can be done about each message.
        let mut said = self.s.last(LAST[0], &self.uri).map_or(vec![], |m| m.j.get("params").get("diagnostics").list().to_vec());
        said.sort_by_key(|d| {
            let p = d.get("range").get("start");
            (p.get("line").num(), p.get("character").num(), d.text())
        });
        for d in some(&said, n / 2) {
            let r = self.ask("textDocument/codeAction", format!("{{\"textDocument\":{doc},\"range\":{},\"context\":{{\"diagnostics\":[{}]}}}}", d.get("range").text(), d.text()))?;
            for a in some(r.list(), 3) {
                self.ask("codeAction/resolve", a.text())?;
            }
        }
        Ok(())
    }
    fn change(&mut self, version: i64, from: String, to: String, text: &str) {
        self.s.tell("textDocument/didChange", &format!("{{\"textDocument\":{{\"uri\":{},\"version\":{version}}},\"contentChanges\":[{{\"range\":{{\"start\":{from},\"end\":{to}}},\"text\":{}}}]}}", quoted(&self.uri), quoted(text)));
    }
}

/// The name of a file with letters for the numbers in it. A server for Windows answers with `file:///c:/Users` where VS Code has written `file:///c%3A/Users`.
fn spelled(uri: &str) -> String {
    let (b, mut r, mut i) = (uri.as_bytes(), vec![], 0);
    while i < b.len() {
        match uri.get(i + 1..i + 3).and_then(|x| u8::from_str_radix(x, 16).ok()) {
            Some(x) if b[i] == b'%' => {
                r.push(x);
                i += 3;
            }
            _ => {
                r.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&r).into_owned()
}
/// The name that a file has for the server. It writes some letters as numbers, and its messages have to be found by this name.
fn uri(p: &Path) -> String {
    // On Windows a path begins with a letter, and VS Code writes `file:///c%3A/Users`.
    let s = p.display().to_string();
    let s = if cfg!(windows) { format!("/{}{}", s[..1].to_lowercase(), s[1..].replace('\\', "/")) } else { s };
    format!("file://{}", s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>())
}

/// What an editor says first.
fn begin(dir: &Path) -> String {
    let root = quoted(&uri(dir));
    format!("{{\"processId\":{},\"clientInfo\":{{\"name\":\"Visual Studio Code\",\"version\":\"1.151.1\"}},\"locale\":\"en\",\"rootPath\":{},\"rootUri\":{root},\"capabilities\":{CAN},\"trace\":\"off\",\"workspaceFolders\":[{{\"uri\":{root},\"name\":\"w\"}}]}}", std::process::id(), quoted(&dir.display().to_string()))
}
fn session(cmd: &[String], file: &Path, text: &str, project: bool, asks: usize, wait: Duration, h: &mut Heard) -> R<()> {
    let dir = file.parent().unwrap();
    let t = Instant::now();
    let name = uri(file);
    let mut s = Server::start(cmd, dir, wait);
    let k = s.ask("initialize", &begin(dir));
    let err = s.err.clone();
    let mut s = Session { s, h, doc: format!("{{\"uri\":{}}}", quoted(&name)), uri: name, project, step: "start" };
    let r = k.and_then(|k| {
        s.h.ms[0] = s.s.all[k].at.duration_since(t).as_micros();
        let m = plain(&s.s.all[k].raw);
        s.h.said.push(("initialize".into(), m));
        whole(&mut s, file, text, asks, t)
    });
    if r.is_err() {
        // What it wrote last may still be on its way.
        std::thread::sleep(Duration::from_millis(100));
    }
    let e = String::from_utf8_lossy(&err.lock().unwrap()).into_owned();
    s.h.err = e;
    r
}
fn whole(s: &mut Session, file: &Path, text: &str, asks: usize, t: Instant) -> R<()> {
    s.s.tell("initialized", "{}");
    if s.project {
        let p = file.parent().unwrap().join("dfyconfig.toml");
        s.s.tell("textDocument/didOpen", &format!("{{\"textDocument\":{{\"uri\":{},\"languageId\":\"toml\",\"version\":1,\"text\":{}}}}}", quoted(&uri(&p)), quoted(&fs::read_to_string(&p).unwrap())));
    }
    s.step = "open";
    s.s.tell("textDocument/didOpen", &format!("{{\"textDocument\":{{\"uri\":{},\"languageId\":\"dafny\",\"version\":1,\"text\":{}}}}}", quoted(&s.uri), quoted(text)));
    let (resolved, verified) = s.rest(1)?;
    s.h.ms[1] = resolved.saturating_duration_since(t).as_micros();
    s.h.ms[2] = verified.saturating_duration_since(t).as_micros();
    let x = Text::new(text);
    s.questions(&x, asks)?;
    s.ask("textDocument/formatting", format!("{{\"textDocument\":{},\"options\":{{\"tabSize\":2,\"insertSpaces\":true}}}}", s.doc))?;
    // For a file with errors in it, Dafny's server never answers that.
    if s.s.last(LAST[2], &s.uri).is_some_and(|m| m.j.get("params").get("status").str() == "ResolutionSucceeded") {
        let k = s.h.said.len();
        s.ask("dafny/counterExample", format!("{{\"textDocument\":{},\"counterExampleDepth\":5}}", s.doc))?;
        // They come in the order in which the proofs have ended.
        let last = &s.s.all[s.s.all.len() - 1].j;
        if let J::List(l) = last.get("result") {
            let mut l: Vec<String> = l.iter().map(J::text).collect();
            l.sort();
            s.h.said[k].1 = l.join(",");
        }
    }
    // A new line in the middle.
    s.step = "line";
    let middle = x.lines.len() / 2;
    s.change(2, place(middle, 0), place(middle, 0), "// a new line\n");
    s.rest(2)?;
    let mut y = Text::new(text);
    y.lines.insert(middle, "// a new line".into());
    s.questions(&y, asks / 3)?;
    // A name becomes another one, and then the old one again.
    let names = y.names();
    if let Some(&(l, c, _)) = names.get(names.len() * 2 / 3) {
        s.step = "name";
        s.change(3, place(l, c), place(l, c + 1), "qx");
        s.rest(3)?;
        s.questions(&y, asks / 3)?;
        s.step = "back";
        let old: String = y.lines[l].encode_utf16().skip(c).take(1).map(|u| char::from_u32(u as u32).unwrap_or('?')).collect();
        s.change(4, place(l, c), place(l, c + 2), &old);
        s.rest(4)?;
        s.questions(&y, asks / 3)?;
    }
    s.step = "end";
    s.s.tell("textDocument/didSave", &format!("{{\"textDocument\":{}}}", s.doc));
    s.s.tell("textDocument/didClose", &format!("{{\"textDocument\":{}}}", s.doc));
    s.ask("no/suchMethod", "{}".into())?;
    s.ask("shutdown", "null".into())?;
    s.s.tell("exit", "null");
    s.s.to = None;
    let end = Instant::now() + Duration::from_secs(20);
    while Instant::now() < end {
        if let Ok(Some(c)) = s.s.child.try_wait() {
            s.h.said.push(("the exit code".into(), format!("{c}")));
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Err(Stop::Late("it does not end".into()))
}
fn hear(cmd: &[String], file: &Path, text: &str, project: bool, asks: usize, wait: Duration) -> Heard {
    let mut h = Heard::default();
    let r = session(cmd, file, text, project, asks, wait, &mut h);
    h.end = match r {
        Ok(()) => "well",
        Err(Stop::Ended) => "ended",
        Err(Stop::Late(s)) => {
            h.said.push(("too late".into(), s));
            "late"
        }
    };
    h
}

// ---------------------------------------------------------------- single messages

/// What one server does with each of these messages. It is started again when it has ended, and after a message that can change what it knows.
fn told(cmd: &[String], file: &Path, text: &str, list: &[(usize, &str)], wait: Duration) -> Vec<(usize, String)> {
    let dir = file.parent().unwrap();
    let (name, root) = (uri(file), uri(dir));
    let start = || {
        let mut s = Server::start(cmd, dir, wait);
        let _ = s.ask("initialize", &begin(dir));
        s.tell("initialized", "{}");
        s.tell("textDocument/didOpen", &format!("{{\"textDocument\":{{\"uri\":{},\"languageId\":\"dafny\",\"version\":1,\"text\":{}}}}}", quoted(&name), quoted(text)));
        let _ = s.rest(&name, 1);
        s
    };
    let (mut s, mut r) = (start(), vec![]);
    for &(k, l) in list {
        let m = Parse(l.as_bytes(), 0).value().unwrap();
        let method = m.get("method").str();
        let params = m.get("params").text().replace("\"URI\"", &quoted(&name)).replace("\"ROOT/", &format!("\"{root}/"));
        // Without `params` at all is something else than `null`.
        let params = if l.contains("\"params\"") { format!(",\"params\":{params}") } else { String::new() };
        let mut said = String::new();
        let mut ended = false;
        // Then an easy question, to see whether it still answers.
        for (method, params, asks) in [(method, params, m.get("asks") == &J::Bool(true)), ("textDocument/hover", format!(",\"params\":{{\"textDocument\":{{\"uri\":{}}},\"position\":{}}}", quoted(&name), place(4, 6)), true)] {
            if !asks {
                s.send(format!("{{\"jsonrpc\":\"2.0\",\"method\":{}{params}}}", quoted(method)));
                continue;
            }
            match s.ask_as(method, &params) {
                Ok(k) => said.push_str(&format!("{}\n", without_number(&plain(&s.all[k].raw)))),
                Err(Stop::Late(_)) => said.push_str("no answer\n"),
                Err(Stop::Ended) => {
                    std::thread::sleep(Duration::from_millis(100));
                    said.push_str(&format!("it ended: {}\n", String::from_utf8_lossy(&s.err.lock().unwrap())));
                    ended = true;
                    break;
                }
            }
        }
        r.push((k, said));
        if ended || ["textDocument/did", "notebook", "workspace/did", "workspace/will"].iter().any(|p| method.starts_with(p)) {
            s = start();
        }
    }
    r
}
/// An answer without the number of its question.
fn without_number(m: &str) -> String {
    let Some(J::Obj(mut l)) = Parse(m.as_bytes(), 0).value() else { return m.into() };
    l.retain(|p| p.0 != "id");
    // Counterexamples come in the order in which the proofs have ended.
    for (_, v) in &mut l {
        if let J::List(v) = v {
            if v.iter().all(|x| x.get("assumption") != &J::Null) {
                v.sort_by_key(J::text);
            }
        }
    }
    J::Obj(l).text()
}
/// Sends all messages to both, and writes down how they differ. How many do?
fn messages(cmds: &[Vec<String>; 2], list: &str, file: &Path, out: &Path, par: usize, wait: Duration) -> usize {
    let text = fs::read_to_string(file).unwrap();
    let all: Vec<(usize, &str)> = list.lines().enumerate().collect();
    let both: Vec<BTreeMap<usize, String>> = cmds
        .iter()
        .map(|cmd| {
            std::thread::scope(|s| {
                let l: Vec<_> = (0..par).map(|k| all.iter().copied().skip(k).step_by(par).collect::<Vec<_>>()).map(|l| (l, &text)).map(|(l, text)| s.spawn(move || told(cmd, file, text, &l, wait))).collect();
                l.into_iter().flat_map(|t| t.join().unwrap()).collect()
            })
        })
        .collect();
    let mut o = String::new();
    let mut n = 0;
    for (k, l) in &all {
        if both[0][k] != both[1][k] {
            n += 1;
            o.push_str(&format!("## {l}\n- {}+ {}\n", both[0][k], both[1][k]));
        }
    }
    fs::write(out.join("messages.txt"), &o).unwrap();
    println!("{} messages, {} the same", all.len(), all.len() - n);
    n
}

// ---------------------------------------------------------------- typing

/// What came of it with one server.
#[derive(Default)]
struct Typed {
    end: String,
    /// What the server said about the text at the beginning.
    first: String,
    changes: i64,
    /// What it said about each version, with `--slowly`.
    all: Vec<String>,
    unanswered: usize,
    megabytes: (u64, u64),
}
/// The memory of a process and of those that it has started, such as Z3, in megabytes, where the system says it in files.
fn megabytes(pid: u32) -> u64 {
    let own = |p: u32| {
        let s = fs::read_to_string(format!("/proc/{p}/status")).unwrap_or_default();
        s.lines().find_map(|l| l.strip_prefix("RssAnon:")).and_then(|l| l.trim().trim_end_matches(" kB").parse::<u64>().ok()).unwrap_or(0)
    };
    let (mut all, mut k) = (vec![pid], 0);
    while k < all.len() {
        for t in fs::read_dir(format!("/proc/{}/task", all[k])).into_iter().flatten().flatten() {
            all.extend(fs::read_to_string(t.path().join("children")).unwrap_or_default().split_whitespace().filter_map(|c| c.parse::<u32>().ok()));
        }
        k += 1;
    }
    all.into_iter().map(own).sum::<u64>() / 1000
}
/// A row of numbers that looks random and is the same each time.
struct Dice(u64);
impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as usize % n.max(1)
    }
}
fn typing(cmd: &[String], file: &Path, text: &str, rounds: usize, slowly: bool, wait: Duration) -> Typed {
    let mut r = Typed::default();
    r.end = match type_in(cmd, file, text, rounds, slowly, wait, &mut r) {
        Ok(()) => "well".into(),
        Err(Stop::Ended) => "it ended".into(),
        Err(Stop::Late(s)) => s,
    };
    r
}
fn type_in(cmd: &[String], file: &Path, text: &str, rounds: usize, slowly: bool, wait: Duration, r: &mut Typed) -> R<()> {
    let dir = file.parent().unwrap();
    let name = uri(file);
    let mut s = Server::start(cmd, dir, wait);
    s.ask("initialize", &begin(dir))?;
    s.tell("initialized", "{}");
    s.tell("textDocument/didOpen", &format!("{{\"textDocument\":{{\"uri\":{},\"languageId\":\"dafny\",\"version\":1,\"text\":{}}}}}", quoted(&name), quoted(text)));
    s.rest(&name, 1)?;
    // What it said last, without the number of the version. Messages about the file sometimes have none, with .NET as well.
    let state = |s: &Server| {
        // No messages at all, or a list without any.
        LAST.iter().map(|m| s.last(m, &name).filter(|x| !x.raw.contains("\"diagnostics\":[]")).map_or("nothing".into(), |x| in_order(&x.j))).map(|t| t.split("\"version\":").map(|p| p.trim_start_matches(|c: char| c.is_ascii_digit())).enumerate().map(|(i, p)| if i == 0 { p } else { p.strip_prefix(',').unwrap_or(p) }).collect::<String>() + "\n").collect::<String>()
    };
    r.first = state(&s);
    let fine = s.last(LAST[2], &name).is_some_and(|m| m.j.get("params").get("status").str() == "ResolutionSucceeded");
    let t = Text::new(text);
    let names = t.names();
    let (mut dice, mut v, mut asked) = (Dice(0x9e3779b97f4a7c15), 1, vec![]);
    for k in 0..if names.is_empty() { 0 } else { rounds } {
        let (l, c, _) = names[dice.below(names.len())];
        let word: Vec<char> = t.lines[l].encode_utf16().skip(c).map(|u| char::from_u32(u as u32).unwrap_or('?')).take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        // Away from its end, and then back.
        let away = (0..word.len()).rev().map(|i| (i, i + 1, String::new()));
        let back = (0..word.len()).map(|i| (i, i, word[i].to_string()));
        for (from, to, new) in away.chain(back) {
            v += 1;
            s.tell("textDocument/didChange", &format!("{{\"textDocument\":{{\"uri\":{},\"version\":{v}}},\"contentChanges\":[{{\"range\":{{\"start\":{},\"end\":{}}},\"text\":{}}}]}}", quoted(&name), place(l, c + from), place(l, c + to), quoted(&new)));
            if dice.below(4) == 0 {
                let method = ["textDocument/completion", "textDocument/hover", "textDocument/documentSymbol", "textDocument/definition", "textDocument/signatureHelp"][dice.below(5)];
                s.asked += 1;
                asked.push(s.asked);
                s.send(format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"method\":\"{method}\",\"params\":{{\"textDocument\":{{\"uri\":{}}},\"position\":{}}}}}", s.asked, quoted(&name), place(l, c + from)));
                // Sometimes the editor doesn't want to know it any more.
                if dice.below(3) == 0 {
                    let id = s.asked;
                    s.tell("$/cancelRequest", &format!("{{\"id\":{id}}}"));
                }
            }
            if slowly {
                s.rest(&name, v)?;
                r.all.push(state(&s));
                continue;
            }
            // Mostly as fast as somebody types, sometimes all at once.
            let end = Instant::now() + Duration::from_millis(if k % 3 == 0 { 0 } else { dice.below(90) as u64 });
            while let Some(left) = end.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()) {
                s.next(left)?;
            }
        }
        r.changes = v;
        if k % 10 == 9 || k + 1 == rounds {
            s.rest(&name, v)?;
            let now = state(&s);
            if now != r.first && fine {
                return Err(Stop::Late(format!("version {v} is not as the first one: {now}")));
            }
            r.megabytes.1 = megabytes(s.child.id());
            if k < 10 {
                r.megabytes.0 = r.megabytes.1;
            }
        }
    }
    let got: std::collections::HashSet<i64> = s.all.iter().filter(|m| m.j.get("method") == &J::Null).map(|m| m.j.get("id").num()).collect();
    r.unanswered = asked.iter().filter(|i| !got.contains(i)).count();
    s.ask("shutdown", "null")?;
    Ok(())
}
/// Types in all files with both servers. In how many is something wrong?
fn all_typed(cmds: &[Vec<String>; 2], list: &[PathBuf], out: &Path, par: usize, rounds: usize, slowly: bool, wait: Duration) -> usize {
    let (at, rows, bad) = (AtomicUsize::new(0), Mutex::new(vec![]), AtomicUsize::new(0));
    std::thread::scope(|s| {
        for _ in 0..par {
            s.spawn(|| loop {
                let i = at.fetch_add(1, Ordering::Relaxed);
                let Some(f) = list.get(i) else { return };
                let text = String::from_utf8_lossy(&fs::read(f).unwrap()).trim_start_matches('\u{feff}').to_string();
                let [a, b] = [0, 1].map(|k| typing(&cmds[k], f, &text, rounds, slowly, wait));
                // If the second one is wrong, it has to be right with the first one, and the other way round that is no fault of the second.
                let at = (0..a.all.len().max(b.all.len())).find(|i| a.all.get(*i) != b.all.get(*i));
                let same = a.first == b.first && at.is_none();
                let wrong = b.end != "well" && a.end == "well" || a.end == "well" && !same;
                if wrong || a.end != "well" {
                    fs::write(out.join(format!("typed.{i}.txt")), format!("{}\n- {}\n+ {}\n{}", f.display(), a.end, b.end, if same { String::new() } else if let Some(i) = at { format!("version {}\n- {}\n+ {}", i + 2, a.all.get(i).map_or("", |s| s), b.all.get(i).map_or("", |s| s)) } else { format!("- {}+ {}", a.first, b.first) })).unwrap();
                }
                bad.fetch_add(wrong as usize, Ordering::Relaxed);
                let one = |t: &Typed| format!("{}\t{}\t{}\t{}\t{}", if t.end == "well" { "well" } else { "not well" }, t.changes, t.unanswered, t.megabytes.0, t.megabytes.1);
                rows.lock().unwrap().push((i, format!("{}\t{}\t{}\t{}\n", f.display(), if wrong { "WRONG" } else if a.end == "well" { "same" } else { "not with the first one" }, one(&a), one(&b)), a, b));
            });
        }
    });
    let mut l = rows.into_inner().unwrap();
    l.sort_by_key(|r| r.0);
    fs::write(out.join("typed.tsv"), l.iter().map(|r| r.1.as_str()).collect::<String>()).unwrap();
    let sum = |f: &dyn Fn(&(usize, String, Typed, Typed)) -> u64| l.iter().map(f).sum::<u64>();
    println!("{} files, {} wrong, {} where the first one is", l.len(), bad.load(Ordering::Relaxed), l.iter().filter(|r| r.2.end != "well").count());
    println!("changes: {} and {}, questions without an answer: {} and {}", sum(&|r| r.2.changes as u64), sum(&|r| r.3.changes as u64), sum(&|r| r.2.unanswered as u64), sum(&|r| r.3.unanswered as u64));
    println!("megabytes of all after ten names and at the end: {} and {}, {} and {}", sum(&|r| r.2.megabytes.0), sum(&|r| r.2.megabytes.1), sum(&|r| r.3.megabytes.0), sum(&|r| r.3.megabytes.1));
    bad.into_inner()
}

// ---------------------------------------------------------------- all files

/// What one has said and not the other.
fn differ(a: &Heard, b: &Heard) -> String {
    let mut r = String::new();
    let (x, y): (BTreeMap<_, _>, BTreeMap<_, _>) = (a.said.iter().cloned().collect(), b.said.iter().cloned().collect());
    for (k, v) in &a.said {
        match y.get(k) {
            Some(w) if w == v => {}
            w => r.push_str(&format!("## {k}\n- {v}\n+ {}\n", w.map_or("(nothing)", |w| w))),
        }
    }
    for (k, v) in b.said.iter().filter(|p| !x.contains_key(&p.0)) {
        r.push_str(&format!("## {k}\n- (nothing)\n+ {v}\n"));
    }
    if a.err != b.err {
        r.push_str(&format!("## what it prints as errors\n- {}\n+ {}\n", a.err, b.err));
    }
    r
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (mut files, mut list_of, mut out, mut par, mut asks, mut wait, mut project, mut again) = (String::new(), String::new(), PathBuf::new(), 8, 12, 120, false, false);
    let (mut rounds, mut slowly) = (0, false);
    let mut next = || args.next();
    while let Some(a) = next() {
        match a.as_str() {
            "--files" => files = next().unwrap(),
            "--messages" => list_of = next().unwrap(),
            "--type" => rounds = next().unwrap().parse().unwrap(),
            "--slowly" => slowly = true,
            "--out" => out = next().unwrap().into(),
            "--par" => par = next().unwrap().parse().unwrap(),
            "--asks" => asks = next().unwrap().parse().unwrap(),
            "--timeout" => wait = next().unwrap().parse().unwrap(),
            "--project" => project = true,
            "--again" => again = true,
            "--" => break,
            a => panic!("{a}?"),
        }
    }
    let rest: Vec<String> = std::iter::from_fn(next).collect();
    let cut = rest.iter().position(|a| a == "--").expect("-- FIRST ARGS... -- SECOND ARGS...");
    let cmds = [rest[..cut].to_vec(), rest[cut + 1..].to_vec()];
    fs::create_dir_all(&out).unwrap();
    // Windows puts `\\?\` in front of a whole path, and no editor does that.
    let whole = |p: &Path| {
        let r = fs::canonicalize(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        r.to_str().and_then(|s| s.strip_prefix(r"\\?\")).map_or(r.clone(), PathBuf::from)
    };
    let out = whole(&out);
    let list: Vec<PathBuf> = fs::read_to_string(&files).unwrap().lines().filter(|l| !l.is_empty()).map(|l| whole(Path::new(l))).collect();
    let (at, results) = (AtomicUsize::new(0), Mutex::new(vec![]));
    let wait = Duration::from_secs(wait);
    if !list_of.is_empty() {
        let n = messages(&cmds, &fs::read_to_string(&list_of).unwrap(), &list[0], &out, par, wait);
        std::process::exit((n > 0) as i32);
    }
    if rounds > 0 {
        std::process::exit((all_typed(&cmds, &list, &out, par, rounds, slowly, wait) > 0) as i32);
    }
    std::thread::scope(|s| {
        for _ in 0..par {
            s.spawn(|| loop {
                let i = at.fetch_add(1, Ordering::Relaxed);
                let Some(f) = list.get(i) else { return };
                let text = String::from_utf8_lossy(&fs::read(f).unwrap()).trim_start_matches('\u{feff}').to_string();
                let mut file = f.clone();
                if project {
                    let d = out.join(format!("{i}.dir"));
                    fs::create_dir_all(&d).unwrap();
                    file = d.join(f.file_name().unwrap());
                    fs::write(&file, &text).unwrap();
                    fs::write(d.join("dfyconfig.toml"), format!("includes = [{}]\n", quoted(&f.file_name().unwrap().to_string_lossy()))).unwrap();
                }
                let go = |k: usize| hear(&cmds[k], &file, &text, project, asks, wait);
                let (a, b) = (go(0), go(1));
                let mut d = differ(&a, &b);
                let mut what = if d.is_empty() && a.end == b.end {
                    if a.end == "well" { "same" } else { a.end }
                } else if b.err.contains("cannot do this yet") {
                    "refused"
                } else if b.end != "well" && a.end == "well" {
                    b.end
                } else {
                    "answers"
                };
                if again && !matches!(what, "same" | "refused") {
                    let c = go(0);
                    let mine = differ(&a, &c);
                    // Each thing in which they differ has to be one in which the first one differs from itself.
                    let of = |d: &str| d.lines().filter(|l| l.starts_with("## ")).map(str::to_string).collect::<Vec<_>>();
                    let own = of(&mine);
                    if what != "ended" && !of(&d).is_empty() && of(&d).iter().all(|l| own.contains(l)) {
                        what = "twice";
                    }
                    d.push_str(&format!("\n==== the first one again ====\n{mine}"));
                }
                if what != "same" {
                    let late = |h: &Heard| h.said.iter().find(|s| s.0 == "too late").map_or(String::new(), |s| format!("{}\n", s.1));
                    fs::write(out.join(format!("{i}.txt")), format!("{}\n{}{}{d}", f.display(), late(&a), late(&b))).unwrap();
                }
                if project {
                    let _ = fs::remove_dir_all(file.parent().unwrap());
                }
                let ms = |h: &Heard| h.ms.iter().map(|m| format!("{:.1}", *m as f64 / 1000.0)).collect::<Vec<_>>().join("\t");
                results.lock().unwrap().push((i, what, a.answers, format!("{}\t{what}\t{}\t{}\t{}\n", f.display(), a.answers.max(b.answers), ms(&a), ms(&b)), a.ms, b.ms));
            });
        }
    });
    let mut l = results.into_inner().unwrap();
    l.sort_by_key(|r| r.0);
    let mut o = File::create(out.join("results.tsv")).unwrap();
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    for r in &l {
        o.write_all(r.3.as_bytes()).unwrap();
        *count.entry(r.1).or_default() += 1;
    }
    println!("{} files, {} answers: {count:?}", l.len(), l.iter().map(|r| r.2).sum::<usize>());
    // The one in the middle, of the files that both have gone through.
    let good: Vec<_> = l.iter().filter(|r| matches!(r.1, "same" | "twice" | "answers") && r.4[2] > 0 && r.5[2] > 0).collect();
    if !good.is_empty() {
        let middle = |f: &dyn Fn(&&(usize, &str, usize, String, [u128; 4], [u128; 4])) -> f64| {
            let mut v: Vec<f64> = good.iter().map(f).collect();
            v.sort_by(f64::total_cmp);
            v[v.len() / 2]
        };
        for (k, n) in ["until the first answer", "until it is resolved", "until it is verified"].iter().enumerate() {
            println!("{n}, in the middle: {:.0} and {:.0} ms", middle(&|r| r.4[k] as f64 / 1000.0), middle(&|r| r.5[k] as f64 / 1000.0));
        }
        println!("for one question, in the middle: {:.1} and {:.1} ms", middle(&|r| r.4[3] as f64 / 1000.0 / r.2.max(1) as f64), middle(&|r| r.5[3] as f64 / 1000.0 / r.2.max(1) as f64));
    }
    std::process::exit(count.keys().any(|k| !matches!(*k, "same" | "twice")) as i32);
}
