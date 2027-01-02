// What cannot be seen in one function alone: which exact types shared code gets, which method runs for each class at a virtual call, and
// whether each method of the IL is somewhere.

using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Linq;
using System.Text.RegularExpressions;
using System.Threading.Tasks;

sealed class Check {
  readonly Tables t; readonly Compare c;
  public readonly List<string> Findings = new();
  public Check(Tables t, Compare c) { this.t = t; this.c = c; }
  void Find(string s) { lock (Findings) Findings.Add(s); }

  // ---- lists of exact types

  /// What a list is for: a method, if its own arguments are classes, or else the type that it belongs to.
  static string Exact(Meth m) => m.Args.Any(a => a.IsRef || a.Canon.Contains('$')) ? m.D.Id + " " + m.Exact : m.Owner.Exact;
  /// A list is a number. Each number has to stand for the same types everywhere, and no two for the same.
  public void Rows() {
    var votes = new ConcurrentDictionary<(string, string), int>(); var all = new ConcurrentBag<(Fun, string, HashSet<string>, string)>();
    int calls = 0;
    Parallel.ForEach(t.Functions, f => {
      var (il, blood, trouble, _, _) = c.Look(f); if (trouble != null) return;
      string where = Compare.Where(f);
      foreach (var g in blood.Where(x => x.Row != null && x.Row != "given").GroupBy(x => x.Text)) {
        var want = il.Where(x => x.Callee != null && x.Text == g.Key).Select(x => (x.K == "virtual" ? x.Callee.D.Id + " " + x.Callee.Exact : Exact(x.Callee)) + (x.Callee.Shared ? " in " + where : "")).ToHashSet();
        foreach (var r in g.Select(x => x.Row.StartsWith("look") ? x.Row + " in " + where : x.Row).Distinct()) {
          System.Threading.Interlocked.Increment(ref calls);
          all.Add((f, r, want, g.Key));
          if (want.Count == 1) votes.AddOrUpdate((r, want.First()), 1, (_, n) => n + 1);
        }
      }
    });
    // Types whose name two assemblies have: the program does not say which one it means.
    var twice = new Regex("@|(^|[<, ])(" + string.Join("|", World.ByName.Where(x => x.Value.Count > 1 && !x.Key.StartsWith("<")).Select(x => Regex.Escape(x.Key))) + ")($|[<>, +\\[])");
    var of = votes.GroupBy(v => v.Key.Item1).ToDictionary(g => g.Key, g => g.OrderByDescending(x => x.Value).First().Key.Item2);
    foreach (var (f, r, want, what) in all) if (of.TryGetValue(r, out var x) && !want.Contains(x)) Find($"{f.Name}: the list {r} is for {x}, but the call of {what} is for {string.Join(" or ", want)}");
    foreach (var g in of.GroupBy(x => x.Value)) if (g.Count() > 1 && !twice.IsMatch(g.Key)) Find($"{g.Key} has several lists: {string.Join(", ", g.Select(x => x.Key).Take(4))}");
    Console.WriteLine($"{calls} calls of shared code with {of.Count} lists of exact types, {all.Count(x => !of.ContainsKey(x.Item2))} of them not clear, {Findings.Count} wrong");
  }

  // ---- virtual calls

