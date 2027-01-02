// The Blood program as files: its functions with the names of the methods that they come from, and what the numbers in them mean.

using System;
using System.Collections;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading.Tasks;

/// A function of the program: what stands in front of it, its head, and its code.
sealed class Fun {
  public string Dir, File, Name, Of, Head, Code; public int Line;
  public List<Meth> Meths;
  public List<(string Name, string Type)> Params = new();
  public string Ret = "()"; public bool Fails;
  public bool HasRow => Params.Any(p => p.Name == "cx");
  public void Read() {
    int a = Head.IndexOf('(', Math.Max(0, Head.IndexOf("fn "))), d = 0, z = a;
    for (; z < Head.Length; z++) { if (Head[z] is '(' or '[') d++; if (Head[z] is ')' or ']' && --d == 0) break; }
    foreach (var p in Split(Head[(a + 1)..z])) { int c = p.IndexOf(": "); if (c > 0) Params.Add((p[..c].Replace("mut ", ""), p[(c + 2)..])); }
    var rest = Head[(z + 1)..];
    Fails = rest.Contains(" fails {");
    if (rest.StartsWith(" -> ")) Ret = Regex.Match(rest, @"^ -> (.+?)( needs | fails | \{$|$)").Groups[1].Value;
  }
  static IEnumerable<string> Split(string s) { int d = 0, a = 0; for (int i = 0; i < s.Length; i++) { if (s[i] is '(' or '[') d++; else if (s[i] is ')' or ']') d--; else if (s[i] == ',' && d == 0) { yield return s[a..i].Trim(); a = i + 1; } } if (a < s.Length) yield return s[a..].Trim(); }
}
static class Facts_ { public static string Quote(string s) { var b = new StringBuilder("\""); foreach (char c in s) if (c is >= ' ' and < (char)127 && c != '"' && c != '\\') b.Append(c); else b.Append($"\\u{(int)c:x4}"); return b.Append('"').ToString(); } }

sealed class Tables {
  public readonly List<Fun> Functions = new();                  // from a method each
  public readonly Dictionary<string, Fun> ByName = new();
  public readonly Dictionary<string, string> Hand = new();      // the method -> the function that somebody wrote for it
  readonly Dictionary<(string, string), string> inside = new(); // the same for calls in one method alone
  public readonly HashSet<string> HandNames = new(), Uncommented = new();
  public readonly Dictionary<string, (bool Fails, int Params)> HandHead = new();
  public readonly Dictionary<string, (string Comment, bool Sel)> Virtual = new();       // functions that choose by the class of an object
  public readonly Dictionary<string, string> Invoke = new();    // functions that call a delegate, and its type
  public readonly Dictionary<string, string> Callbacks = new();  // numbers that the system gets for methods
  public readonly Dictionary<int, Node> Delegates = new();      // what the number in a delegate stands for
  public readonly Dictionary<string, int> Classes = new();      // C_...
  public readonly Dictionary<string, int> texts = new();        // S_...
  public readonly Dictionary<string, int> Starts = new();       // on_..., and the place where the class has its static fields
  public readonly Dictionary<int, int> StartOf = new();         // the class for such a place
  readonly Dictionary<string, string> system = new();           // Sys....: the function of the system
  readonly Dictionary<string, Dictionary<string, int>> places = new();      // type, field (with a dot in front for a struct) -> bytes
  readonly Dictionary<string, int> sizes = new();
  public readonly Dictionary<string, Dictionary<string, string>> Structs = new();       // the types of the fields of structs
  readonly Dictionary<string, string> types = new();            // the name in Blood of a type
  public readonly List<string> Wrong = new();                   // two names for one type, and the like
  int[] classDefs, classArgs, defFacts; string[] modules = new string[0]; public string Module(int i) => modules[i]; int imageAt; uint[] image; byte[] defText;
  readonly Ty[] classes; readonly int[] elements;
  /// Classes of which there can be an object.
  public readonly bool[] Made;
  public readonly string[] Dispatch;
  readonly string root;
  static readonly string[] written = { "runtime", "boogie", "dafny", "server", "inside" };

