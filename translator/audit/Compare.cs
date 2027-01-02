// Holds what the IL of a method does against what the function in Blood does.

using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Linq;

/// What is left of one function: there in the IL and not in Blood, and the other way round.
sealed class Result { public Fun F; public List<Fact> Lost = new(), More = new(); public string Trouble; public int Compared; }

sealed class Compare {
  readonly Tables t;
  public Compare(Tables t) { this.t = t; }

  public readonly List<(string F, string What)> Gone = new();
  public readonly List<(string F, Fact, Fact)> Unplaced = new();
  /// Every function is looked at several times, until the static fields are known.
  readonly ConcurrentDictionary<Fun, (List<Fact>, List<Fact>, string, Eval, Walk)> kept = new();
  public void Keep(Fun f) { var x = kept[f] = Read(f); if (x.Item4 != null) foreach (var h in x.Item4.hits) Rules.Hit(h); if (x.Item5 != null) foreach (var h in x.Item5.Hits) Rules.Hit(h); }
  public (List<Fact> Il, List<Fact> Blood, string Trouble, Eval E, Walk W) Look(Fun f) => kept.TryGetValue(f, out var x) ? x : Read(f);
  (List<Fact> Il, List<Fact> Blood, string Trouble, Eval E, Walk W) Read(Fun f) {
    var m = f.Meths[0];
    Walk w;
    try { w = new Walk(t, f); } catch (Exception e) { return (null, null, "Blood: " + e.Message, null, null); }
    if (f.Name[(f.Name.LastIndexOf('.') + 1)..].StartsWith("new") && m.D.Name == ".ctor" && f.Ret != "()") return (Made(m), w.Facts, null, null, w);
    var ps = f.Params.Where(p => p.Name is not ("vm" or "th" or "cx")).ToList(); var ts = m.Takes;
    if (ps.Count != ts.Length) return (null, null, $"{ps.Count} arguments, not {ts.Length}", null, w);
    var lent = ts.Select((x, i) => x.K == Kind.ByRef && ps[i].Type != "Loc").ToArray();
    Eval e1;
    try { e1 = new Eval(m, t, lent); } catch (Exception e) { return (null, null, "IL: " + e.Message + e.StackTrace.Split('\n').Take(3).Aggregate("", (a, b) => a + " " + b.Trim()), null, w); }
    Found(e1.Facts);
    return (e1.Facts, w.Facts, e1.Stuck, e1, w);
  }
  /// A function that makes an object and calls its constructor.
  List<Fact> Made(Meth m) {
    var l = new List<Fact> { new() { K = "alloc", T = Eval.Class(m.Owner) } };
    string n = m.Owner.Def.Full;
    if (m.Owner.Def.Starter != null && !m.Owner.Def.BeforeFieldInit) l.Add(new() { K = "start", T = Eval.Class(m.Owner) });
    if (!(m.Owner.Def.Mod.IsCore && n is "System.Object")) l.Add(new() { K = "call", T = t.HandFor(m.D) ?? m.Canon, Callee = m });
    return l;
  }

  static readonly System.Text.RegularExpressions.Regex twice = new(@"@[\w.]+");
  /// A field by its name: of an object, or of a struct in a variable.
  static bool Same(Fact il, Fact blood) => blood.Field.StartsWith(".") ? il.Base == 'v' && blood.Field.TrimEnd('_') == il.T.TrimEnd('_') : il.Base == 'o' && il.Deep == 1 && il.Field == blood.Field;
  /// A variable lies in the frame, and nothing else does; but something can look at it through its address, as another type.
  static bool Lies(Fact il, Fact blood) => blood.Base == 'f' ? il.Base == 'v' || blood.Through && il.Base == 'l' : il.Base != 'v';
  static List<(Fact, Fact)> Pair(List<Fact> a, List<Fact> b, Func<Fact, Fact, bool> same) {
    var r = new List<(Fact, Fact)>();
    for (int i = 0; i < a.Count; i++) { int k = b.FindIndex(x => same(a[i], x)); if (k < 0) continue; r.Add((a[i], b[k])); a.RemoveAt(i--); b.RemoveAt(k); }
    return r;
  }

  // ---- fields of structs that no function in Blood names: their places