  /// For each virtual method and each class: whether the function in Blood calls what .NET would run.
  public void Calls() {
    var l = t.Dispatch; int had = Findings.Count;
    var bodies = new Dictionary<string, Node>(); var tables = new Dictionary<string, int[]>();
    for (int i = 0; i < l.Length; i++) {
      if (l[i].StartsWith("pub const DISPATCH_")) { int at = l[i].IndexOf(':'); string n = l[i][10..at]; var v = new List<int>(); for (i++; l[i] != "]"; i++) foreach (var p in l[i].Split(',', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries)) v.Add((int)uint.Parse(p)); tables[n] = v.ToArray(); continue; }
      int k = l[i].IndexOf("fn "); if (k < 0 || !l[i].EndsWith("{") || !l[i].StartsWith("@")) continue;
      int z = i; while (l[z] != "}") z++;
      bodies[l[i][(k + 3)..l[i].IndexOf('(', k)]] = Blood.Body(string.Join("\n", l[(i + 1)..z]), i + 1);
      i = z;
    }
    // Classes that there can be an object of, by what they count as.
    var by = new Dictionary<TDef, List<int>>();
    for (int i = 1; i < t.ClassCount; i++) if (t.Made[i] && t.Class(i) is { } y && !y.IsInterface) foreach (var d in y.Chain().Concat(y.Interfaces).Where(x => x.Def != null).Select(x => x.Def).Distinct()) { if (!by.TryGetValue(d, out var v)) by[d] = v = new(); v.Add(i); }
    // Virtual calls whose types are known where they stand. What shared code calls depends on who calls that, and is not looked at here.
    var exact = new ConcurrentDictionary<string, ConcurrentDictionary<string, Meth>>();
    Parallel.ForEach(t.Functions, f => { var (il, _, trouble, _, _) = c.Look(f); if (trouble == null) foreach (var x in il) if (x.Callee is { Shared: false } y && (x.K == "virtual" || x.K == "delegate" && x.T.Contains(" virtual "))) exact.GetOrAdd(y.Canon, _ => new())[y.Exact] = y; });
    long pairs = 0, asked = 0; int missing = 0, absent = 0;
    Parallel.ForEach(t.Virtual.Keys, name => {
      var m = t.VirtualOf(name); var arms = new Dictionary<int, string>(); var lists = new List<(int Class, string What)>();
      void Arms(Node n, Action<int, Node> put) { foreach (var a in n.L.Skip(1)) if (a.S != "_") foreach (var s in a.S.Split('|')) put(int.Parse(s), a[0]); }
      var b = bodies[name]; var match = b.L[^1];
      if (match.K == "do") match = match[0];
      string first = null, of = null; int from = 0; var code = new Dictionary<int, string>();
      foreach (var n in b.L) {
        if (n.K == "let" && n.S == "to") first = n[0].S;
        if (n.K == "let" && n.S == "i" && first != null && n[0].K == "if") { var x = n[0][0][0][1]; from = int.Parse(x.S); }
        if (n.K == "let" && n.S == "of") of = n[0].S;
      }
      if (match.K == "match") {
        if (match[0].K == "id" && match[0].S == "k") Arms(match, (i, x) => { if (i != 0) arms[i] = Target(x); });
        else {
          if (match[0].K == "id") Arms(match, (i, x) => code[i] = Target(x));
          else Arms(match, (i, x) => Arms(bodies[$"{name}_part{i}"].L[^1] is { K: "do" } q ? q[0] : bodies[$"{name}_part{i}"].L[^1], (j, y) => code[j] = Target(y)));
          if (of != null) { var v = tables[of]; for (int i = 0; i + 2 < v.Length; i += 3) lists.Add((v[i], code[v[i + 1]])); }
          else { var v = tables[first]; for (int i = 0; i < v.Length; i++) if (v[i] != 0) arms[from + i] = code[v[i]]; }
        }
      }
      foreach (var (k, w) in arms) lists.Add((k, w));
      HashSet<string> Want(Ty y) => y.Chain().Concat(y.Interfaces).Where(o => o.Def == m.Owner.Def && (o.Canon == m.Owner.Canon)).Select(o => y.Runs(new Meth(m.D, o, m.Args)) is { } r ? t.HandFor(r.D) ?? r.Canon : "nothing").ToHashSet();
      var seen = new HashSet<int>();
      foreach (var (k, w) in lists) {
        seen.Add(k); System.Threading.Interlocked.Increment(ref pairs);
        var y = t.Class(k);
        var want = Want(y);
        // An interface that only fits, as `IEnumerable<object>` for a list of texts.
        if (!want.Contains(w)) foreach (var o in y.Interfaces.Where(o => o.Def == m.Owner.Def)) if (y.Runs(new Meth(m.D, o, m.Args)) is { } r) want.Add(t.HandFor(r.D) ?? r.Canon);
        // An array also stands for a list of other numbers of the same size.
        if (y.K == Kind.Array && m.Owner.IsInterface && y.Fits(m.Owner) && y.Runs(new Meth(m.D, m.Owner, m.Args)) is { } a) want.Add(t.HandFor(a.D) ?? a.Canon);
        if (w.StartsWith("absent ")) { System.Threading.Interlocked.Increment(ref absent); w1(w[7..]); } else w1(w);
        void w1(string x) { if (Tables.Twice(y) && want.Count == 0) return; if (!want.Contains(x) && !want.Any(a => strip.Replace(a, "") == strip.Replace(x, ""))) Find($"{name} for {y} calls {x}, not {string.Join(" or ", want)}"); }
      }
      if (exact.TryGetValue(m.Canon, out var ex) && by.TryGetValue(m.Owner.Def, out var can)) foreach (var x in ex.Values) foreach (int k in can) {
        var y = t.Class(k); if (Tables.Twice(y) || !y.Fits(x.Owner)) continue;
        System.Threading.Interlocked.Increment(ref asked);
        if (seen.Contains(k) || y.Runs(x) is not { } r) continue;
        System.Threading.Interlocked.Increment(ref missing); Find($"{name} has nothing for {y}, where {r} would run");
      }
    });
    Console.WriteLine($"{t.Virtual.Count} virtual methods with {pairs} pairs of a class and what runs, {absent} of them not there; {asked} that calls with known types can need, {missing} of them missing; {Findings.Count - had} wrong");
  }
  static readonly Regex strip = new(@"@[\w.]+");
  string Target(Node n) => Find(n) ?? "nothing";
  string Find(Node x) {
    if (x.K == "call" && x[0].Path is { } p) {
      if (p == "absent") { string s = Regex.Replace(x[1].S[1..^1], @"\\(.)|\$\$", m => m.Value == "$$" ? "$" : m.Groups[1].Value); var l = Names.Method(null, s); return "absent " + (l.Count > 0 ? t.HandFor(l[0].D) ?? l[0].Canon : s); }
      if (t.ByName.TryGetValue(p, out var g)) return g.Meths[0].Canon;
      if (t.HandNames.Contains(p)) return p;
      if (p.StartsWith("Sys.")) return t.SystemCall(p);
    }
    foreach (var y in x.L) if (Find(y) is { } r) return r;
    return null;
  }

