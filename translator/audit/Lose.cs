// Takes away or changes single things in copies of the Blood files, and looks whether the comparison sees each of them.

using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading.Tasks;

sealed class Lose {
  readonly Tables t; readonly Compare c; readonly string root, to; readonly Random random;
  readonly Dictionary<string, List<Fun>> alike;       // functions that take and give the same types
  readonly string[] texts, classes;
  sealed class Change { public string Kind; public Fun F; public int From, To; public string Word, New; public bool Found; public string By; }

  public Lose(Tables t, Compare c, string root, string to, int seed) {
    this.t = t; this.c = c; this.root = root; this.to = to; random = new Random(seed);
    alike = t.Functions.GroupBy(Shape).ToDictionary(g => g.Key, g => g.ToList());
    texts = t.texts.Keys.OrderBy(x => x, StringComparer.Ordinal).ToArray(); classes = t.Classes.Keys.OrderBy(x => x, StringComparer.Ordinal).ToArray();
  }
  static string Shape(Fun f) => f.Head[f.Head.IndexOf('(', f.Head.IndexOf("fn "))..] is var h ? System.Text.RegularExpressions.Regex.Replace(h, @"(mut )?\w+: ", "$1: ") : "";
  /// What stands there instead, or null if there is nothing to change.
  string Other(string kind, string word, Fun f) {
    switch (kind) {
      case "variable gone" or "end of finally gone" or "call gone" or "throw gone" or "store gone" or "static store gone" or "element store gone": return "";
      case "call": {
        if (!t.ByName.TryGetValue(word, out var g)) return null;
        var l = alike[Shape(g)].Where(x => x.Meths[0].Canon != g.Meths[0].Canon).ToList();
        return l.Count == 0 ? null : l[random.Next(l.Count)].Name;
      }
      case "text": { string s = texts[random.Next(texts.Length)]; return s == word ? null : s; }
      case "class": { string s = classes[random.Next(classes.Length)]; return s == word ? null : s; }
      case "truth": return word == "true" ? "false" : "true";
      case "number": {
        bool minus = word[0] == '-'; string w = minus ? word[1..] : word;
        int k = 0; while (k < w.Length && (char.IsDigit(w[k]) || w[k] == '.')) k++;
        if (!ulong.TryParse(w[..k], out ulong n)) return null;
        // One more, so that it still fits its type; sometimes ten times as much.
        string s = w[k..]; ulong most = s switch { "u8" => 255, "i8" => 127, "i16" => 32767, "u16" => 65535, _ => int.MaxValue };
        ulong m = random.Next(3) == 0 && n > 0 && n * 10 <= most ? n * 10 : n < most ? n + 1 : n - 1;
        return (minus ? "-" : "") + m + s;
      }
      case "null check gone" or "two variables swapped" or "two calls swapped": return word;
      case "place": return (int.Parse(word) + 4).ToString();
      case "case": { var l = word.Split('|').ToList(); int i = random.Next(l.Count); if (l.Count == 1) return "9999"; l.RemoveAt(i); return string.Join(" | ", l); }
      case "operator": return word switch { "+" => "-", "-" => "+", "*" => "+", "&" => "|", "|" => "&", "^" => "|", "<<" => ">>", ">>" => "<<", "<" => "<=", "<=" => "<", ">" => ">=", ">=" => ">", "==" => "<", _ => null };
      case "condition": return word switch { "<" => ">=", "<=" => ">", ">" => "<=", ">=" => "<", "==" => "!=", "!=" => "==", _ => null };
      case "field" or "read": {
        string end = word.EndsWith("_set") ? "_set" : kind == "read" ? "_" : "";
        var l = f.Meths[0].Owner.Def.Fields.Where(x => !x.IsStatic).Select(x => end == "" ? Tables.LocalName(x) : Tables.FieldName(x) + end).Where(x => x != word).ToList();
        return l.Count == 0 ? null : l[random.Next(l.Count)];
      }
    }
    return null;
  }

  static string One(string s) => s.Replace("\n", " ");

  public void Run(int files, int each) {
    Directory.CreateDirectory(to);
    var some = t.Functions.Select(f => f.File).Distinct().OrderBy(_ => random.Next()).Take(files).ToHashSet();
    var all = new List<(string Kind, Fun F, int From, int To, string Word)>();
    foreach (var f in t.Functions.Where(f => some.Contains(f.File)).OrderBy(f => f.Name, StringComparer.Ordinal)) {
      var (_, _, trouble, _, w) = c.Look(f);
      if (trouble != null) continue;
      foreach (var (what, a, z, word) in w.Places) { all.Add((what, f, a, z, word)); if (what == "operator") all.Add(("condition", f, a, z, word)); }
    }
    var used = new HashSet<Fun>(); var changes = new List<Change>();
    foreach (var g in all.GroupBy(x => x.Kind).OrderBy(g => g.Count())) {
      int n = 0;
      foreach (var x in g.OrderBy(_ => random.Next())) {
        if (n == each) break;
        if (used.Contains(x.F) || Other(x.Kind, x.Word, x.F) is not { } other || other == x.Word && other != "" && !x.Kind.EndsWith("swapped") && x.Kind != "null check gone") continue;
        used.Add(x.F); n++;
        changes.Add(new Change { Kind = x.Kind, F = x.F, From = x.From, To = x.To, Word = x.Word, New = other });
      }
    }
    // The copies, each with all changes in it, from the end to the beginning.
    var files1 = changes.GroupBy(x => x.F.File).ToList();
    foreach (var g in files1) {
      string path = Path.Combine(root, g.Key), s = File.ReadAllText(path);
      foreach (var x in g.OrderByDescending(x => x.F.Line)) {
        int at = s.IndexOf("fn " + x.F.Name + "(", StringComparison.Ordinal); at = s.IndexOf('\n', at);
        // A call can go on on the next line only in tables, so a line is a whole.
        s = s[..(at + x.From)] + x.New + s[(at + x.To)..];
      }
      string copy = Path.Combine(to, g.Key); Directory.CreateDirectory(Path.GetDirectoryName(copy)); File.WriteAllText(copy, s);
    }
    // Read again from the copies, like any other file.
    Parallel.ForEach(files1, g => {
      var l = Tables.Split(g.Key.Split('/')[0], g.Key, File.ReadAllText(Path.Combine(to, g.Key))).ToDictionary(f => f.Name);
      foreach (var x in g) {
        var f = l[x.F.Name]; f.Read(); f.Meths = x.F.Meths;
        var r = c.Hold(f);
        x.Found = r.Trouble != null || r.Lost.Count + r.More.Count > 0;
        x.By = r.Trouble ?? string.Join("; ", r.Lost.Concat(r.More).Take(2));
      }
    });
    using (var o = new StreamWriter(Path.Combine(to, "changes.txt"))) foreach (var x in changes) o.WriteLine($"{(x.Found ? "found" : "NOT")}\t{x.Kind}\t{x.F.Name}\t{x.F.File}:{x.F.Line}\t{One(x.Word)} -> {One(x.New)}\t{x.By}");
    Console.WriteLine($"{changes.Count} changes in copies of {files1.Count} files:");
    var places = all.GroupBy(x => x.Kind).ToDictionary(g => g.Key, g => g.Count());
    foreach (var g in changes.GroupBy(x => x.Kind).OrderByDescending(g => g.Count(x => x.Found) * 1000 / g.Count()).ThenBy(g => g.Key)) Console.WriteLine($"  {g.Key}: {g.Count(x => x.Found)} of {g.Count()} found ({places[g.Key]} places)");
  }
}