  public readonly Dictionary<string, int> FieldAt = new();
  /// Where a field can lie so that each of its loads and stores in a function is there. If that is one place only, it counts.
  public int Fields(IEnumerable<Fun> all) {
    var votes = new ConcurrentDictionary<(string, int), int>();
    System.Threading.Tasks.Parallel.ForEach(all, f => {
      var (il, blood, trouble, _, _) = Look(f); if (trouble != null) return;
      var open = il.Where(x => x.Open is { Length: 1 } && x.Off < 0 && x.May == null && x.Static == null).GroupBy(x => x.Open[0]).ToList(); if (open.Count == 0) return;
      static string Kind(Fact x) => x.K == "address" ? "address" : $"{x.K} {x.Letter} {x.Volatile} {(x.K == "store" ? x.Value : "")} {(x.Base == 'f' || x.Base == 'v' ? 'v' : 'l')}";
      var there = new Dictionary<(string, int), int>();
      foreach (var x in blood.Where(x => x.K is "load" or "store" or "address" && x.Field == null && x.Static == null)) there[(Kind(x), x.Off)] = there.GetValueOrDefault((Kind(x), x.Off)) + 1;
      foreach (var x in il.Where(x => x.K is "load" or "store" or "address" && x.Static == null && x.Off >= 0)) if (there.ContainsKey((Kind(x), x.Off))) there[(Kind(x), x.Off)]--;
      foreach (var g in open) {
        List<int> can = null;
        foreach (var h in g.GroupBy(x => (Kind(x), x.Known))) { var l = there.Where(x => x.Key.Item1 == h.Key.Item1 && x.Value >= h.Count() && x.Key.Item2 >= h.Key.Known).Select(x => x.Key.Item2 - h.Key.Known); can = can == null ? l.ToList() : can.Intersect(l).ToList(); }
        if (can.Count == 1) votes.AddOrUpdate((g.Key, can[0]), 1, (_, n) => n + 1);
      }
    });
    int had = FieldAt.Count;
    foreach (var g in votes.GroupBy(v => v.Key.Item1)) FieldAt[g.Key] = g.OrderByDescending(x => x.Value).ThenBy(x => x.Key.Item2).First().Key.Item2;
    foreach (var (il, _, _, _, _) in kept.Values) if (il != null) Found(il);
    return FieldAt.Count - had;
  }
  void Found(List<Fact> l) { foreach (var x in l) if (x.Open != null && x.Off < 0 && x.Open.All(FieldAt.ContainsKey)) x.Off = x.Known + x.Open.Sum(o => FieldAt[o]); }

  // ---- static fields: in Blood they are numbers, a place for each class and the bytes behind it