  /// How the names of methods begin that the program leaves out on purpose.
  public readonly List<string> Gaps = new();
  void Written(string[] l) { HandFile(l); foreach (var x in l) if (x.StartsWith("// gap: ")) Gaps.Add(x[8..].Trim()); }

  public Tables(string root) {
    this.root = root;
    var dirs = Directory.GetDirectories(root).Select(Path.GetFileName).Where(d => d is not ("gen" or "z3") && !written.Contains(d)).OrderBy(d => d, StringComparer.Ordinal).ToList();
    string At(string f) => Path.Combine(root, f);
    var files = dirs.SelectMany(d => Directory.GetFiles(Path.Combine(root, d), "*.blood").Select(f => (d, f: d + "/" + Path.GetFileName(f)))).ToArray();
    var found = new List<Fun>[files.Length];
    Parallel.For(0, files.Length, i => found[i] = Split(files[i].d, files[i].f, File.ReadAllText(At(files[i].f))));
    Files = files.Length;
    foreach (var l in found) foreach (var f in l) { if (f.Of == null) { Uncommented.Add(f.Name); continue; } Functions.Add(f); if (!ByName.TryAdd(f.Name, f)) Wrong.Add($"two functions are called {f.Name}"); }
    Parallel.ForEach(Functions, f => { try { f.Read(); f.Meths = Names.Method(World.Mods[f.Dir], f.Of); } catch (Exception e) { f.Meths = new(); lock (Wrong) Wrong.Add($"{f.Of}: {e.Message}"); } });
    // What is written by hand.
    foreach (string d in written.Where(d => Directory.Exists(Path.Combine(root, d)))) foreach (string f in Directory.GetFiles(Path.Combine(root, d), "*.blood", SearchOption.AllDirectories)) Written(File.ReadAllLines(f));
    // Tables.
    var gen = Directory.GetFiles(Path.Combine(root, "gen"), "*.blood").ToDictionary(Path.GetFileName, f => f);
    string[] Lines(string start) => gen.Where(g => g.Key.StartsWith(start)).OrderBy(g => Number(g.Key)).SelectMany(g => File.ReadLines(At("gen/" + g.Key))).ToArray();
    var tl = Lines("tables");
    classDefs = Ints(tl, "CLASS_DEFS"); classArgs = Ints(tl, "CLASS_ARGS"); defFacts = Ints(tl, "DEF_FACTS"); image = Ints(tl, "IMAGE").Select(x => (uint)x).ToArray();
    foreach (var l in tl) {
      if (!l.StartsWith("pub const ")) continue;
      if (l.StartsWith("pub const C_")) { int c = l.IndexOf(':'); Classes[l[10..c]] = (int)long.Parse(l[(l.IndexOf('=') + 2)..]); }
      else if (l.StartsWith("pub const S_")) { int c = l.IndexOf(':'); texts[l[10..c]] = int.Parse(Regex.Match(l, @"r: (\d+)").Groups[1].Value); }
      else if (l.StartsWith("pub const IMAGE_AT:")) imageAt = int.Parse(l[(l.IndexOf('=') + 2)..]);
      else if (l.StartsWith("pub const MODULES:")) modules = Regex.Matches(l[l.IndexOf('=')..], "\"([^\"]*)\"").Select(x => x.Groups[1].Value).ToArray();
      else if (l.StartsWith("pub const DEF_TEXT:")) defText = Bytes(l[(l.IndexOf("b\"") + 2)..^1]);
    }
    classes = new Ty[classDefs.Length / 2];
    var facts = Long(tl, "CLASS_FACTS");
    elements = facts.Where((_, i) => i % 8 == 7).ToArray(); Made = facts.Where((_, i) => i % 8 == 3).Select(x => (x >> 30 & 1) != 0).ToArray();
    Types(Lines("types"));
    var sl = Lines("starts");
    foreach (var l in sl) if (Regex.Match(l, @"pub fn (on_\w+)\(.*vm\.started\((\d+)\)") is { Success: true } g) Starts[g.Groups[1].Value] = int.Parse(g.Groups[2].Value);
    var st = Ints(sl, "STARTS");
    for (int i = 0; i + 3 < st.Length; i += 4) StartOf[st[i]] = st[i + 1];
    string before = "";
    Dispatch = Lines("dispatch");
    foreach (var l in Dispatch) { if (l.StartsWith("@overflow(wrap) pub fn ") && before.StartsWith("// ")) Virtual[l[23..l.IndexOf('(', 23)]] = (before[3..], l.Contains(", sel: u32") || l.Contains("(sel: u32")); before = l; }
    DelegateFiles(Lines("delegates"));
    foreach (var l in Lines("callbacks")) if (Regex.Match(l, @"^\s+(\d+) => \{ (?:\w+\(vm, mut th\)\?; )?([\w.]+)\(") is { Success: true } g) Callbacks[g.Groups[1].Value] = ByName.TryGetValue(g.Groups[2].Value, out var f) ? f.Meths[0].Canon : g.Groups[2].Value;
    foreach (var l in Lines("calls")) if (Regex.Match(l, @"^pub fn (Sys\.\w+)\(.*?\bOs\.(\w+)\((?!vm\.t)") is { Success: true } g && Regex.Matches(l, @"Os\.(\w+)\(").Select(x => x.Groups[1].Value).FirstOrDefault(x => !x.StartsWith("errno")) is { } n) system[g.Groups[1].Value] = n;
    string os = Path.Combine(root, "runtime/native/os.blood");
    if (File.Exists(os)) { var symbol = Regex.Matches(File.ReadAllText(os), "fn (\\w+)\\([^\\n]*= \"(\\w+)\"").GroupBy(x => x.Groups[1].Value).ToDictionary(x => x.Key, x => x.First().Groups[2].Value); foreach (var k in system.Keys.ToArray()) if (symbol.TryGetValue(system[k], out var s)) system[k] = s; }
  }
  public readonly int Files;
  static int Number(string f) => Regex.Match(f, @"_(\d+)\.blood$") is { Success: true } m ? int.Parse(m.Groups[1].Value) : 1;
  public static List<Fun> Split(string dir, string file, string s) {
    var v = new List<Fun>();
    int at = 0, line = 1; string of = null;
    while (at < s.Length) {
      int e = s.IndexOf('\n', at); if (e < 0) e = s.Length;
      var l = s.AsSpan(at, e - at);
      if (l.StartsWith("// ")) of = l[3..].ToString();
      else if (l.Length > 0 && (l[0] == '@' || l.StartsWith("pub fn ") || l.StartsWith("fn "))) {
        int z = s.IndexOf("\n}", at); if (z < 0 || l.EndsWith("}")) z = e - 1;
        string head = l.ToString(); int k = head.IndexOf("fn ") + 3;
        v.Add(new Fun { Dir = dir, File = file, Line = line, Of = of, Head = head, Name = head[k..head.IndexOf('(', k)], Code = s[Math.Min(e, s.Length)..Math.Max(Math.Min(e, s.Length), z)] });
        for (int i = at; i < z + 1; i++) if (s[i] == '\n') line++;
        at = s.IndexOf('\n', z + 1); if (at < 0) break; at++; line++; of = null; continue;
      } else of = null;
      at = e + 1; line++;
    }
    return v;
  }
  void HandFile(string[] lines) {
    var names = new List<string>();
    foreach (var raw in lines) {
      string l = raw.Trim();
      if (l.StartsWith("/// .NET: ")) names.Add(l[10..].Trim()); else if (l.StartsWith("/// .NET in ")) names.Add("in " + l[12..].Trim());
      else if (names.Count > 0 && !l.StartsWith("//") && l.IndexOf("fn ") is var k and >= 0) {
        var f = new Fun { Head = l[(k + 3)..] }; string n = f.Head[..f.Head.IndexOf('(')]; f.Read();
        foreach (var x in names) if (x.StartsWith("in ") && x.IndexOf(": ") is var c and > 0) inside[(x[3..c], x[(c + 2)..])] = n; else Hand[x] = n;
        HandNames.Add(n); HandHead[n] = (f.Fails, f.Params.Count(p => p.Type is not ("VM" or "Th")));
        names.Clear();
      }
    }
  }
  /// The function that stands for a method, or nothing.
  readonly ConcurrentDictionary<MDef, string> handFor = new();
  public string HandFor(MDef d) => handFor.GetOrAdd(d, d => {
    if (Hand.TryGetValue(d.Key, out var n)) return n;
    if (d.Import is not var (lib, name)) return null;
    lib = lib switch { "System.Globalization.Native" => "libSystem.Globalization.Native", "System.IO.Compression.Native" => "libSystem.IO.Compression.Native", _ => lib };
    return Hand.TryGetValue($"{lib}!{name}", out n) ? n : lib == "libSystem.Native" ? "system " + name : null;
  });
  public string SystemCall(string n) => system.TryGetValue(n, out var s) ? "system " + s : null;
  public string HandInside(MDef by, Meth t) => inside.Count > 0 && inside.TryGetValue(($"{by.Owner.Full}.{by.Name}", t.D.Key), out var n) && t.Args.All(a => a.IsRef) ? n : null;
  public IEnumerable<string> AllInside => inside.Select(x => $"{x.Key.Item1}: {x.Key.Item2}");

