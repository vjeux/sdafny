// Compares each function of the Blood program with the IL of the method that it comes from. See README.md.

using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Threading.Tasks;

static class Program {
  static int Main(string[] args) {
    if (args.Length < 2) { Console.Error.WriteLine("audit LIBRARY PROGRAM                    compares all\naudit LIBRARY PROGRAM one NAME [raw] [ways]   what both sides of one function do\naudit LIBRARY PROGRAM lose OUT [SEED]     changes single things in copies, and counts which changes are found"); return 2; }
    // Some expressions are nested very deeply.
    int r = 2; var t = new System.Threading.Thread(() => r = Run(args), 1 << 30); t.Start(); t.Join();
    return r;
  }
  static readonly Stopwatch watch = Stopwatch.StartNew();
  static void Say(string s) => Console.WriteLine($"{s} ({watch.Elapsed.TotalSeconds:f0} s)");

  static int Run(string[] args) {
    World.Load(args[0]);
    Say($"{World.Mods.Count} assemblies with {World.Mods.Values.Sum(m => m.Methods.Length - 1)} methods");
    var t = new Tables(args[1]);
    Say($"{t.Files} files with {t.Functions.Count} functions, {t.Virtual.Count} virtual calls, {t.Delegates.Count} delegates");
    foreach (var l in t.Wrong) Console.WriteLine("  " + l);
    foreach (var f in t.Functions.Where(f => f.Meths.Count != 1)) Console.WriteLine($"  {f.Name}: {f.Meths.Count} methods are called {f.Of}");
    foreach (var n in t.Uncommented) Console.WriteLine($"  {n} does not say which method it is");
    var c = new Compare(t);
    string mode = args.Length > 2 ? args[2] : "";
    if (mode == "one") { One(t, c, args); return 0; }

    // All functions are looked at several times, so what each of them does is kept.
    Parallel.ForEach(t.Functions, c.Keep);
    c.Heads();
    while (c.Fields(t.Functions) > 0) { }
    foreach (var g in c.FieldAt.GroupBy(x => x.Key[..x.Key.LastIndexOf('.')] + "@" + x.Value)) if (g.Count() > 1) Console.WriteLine($"  several fields at one place: {string.Join(", ", g.Select(x => x.Key))} {g.First().Value}");
    c.Places();
    for (int round = 0, still = 0; round < 12 && still < 3; round++) {
      var votes = new ConcurrentDictionary<(string, string), int>();
      Parallel.ForEach(t.Functions, f => { var (il, blood, trouble, _, _) = c.Look(f); if (trouble == null) c.Statics(f, il, blood, votes, still > 0); });
      int had = c.BaseOf.Count; c.Learn(votes);
      still = c.BaseOf.Count == had ? still + 1 : still;
    }
    Say($"found out from the functions: where {c.FieldAt.Count} fields lie in their structs, and where {c.BaseOf.Count} classes have their static fields");
    if (mode == "lose") { new Lose(t, c, args[1], args[3], args.Length > 4 ? int.Parse(args[4]) : 1).Run(400, 200); return 0; }

    var all = new Result[t.Functions.Count];
    Parallel.For(0, all.Length, i => all[i] = c.Hold(t.Functions[i]));
    Say($"{all.Sum(r => r.Compared)} things in the IL compared");
    Kinds(all, c);
    Console.WriteLine($"{c.Conditions} conditions and comparisons: {c.Seen} would be seen if they stood the other way round");
    Console.WriteLine($"{c.Passed} arguments of calls are variables on both sides, {c.Ordered} pairs of calls stand behind each other");
    Explained();
    var k = new Check(t, c); k.Rows(); k.Calls(); k.Account(all);
    Say("done");

    int wrong = k.Findings.Count;
    foreach (var x in k.Findings) Console.WriteLine("  " + x);
    foreach (var r in all.Where(r => r.Trouble != null || r.Lost.Count + r.More.Count > 0)) {
      wrong++;
      Console.WriteLine($"{r.F.Name}, {r.F.File}:{r.F.Line}, from {r.F.Of}");
      if (r.Trouble != null) Console.WriteLine($"  not understood: {r.Trouble}");
      foreach (var x in r.Lost) Console.WriteLine($"  in the IL at {x.At:x4}, and not in Blood: {x}");
      foreach (var x in r.More) Console.WriteLine($"  in Blood in line {x.At}, and not in the IL: {x}");
    }
    Console.WriteLine(wrong == 0 ? "no differences" : $"{wrong} differences");
    return wrong == 0 ? 0 : 1;
  }

  /// How many of each kind were compared.
  static void Kinds(Result[] all, Compare c) {
    var n = new ConcurrentDictionary<string, int>();
    Parallel.ForEach(all, r => { foreach (var g in (c.Look(r.F).Il ?? new()).GroupBy(x => x.K)) n.AddOrUpdate(g.Key, g.Count(), (_, k) => k + g.Count()); });
    Console.WriteLine("  " + string.Join(", ", n.OrderByDescending(x => x.Value).Select(x => $"{x.Key} {x.Value}")));
  }
  /// The rules, with how often each of them was needed. Those that are about single methods of .NET's library stand together.
  static void Explained() {
    string[] groups = { "done by the translator: ", "the answer is always the same: ", "a constant: ", "does nothing: ", "a gap: " };
    Console.WriteLine("rules:");
    foreach (var g in Rules.Count.GroupBy(x => groups.FirstOrDefault(g => x.Key.StartsWith(g)) ?? x.Key).OrderByDescending(g => g.Sum(x => x.Value)))
      Console.WriteLine($"  {g.Sum(x => x.Value)} {g.Key}{(groups.Contains(g.Key) ? string.Join(", ", g.OrderByDescending(x => x.Value).Select(x => $"{x.Key[g.Key.Length..]} {x.Value}")) : "")}");
  }

  static void One(Tables t, Compare c, string[] args) {
    string only = args[3];
    foreach (var f in t.Functions.Where(f => f.Name == only || f.Of.StartsWith(only)).Take(3)) {
      var (il, blood, trouble, e, w) = c.Look(f);
      Console.WriteLine($"{f.Name}, {f.File}:{f.Line}, from {f.Of} {trouble}");
      if (args.Contains("raw")) foreach (var i in f.Meths[0].D.Body.Code) Console.WriteLine($"  code  {i.At:x4} {i.Op} {(i.To != null ? string.Join(" ", i.To.Select(x => x.ToString("x4"))) : i.Token != 0 ? i.Token.ToString("x8") : i.N.ToString())}");
      foreach (var x in il ?? new()) Console.WriteLine($"  il    {x.At:x4} {x}");
      foreach (var x in blood ?? new()) Console.WriteLine($"  blood {x.At} {x}");
      if (e == null || !args.Contains("ways")) continue;
      static string All(HashSet<string> s) => s == null ? "?" : string.Join(" | ", s);
      foreach (var x in e.Tests()) Console.WriteLine($"  il    {x.Test?.At:x4} if {(x.Neg ? "not " : "")}{Compare.Of(x.Test)}: {All(x.Yes)}  else: {All(x.No)}");
      foreach (var x in w.Tests()) Console.WriteLine($"  blood {x.Line} if {(x.Neg ? "not " : "")}{Compare.Of(x.Test)}: {x.Yes ?? "?"}  else: {x.No ?? "?"}");
    }
  }
}