  /// How many bytes behind the place of its class a static field lies: the ones that the program uses, in the order of the file, each at a multiple of its size. Of a generic class all of them.
  readonly Dictionary<Ty, Dictionary<FDef, int>> bytes = new();
  /// Where a class has its static fields, and the other way round. In shared code: which entry of the list that the function gets.
  public readonly Dictionary<string, string> BaseOf = new(), ClassAt = new();
  public void Places() {
    var used = new Dictionary<Ty, HashSet<FDef>>();
    foreach (var (il, _, _, _, _) in kept.Values) foreach (var x in il ?? new()) if (x.StaticField != null) { if (!used.TryGetValue(x.StaticOwner, out var h)) used[x.StaticOwner] = h = new(); h.Add(x.StaticField); }
    foreach (var (o, h) in used) {
      var l = o.Args.Length > 0 ? o.Def.Fields.Where(f => f.IsStatic && (f.Flags & System.Reflection.FieldAttributes.Literal) == 0 && f.Rva == 0).ToList() : h.OrderBy(f => f.Row).ToList();
      int k = 8, own = 0; var d = bytes[o] = new();
      foreach (var f in l) {
        var ft = f.Type.With(o.Args, null); int n = t.Size(ft), align = t.Align(ft);
        if (f.PerThread) { own = (own + align - 1) / align * align; d[f] = own; own += n; } else { k = (k + align - 1) / align * align; d[f] = k; k += n; }
      }
    }
    // Where a class with an initializer has them stands in the list of the initializers.
    foreach (var (place, c) in t.StartOf) if (t.Class(c) is { } y) { BaseOf[y.Exact] = place.ToString(); ClassAt[place.ToString()] = y.Exact; }
  }
  /// In shared code, the numbers only mean something in the functions that get the same list of types.
  public static string Where(Fun f) { var m = f.Meths[0]; return m.Args.Any(a => a.Shared) ? m.Canon : m.Owner.Canon; }
  static string Place(string s, string where) => s.Contains("look") ? s + " in " + where : s;
  static string Class(Fact x, string where) => (x.StaticField.PerThread ? "own " : "") + x.StaticOwner.Exact + (x.StaticOwner.Shared ? " in " + where : "");
  int Byte(Fact x) => x.Off < 0 ? -1 : bytes[x.StaticOwner][x.StaticField] + x.Off;
  bool Could(Fact p, Fact q) => p.K == q.K && p.Volatile == q.Volatile && (p.K == "address" || p.Letter == q.Letter) && (p.K != "store" || p.Value == q.Value) && (Byte(p) is var n && (n < 0 || n == q.Off));
  public void Statics(Fun f, List<Fact> il, List<Fact> blood, ConcurrentDictionary<(string, string), int> votes, bool inOrder) {
    string where = Where(f);
    var a = il.Where(x => x.Static != null && !x.Vague && !BaseOf.ContainsKey(Class(x, where))).GroupBy(x => Class(x, where)).ToList();
    if (a.Count == 0) return;
    var b = blood.Where(x => x.Static != null && !ClassAt.ContainsKey(Place(x.Static, where))).GroupBy(x => Place(x.Static, where)).ToList();
    for (int i = 0; i < a.Count; i++) {
      var g = a[i].Where(x => x.May == null).ToList(); if (g.Count == 0) continue;
      var can = b.Where(h => g.All(p => h.Any(q => Could(p, q)))).ToList();
      if (can.Count == 1) votes.AddOrUpdate((a[i].Key, can[0].Key), 1, (_, n) => n + 1);
      // Where several could be it, the one at the same position. If that is wrong, this or another function will differ.
      else if (inOrder && a.Count == b.Count && can.Contains(b[i])) votes.AddOrUpdate((a[i].Key, b[i].Key), 1, (_, n) => n + 1);
    }
  }
  public void Learn(ConcurrentDictionary<(string Class, string Place), int> votes) {
    foreach (var (k, _) in votes.OrderByDescending(v => v.Value).ThenBy(v => v.Key.Class, StringComparer.Ordinal).ThenBy(v => v.Key.Place, StringComparer.Ordinal))
      if (!BaseOf.ContainsKey(k.Class) && !ClassAt.ContainsKey(k.Place)) { BaseOf[k.Class] = k.Place; ClassAt[k.Place] = k.Class; }
  }