  static int[] Ints(string[] l, string name) {
    int i = Array.FindIndex(l, x => x.StartsWith($"pub const {name}: ["));
    if (i < 0) throw new Exception($"no table {name}");
    var v = new List<int>();
    for (i++; l[i] != "]"; i++) foreach (var p in l[i].Split(',', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries)) v.Add((int)uint.Parse(p));
    return v.ToArray();
  }
  /// A table that can be in several parts.
  static int[] Long(string[] l, string name) => l.Any(x => x.StartsWith($"pub const {name}: [")) ? Ints(l, name) : Enumerable.Range(0, 1000).TakeWhile(k => l.Any(x => x.StartsWith($"pub const {name}_{k}: ["))).SelectMany(k => Ints(l, $"{name}_{k}")).ToArray();
  static byte[] Bytes(string s) { var v = new List<byte>(); for (int i = 0; i < s.Length; i++) if (s[i] == '\\') { v.Add(Convert.ToByte(s.Substring(i + 2, 2), 16)); i += 3; } else v.Add((byte)s[i]); return v.ToArray(); }

  readonly ConcurrentDictionary<string, Meth> virtuals = new();
  public Meth VirtualOf(string n) => virtuals.GetOrAdd(n, _ => Names.Method(null, Virtual[n].Comment) is { Count: > 0 } l ? l[0] : throw new Exception($"nobody knows what {Virtual[n].Comment} is"));

