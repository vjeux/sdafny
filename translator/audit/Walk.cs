// Goes through a function of the Blood program and writes down what it does, in the same form as `Eval` does for the IL.

using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Text.RegularExpressions;

sealed class Walk {
  readonly Tables t; readonly Fun f;
  public readonly List<Fact> Facts = new();
  readonly Dictionary<string, string> types = new();
  readonly HashSet<string> copies = new();      // addresses that were only taken to lend what is there
  public readonly List<string> Hits = new();
  string caught;
  int line;
  /// Where things stand that somebody could lose: what it is, from where to where in the code, and the word itself.
  public readonly List<(string What, int From, int To, string Word)> Places = new();
  void Mark(string what, int from, int to, string word = "") => Places.Add((what, from, to, word));

  /// What an expression gives: a constant, or `_`, `class`.
  struct R { public string D, S; }
  static readonly R no = new() { D = "_" };

  public Walk(Tables t, Fun f) {
    this.t = t; this.f = f;
    foreach (var (n, y) in f.Params.Where(p => p.Name is not ("vm" or "th"))) { types[n] = y; if (n.EndsWith("_") && n is not ("vm_" or "th_" or "cx_" or "sf_")) types[n[..^1]] = y; }
    var b = Blood.Body(f.Code, f.Line);
    Block(b.L);
    if (goingOn.Count > 0) throw new Exception($"{f.File}:{f.Line}: a `finally` that does not let the exception go on");
  }
  /// Exceptions that a `finally` has to let go on behind it.
  readonly HashSet<string> goingOn = new();
  Fact Add(string k, string text = "") { var x = new Fact { K = k, T = text, At = line }; Facts.Add(x); return x; }
  Exception Odd(string what, Node n) { string s = n.ToString(); return new Exception($"{f.File}:{line}: {what}: {(s.Length > 200 ? s[..200] : s)}"); }

  static readonly Regex way = new(@"^(go|which|ok|(way|door)\d+)$"), lend = new(@"^l\d+$"), lendAt = new(@"^a\d+$"), held = new(@"^x\d+$");
  // ---- conditions, and what happens first on each of their two ways

  readonly List<(List<Node> Among, int At, Fact Test, bool Neg)> tests = new();
  /// Which facts a statement made. For `if`, only its condition.
  readonly Dictionary<Node, (int From, int To)> ends = new();
  readonly Dictionary<string, (Fact, bool)> truths = new();
  /// What made a value: the last thing that its expression does, or that of the variable that has it.
  Fact Came(Node n, int had) {
    if (Facts.Count > had) return Facts[^1];
    while (n.K is "." or "?" || n.K == "new" && n.L.Count == 1 || n.K == "call" && n.L.Count == 1 && n[0].K == ".") n = n.K == "new" || n.K == "call" ? n[0][0] : n[0];
    return n.K != "id" || n.S[0] != 't' ? null : made.TryGetValue(n.S, out var x) ? x : unknown;
  }
  readonly Dictionary<string, Fact> made = new();
  /// What is in a variable is not known.
  static readonly Fact unknown = new() { K = "unknown" };
  (Fact, bool) Test(Node n) {
    int had = Facts.Count; E(n); if (Facts.Count > had) Facts[^1].Sign = 0;
    bool neg = false;
    for (; ; n = n[0]) if (n.K == "un" && n.S == "!") neg = !neg; else if (n.K != "?") break;
    if (n.K == "id") return truths.TryGetValue(n.S, out var x) ? (x.Item1, x.Item2 ^ neg) : (n.S[0] == 't' ? unknown : null, neg);
    if (n.K == "bin" && n.S is "!=" or ">=" or "<=") neg = !neg;
    return (Facts.Count > had ? Facts[^1] : null, neg);
  }
  /// The statements around this one, and where each stands.
  readonly List<Node> open = new();
  readonly Dictionary<Node, (List<Node> L, int I, Node Up)> inside = new();
  /// What these statements do first, or null if that is not known.
  string First(List<Node> l, int i, Node up, int steps = 0) {
    if (steps > 40) return null;
    for (; i < l.Count; i++) {
      var n = l[i]; if (!ends.TryGetValue(n, out var e)) return null;
      if (n.K == "loop") return First(n.L[^1].L, 0, n, steps + 1);
      if (n.K == "try") return First(n[0].L, 0, n, steps + 1);
      if (n.K == "block") return First(n.L, 0, n, steps + 1);
      for (int k = e.From; k < e.To; k++) if (Eval.Compared(Facts[k])) return Facts[k].Text;
      // Which way it goes on is in a variable.
      if (n.K == "set" && n[0].Path is { } p && way.IsMatch(p)) return null;
      if (n.K == "return") return "return";
      if (n.K == "if" && n[0].K == "bin" && n[0][0].K == "." && n[0][0].S == "v" && n[0][0][0].K == "id" && held.IsMatch(n[0][0][0].S)) return "end of finally";
      if (n.K is "if" or "match" or "fail") return null;
      if (n.K is "break" or "continue") {
        while (up != null && up.K != "loop") { if (up.K == "try") return null; up = inside[up].Up; }
        if (up == null) return null;
        if (n.K == "continue") return First(up.L[^1].L, 0, up, steps + 1);
        return Behind(up, steps);
      }
    }
    return up == null ? f.Ret == "()" ? "return" : null : up.K == "loop" ? First(up.L[^1].L, 0, up, steps + 1) : up.K == "try" ? null : Behind(up, steps);
  }
  string Behind(Node n, int steps) => inside[n] is var x ? First(x.L, x.I + 1, x.Up, steps + 1) : null;
  public IEnumerable<(Fact Test, bool Neg, string Yes, string No, int Line)> Tests() {
    foreach (var (l, i, f, neg) in tests) { var n = l[i]; yield return (f, neg, First(n[1].L, 0, n), n.L.Count > 2 ? First(n[2].L, 0, n) : Behind(n, 0), n.Line); }
  }