  public Result Hold(Fun f) {
    var r = new Result { F = f };
    var (il, blood, trouble, e, w) = Look(f);
    if (trouble != null) { r.Trouble = trouble; return r; }
    string where = Where(f);
    r.Compared = il.Count;
    var a = new List<Fact>(il); var b = new List<Fact>(blood);

    var lost0 = new List<Fact>();
    // ---- loads, stores and addresses
    int through = 0;
    foreach (string k in new[] { "store", "load", "address" }) {
      bool Access(Fact x) => x.K == k;
      var x = a.Where(Access).OrderBy(y => y.May != null).ToList(); var y = b.Where(Access).ToList(); a.RemoveAll(Access); b.RemoveAll(Access);
      bool Value(Fact p, Fact q) => k != "store" || p.Value == q.Value;
      Pair(x, y, (p, q) => p.Static != null && q.Static != null && !p.Vague && Could(p, q) && BaseOf.TryGetValue(Class(p, where), out var at) && Place(q.Static, where) == at);
      foreach (var _ in Pair(x, y, (p, q) => p.Vague && q.Static != null && p.Volatile == q.Volatile && Value(p, q) && (k == "address" || p.Letter == q.Letter))) Rules.Hit("a static field of a class whose name two assemblies have: only the kind of its value is compared");
      Pair(x, y, (p, q) => p.Static == null && q.Static == null && p.Field != null && q.Field != null && Same(p, q) && Value(p, q) && (p.Volatile == q.Volatile || p.Base == 'v'));
      // An argument that is lent, and that the other method only reads, looks like one that is read here.
      if (k == "address") foreach (var (_, q) in Pair(x, b.Where(q => q.K == "load" && q.Field != null).ToList(), Same)) { b.Remove(q); Rules.Hit("a part of a struct that is lent, and that the other method only reads, is read here"); }
      foreach (var (_, q) in Pair(x, y, (p, q) => p.Static == null && q.Static == null && q.Field == null && Lies(p, q) && p.Off >= 0 && p.Off == q.Off && (k == "address" || p.Letter == q.Letter) && Value(p, q) && p.Volatile == q.Volatile)) if (q.Through) through++;
      // The place of a field that nothing in Blood names is not known.
      foreach (var (p0, q0) in Pair(x, y, (p, q) => p.Static == null && q.Static == null && q.Field == null && Lies(p, q) && p.Off < 0 && (k == "address" || p.Letter == q.Letter) && Value(p, q) && p.Volatile == q.Volatile)) { Rules.Hit("a field whose place nothing in the program says: only the kind of its value is compared"); lock (Unplaced) Unplaced.Add((f.Name, p0, q0)); }
      a.AddRange(x); b.AddRange(y);
    }
    // The address of a field, and what lies there as another type of the same size: one step in Blood.
    foreach (var q in b.Where(q => q.K is "load" or "store" && q.Field == null && q.Static == null && q.Off > 0).ToList()) {
      var p = a.Find(p => p.K == "address" && p.Off == q.Off); var l = a.Find(p => p.K == q.K && p.Off == 0 && p.Field == null && p.Letter == q.Letter && p.Value == q.Value);
      if (p != null && l != null) { a.Remove(p); a.Remove(l); b.Remove(q); Rules.Hit("the address of a field, and what lies there as another type: one step in Blood"); }
    }
    for (; through > 0 && a.Find(p => p.K == "address" && p.Base == 'v' && p.Off == 0) is { } p0; through--) { a.Remove(p0); Rules.Hit("a variable that is looked at as another type needs no address when it lies in the frame"); }
    // A variable in the frame is written like a field.
    for (int i = 0; i < b.Count; i++) {
      var x = b[i];
      if (x.K == "address" && x.Base is 'l' or 'p' && x.Off == 0) { b.RemoveAt(i--); Rules.Hit("added: a pointer, or what it leads to, is turned into an address"); continue; }
      if (x.Base != 'f' || x.Off != 0) continue;
      Rules.Hit("added: a variable that something has the address of lies in the frame, and is read and written there");
      if (x.K != "store" || x.Value == "_") { b.RemoveAt(i--); continue; }
      if (x.Value == "text") { int k = b.FindIndex(y => y.K == "text" && y.At == x.At && y.T.StartsWith("store ")); b[k] = new Fact { At = x.At, K = "text", T = "copy " + b[k].T[6..] }; b.RemoveAt(i--); continue; }
      b[i] = new Fact { At = x.At, K = x.Value switch { "zero" => "zero", "null" => "null", _ => "number" }, T = x.Value is "zero" or "null" ? "copy" : "copy " + x.Value };
    }

    // ---- all others, by what they are
    // An initializer has to have run once in front of what needs it, so only which ones matters, and not how often.
    {
      var x = a.Where(y => y.K == "start").GroupBy(y => y.T).ToDictionary(g => g.Key, g => g.First()); var y = b.Where(y => y.K == "start").GroupBy(y => y.T).ToDictionary(g => g.Key, g => g.First());
      a.RemoveAll(z => z.K == "start"); b.RemoveAll(z => z.K == "start");
      Rules.Hit("whether the initializer of a class has run is asked where its static fields are used, often in another order", x.Count);
      foreach (var (k, z) in x) if (!y.Remove(k)) { z.May = null; a.Add(z); }
      b.AddRange(y.Values);
    }
    // Where two assemblies have a type with one name, the comments do not say which one it is.
    foreach (var x in a.Concat(b)) if (x.T.Contains('@')) x.T = twice.Replace(x.T, "");
    foreach (var x in b.Where(x => x.K == "absent").ToList()) {
      int k = a.FindIndex(y => y.K is "call" or "virtual" or "new" && y.T == x.T);
      if (k < 0) continue;
      a.RemoveAt(k); b.Remove(x); a.RemoveAll(y => y.T.StartsWith(x.T + "#")); Rules.Hit("a call of a method that is not there: the program ends here with a message"); lock (Gone) Gone.Add((f.Name, x.T));
    }
    // First values, by what they are: in Blood a place says where they lie.
    foreach (string k in new[] { "data", "fill" }) {
      var x = a.Where(y => y.K == k).ToList(); var y = b.Where(y => y.K == k).ToList(); a.RemoveAll(y => y.K == k); b.RemoveAll(y => y.K == k);
      Pair(x, y, (p, q) => t.DataOf(p.T) is var d && (k == "data" || q.T == d.Length.ToString()) && t.Words(q.Off, d.Length).AsSpan().SequenceEqual(d));
      a.AddRange(x); b.AddRange(y);
    }
    foreach (var x in b) {
      // A delegate for something that the program does not have: it ends with a message when it is called.
      if (x.K == "delegate" && x.T.IndexOf(" absent ") is var i and > 0 && a.Exists(y => y.K == "delegate" && y.T == x.T.Remove(i, 7))) { x.T = x.T.Remove(i, 7); Rules.Hit("a delegate for a method that is not there: a call of it ends the program with a message"); }
      // The tables have no name for the type of a pointer.
      if (x.K == "typeof" && x.T.StartsWith("?class ") && a.Find(y => y.K == "typeof" && y.T.EndsWith("*")) is { } z) { x.T = z.T; Rules.Hit("the type of a pointer, for which the program has no name"); }
    }
    // Constants for local variables, by which variable it is. One that begins with zeros needs no zero for the first time, but it does in a loop.
    {
      bool Copy(Fact x) => x.Var >= 0 && (x.T == "copy" || x.T.StartsWith("copy "));
      var x = a.Where(x => Copy(x) && x.May == null).OrderByDescending(x => x.Again).ToList(); var y = b.Where(Copy).OrderBy(x => x.May != null).ToList();
      foreach (var (p, q) in Pair(x, y, (p, q) => p.Var == q.Var && p.Text == q.Text && !(q.First && p.Again))) { a.Remove(p); b.Remove(q); }
      foreach (var p in x) if (b.Find(q => q.Text == p.Text && q.Var < 0) is null) { lost0.Add(p); a.Remove(p); }
      // A variable for a value on .NET's stack gets one on each way, so the zeros that it begins with are none of them. The same for the zeros of other variables.
      b.RemoveAll(q => { bool r = q.May != null && (q.Made ? q.First && q.K != "zero" : q.Var >= 0); if (r) Rules.Hit("added: " + q.May); return r; });
      // What is left are values on .NET's stack, which only knows 32 and 64 bits and not whether they have a sign.
      foreach (var z in a.Concat(b)) if (z.K == "number" && z.T.StartsWith("copy u")) z.T = "copy i" + z.T[6..];
    }
    var had = new Dictionary<string, int>();
    foreach (var x in b) had[x.Text] = had.GetValueOrDefault(x.Text) + 1;
    var lost = new List<Fact>(lost0); int again = 0;
    foreach (var x in a.OrderBy(x => x.May != null)) if (had.GetValueOrDefault(x.Text) > 0) had[x.Text]--; else if (x.May == null) lost.Add(x); else Rules.Hit("not there: " + x.May);
    var returned = il.Where(x => x.Ways > 1).GroupBy(x => x.Text).ToDictionary(g => g.Key, g => g.Sum(x => x.Ways - 1));
    foreach (var x in b.OrderBy(x => x.May == null)) if (had[x.Text] > 0) { had[x.Text]--; if (x.May != null) { Rules.Hit("added: " + x.May); continue; } if (returned.GetValueOrDefault(x.Text) > 0) { returned[x.Text]--; again++; continue; } r.More.Add(x); }
    r.Lost = lost;
    if (again > 0) Rules.Hit("a block that only returns a constant stands at each jump to it", again);
    if (e != null) Explain(r, e, il, blood);
    if (e != null) { Ways(r, e, w); Values(r, il, blood); Calls(r, il, blood); }
    return r;
  }