  /// The type that a number of a class stands for.
  public Ty Class(int id) {
    if (id <= 0 || id >= classes.Length) return null;
    if (classes[id] is { } had) return had;
    uint d = (uint)classDefs[2 * id]; int a = classDefs[2 * id + 1], z = 2 * id + 3 < classDefs.Length ? classDefs[2 * id + 3] : classArgs.Length;
    var args = Enumerable.Range(a, Math.Max(0, z - a)).Select(k => Class(classArgs[k]) ?? Ty.Missing("class " + classArgs[k])).ToArray();
    Ty t;
    if (d == 0xffffff00) t = Ty.Array(Class(elements[id])); else if (d > 0xffffff00 && d < 0xffffff80) t = Ty.Multi(Class(elements[id]), (int)(d & 255)); else if (d >= 0xfffffffe) t = Ty.Missing("class " + id);
    else {
      int k = (int)d * 8; var m = World.Mods[modules[defFacts[k + 6]]]; var def = m.Types[defFacts[k + 7]];
      string n = Encoding.UTF8.GetString(defText, defFacts[k], defFacts[k + 1]);
      if (n != def.Name) lock (Wrong) Wrong.Add($"class {id} is {def.Full}, but its name is {n}");
      t = Ty.Of(def, args);
    }
    return classes[id] = t;
  }
  public int ClassCount => classes.Length;
  /// What a text has, from the words that the program begins with.
  public string Text(string name) {
    if (!texts.TryGetValue(name, out int r)) return null;
    int i = r - imageAt; if (Class((int)image[i]) is not { } t || t.Name != "System.String") throw new Exception($"{name} is no text");
    int n = (int)image[i + 2]; var b = new StringBuilder(n);
    for (int k = 0; k < n; k++) b.Append((char)(image[i + 3 + k / 2] >> 16 * (k & 1) & 0xffff));
    return b.ToString();
  }
  public bool Has(int word) => word >= imageAt && word < imageAt + image.Length;
  public byte[] Words(int word, int bytes) { var v = new byte[bytes]; for (int k = 0; k < bytes; k++) { int i = word - imageAt + k / 4; v[k] = i < image.Length ? (byte)(image[i] >> 8 * (k & 3)) : (byte)0; } return v; }