  /// Still among the variables that the function begins with.
  bool first = true;
  string did;
  void Block(List<Node> l) {
    int had = open.Count; string before = null;
    for (int i = 0; i < l.Count; i++) {
      inside[l[i]] = (l, i, had > 0 ? open[had - 1] : null); if (open.Count > had) open.RemoveAt(had); open.Add(l[i]);
      var n = l[i]; line = n.Line; int from = Facts.Count;
      if (first && !(n.K == "let" && (n[0].K is "num" or "id" or "." or "new" or "str" || n.S is "sf" or "cx") || n.K == "do" && n[0].K == "call" && n[0][0].Path is "vm.root" or "th.poll" or "vm.box")) first = false;
      switch (n.K) {
        case "let": {
          string v = n.S;
          if (v is "sf" or "cx" || way.IsMatch(v)) break;
          if (held.IsMatch(v) && n[0].K == "id" && n[0].S == "NO_EX") { Add("finally"); goingOn.Add(v); break; }
          if (n.T != "") types[v] = n.T;
          if (lendAt.IsMatch(v) && n.T == "Loc" && i + 1 < l.Count && l[i + 1].K == "let" && lend.IsMatch(l[i + 1].S)) { copies.Add(v); E(n[0]); break; }
          if (lend.IsMatch(v)) {
            if (n[0].K == "call" && n[0].L.Exists(x => x.K == "id" && copies.Contains(x.S)) || n[0].K == "new" && n[0][0][0].K == "call" && n[0][0][0].L.Exists(x => x.K == "id" && copies.Contains(x.S))) break;
            // Without a type, it keeps what an argument had before the variable was lent in the same call.
            if (n.T == "") { E(n[0]); break; }
            if (Chain(n[0]) is { } c) { if (c.Path != null) Named("address", c); break; }
          }
          if (n.T == "bool" && v[0] == 't' && n[0].K != "id") { int at = Facts.Count; truths[v] = Test(n[0]); made[v] = Came(n[0], at); if (truths[v].Item1 != null) truths[v].Item1.Kept = true; break; }
          int start = Facts.Count;
          // At the top, variables whose first value stands further inside begin with zeros.
          Const("copy", E(n[0]), x => { if (IsZero(x)) x.May = "a variable begins with zeros"; x.Var = Number(v); x.First = first; x.Made = v[0] == 't'; });
          if (v[0] == 't') made[v] = Came(n[0], start);
          break;
        }
        case "set": Set(n); break;
        case "do": {
          E(n[0]);
          if (Bare(n[0]) is { K: "call" } c) {
            string p = c[0].Path ?? "";
            string what = t.ByName.ContainsKey(p) || t.Virtual.ContainsKey(p) || t.Invoke.ContainsKey(p) || t.HandNames.Contains(p) ? "call gone" : c[0].K == "." && c[0].S.EndsWith("_set") && c[1].Path != "vm" ? "store gone"
              : memory.Match(p) is { Success: true } m && m.Groups[1].Value == "put" ? c[1].K == "num" || c[1].K == "call" && c[1][0].Path == "vm.look" ? "static store gone" : "store gone"
              : element.Match(p) is { Success: true } q && q.Groups[1].Value == "set" || p.EndsWith(".setElem") ? "element store gone" : p.EndsWith(".put") || p.EndsWith(".at_set") ? "store gone" : null;
            if (what != null) Mark(what, n.From, n.To); did = what;
          }
          break;
        }
        case "if": {
          if (Mentions(n[0], "go")) { Block(n[1].L); if (n.L.Count > 2) Block(n[2].L); break; }
          // Behind a `finally`: the exception goes on.
          if (n[0].K == "bin" && n[0][0].K == "." && n[0][0].S == "v" && n[0][0][0].K == "id" && held.IsMatch(n[0][0][0].S)) {
            if (n[0].S != "!=" || n.L.Count != 2 || n[1].L.Count != 1 || n[1][0].K != "fail" || n[1][0][0].S != n[0][0][0].S) throw Odd("the end of a `finally`", n);
            goingOn.Remove(n[0][0][0].S); Mark("end of finally gone", n.From, n.To); break;
          }
          var (f1, neg) = Test(n[0]); tests.Add((l, i, f1, neg));
          ends[n] = (from, Facts.Count);
          Block(n[1].L); if (n.L.Count > 2) Block(n[2].L); break;
        }
        case "loop": if (n.S == "while" && !(n[0].K == "id" && n[0].S == "true")) throw Odd("a loop", n); Block(n.L[^1].L); break;
        case "match": {
          if (n[0].K == "id" && way.IsMatch(n[0].S)) { foreach (var a in n.L.Skip(1)) Block(a[0].L); break; }
          E(n[0]);
          line = n.Line;
          Add("switch", string.Join(" ", n.L.Skip(1).Where(a => a.S != "_").Select(a => a.S).OrderBy(s => s, StringComparer.Ordinal)));
          foreach (var a in n.L.Skip(1)) { if (a.S != "_") Mark("case", a.From, a.Mid, a.S); Block(a[0].L); }
          break;
        }
        case "try": Try(n); break;
        case "return": if (n.L.Count > 0) { var x = n[0]; if (x.K == "call" && x[0].Path == "leave") x = x[1]; if (x.K == "call" && x[0].Path == "unreachable_") break; Const("return", E(x)); } break;
        case "fail": Fail(n); break;
        case "break": case "continue": break;
        case "block": Block(n.L); break;
        default: throw Odd("a statement", n);
      }
      ends.TryAdd(n, (from, Facts.Count));
      // What stands behind never runs.
      if (Leaves(n)) break;
      if (did == "call gone" && before == did) Mark("two calls swapped", l[i - 1].From, n.To, f.Code[n.From..n.To] + f.Code[l[i - 1].To..n.From] + f.Code[l[i - 1].From..l[i - 1].To]);
      before = did; did = null;
    }
    if (open.Count > had) open.RemoveAt(had);
  }
  static bool IsZero(Fact x) => x.K is "zero" or "null" || x.K == "number" && (x.T.EndsWith(" false") || x.T.EndsWith(":0"));
  static bool Mentions(Node n, string v) => n.K == "id" && n.S == v || n.L.Exists(x => Mentions(x, v));
  /// Whether nothing behind this statement can run.
  static bool Leaves(Node n) => n.K is "return" or "fail" or "break" or "continue" || n.K == "if" && n.L.Count > 2 && End(n[1]) && End(n[2]) || n.K == "loop" && !Breaks(n.L[^1]) || n.K == "match" && n.L.Count > 1 && n.L[^1].S == "_" && n.L.Skip(1).All(a => End(a[0]));
  static bool End(Node block) => block.L.Count > 0 && Leaves(block.L[^1]);
  static bool Breaks(Node n) => n.K == "break" || n.L.Exists(x => x.K != "loop" && Breaks(x));
  void Fail(Node n) {
    var x = n[0];
    if (x.K == "call" && x[0].Path == "thrown") { E(x[1]); line = n.Line; Add("throw"); Mark("throw gone", n.From, n.To); }
    else if (x.K == "call" && x[0].Path == "notThere") Add("gap");
    else if (x.K == "id" && held.IsMatch(x.S)) { if (x.S == caught) Add("rethrow"); }
    else throw Odd("a fail", n);
  }
  /// What a call has written to copies of variables comes back also if it fails. Only that may stand there, and then the exception goes on.
  void Back(Node n) {
    var l = n[1].L;
    if (!Ends(new() { l[^1] }, n.S)) throw Odd("what happens if a call fails", n);
    foreach (var x in l.Take(l.Count - 1)) if (x.K != "set" || Chain(x[1]) is not { K: "id" } c || !lend.IsMatch(c.S)) throw Odd("what happens if a call fails", n);
    Hits.Add("added: what a call has written to copies of variables comes back also if it fails");
  }
  void Try(Node n) {
    Block(n[0].L);
    var l = n[1].L; int i = 0;
    // An exception in the condition of a handler ends there, and counts as a no.
    if (n.S == "_") {
      if (l.Count != 2 || !l.Exists(x => x.K == "set" && x[0].Path == "ok" && x[1].S == "false") || !l.Exists(x => x.K == "set" && x[0].Path == "th.sp")) throw Odd("a condition that fails", n);
      Hits.Add("added: an exception in the condition of a handler counts as a no"); return;
    }
    if (l.Count > 1 && Ends(new() { l[^1] }, n.S) && l[0].K == "set" && Chain(l[0][1]) is { K: "id" } c && lend.IsMatch(c.S)) { Back(n); return; }
    while (!(l[i].K is "let" or "set" && l[i].L[^1].K == "call" && l[i].L[^1][0].Path == "vm.hold")) { if (!(l[i].K == "set" && l[i][0].Path == "th.sp" || l[i].K == "do" && l[i][0].K == "call" && l[i][0][0].Path == "vm.root")) throw Odd("in front of a handler", l[i]); i++; }
    if (l[i].K == "set") return;      // a `finally`, which stands behind
    string x = l[i++].S, had = caught; caught = x;
    Handlers(l.Skip(i).ToList(), x);
    caught = had;
  }
  static bool Ends(List<Node> l, string x) => l.Count == 1 && l[0].K == "fail" && l[0][0].K == "id" && l[0][0].S == x;
  /// The class that a handler asks for.
  string Asks(Node c, string x) {
    if (c.K == "bin" && c.S == "&&") c = c[1];
    if (c.K != "call" || c[0].Path is not ("vm.isA" or "vm.is" or "vm.under") || c[1].K != "call" || c[1][0].Path != x + ".ref") return null;
    return Class(c[2]);
  }
  void Handlers(List<Node> l, string x) {
    bool filters = l.Exists(n => n.K == "let" && n.S == "which");
    if (filters) {
      foreach (var n in l) {
        line = n.Line;
        if (n.K == "let") continue;
        if (n.K != "if") throw Odd("a handler", n);
        if (Asks(n[0], x) is { } c) { Add("catch", c); continue; }
        if (n[0].K == "bin" && n[0].S == "&&" && n[0][1].S == "true") { Add("catch", "all"); continue; }
        bool first = n[0].K == "bin" && n[0].S == "==" && n[0][1].S == "0";
        if (first && Ends(n[1].L, x)) continue;
        if (first) { Add("filter"); Block(n[1].L.Where(y => !(y.K == "if" && y[0].K == "id" && y[0].S == "ok")).ToList()); } else Block(n[1].L);
      }
      return;
    }
    for (int i = 0; i < l.Count; i++) {
      var n = l[i]; line = n.Line;
      if (i == l.Count - 1 && Ends(new() { n }, x)) return;
      if (n.K == "block" && i == l.Count - 1) { Add("catch", "all"); Block(n.L); return; }
      if (n.K == "if" && Asks(n[0], x) is { } c) {
        Add("catch", c); Block(n[1].L);
        if (n.L.Count > 2) { Rest(n[2].L, x); return; }
        continue;
      }
      // What runs in any case, and then the exception goes on.
      if (i > 0 || !Ends(new() { l[^1] }, x)) throw Odd("a handler", n);
      Add("fault"); Block(l.Take(l.Count - 1).ToList()); return;
    }
  }
  /// More handlers for the same exception. A last one for all of them stands there without a condition.
  void Rest(List<Node> l, string x) {
    if (Ends(l, x)) return;
    if (l.Count == 1 && l[0].K == "if" && Asks(l[0][0], x) is { } c) { line = l[0].Line; Add("catch", c); Block(l[0][1].L); if (l[0].L.Count > 2) Rest(l[0][2].L, x); else throw Odd("a handler", l[0]); return; }
    Add("catch", "all"); Block(l);
  }
  void Set(Node n) {
    var a = n[0]; string p = a.Path;
    if (p == "th.sp") return;
    if (p != null && way.IsMatch(p)) { if (p == "ok") E(n[1]); return; }
    if (n[1].K == "call" && n[1][0].Path == "vm.hold") return;
    // What was lent goes back.
    if (Chain(n[1]) is { Path: { } q } && lend.IsMatch(q)) return;
    var v = E(n[1]);
    if (a.K == "idx") a = a[0];
    if (a.K == "id") { if (v.D is not ("_" or "class")) Mark("variable gone", n.From, n.To, p); Const("copy", v, x => x.Var = Number(p)); return; }
    var x = Named("store", a) ?? throw Odd("a store", n);
    Mark("store gone", n.From, n.To); Mark("field", a.Mid, a.Mid + a.S.Length, a.S);
    x.Value = v.D == "text" ? "text" : v.D;
    if (v.D == "text") Const("store", v);
  }
  static readonly Regex local = new(@"^v(\d+)$");
  /// Which local variable of the method this is, or -1 for one that the translator made.
  int Number(string s) => f.Params.Exists(p => p.Name == s) ? -1 : local.Match(s) is { Success: true } g ? int.Parse(g.Groups[1].Value) : -1;
  /// The chain of fields under conversions: `T { r: x.y.r }` is `x.y`.
  static Node Chain(Node n) {
    if (n.K == "new" && n.L.Count == 1 && n[0].S == "r") n = n[0][0];
    if (n.K == "." && n.S == "r" && n[0].Path != null) n = n[0];
    return n.Path != null ? n : null;
  }
  /// A field of a struct in a variable: `x.field`. Null if the last name is no field.
  Fact Named(string k, Node n) {
    var names = n.Path.Split('.');
    if (!types.TryGetValue(names[0], out var type) || names.Length < 2) return null;
    for (int i = 1; i < names.Length; i++) { if (!t.Structs.TryGetValue(type, out var s) || !s.TryGetValue(names[i], out type)) return null; }
    var x = Add(k); x.Field = "." + names[^1]; x.Base = 'v'; x.Letter = Letter(type);
    return x;
  }
  char Letter(string type) => type switch { "bool" => 'Z', "u16" => 'C', "i8" => 'B', "u8" => 'Y', "i16" => 'S', "i32" => 'I', "u32" => 'U', "i64" => 'J', "u64" => 'Q', "f32" => 'F', "f64" => 'D', "Loc" => 'A', _ => t.Structs.ContainsKey(type) || type.StartsWith("[") ? '.' : 'L' };