  /// How many conditions there are, and for how many a change into their opposite would be seen.
  public int Conditions, Seen;
  /// For each condition in Blood, one in the IL that compares the same and goes the same ways. That is looked at with what comes first on each way.
  void Ways(Result r, Eval e, Walk w) {
    var il = e.Tests().ToLookup(x => Of(x.Test));
    foreach (var (f, neg, yes, no, line) in w.Tests()) {
      System.Threading.Interlocked.Increment(ref Conditions);
      if (yes == null && no == null || f?.K == "unknown") continue;
      // The same comparison can be there several times. Then, if possible, the ones whose first value comes from the same place.
      var all = il[Of(f)].ToList(); var near = all.Where(x => f?.K == "op" ? From(x.Test.Left, f.Left) : From(x.Test, f)).ToList(); if (near.Count == 0 || f?.Left?.K == "unknown") near = all;
      // In the IL, a value that is used twice often goes into a variable first, and then nothing says where it came from.
      var far = near.Concat(all.Where(x => x.Test == null || x.Test.K == "op" && x.Test.Left == null)).Concat(il["variable"]).ToList();
      bool Could(List<(Fact Test, bool Neg, HashSet<string> Yes, HashSet<string> No)> l, bool other) =>
        l.Any(x => { var (a, b) = x.Neg == (neg ^ other) ? (x.Yes, x.No) : (x.No, x.Yes); return (yes == null || a == null || a.Contains(yes)) && (no == null || b == null || b.Contains(no)); });
      if (Could(near, false) && !Could(far, true)) System.Threading.Interlocked.Increment(ref Seen);
      if (!Could(far, false) && Could(near, true)) r.More.Add(new Fact { K = "the other way round", T = Of(f), At = line });
    }
  }
  /// Comparisons whose result is a value: how many stand as they are, and how many are the opposite.
  void Values(Result r, List<Fact> il, List<Fact> blood) {
    var a = il.Where(x => x.Sign > 0 && x.May == null).ToLookup(x => x.Text);
    foreach (var g in blood.Where(x => x.Sign > 0).GroupBy(x => x.Text)) {
      var l = a[g.Key].ToList();
      System.Threading.Interlocked.Add(ref Conditions, g.Count());
      if (l.Count != g.Count()) continue;
      System.Threading.Interlocked.Add(ref Seen, g.Count());
      if (l.Count(x => x.Sign == 1) != g.Count(x => x.Sign == 1)) r.More.Add(new Fact { K = "the other way round", T = g.Key, At = g.First().At });
    }
  }
  /// How many arguments of calls are variables on both sides, and how many pairs of calls stand one behind the other.
  public int Passed, Ordered;
  void Calls(Result r, List<Fact> il, List<Fact> blood) {
    static bool Call(Fact x) => x.K is "call" or "virtual" or "new" or "invoke";
    var a = il.Where(x => Call(x) && x.May == null).ToLookup(x => x.Text); var b = blood.Where(Call).ToLookup(x => x.Text);
    // Which variables a call gets: for each call in Blood, one in the IL that gets the same, as far as both sides say it.
    foreach (var g in b) foreach (var q in g) {
      if (q.With == null) continue;
      bool any = false, fits = false; int n = 0;
      foreach (var p in a[g.Key]) { if (p.With == null || p.With.Length != q.With.Length) { fits = true; continue; } any = true; int k = 0; bool ok = true; for (int i = 0; i < q.With.Length; i++) if (p.With[i] != null && q.With[i] != null) { k++; if (p.With[i] != q.With[i]) ok = false; } if (ok) { fits = true; n = Math.Max(n, k); } }
      System.Threading.Interlocked.Add(ref Passed, n);
      if (any && !fits) r.More.Add(new Fact { K = "other variables", T = $"{q.Text} ({string.Join(", ", q.With.Select(x => x ?? "?"))}), not {string.Join(" or ", a[g.Key].Select(p => "(" + string.Join(", ", p.With.Select(x => x ?? "?")) + ")").Distinct().Take(4))}", At = q.At });
    }
    // The order of two calls in one block.
    var at = new Dictionary<Fact, int>(); for (int i = 0; i < blood.Count; i++) at[blood[i]] = i;
    foreach (var g in il.Where(x => Call(x) && x.May == null && x.Block >= 0).GroupBy(x => x.Block)) {
      Fact last = null;
      foreach (var x in g) {
        if (a[x.Text].Count() != 1 || b[x.Text].Count() != 1) continue;
        var y = b[x.Text].First();
        if (last != null) { System.Threading.Interlocked.Increment(ref Ordered); if (at[y] < at[last]) r.More.Add(new Fact { K = "another order", T = $"{y.Text} before {last.Text}", At = y.At }); }
        last = y;
      }
    }
  }
  /// Whether two values come from the same place.
  static bool From(Fact il, Fact blood) {
    if (il == null || blood == null || blood.Base == 'f') return il == null && (blood == null || blood.Base == 'f');
    if (il.K != blood.K) return false;
    if (il.K != "load") return il.Text == blood.Text;
    return blood.Static != null ? il.Static != null : blood.Field != null ? Same(il, blood) : il.Static == null && il.Off == blood.Off;
  }
  public static string Of(Fact f) => f == null || f.Base == 'f' ? "variable" : f.K is "load" or "address" ? "load" : f.Text;