  void Types(string[] l) {
    string before = "", last = ""; var structs = new List<(Ty, string)>();
    foreach (var x in l) {
      if (x.StartsWith("@derive(Copy) pub struct ")) {
        last = x[25..x.IndexOf(' ', 25)];
        var t = new Dictionary<string, string>();
        foreach (Match f in Regex.Matches(x[x.IndexOf('{')..], @"pub (\w+): (\[[^\]]*\]|\w+)")) t[f.Groups[1].Value] = f.Groups[2].Value;
        Structs[last] = t; places[last] = new();
        if (before.StartsWith("// ")) structs.Add((Names.Type(World.Mods["System.Private.CoreLib"], before[3..]), last));
      } else if (last != "" && x.Contains($" pub fn {last}.get(vm: VM, o: u32, k: u32) -> ")) {
        var n = Blood.Body(x[(x.IndexOf("-> ") + 3 + last.Length + 2)..], 0);
        if (n.L.Count == 1 && n[0].K == "do" && n[0][0].K == "new") foreach (var f in n[0][0].L) places[last]["." + f.S] = Place(f[0]);
      } else if (last != "" && x.Contains($" pub fn {last}.elem(")) sizes[last] = int.Parse(Regex.Match(x, @"elemAt\(a, i, (\d+)\)").Groups[1].Value);
      else if (Regex.Match(x, @"^@inline\(always\) @overflow\(wrap\) pub fn (\w+)\.(\w+)_\(this: \w+, vm: VM\) -> \S+ \{ (.*) \}$") is { Success: true } g) {
        if (!places.TryGetValue(g.Groups[1].Value, out var p)) places[g.Groups[1].Value] = p = new();
        p[g.Groups[2].Value] = Place(Blood.Expression(g.Groups[3].Value));
      }
      before = x;
    }
    foreach (var f in Functions.Where(f => f.Meths.Count > 0)) {
      var m = f.Meths[0];
      if (f.Name.LastIndexOf('.') is var k and > 0) Named(m.Owner, f.Name[..k]);
      var ps = f.Params.Where(p => p.Name is not ("vm" or "th" or "cx")).ToList(); var ts = f.Name.EndsWith(".new") || ps.Count == m.Params.Length ? m.Params : m.Takes;
      for (int i = 0; i < ps.Count && i < ts.Length; i++) Named(ts[i].K == Kind.ByRef ? ts[i].Args[0] : ts[i], ps[i].Type);
    }
    foreach (var (ty, n) in structs) if (!types.ContainsKey(ty.Canon)) Named(ty, n);
  }
  static int Place(Node n) => n.K switch { "num" => int.Parse(n.S), "bin" => Place(n[1]), "new" or "field" or "?" => Place(n[0]), "call" => n.Path == null && n.L.Count > 1 ? Place(n.L[^1]) : -1, _ => -1 };
  void Named(Ty t, string n) {
    if (t.Number != Prim.None || t.K != Kind.Def || n is "Loc" or "u32" or "i32") return;
    // Where two assemblies have a type with the same name, the program does not say which one it means.
    if (!types.TryAdd(t.Canon, n) && types[t.Canon] != n && !Twice(t)) Wrong.Add($"{t} is {n} and {types[t.Canon]}");
  }
  public static bool Twice(Ty t) => t.Def != null && World.ByName[t.Def.Full].Count > 1 || t.Args.Any(Twice);
  public string NameOf(Ty t) => t.K is Kind.Array or Kind.Multi ? "Arr" : types.GetValueOrDefault(t.Canon);
  /// The byte that a field begins at, or -1. Only Blood's own functions for the fields say it.
  public int Offset(Ty owner, FDef f) {
    if (NameOf(owner) is not { } n || !places.TryGetValue(n, out var p)) return -1;
    if (owner.IsValue) { foreach (string s in new[] { "." + LocalName(f), "." + LocalName(f) + "_" }) if (p.TryGetValue(s, out int k)) return k; return -1; }
    return p.TryGetValue(FieldName(f), out int j) ? j : -1;
  }
  public int Size(Ty t) => t.IsRef ? 4 : t.K == Kind.ByRef ? 8 : t.Number is not (Prim.None or Prim.Void) ? t.Number.Size() : NameOf(t) is { } n && sizes.TryGetValue(n, out int s) ? s : Layout(t).Size;
  public int Align(Ty t) => Layout(t).Align;
  /// For structs that no function of the program has: one field behind the other, each at a multiple of its size.
  (int Size, int Align) Layout(Ty t) {
    if (t.IsRef) return (4, 4); if (t.K == Kind.ByRef) return (8, 4); if (t.Number is not (Prim.None or Prim.Void)) return (t.Number.Size(), t.Number.Size());
    if (t.K != Kind.Def) return (-1, 1);
    int at = 0, align = 1;
    foreach (var f in t.Def.Fields.Where(f => !f.IsStatic)) { var (s, a) = Layout(f.Type.With(t.Args, null)); if (s < 0) return (-1, 1); at = (at + a - 1) / a * a + s; align = Math.Max(align, a); }
    return ((Math.Max(at, 1) + align - 1) / align * align, align);
  }