  void Const(string who, R v, Action<Fact> then = null) {
    if (v.D is "_" or "class") return;
    var x = v.D switch { "text" => Add("text", $"{who} {Facts_.Quote(v.S)}"), "null" => Add("null", who), "zero" => Add("zero", who), _ => Add("number", $"{who} {v.D}") };
    then?.Invoke(x);
  }
  string Class(Node n) {
    if (n.K == "id" && n.S.StartsWith("C_")) Mark("class", n.From, n.To, n.S);
    if (n.K == "id" && n.S.StartsWith("C_")) return t.Classes.TryGetValue(n.S, out int c) ? t.Class(c).Exact : throw Odd("no class", n);
    if (n.K == "call" && n[0].Path == "vm.look") return "?";
    throw Odd("a class", n);
  }
  /// The number in `vm.look(cx + 3)`.
  static string Look(Node n) => n[1].K == "bin" ? n[1][1].S : "0";

  static readonly Regex number = new(@"^(\d+(?:\.\d+)?)([a-z]\d+)?$");
  static string Num(string s, bool minus) {
    var m = number.Match(s); if (!m.Success) throw new Exception($"no number: {s}");
    string k = m.Groups[2].Value, d = m.Groups[1].Value;
    if (k is "f32") return "f32:" + BitConverter.SingleToUInt32Bits((minus ? -1 : 1) * float.Parse(d, CultureInfo.InvariantCulture));
    if (k is "f64") return "f64:" + BitConverter.DoubleToUInt64Bits((minus ? -1 : 1) * double.Parse(d, CultureInfo.InvariantCulture));
    if (k == "") k = "i32";
    int bits = int.Parse(k[1..]);
    ulong v = ulong.Parse(d); if (minus) v = 0 - v;
    return k + ":" + (bits == 64 ? v : v & (1UL << bits) - 1);
  }
  /// A constant in an operation: only its value.
  static string Small(R r) {
    if (r.D is "true") return "1"; if (r.D is "false") return "0"; if (r.D is "null") return "0";
    int c = r.D.IndexOf(':'); if (c < 0) return "_";
    string k = r.D[..c]; ulong v = ulong.Parse(r.D[(c + 1)..]);
    return k switch { "i8" => ((sbyte)v).ToString(), "i16" => ((short)v).ToString(), "i32" or "u32" => ((int)v).ToString(), "i64" or "u64" => ((long)v).ToString(), "f32" => "real " + BitConverter.DoubleToUInt64Bits(BitConverter.UInt32BitsToSingle((uint)v)), "f64" => "real " + v, _ => v.ToString() };
  }