  /// Whether one of the functions in Blood for a method can fail. Blood itself looks that none fails whose head does not say so.
  readonly Dictionary<string, bool> fails = new();
  public void Heads() { foreach (var f in t.Functions) { string k = f.Meths[0].Canon; fails[k] = fails.GetValueOrDefault(k) | f.Fails; } foreach (var (n, h) in t.HandHead) fails[n] = h.Fails; }
  bool CanFail(Fact x) => x.K switch {
    "call" => x.T.StartsWith("system ") ? false : !fails.TryGetValue(x.T, out var f) || f,
    "number" or "text" or "null" or "zero" or "op" or "typeof" or "data" or "switch" or "function" or "finally" or "return" => x.K == "op" && (x.T.Contains('/') || x.T.Contains('%') || x.T.Contains("checked") || x.T.StartsWith("fit")),
    "load" or "store" or "address" => !x.Sure,
    _ => true };
  void Explain(Result r, Eval e, List<Fact> il, List<Fact> blood) {
    // A `try` whose code cannot fail needs no handlers, and a `finally` behind it is only the next piece of code.
    foreach (var (f, h) in e.Regions) {
      // Two of one kind look the same, so it does not matter which one is not there.
      if (r.Lost.Find(x => x.Text == f.Text) is not { } gone || il.Any(x => x.At >= h.Try && x.At < h.TryEnd && !e.Regions.Any(y => y.Fact == x) && x.May == null && CanFail(x)
        // What another `catch` inside of it gets does not come here.
        && !e.Regions.Any(y => y.Fact.K == "catch" && y.Fact.T == "all" && y.Handler.Try >= h.Try && y.Handler.TryEnd <= h.TryEnd && y.Handler != h && x.At >= y.Handler.Try && x.At < y.Handler.TryEnd))) continue;
      r.Lost.Remove(gone);
      if (f.K != "finally") r.Lost.RemoveAll(x => x.At >= h.At && x.At < h.End);
      Rules.Hit("no handlers for a `try` whose code cannot fail");
    }
    // `b = x == null` and then `if b`: in Blood the condition compares once more.
    foreach (var x in r.More.Where(x => x.K == "op" && x.Sign == 0 && !x.Kept).ToList()) if (blood.Find(y => y.Kept && y.Text == x.Text) is { } y) { y.Kept = false; r.More.Remove(x); Rules.Hit("a comparison that is kept in a variable is made again for the condition"); }
    // A loop that can be entered at several places stands there once for each jump to it, if one `switch` has several. Then whole blocks are there again.
    if (r.Lost.Count == 0 && r.More.Count > 0) {
      var left = new List<Fact>(r.More); int copies = 0;
      bool Equal(Fact p, Fact q) => p.K is "load" or "store" or "address"
        ? (p.K == q.K || p.K == "address" && q.K == "load" && q.Field != null) && (p.K != "store" || p.Value == q.Value) && (p.Static != null ? q.Static != null && (p.Vague || Could(p, q)) : q.Static == null && (q.Field != null ? p.Field != null && Same(p, q) : Lies(p, q) && (p.Off < 0 || p.Off == q.Off) && (p.K == "address" || p.Letter == q.Letter)))
        : p.Text == q.Text;
      // The largest blocks first. Jumps that are only there once do not count.
      foreach (var g in il.Where(x => x.Block >= 0).GroupBy(x => x.Block).Select(g => g.OrderBy(x => x.May != null).ToList()).OrderByDescending(g => g.Count(x => x.May == null)))
        while (left.Count > 0 && g.Any(x => x.May == null)) {
          var rest = new List<Fact>(left); bool all = true;
          foreach (var x in g) { int k = rest.FindIndex(y => Equal(x, y)); if (k >= 0) rest.RemoveAt(k); else if (x.May == null) { all = false; break; } }
          if (!all) break;
          left = rest; copies++;
        }
      if (left.Count == 0) { r.More.Clear(); Rules.Hit("whole blocks that are there again, because one `switch` jumps to several places of a loop", copies); }
    }
  }
}