  // ---- names, by the same rules as the translator's

  static readonly HashSet<string> words = new("as break catch const continue defer else enum errdefer fail fails false fn for from if impl in is layer let linear loop match move mut namespace needs priv provide pub recur region return scope service struct test trait true try type view where while with fork bundle extern shareable requires ensures assert race all dyn self use copy async await yield do bool str u8 u16 u32 u64 i8 i16 i32 i64 f32 f64 buf pkg vm th cx sf default invariant budget inline union static var import export macro derive".Split(' '));
  public static string Clean(string s) {
    var r = new StringBuilder();
    foreach (char c in s) {
      if (char.IsAsciiLetterOrDigit(c) || c == '_') r.Append(c);
      else if ("<>|$`".IndexOf(c) >= 0) { if (r.Length > 0 && r[^1] != '_') r.Append('_'); } else if (".+-=,/".IndexOf(c) >= 0) { if (r.Length == 0 || r[^1] != '_') r.Append('_'); } else r.Append('u');
    }
    while (r.Length > 1 && r[^1] == '_') r.Length--;
    if (r.Length == 0 || char.IsDigit(r[0])) r.Insert(0, 'n');
    return r.ToString();
  }
  static string Inner(string n) => n.StartsWith("<") && n.IndexOf(">k__BackingField") is var i and > 0 ? n[1..i] : n;
  static readonly ConcurrentDictionary<FDef, string> fieldNames = new();
  public static string FieldName(FDef f) => fieldNames.GetOrAdd(f, f => { string n = Clean(Inner(f.Name)); int same = f.Owner.Fields.Count(x => x.Row < f.Row && Clean(Inner(x.Name)) == n); return same > 0 ? n + (same + 1) : n; });
  public static string LocalName(FDef f) { string n = Clean(Inner(f.Name).TrimStart('@')); if (n[0] == '_' || char.IsUpper(n[0])) n = "v" + n; return words.Contains(n) || n == "this" ? n + "_" : n; }