  static readonly Regex memory = new(@"^vm\.(get|put)([A-Z])(at)?(odd)?(v)?$"), element = new(@"^vm\.(elem|set)([A-Z])$"), real = new(@"^f(32|64)_\w+$"), exact = new(@"^(add|sub|mul)x_([iu])\d+$"), divide = new(@"^(div|rem|fmod)_([iuf])\d+$"), fit = new(@"^fit_(\w+)_(\w+)$"), box = new(@"^box([A-Z])$"), unboxed = new(@"^vm\.getUnboxed([A-Z])$"), own = new(@"^\w+\.(get|put|at|atv|at_set|atv_set|elem|setElem|box|open)$");

  R E(Node n) {
    switch (n.K) {
      case "num": Mark("number", n.From, n.To, n.S); return new R { D = Num(n.S, false) };
      case "chr": Mark("number", n.From, n.To, n.S); return new R { D = "u16:" + n.S };
      case "id":
        if (n.S is "true" or "false") Mark("truth", n.From, n.To, n.S);
        if (n.S is "true" or "false") return new R { D = n.S };
        if (n.S == "I32_MIN") return new R { D = "i32:2147483648" }; if (n.S == "I64_MIN") return new R { D = "i64:9223372036854775808" }; if (n.S == "I16_MIN") return new R { D = "i16:32768" }; if (n.S == "I8_MIN") return new R { D = "i8:128" };
        if (n.S.StartsWith("S_") && t.Text(n.S) is { } s) { Mark("text", n.From, n.To, n.S); return new R { D = "text", S = s }; }
        if (n.S.StartsWith("C_")) return new R { D = "class" };
        return no;
      case "mut": { if (n[0].K == "." && n[0].Path != null && Named("address", n[0]) != null) return no; if (n[0].K == "idx") { Named("address", n[0][0]); return no; } return no; }
      case "back": Back(n); return E(n[0]);
      case "?": if (n[0].K == "call" && n[0][0].Path == "there") Mark("null check gone", n.From, n.To, f.Code[n[0][1].From..n[0][1].To]); return E(n[0]);
      case "new":
        if (n.S == "Loc") return Loc(n);
        if (n.L.Count == 1 && n[0].S == "r") return E(n[0][0]);
        throw Odd("a struct", n);
      case ".":
        if (n.S == "null") return new R { D = "null" }; if (n.S == "zero") return new R { D = "zero" };
        if (n.Path != null && n.Path.Split('.') is var ps && types.ContainsKey(ps[0]) && Named("load", n) != null) return no;
        if (n.S is "r" or "o" or "k" or "v") return E(n[0]);
        throw Odd("a field", n);
      case "idx": if (n[0].Path != null && Named("load", n[0]) != null) return no; throw Odd("an index", n);
      case "un":
        if (n.S == "-" && n[0].K == "num") Mark("number", n.From, n.To, "-" + n[0].S);
        if (n.S == "-" && n[0].K == "num") return new R { D = Num(n[0].S, true) };
        { int had = Facts.Count; E(n[0]); if (n.S != "!") Add("op", n.S + " _"); else if (Facts.Count > had && Facts[^1].Sign > 0) Facts[^1].Sign = 3 - Facts[^1].Sign; }
        return no;
      case "bin": {
        if (n.S == "-" && n[0].K == "call" && n[1].K == "call" && n[0][0].K == "." && n[1][0].K == "." && n[0][0].S == "b" && n[1][0].S == "b") { E(n[0]); E(n[1]); Add("op", "between"); return no; }
        int had = Facts.Count; var a = E(n[0]); var left = Came(n[0], had); var b = E(n[1]); string l = Small(a), r = Small(b);
        string o = n.S is "==" or "!=" or "<" or "<=" or ">" or ">=" ? Eval.Order(n.S) : n.S;
        Mark("operator", n.Mid, n.Mid + n.S.Length, n.S);
        var x = Add("op", $"{l} {o} {r}"); x.Left = left; x.Sign = n.S is "!=" or ">=" or "<=" ? 2 : n.S is "==" or "<" or ">" ? 1 : 0; return no;
      }
      case "block": {
        // A call of something that the program does not have.
        if (n.L.Count == 2 && n[0].K == "do" && n[0][0].K == "?" && n[0][0][0].K == "call" && n[0][0][0][0].Path == "absent") { Absent(n[0][0][0]); return no; }
        throw Odd("a block", n);
      }
      case "call": return Call(n);
      case "nothing": return no;
    }
    throw Odd("an expression", n);
  }
  void Absent(Node c) {
    string s = Regex.Replace(c[1].S[1..^1], @"\\(.)|\$\$", m => m.Value == "$$" ? "$" : m.Groups[1].Value);
    var m = Names.Method(null, s);
    Add("absent", m.Count > 0 ? t.HandFor(m[0].D) ?? m[0].Canon : s);
  }
  /// Where something lies: the numbers of a static field, a variable in the frame, or an object.
  void At(Fact x, Node a) {
    if (a.K == "num") { x.Base = 's'; x.Static = a.S; return; }
    if (a.K == "bin" && a[0].Path == "sf") { x.Base = 'f'; x.Static = null; x.T = a[1].S; return; }
    if (a.K == "bin" && a[0].Path == "th.own") { x.Base = 's'; x.Static = "own " + (a[1].K == "num" ? a[1].S : "look " + Look(a[1])); return; }
    if (a.K == "call" && a[0].Path == "vm.look") { x.Base = 's'; x.Static = "look " + Look(a); return; }
    E(a); x.Base = 'o';
  }
  R Loc(Node n) {
    int k = int.Parse(n[1][0].S); var o = n[0][0];
    if (o.K == "num" && t.Has(int.Parse(o.S))) { var d = Add("data"); d.Off = int.Parse(o.S); return no; }
    var x = Add("address"); x.Off = k; At(x, o); return no;
  }
  static Node Bare(Node n) => n.K == "?" ? Bare(n[0]) : n;
  static bool Plain(Node n) => n.K == "num" && n.S.All(char.IsDigit);
  /// An address in a pointer: `placeOf(p + 12)?`, where the number without a type is the place of a field.
  int Pointer(Node n) { if (n.K == "bin" && n.S == "+" && Plain(n[1])) { E(n[0]); return int.Parse(n[1].S); } E(n); return 0; }