  // ---- all methods

  /// Each method of the assemblies: translated, written by hand, or not there. What is not there must not be called by what is.
  public void Account(Result[] all) {
    var translated = t.Functions.Select(f => f.Meths[0].D).ToHashSet(); var hand = new HashSet<MDef>();
    int abstracts = 0, total = 0;
    var unused = new List<MDef>();
    foreach (var m in World.Mods.Values.SelectMany(m => m.Methods.Skip(1))) {
      total++;
      if (translated.Contains(m)) continue;
      if (t.HandFor(m) != null) { hand.Add(m); continue; }
      if (m.IsAbstract || !m.HasCode && m.Import == null) { abstracts++; continue; }
      unused.Add(m);
    }
    var of = unused.ToHashSet(); var called = new ConcurrentDictionary<MDef, string>(); var gone = new ConcurrentDictionary<MDef, int>();
    Parallel.ForEach(all, r => {
      var (il, blood, trouble, _, _) = c.Look(r.F); if (trouble != null) return;
      var said = blood.Where(x => x.K == "absent" || x.T.Contains(" absent ")).Select(x => x.K == "absent" ? x.T : x.T[(x.T.IndexOf(" absent ") + 8)..]).ToHashSet();
      foreach (var x in il) if (x.Callee != null && x.K is "call" or "new" or "delegate" && !t.HandNames.Contains(x.T) && !x.T.Contains(" virtual ") && of.Contains(x.Callee.D)) { if (said.Contains(x.Callee.Canon)) gone[x.Callee.D] = 1; else called[x.Callee.D] = r.F.Name; }
    });
    foreach (var (d, by) in called) Find($"{by} calls {d.Key}, which is not there, and the program does not say so");
    // Why they are not there: somebody wrote down that it is so, or they are a part of .NET's own runtime.
    var meant = gone.Keys.Where(d => t.Gaps.Exists(g => d.Key.StartsWith(g))).ToList(); var system = gone.Keys.Where(d => !d.HasCode).Except(meant).ToList();
    foreach (var d in gone.Keys.Except(meant).Except(system)) Find($"{d.Key} is called and not there, and no list says that it is left out");
    Console.WriteLine($"{total} methods in {World.Mods.Count} assemblies: {translated.Count} translated ({t.Functions.Count} functions), {hand.Count} written by hand, {abstracts} without code, {unused.Count} not reached. Of these, {gone.Count} are called somewhere, and the program ends there with a message: {meant.Count} are left out on purpose, {system.Count} are functions of .NET's own runtime or of ICU");
    var keys = World.Mods.Values.SelectMany(m => m.Methods.Skip(1)).Select(m => m.Key).ToHashSet();
    var others = t.Hand.Keys.Where(k => !k.Contains('!') && !keys.Contains(k) && !k.Contains("MethodTable.")).ToList();
    Console.WriteLine($"{t.Hand.Count} methods and functions of the system have something written by hand, {others.Count} of them only on other systems: {string.Join(", ", others)}");
  }
}