  // ---- data and texts of the assemblies

  public static int DataSize(FDef f) => f.Type.Number is not (Prim.None or Prim.Void) ? f.Type.Number.Size() : f.Mod.Md.GetTypeDefinition(global::System.Reflection.Metadata.Ecma335.MetadataTokens.TypeDefinitionHandle(f.Type.Def.Row)).GetLayout().Size;
  readonly ConcurrentDictionary<string, byte[]> data = new();
  public string Data(FDef f) { string n = $"{f.Mod.Name}:{f.Row}"; data.GetOrAdd(n, _ => f.Mod.Data(f.Rva, DataSize(f))); return n; }
  public byte[] DataOf(string n) => data[n];
  readonly ConcurrentDictionary<string, Dictionary<string, string>> files = new();
  static Dictionary<string, string> Read(byte[] b) {
    var v = new Dictionary<string, string>();
    using var r = new global::System.Resources.ResourceReader(new MemoryStream(b));
    var keys = new List<string>(); var e = r.GetEnumerator(); while (e.MoveNext()) keys.Add((string)e.Key);
    foreach (string k in keys) { r.GetResourceData(k, out string type, out byte[] d); if (type == "ResourceTypeCode.String") v[k] = new BinaryReader(new MemoryStream(d)).ReadString(); }
    return v;
  }
  public string TextOf(Mod m, string key) => files.GetOrAdd(m.Name, _ => {
    var v = new Dictionary<string, string>();
    foreach (var (n, b) in m.Resources) if (n.StartsWith("FxResources.") && n.EndsWith(".SR.resources") || n == "System.Private.CoreLib.Strings.resources") foreach (var x in Read(b)) v[x.Key] = x.Value;
    return v;
  }).GetValueOrDefault(key);
  public Dictionary<string, string> NamedTexts(TDef d) {
    if (d.Outer != null || !d.Methods.Exists(m => m.Name == "get_ResourceManager")) return null;
    return files.GetOrAdd(d.Mod.Name + " " + d.Full, _ => d.Mod.Resources.TryGetValue(d.Full + ".resources", out var b) ? Read(b) : null);
  }

  // ---- delegates

  void DelegateFiles(string[] l) {
    string type = null;
    for (int i = 0; i < l.Length; i++) {
      if (l[i].StartsWith("// ")) { type = l[i][3..]; continue; }
      int k = l[i].IndexOf("fn "); if (k < 0 || !l[i].EndsWith("{")) continue;
      string name = l[i][(k + 3)..l[i].IndexOf('(', k)];
      int z = i; while (l[z] != "}") z++;
      if (name.EndsWith(".Invoke_v")) Invoke[name] = Names.Type(World.Mods["System.Private.CoreLib"], type).Canon;
      if (!name.EndsWith(".Invoke_all")) {
        var b = Blood.Body(string.Join("\n", l[(i + 1)..z]), i);
        void Arms(Node n) { if (n.K == "match" && n[0].K == "id") { foreach (var a in n.L.Skip(1)) if (a.S != "_") foreach (var s in a.S.Split('|')) Delegates[int.Parse(s)] = a[0]; } else foreach (var x in n.L) Arms(x); }
        Arms(b);
      }
      i = z;
    }
  }
}