  R Call(Node n) {
    string p = n[0].Path; var a = n.L.GetRange(1, n.L.Count - 1); int here = line;
    if (p == null || n[0].K == "." && p.Split('.')[0] is var first && (types.ContainsKey(first) || held.IsMatch(first))) return Member(n, n[0].S, n[0][0], a);
    Match m;
    if (t.ByName.TryGetValue(p, out var g)) {
      a = Arguments(a); string row = null;
      if (g.HasRow) { row = a[^1].K == "num" ? a[^1].S : a[^1].K == "call" ? "look " + Look(a[^1]) : "given"; a.RemoveAt(a.Count - 1); }
      if (g.Meths.Count == 0) throw Odd($"nobody knows what {g.Of} is", n);
      string who = g.Meths[0].Canon;
      Mark("call", n[0].From, n[0].To, p);
      bool made = g.Meths[0].D.Name == ".ctor" && g.Ret != "()";
      for (int i = 0; i + 1 < a.Count; i++) if (a[i].K == "id" && a[i + 1].K == "id" && a[i].S != a[i + 1].S && a[i].S.Length > 1 && !a[i].S.StartsWith("S_") && !a[i + 1].S.StartsWith("S_")) { Mark("two variables swapped", a[i].From, a[i + 1].To, a[i + 1].S + f.Code[a[i].To..a[i + 1].From] + a[i].S); break; }
      Given(who, a); line = here;
      var x = Add(made ? "new" : "call", who); x.Callee = g.Meths[0]; x.With = a.Select(Name).ToArray();
      x.Row = row;
      return no;
    }
    if (t.Invoke.TryGetValue(p, out var type)) { Mark("call", n[0].From, n[0].To, p); Given("invoke", Arguments(a)); Add("invoke", type); return no; }
    if (t.Virtual.TryGetValue(p, out var v)) {
      a = Arguments(a); string sel = null;
      if (v.Sel) { sel = a[^1].K == "num" ? a[^1].S : "look " + Look(a[^1]); a.RemoveAt(a.Count - 1); }
      Mark("call", n[0].From, n[0].To, p);
      string who = t.VirtualOf(p).Canon; Given(who, a); { var x = Add("virtual", who); x.Callee = t.VirtualOf(p); x.Row = sel; x.With = a.Select(Name).ToArray(); } return no;
    }
    if (t.HandNames.Contains(p)) {
      a = Arguments(a);
      // The system calls back: the number of the function stands for the method.
      for (int i = 0; i < a.Count; i++) if (a[i].K == "num" && a[i].S.EndsWith("u64") && t.Callbacks.TryGetValue(a[i].S[..^3], out var back)) { Add("callback", back); a[i] = new Node { K = "nothing" }; }
      Mark("call", n[0].From, n[0].To, p);
      Given(p, a); Add("call", p); return no;
    }
    if (p.StartsWith("Sys.") && t.SystemCall(p) is { } sys) { Given(sys, Arguments(a)); Add("call", sys); return no; }
    if ((m = memory.Match(p)).Success) {
      bool put = m.Groups[1].Value == "put", at = m.Groups[3].Success, odd = m.Groups[4].Success;
      if (at && a[0].K == "id" && copies.Contains(a[0].S)) return no;
      var val = put ? E(a[^1]) : no;
      if (!odd && Plain(a[1]) && !(a[0].K == "bin" && a[0][0].Path == "sf")) Mark("place", a[1].From, a[1].To, a[1].S);
      var x = Add(put ? "store" : "load"); x.Letter = m.Groups[2].Value[0]; x.Volatile = m.Groups[5].Success;
      if (odd) { x.Base = 'p'; x.Off = Pointer(a[0]); }
      else if (at) { x.Base = 'l'; if (Bare(a[0]) is { K: "call" } q && q[0].Path == "placeOf") { x.Base = 'p'; x.Off = Pointer(q[1]); } else { if (a[0].K == "new" && a[0].S == "Loc") { At(x, a[0][0][0]); x.Through = true; x.Off = int.Parse(a[0][1][0].S); return Done(x, put, val); } E(a[0]); x.Off = int.Parse(a[1].S); } }
      else { At(x, a[0]); x.Off = int.Parse(a[1].S); }
      return Done(x, put, val);
    }
    if ((m = element.Match(p)).Success) {
      bool put = m.Groups[1].Value == "set"; string l = m.Groups[2].Value; if (l == "R") l = "L";
      var val = put ? E(a[2]) : no; Const("index", E(a[1])); E(a[0]); Add(put ? "set element" : "element", l); if (put) Const("element", val); return no;
    }
    if (own.IsMatch(p) && t.Structs.ContainsKey(p[..p.LastIndexOf('.')])) return OfStruct(p, a);
    switch (p) {
      case "vm.elemAt": Const("index", E(a[1])); E(a[0]); Add("element address"); return no;
      case "vm.len": E(a[0]); Add("length"); return no;
      case "vm.first": E(a[0]); Add("first element"); return no;
      case "vm.classOf": E(a[0]); Add("class of"); return no;
      case "vm.castUnder" or "vm.castTo": E(a[0]); Add("cast", Class(a[1])); return no;
      case "vm.asUnder" or "vm.asTo": E(a[0]); Add("as", Class(a[1])); return no;
      case "vm.unbox": E(a[0]); Add("unbox", Class(a[1])); return no;
      case "vm.exactly": E(a[0]); Hits.Add("added: what an array was made for is checked before the address of an element is taken"); return no;
      case "vm.holds": E(a[0]); E(a[1]); Hits.Add("added: whether an array of several dimensions can hold an object"); return no;
      case "vm.multiAt": foreach (var i in a[1].L) Const("index", E(i)); E(a[0]); Add("element of several"); return no;
      case "vm.fill": { E(a[0]); var x = Add("fill", a[2].S); x.Off = int.Parse(a[1].S); return no; }
      case "vm.copyBytes" or "vm.fillBytes": foreach (var i in a) Const("bytes", E(i)); Add(p == "vm.copyBytes" ? "copy bytes" : "fill bytes"); return no;
      case "vm.root" or "vm.box" or "th.enter" or "th.poll" or "vm.rowOf": return no;
      case "absent": Absent(n); return no;
      case "room": Const("room", E(a[0])); Add("room"); return no;
      case "there" or "hasTarget": E(a[0]); return no;
      case "typeOf": Add("typeof", Class(a[0])); return no;
      case "newArr": Const("newarr", E(a[1])); Add("newarr", Class(a[0])); return no;
      case "newMulti": foreach (var i in a[1].L) Const("newarr", E(i)); Add("newarr", Class(a[0])); return no;
      case "alloc" or "allocFinal": Add("alloc", Class(a[0])); return no;
      case "newDelegate": {
        Const("delegate", E(a[1]) is var o && o.D == "i32:0" ? new R { D = "null" } : o);
        var x = Add("delegate", $"{Class(a[0])} {Delegate(int.Parse(a[2].S))}");
        if (a[3].S != "0") x.Row = a[3].K == "num" ? a[3].S : "look " + Look(a[3]); return no;
      }
      case "startAt": Add("start", a[0].K == "num" ? t.StartOf.TryGetValue(int.Parse(a[0].S), out int c) ? t.Class(c).Exact : "nothing" : "?"); return no;
      case "assemblyObject": Add("assembly", t.Module(int.Parse(a[0].S))); return no;
      case "band" or "bor": { var x = Small(E(a[0])); var y = Small(E(a[1])); Add("op", $"{x} {(p == "band" ? "&" : "|")} {y}").Left = unknown; return no; }
      case "b2i" or "locOf" or "placeOf": {
        if (p == "locOf" && a[0].K == "bin" && a[0].S == "+" && Plain(a[0][1])) { E(a[0][0]); var x = Add("address"); x.Base = 'p'; x.Off = int.Parse(a[0][1].S); return no; }
        var r = E(a[0]); return no;
      }
      case "std.f64.from_bits" or "std.f32.from_bits": { var r = E(a[0]); return a[0].K == "num" ? new R { D = (p == "std.f64.from_bits" ? "f64:" : "f32:") + r.D[4..] } : no; }
    }
    if (t.Starts.TryGetValue(p, out int place)) { Add("start", t.Class(t.StartOf[place]).Exact); return no; }
    if (real.IsMatch(p)) { E(a[0]); return no; }
    if (p.StartsWith("finite_")) { E(a[0]); Add("op", "finite"); return no; }
    if ((m = exact.Match(p)).Success) { string x = Small(E(a[0])), y = Small(E(a[1])); Add("op", $"{x} checked {(m.Groups[1].Value switch { "add" => "+", "sub" => "-", _ => "*" })}{(m.Groups[2].Value == "u" ? " unsigned" : "")} {y}"); return no; }
    if ((m = divide.Match(p)).Success) { string x = Small(E(a[0])), y = Small(E(a[1])); Add("op", $"{x} {(m.Groups[1].Value == "div" ? "/" : "%")}{(m.Groups[2].Value == "u" ? " unsigned" : "")} {y}"); return no; }
    if ((m = fit.Match(p)).Success) { E(a[0]); Add("op", $"fit {m.Groups[1]} {m.Groups[2]}"); return no; }
    if (box.IsMatch(p)) { var v1 = E(a[0]); Add("box", Class(a[1])); Const("box", v1); return no; }
    if (unboxed.IsMatch(p)) { E(a[0]); Add("unbox value", Class(a[1])); return no; }
    throw Odd("a call of " + p, n);
  }
  R Done(Fact x, bool put, R val) { if (put) { x.Value = val.D; if (val.D == "text") Const("store", val); } return no; }
  /// The functions that each struct has for the places where one lies.
  R OfStruct(string p, List<Node> a) {
    string what = p[(p.LastIndexOf('.') + 1)..]; Fact x;
    switch (what) {
      case "get":
        if (a[1].K == "." && a[1].S == "o" && Bare(a[1][0]) is { K: "call" } u && u[0].Path == "vm.unbox") { E(u[1]); Add("unbox value", Class(u[2])); return no; }
        x = Add("load"); x.Letter = '.'; At(x, a[1]); x.Off = int.Parse(a[2].S); return no;
      case "put": { var v = E(a[3]); x = Add("store"); x.Letter = '.'; At(x, a[1]); x.Off = int.Parse(a[2].S); x.Value = v.D; return no; }
      case "at" or "atv" or "at_set" or "atv_set": {
        if (a[1].K == "id" && copies.Contains(a[1].S)) return no;
        bool put = what.EndsWith("_set"); var v = put ? E(a[3]) : no;
        x = Add(put ? "store" : "load"); x.Letter = '.'; x.Volatile = what.StartsWith("atv"); x.Base = 'l'; x.Value = v.D;
        if (Bare(a[1]) is { K: "call" } q && q[0].Path == "placeOf") { x.Base = 'p'; x.Off = Pointer(q[1]); return no; }
        if (a[1].K == "new" && a[1].S == "Loc") { At(x, a[1][0][0]); x.Through = true; x.Off = int.Parse(a[1][1][0].S) + int.Parse(a[2].S); return no; }
        E(a[1]); x.Off = int.Parse(a[2].S); return no;
      }
      case "elem": Const("index", E(a[2])); E(a[1]); Add("element", "."); return no;
      case "setElem": { var v = E(a[3]); Const("index", E(a[2])); E(a[1]); Add("set element", "."); Const("element", v); return no; }
      case "box": { var v = E(a[0]); Add("box", Class(a[1])); Const("box", v); return no; }
      default: E(a[1]); Add("unbox value", Class(a[2])); return no;
    }
  }
  /// `x.field_(vm)`, `x.field_set(value, vm)`, and what numbers and addresses have.
  R Member(Node n, string what, Node self, List<Node> a) {
    if (Regex.IsMatch(what, @"^to_([iuf]\d+|bits)$")) { var r = E(self); return r.D.Contains(':') && what != "to_bits" ? new R { D = "move:" + r.D } : no; }
    switch (what) {
      case "ptr" or "b" or "ref": E(self); return no;
      case "by": {
        E(self);
        if (Plain(a[0])) { var x = Add("address"); x.Base = 'l'; x.Off = int.Parse(a[0].S); return no; }
        var r = E(a[0]); if (r.D.StartsWith("move:")) Add("number", "move " + Small(new R { D = r.D[5..] })); else Add("op", "move"); return no;
      }
    }
    if (a.Count == 1 && a[0].Path == "vm" && what.EndsWith("_")) { Mark("read", n[0].Mid, n[0].Mid + what.Length, what); E(self); var x = Add("load"); x.Field = what[..^1]; x.Base = 'o'; return no; }
    if (a.Count == 2 && a[1].Path == "vm" && what.EndsWith("_set")) { Mark("field", n[0].Mid, n[0].Mid + what.Length, what); var v = E(a[0]); E(self); var x = Add("store"); x.Field = what[..^4]; x.Base = 'o'; x.Value = v.D; if (v.D == "text") Const("store", v); return no; }
    throw Odd("a call of " + what, n);
  }
  /// Without what each function gets: the memory and the thread.
  static List<Node> Arguments(List<Node> a) { var v = new List<Node>(a); while (v.Count > 0 && (v[^1].Path == "vm" || v[^1].K == "mut" && v[^1][0].Path == "th")) v.RemoveAt(v.Count - 1); return v; }
  void Given(string who, List<Node> a) { for (int i = 0; i < a.Count; i++) Const($"{who}#{i}", E(a[i])); }
  /// The variable that an argument is, under what makes another type of it or looks whether it is null.
  string Name(Node n) {
    for (; ; ) {
      if (n.K is "?" or "mut") n = n[0];
      else if (n.K == "call" && n[0].Path is "there" or "hasTarget") n = n[1];
      else if (n.K == "new" && n.L.Count == 1 && n[0].S == "r") n = n[0][0];
      else if (n.K == "." && n.S == "r" && n[0].K is "id" or "call" or "?" or "new") n = n[0];
      else break;
    }
    if (n.K != "id") return null;
    // An argument can be called `v1`, too.
    var l = f.Params.Where(p => p.Name is not ("vm" or "th" or "cx")).Select(p => p.Name).ToList();
    int k = l.IndexOf(n.S); if (k < 0) k = l.IndexOf(n.S + "_");
    return k >= 0 ? "a" + k : local.IsMatch(n.S) ? n.S : null;
  }
  string Delegate(int id) {
    if (!t.Delegates.TryGetValue(id, out var n)) return "nothing " + id;
    string Find(Node x) {
      if (x.K == "call" && x[0].Path is { } p) {
        if (p == "absent") { string s = Regex.Replace(x[1].S[1..^1], @"\\(.)|\$\$", m => m.Value == "$$" ? "$" : m.Groups[1].Value); var l = Names.Method(null, s); return "absent " + (l.Count > 0 ? t.HandFor(l[0].D) ?? l[0].Canon : s); }
        if (t.ByName.TryGetValue(p, out var g)) return g.Meths.Count > 0 ? g.Meths[0].Canon : g.Of;
        if (t.Virtual.ContainsKey(p)) return "virtual " + t.VirtualOf(p).Canon;
        if (t.HandNames.Contains(p)) return p;
        if (p.StartsWith("Sys.")) return t.SystemCall(p);
      }
      foreach (var y in x.L) if (Find(y) is { } r) return r;
      return null;
    }
    return Find(n) ?? "nothing " + id;
  }
}
