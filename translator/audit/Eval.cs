// Goes through the IL of a method as .NET's compiler for machine code does, for the types that it is made for, and writes down what it does.
// What is known without running it is worked out here: `typeof(T) == typeof(int)`, constants, whether the processor has vectors (never: see
// `Answer`). So what stands behind a condition that is always false is not expected in the Blood code. Each such step has a name in `Rules`.

using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection.Metadata;
using System.Reflection.Metadata.Ecma335;

/// Something that the stack holds: `o` a value, `a` an address, `f` a method, `t` a type token, `T` the object for a type, `d` a field token, `m` a method token, `b` a value that is to be put into a box.
sealed class Val {
  public char K; public Ty T; public Place P; public Meth F; public bool Virt; public FDef D; public Val In;
  /// A constant: n a number, 0 null, s a text, z a struct with only zeros.
  public char Lit; public Prim Prim; public ulong N; public string S;
  /// The load that it comes from, if nobody else has it, or the local variable.
  public bool Arg0; public int Arg = -1; public Fact Src; public int Var = -1; public bool Gone; public Val[] From;
  /// A condition: the comparison or call that it comes from, and whether it is the opposite of that.
  public Fact Test; public bool Neg;
  public static Val Of(Ty t, Fact src = null) => new() { K = 'o', T = t, Src = src };
  public static Val Num(Prim p, ulong v) => new() { K = 'o', T = Eval.Type(p), Lit = 'n', Prim = p, N = v };
  public static Val Truth(bool b) => Num(Prim.Bool, b ? 1u : 0u);
  public static readonly Val Null = new() { K = 'o', T = World.Core("System.Object"), Lit = '0' };
  public static Val Text(string s) => new() { K = 'o', T = World.Core("System.String"), Lit = 's', S = s };
}
sealed class Place {
  /// v a variable, o an object, s static, l an address, p a pointer.
  public char Base; public Ty T; public int Off; public FDef Last; public Ty LastOwner; public FDef Static; public Ty StaticOwner; public int Deep; public int Var = -1, Arg = -1; public bool Odd, This;
  /// The bytes of the fields on the way whose place is known, and the others.
  public int Known; public string[] Open;
  public Place Add(Ty owner, FDef f, Tables t) { int o = t.Offset(owner, f); return new Place { Base = Base, T = f.Type.With(owner.Args, null), Off = Off < 0 || o < 0 ? -1 : Off + o, Known = Known + Math.Max(o, 0), Open = o >= 0 ? Open : (Open ?? new string[0]).Append(owner.Canon + "." + f.Name).ToArray(), Last = f, LastOwner = owner, Static = Static, StaticOwner = StaticOwner, Deep = Deep + 1, Var = Var, Odd = Odd, This = This }; }
}

sealed class Eval {
  readonly Meth m; readonly Tables tables; readonly Body body; readonly bool[] lent;
  readonly Ty[] args, locals;
  public readonly List<Fact> Facts = new();
  /// Instructions that this does not know.
  public string Stuck;
  readonly SortedDictionary<int, int> starts = new();       // where blocks begin, and their numbers
  int[] before, at; List<Val>[] entry; readonly SortedSet<int> todo = new();
  readonly Dictionary<(int, int), Ty> merged = new(); bool changed;
  List<Val> stack; int now, block;
  readonly Dictionary<int, int> reads = new(), writes = new();
  readonly bool[] reached;
  readonly List<(int From, int To)> backs = new();      // jumps back
  readonly Dictionary<int, int> firsts = new();         // where each variable gets its first value, or somebody its address

  public static Ty Type(Prim p) => World.Core(p switch { Prim.Bool => "System.Boolean", Prim.Char => "System.Char", Prim.I1 => "System.SByte", Prim.U1 => "System.Byte", Prim.I2 => "System.Int16", Prim.U2 => "System.UInt16", Prim.I4 => "System.Int32", Prim.U4 => "System.UInt32", Prim.I8 => "System.Int64", Prim.U8 => "System.UInt64", Prim.R4 => "System.Single", Prim.R8 => "System.Double", Prim.I => "System.IntPtr", _ => "System.UIntPtr" });
  static readonly Ty Obj = World.Core("System.Object"), Str = World.Core("System.String"), Int = World.Core("System.Int32"), Long = World.Core("System.Int64"), Bool = World.Core("System.Boolean"), UInt = World.Core("System.UIntPtr"), RType = World.Core("System.RuntimeType");

  public Eval(Meth m, Tables t, bool[] lent) {
    this.m = m; tables = t; body = m.D.Body; this.lent = lent;
    args = m.Takes;
    locals = body.Locals.Select(l => l.With(m.Owner.Args, m.Args)).ToArray();
    reached = new bool[body.Code.Count];
    for (int k = 0; k < body.Code.Count; k++) {
      var i = body.Code[k]; int n = Local(i, out char what);
      if (what == 'r' || what == 'a') reads[n] = reads.GetValueOrDefault(n) + 1;
      if (what is 'w' or 'a') firsts.TryAdd(n, what == 'a' && body.Code[k + 1].Op == ILOpCode.Initobj ? body.Code[k + 1].At : i.At);
      if (what == 'w') writes[n] = writes.GetValueOrDefault(n) + 1;
    }
    Blocks();
    foreach (var i in body.Code) if (i.To != null) foreach (int to in i.To) if (to <= i.At) backs.Add((i.At, to));
    for (int round = 0; ; round++) {
      changed = false; hits.Clear(); Facts.Clear(); dropped.Clear(); stored.Clear(); branches.Clear(); onlyTo.Clear(); writes1.Clear(); ways.Clear(); Array.Clear(reached); Array.Clear(entry); todo.Clear();
      entry[0] = new(); todo.Add(0);
      while (todo.Count > 0 && Stuck == null) { int b = todo.Min; todo.Remove(b); One(b); }
      if (!changed || Stuck != null) break;
      if (round > 50) { Stuck = "no end"; break; }
    }
    Idle();
    // A variable that is only read where nobody needs it, and what is written to it.
    for (bool more = true; more;) {
      more = false;
      var live = new Dictionary<int, int>();
      for (int k = 0; k < body.Code.Count; k++) if (reached[k] && Local(body.Code[k], out char what) is var n && n >= 0 && what != 'w') live[n] = live.GetValueOrDefault(n) + 1;
      foreach (var (n, v) in stored) if (!v.Gone && dropped.GetValueOrDefault(n) >= live.GetValueOrDefault(n)) { v.Gone = true; Drop(v); more = true; }
      foreach (var f in Facts) if (f.Var >= 0 && dropped.GetValueOrDefault(f.Var) >= live.GetValueOrDefault(f.Var)) f.May = "a variable that nobody reads";
    }
    foreach (var g in Facts.GroupBy(f => f.Block)) if (g.Count() == 1 && g.First() is var r && r.T.StartsWith("return") && !writes1.Contains(g.Key)) r.Ways = ways.GetValueOrDefault(g.Key);
    block = -1;
    Handlers();
    if (m.D.Synchronized) {
      var monitor = World.Core("System.Threading.Monitor"); Hit("`[MethodImpl(Synchronized)]` takes a lock and gives it back in any case");
      foreach (string n in new[] { "Enter", "Exit" }) Add("call", Target(new Meth(monitor.Def.Methods.First(x => x.Name == n && x.Params.Length == 1), monitor)));
      Add("finally"); if (m.D.IsStatic) Add("typeof", Class(m.Owner));
    }
  }
  static int Local(Ins i, out char what) {
    what = ' ';
    switch (i.Op) {
      case >= ILOpCode.Ldloc_0 and <= ILOpCode.Ldloc_3: what = 'r'; return i.Op - ILOpCode.Ldloc_0;
      case ILOpCode.Ldloc_s or ILOpCode.Ldloc: what = 'r'; return (int)i.N;
      case ILOpCode.Ldloca_s or ILOpCode.Ldloca: what = 'a'; return (int)i.N;
      case >= ILOpCode.Stloc_0 and <= ILOpCode.Stloc_3: what = 'w'; return i.Op - ILOpCode.Stloc_0;
      case ILOpCode.Stloc_s or ILOpCode.Stloc: what = 'w'; return (int)i.N;
    }
    return -1;
  }
  static bool Ends(ILOpCode o) => o is ILOpCode.Br or ILOpCode.Br_s or ILOpCode.Leave or ILOpCode.Leave_s or ILOpCode.Ret or ILOpCode.Throw or ILOpCode.Rethrow or ILOpCode.Endfinally or ILOpCode.Endfilter;
  void Blocks() {
    var s = new SortedSet<int> { 0 };
    var to = new List<int>();
    for (int k = 0; k < body.Code.Count; k++) {
      var i = body.Code[k];
      int next = k + 1 < body.Code.Count ? body.Code[k + 1].At : body.Size;
      if (i.To != null) to.AddRange(i.To);
      if (i.To != null || Ends(i.Op)) { s.Add(next); if (!Ends(i.Op)) to.Add(next); }
    }
    s.UnionWith(to);
    foreach (var h in body.Handlers) { s.Add(h.Try); s.Add(h.TryEnd); s.Add(h.At); s.Add(h.End); if (h.Filter >= 0) s.Add(h.Filter); }
    s.Remove(body.Size);
    int n = 0;
    foreach (int x in s) starts[x] = n++;
    at = s.ToArray(); before = new int[n]; entry = new List<Val>[n];
    foreach (int t in to) if (starts.TryGetValue(t, out int b)) before[b]++;
    for (int k = 1; k < body.Code.Count; k++) if (starts.TryGetValue(body.Code[k].At, out int b) && !(body.Code[k - 1].To != null || Ends(body.Code[k - 1].Op))) before[b]++;
  }
  /// How many jumps lead to a block.
  readonly Dictionary<int, int> ways = new();
  void Reach(int b, List<Val> s) { if (entry[b] == null) { entry[b] = s; todo.Add(b); } }
  /// This block can go on in another one, which gets what the stack holds. Where several ways meet, each puts its value into a variable.
  void Jump(int b) {
    ways[b] = ways.GetValueOrDefault(b) + 1;
    if (stack.Count == 0 || before[b] == 1) { Reach(b, new(stack)); return; }
    var e = new List<Val>();
    for (int i = 0; i < stack.Count; i++) {
      var v = stack[i];
      Ty t = v switch { { K: 'o', Lit: 'n', Prim: Prim.I4, N: 0 or 1 } => null, { K: 'a' } => Ty.ByRef(v.P.T), { K: 'T' } => RType, { K: 'b' } => Obj, _ => v.T };
      Ty had = merged.GetValueOrDefault((b, i));
      var r = had is null ? t ?? Int : t is null || v.Lit == '0' && had.IsRef ? had : Common(had, t);
      if (had is null || had != r) { changed |= had is not null; merged[(b, i)] = r; }
      Value("copy", v, r);
      e.Add(r.K == Kind.ByRef ? At(new Place { Base = 'l', T = r.Args[0] }) : Val.Of(r));
    }
    Reach(b, e);
  }
  static Prim Stacked(Prim p) => p switch { Prim.Bool or Prim.Char or Prim.I1 or Prim.U1 or Prim.I2 or Prim.U2 or Prim.I4 or Prim.U4 => Prim.I4, Prim.U8 or Prim.I8 or Prim.I or Prim.U => Prim.I8, _ => p };
  static Ty Common(Ty a, Ty b) {
    if (a == b) return a;
    Prim p = a.Number, q = b.Number;
    if (p != Prim.None && q != Prim.None) return Stacked(p) == Prim.I4 && Stacked(q) == Prim.I4 ? Int : Stacked(p) == Prim.I8 || Stacked(q) == Prim.I8 ? Long : Type(Prim.R8);
    if (a.Fits(b)) return b;
    if (b.Fits(a)) return a;
    var up = a.Chain().ToList();
    return b.Chain().FirstOrDefault(up.Contains) ?? Obj;
  }

  /// What was explained by which rule. It counts when the method is done, because some need several turns.
  public readonly List<string> hits = new();
  void Hit(string rule) => hits.Add(rule);

  // ---- what is done with a value

  /// Nobody needs it after all.
  void Drop(Val v) { if (v.K == 'a' && v.P.Base == 'v' && v.P.Var >= 0) dropped[v.P.Var] = dropped.GetValueOrDefault(v.P.Var) + 1; if (v.Src != null) v.Src.May = "a value that nobody uses"; if (v.Var >= 0) dropped[v.Var] = dropped.GetValueOrDefault(v.Var) + 1; if (v.In != null) Drop(v.In); if (v.From != null) foreach (var x in v.From) Drop(x); }
  readonly Dictionary<int, int> dropped = new();
  readonly List<(int, Val)> stored = new();

  Fact Add(string k, string t = "") { var f = new Fact { K = k, T = t, At = now, Block = block }; Facts.Add(f); return f; }
  static Val At(Place p) => new() { K = 'a', T = p.T, P = p };
  public static ulong Extend(Prim p, ulong v) => p switch { Prim.Bool => v & 1, Prim.I1 => (ulong)(sbyte)v, Prim.U1 => (byte)v, Prim.I2 => (ulong)(short)v, Prim.U2 or Prim.Char => (ushort)v, Prim.I4 => (ulong)(int)v, Prim.U4 => (uint)v, _ => v };
  public static ulong Convert(ulong v, Prim from, Prim to) {
    if (from == to) return v;
    if (from.Real() || to.Real()) {
      double d = from == Prim.R4 ? BitConverter.UInt32BitsToSingle((uint)v) : from == Prim.R8 ? BitConverter.UInt64BitsToDouble(v) : from == Prim.U4 ? (uint)v : Stacked(from) == Prim.I4 ? (int)v : from is Prim.U8 or Prim.U ? v : (long)v;
      if (to == Prim.R8) return BitConverter.DoubleToUInt64Bits(d);
      if (to == Prim.R4) return BitConverter.SingleToUInt32Bits(from.Real() || Stacked(from) == Prim.I4 ? (float)d : from is Prim.U8 or Prim.U ? v : (long)v);
      throw new Exception("a real number as another one");
    }
    if (Stacked(from) == Prim.I4) v = (ulong)(int)v;
    return to == Prim.Bool ? v != 0 ? 1u : 0u : Extend(to, v);
  }
  public static string Number(Prim p, ulong v) => p == Prim.Bool ? (v & 1) != 0 ? "true" : "false" : p.Blood() + ":" + (p.Size() == 8 ? v : v & (1UL << 8 * p.Size()) - 1);
  /// What a value is at a place that wants a certain type: a constant, or `_`. What has to happen for that is written down.
  string Use(Val v, Ty want) {
    Prim p = want.Number;
    if (want.K == Kind.ByRef) { if (v.K == 'a') Address(v); return "_"; }
    if (p != Prim.None && p != Prim.Void) {
      if (v.Lit == 'n') return Real(v.Prim) && !p.Real() ? "_" : Number(p, Convert(v.N, v.Prim, p));
      if (v.Lit == '0') return Number(p, 0);
      if (v.K == 'a' && !(v.P.Base == 'p' && v.P.Deep == 0)) Address(v);
      if (v.K == 'f') return "function";
      if (p == Prim.Bool && PrimOf(v) is not (Prim.Bool or Prim.None)) Add("op", "_ == 0").Sign = 2;
      else if (v.Test?.K == "op") v.Test.Sign = v.Neg ? 2 : 1;
      return "_";
    }
    switch (v.K) {
      case 'b': Box(v); return "_";
      case 'T': Add("typeof", Class(v.T)); return "_";
      case 't': Add("typeof", Class(v.T)); Made(World.Core("System.RuntimeTypeHandle"), ("m_type", "_")); return "_";
      case 'a': Address(v); return "_";
    }
    return v.Lit switch { '0' => "null", 's' => "text", 'z' => "zero", 'n' => Number(v.Prim, v.N), _ => "_" };
  }
  /// A struct that the translator puts together by itself, field by field.
  void Made(Ty t, params (string, string)[] fields) { Add("zero", "copy"); foreach (var (n, v) in fields) Access("store", new Place { Base = 'v', T = t }.Add(t, t.Def.Fields.Find(f => f.Name == n), tables), v, false); }
  static bool Real(Prim p) => p.Real();
  void Box(Val v) { string c = Use(v.In, v.T); Add("box", Class(v.T.Nullable ?? v.T)); Constant("box", v.In, c); }
  void Address(Val v) { if (v.P.Deep > 0 || v.P.Static != null) Access("address", v.P, "_", false); }
  /// A constant, with who gets it.
  void Constant(string who, Val v, string c) {
    if (c == "_") return;
    if (c == "text") Add("text", $"{who} {Facts_.Quote(v.S)}"); else if (c == "null") Add("null", who); else if (c == "zero") Add("zero", who); else if (c == "function") Add("function", who); else Add("number", $"{who} {c}");
  }
  void Value(string who, Val v, Ty want) => Constant(who, v, Use(v, want));
  /// A class as the program knows it: by its number, or from the types that its caller gives.
  public static string Class(Ty t) => t.Shared ? "?" : t.Exact;
  Fact Access(string k, Place p, string value, bool isVolatile) {
    var f = Add(k);
    f.Base = p.Base; f.Value = value; f.Sure = p.Base is 'v' or 's' or 'l' || p.This; f.Volatile = isVolatile; f.Letter = Letter(p.T);
    if (p.Static != null) { f.Static = p.Static.Id + "|" + p.StaticOwner.Exact; f.Vague = Tables.Twice(p.StaticOwner); f.StaticField = p.Static; f.StaticOwner = p.StaticOwner; f.Off = p.Off; f.Base = 's'; }
    else { f.Off = p.Off; f.Known = p.Known; f.Open = p.Open; if (p.Last != null) { f.Deep = p.Deep; f.Field = Tables.FieldName(p.Last); f.T = "." + Tables.LocalName(p.Last); } }
    return f;
  }
  public static char Letter(Ty t) => t.K == Kind.ByRef ? 'A' : t.Number switch { Prim.Bool => 'Z', Prim.Char or Prim.U2 => 'C', Prim.I1 => 'B', Prim.U1 => 'Y', Prim.I2 => 'S', Prim.I4 => 'I', Prim.U4 => 'U', Prim.I8 or Prim.I => 'J', Prim.U8 or Prim.U => 'Q', Prim.R4 => 'F', Prim.R8 => 'D', _ => t.IsRef ? 'L' : '.' };
  Ty Plain(Ty t) => t.K is Kind.Ptr or Kind.Fn || t.Number is Prim.None or Prim.Void ? t : Type(t.Number);

  Val Load(Place p, bool v) {
    if (p.Last != null && p.LastOwner.K == Kind.Def && p.LastOwner.Def.Name == "MethodTable" && p.Deep == 1 && p.Base is 'p' or 'l' && p.Last != null && tables.Hand.TryGetValue(p.LastOwner.Def.Full + "." + p.Last.Name, out var h)) { Add("call", h); return Val.Of(Plain(p.T)); }
    if (p.Base == 'v' && p.Deep == 0) return Val.Of(Plain(p.T));
    var f = Access("load", p, "_", v);
    // An address in a `ref` field stays one, so that it keeps its object.
    return p.T.K == Kind.ByRef ? At(new Place { Base = 'l', T = p.T.Args[0] }) : Val.Of(Plain(p.T), f);
  }
  void Store(Place p, Val x, bool v) {
    string c = Use(x, p.T);
    writes1.Add(block);
    if (p.Base == 'v' && p.Deep == 0) {
      int n = Facts.Count; Constant("copy", x, c);
      if (Facts.Count > n) { Facts[n].Var = p.Var; Facts[n].Again = backs.Exists(b => b.From >= now && b.To <= now) || firsts.GetValueOrDefault(p.Var, now) < now; }
      if (p.Var >= 0) stored.Add((p.Var, x));
      return;
    }
    Access("store", p, c, v);
    if (c == "text") Add("text", "store " + Facts_.Quote(x.S));
  }
  Val Pop() { if (stack.Count == 0) throw new Exception($"nothing on the stack at {now:x}"); var v = stack[^1]; stack.RemoveAt(stack.Count - 1); return v; }
  void Push(Val v) => stack.Add(v);
  void Push(Ty t) => stack.Add(Val.Of(Plain(t)));
  bool IsRef(Val v) => v.K is 'b' or 'T' || v.K == 'o' && (v.Lit is '0' or 's' || v.T.IsRef);
  Prim PrimOf(Val v) => v.K == 'o' && v.T.Number != Prim.None ? v.T.Number : Prim.None;

  Place Field(Val v, Ty owner, FDef f) {
    // A number is its own only field.
    if (owner.Number != Prim.None) return v.K == 'a' ? v.P : v.T.Number == owner.Number && v.T.K != Kind.Ptr ? new Place { Base = 'v', T = owner } : new Place { Base = 'p', T = owner };
    if (v.K == 'a') return v.P.Add(owner, f, tables);
    if (owner.IsRef) { Use(v, owner); return new Place { Base = 'o', T = owner, This = IsThis(v) }.Add(owner, f, tables); }
    return new Place { Base = v.K == 'o' && v.T.Number != Prim.None ? 'p' : 'v', T = owner }.Add(owner, f, tables);
  }
  /// Whether this is the object that the method is called for, which is never null.
  bool IsThis(Val v) => v.K == 'o' && v.Arg0;
  /// What an address on the stack leads to.
  Place Deref(Val v, Ty want) {
    if (v.K == 'a') {
      var w = want ?? v.P.T;
      if (w == v.P.T || Plain(w) == Plain(v.P.T) || w.IsRef && v.P.T.IsRef) return v.P;
      Use(v, Ty.ByRef(w));
      return new Place { Base = 'l', T = w };
    }
    return new Place { Base = 'p', T = want ?? (v.T.K == Kind.Ptr ? v.T.Args[0] : Obj) };
  }

  Val Binary(ILOpCode op, Val a, Val b) {
    bool exact = op is ILOpCode.Add_ovf or ILOpCode.Add_ovf_un or ILOpCode.Sub_ovf or ILOpCode.Sub_ovf_un or ILOpCode.Mul_ovf or ILOpCode.Mul_ovf_un, un = op is ILOpCode.Add_ovf_un or ILOpCode.Sub_ovf_un or ILOpCode.Mul_ovf_un or ILOpCode.Div_un or ILOpCode.Rem_un or ILOpCode.Shr_un;
    string o = op switch { ILOpCode.Add or ILOpCode.Add_ovf or ILOpCode.Add_ovf_un => "+", ILOpCode.Sub or ILOpCode.Sub_ovf or ILOpCode.Sub_ovf_un => "-", ILOpCode.Mul or ILOpCode.Mul_ovf or ILOpCode.Mul_ovf_un => "*", ILOpCode.Div or ILOpCode.Div_un => "/", ILOpCode.Rem or ILOpCode.Rem_un => "%", ILOpCode.And => "&", ILOpCode.Or => "|", ILOpCode.Xor => "^", ILOpCode.Shl => "<<", _ => ">>" };
    if (a.K == 'a' && b.K == 'a' && o == "-") { Use(a, Ty.ByRef(a.T)); Use(b, Ty.ByRef(b.T)); Add("op", "between"); return Val.Of(Type(Prim.I)); }
    if (a.K == 'a' && a.P.Base != 'p' && o is "+" or "-" && a.K == 'a') {
      Use(a, Ty.ByRef(a.T));
      if (b.Lit == 'n') Add("number", $"move {(o == "-" ? -(long)Convert(b.N, b.Prim, Prim.I) : (long)Convert(b.N, b.Prim, Prim.I))}"); else Add("op", "move");
      return At(new Place { Base = 'l', T = a.T });
    }
    Prim p = PrimOf(a), q = PrimOf(b);
    if (p == Prim.None) p = Prim.U; if (q == Prim.None) q = Prim.U;
    var ptr = a.K == 'o' && a.T.K == Kind.Ptr ? a.T : b.K == 'o' && b.T.K == Kind.Ptr ? b.T : null;
    if (p == Prim.Bool && q == Prim.Bool && o is "&" or "|" or "^" && p == Prim.Bool && q == Prim.Bool) return Tested(Operation(o == "^" ? "==" : o, a, b, Prim.Bool), o == "^", a, b);
    bool shift = o is "<<" or ">>";
    Prim sp = Stacked(p), sq = Stacked(q);
    Prim k = shift ? sp : sp == Prim.R8 || sq == Prim.R8 ? Prim.R8 : sp == Prim.R4 || sq == Prim.R4 ? Prim.R4 : sp == Prim.I8 || sq == Prim.I8 ? Prim.I8 : Prim.I4;
    if (a.Lit == 'n' && b.Lit == 'n' && !exact && !k.Real() && o is not ("/" or "%")) {
      ulong x = Convert(a.N, a.Prim, k), y = Convert(b.N, b.Prim, k); int s = (int)(y & (k == Prim.I8 ? 63u : 31u));
      ulong r = o switch { "+" => x + y, "-" => x - y, "*" => x * y, "&" => x & y, "|" => x | y, "^" => x ^ y, "<<" => x << s, _ => un ? (k == Prim.I4 ? (uint)x : x) >> s : (ulong)((long)x >> s) };
      bool no = !exact && (Unsigned(p) || Unsigned(q));
      var t = no ? k == Prim.I4 ? Prim.U4 : Prim.U8 : p == Prim.I || q == Prim.I ? Prim.I : k;
      Hit("arithmetic on two constants is done by the translator");
      return Val.Num(t, Extend(t, r));
    }
    var did = Operation((exact ? "checked " : "") + o + (un && o != ">>" ? " unsigned" : ""), a, b, k);
    Ty type = ptr is not null && !shift && o is "+" or "-" && ptr is not null && !(o == "-" && a.T.Number == Prim.U && b.K == 'o' && b.T.K == Kind.Ptr) ? ptr : Type(k == Prim.I4 && !(sp == Prim.R8) && Unsigned(p) && (shift || Unsigned(q)) ? Prim.U4 : k == Prim.I8 ? Unsigned(p) || Unsigned(q) ? Prim.U : p == Prim.I || q == Prim.I ? Prim.I : Prim.I8 : k);
    return exact || o is "/" or "%" && !k.Real() ? Val.Of(type) : new Val { K = 'o', T = type, Src = did, From = new[] { a, b } };
  }
  static bool Unsigned(Prim p) => p is Prim.U4 or Prim.U8 or Prim.U;
  /// An operation with its constants. Their types do not matter here, only their values.
  Fact Operation(string o, Val a, Val b, Prim k) {
    string A(Val v) { if (v.K == 'a') Use(v, Ty.ByRef(v.T)); return v.Lit == 'n' ? Small(v, k) : v.Lit == '0' ? "0" : "_"; }
    return Add("op", $"{A(a)} {o} {A(b)}");
  }
  static string Small(Val v, Prim k) => v.Prim.Real() || k.Real() ? "real " + BitConverter.DoubleToUInt64Bits(v.Prim == Prim.R4 ? BitConverter.UInt32BitsToSingle((uint)v.N) : v.Prim == Prim.R8 ? BitConverter.UInt64BitsToDouble(v.N) : (double)(long)v.N) : k == Prim.Bool ? (v.N != 0 ? "1" : "0") : k == Prim.I4 ? ((int)v.N).ToString() : v.Prim == Prim.U4 ? ((long)(int)v.N).ToString() : ((long)v.N).ToString();

  /// A comparison: `=`, `<` or `>`, where `>=` counts as the opposite of `<`, because the branches can stand in either order.
  Val Compare(string c, bool un, Val a, Val b) {
    if (a.K == 'T' && b.K == 'T' && Same(a.T, b.T) is { } same) { Hit("which of two types it is, is known for each instance of generic code"); return Val.Truth(same == (c == "==")); }
    if (IsRef(a) || IsRef(b)) {
      bool eq = c == "==";
      if (a.Lit == '0' && b.Lit == '0') return Val.Truth(eq);
      foreach (var (x, y) in new[] { (a, b), (b, a) }) {
        if (y.Lit != '0') continue;
        if (x.K == 'b' && x.T.Nullable is null) { Drop(x); Hit("a value in a box is never null"); return Val.Truth(!eq); }
        if (x.K == 'b') { HasValue(x); return Val.Of(Bool); }
        if (x.K == 'T' || x.Lit == 's') return Val.Truth(!eq);
      }
      string A(Val v) => Use(v, Obj) is "null" ? "0" : "_";
      string l = A(a), r = A(b);
      if (l == "0") (l, r) = (r, l);
      return Tested(Add("op", $"{l} == {r}"), c != "==", a, b);
    }
    Prim p = PrimOf(a), q = PrimOf(b);
    if (p == Prim.Bool && a.Lit != 'n' && b.Lit == 'n' && b.N <= 1 && (c is "==" or "!=" || c == ">" && un && b.N == 0)) return new Val { K = 'o', T = Bool, From = new[] { a }, Test = a.Test ?? a.Src, Neg = a.Neg ^ (c == "==" && b.N == 0 || c == "!=" && b.N == 1) };
    if (a.Lit == 'n' && b.Lit == 'n' && !a.Prim.Real() && !b.Prim.Real()) {
      bool wide = Stacked(a.Prim) == Prim.I8 || Stacked(b.Prim) == Prim.I8;
      long x = (long)Convert(a.N, a.Prim, wide ? Prim.I8 : Prim.I4), y = (long)Convert(b.N, b.Prim, wide ? Prim.I8 : Prim.I4);
      int o = un ? wide ? ((ulong)x).CompareTo((ulong)y) : ((uint)x).CompareTo((uint)y) : x.CompareTo(y);
      Hit("a comparison of two constants is done by the translator");
      return Val.Truth(c switch { "==" => o == 0, "!=" => o != 0, "<" => o < 0, "<=" => o <= 0, ">" => o > 0, _ => o >= 0 });
    }
    Prim k = p.Real() || q.Real() ? Prim.R8 : Stacked(p) == Prim.I4 && Stacked(q) == Prim.I4 ? Prim.I4 : Prim.I8;
    string Side(Val v) { if (v.K == 'a') Use(v, Ty.ByRef(v.T)); return v.Lit == 'n' ? Small(v, k) : v.Lit == '0' ? "0" : "_"; }
    return Tested(Add("op", $"{Side(a)} {Order(c)} {Side(b)}"), c is "!=" or ">=" or "<=", a, b);
  }
  static Val Not(Val c) => new() { K = c.K, T = c.T, P = c.P, In = c.In, Src = c.Src, Var = c.Var, From = c.From, Arg0 = c.Arg0, Test = c.Test ?? c.Src, Neg = !c.Neg };
  static Val Tested(Fact f, bool neg, params Val[] from) { f.Left = from[0].Src ?? from[0].Test; return new() { K = 'o', T = Bool, Src = f, From = from, Test = f, Neg = neg }; }
  public static string Order(string c) => c switch { "==" or "!=" => "==", "<" or ">=" => "<", _ => ">" };
  void HasValue(Val boxed) { var f = boxed.T.Def.Fields.First(f => !f.IsStatic && f.Name == "hasValue"); Load(new Place { Base = 'v', T = boxed.T }.Add(boxed.T, f, tables), false); }
  static bool? Same(Ty a, Ty b) {
    if (a == b) return true;
    if (!a.Shared && !b.Shared || a.IsValue != b.IsValue) return false;
    if (a.K != Kind.Def || b.K != Kind.Def) return null;
    if (a.Def != b.Def) return false;
    bool? r = null;
    for (int i = 0; i < a.Args.Length && i < b.Args.Length; i++) if (Same(a.Args[i], b.Args[i]) == false) r = false;
    return r;
  }
  /// The value as a condition.
  Val Condition(Val v) {
    if (v.K == 'b') { if (v.T.Nullable is null) { Drop(v); Hit("a value in a box is never null"); return Val.Truth(true); } HasValue(v); return Val.Of(Bool); }
    if (v.K == 'T' || v.Lit == 's') return Val.Truth(true);
    if (IsRef(v)) return Compare("!=", false, v, Val.Null);
    if (v.Lit == 'n' && !v.Prim.Real()) return Val.Truth(v.N != 0);
    if (PrimOf(v) != Prim.Bool) { if (v.K == 'a') Use(v, Ty.ByRef(v.T)); return Tested(Add("op", "_ == 0"), true, v); }
    return v;
  }

  // ---- initializers of classes

  /// The initializer runs when the first static method or constructor is called, and not just before a static field is used.
  static bool Exactly(Ty t) => t.K == Kind.Def && t.Def.Starter != null && !t.Def.BeforeFieldInit;
  void Start(Ty t) => Add("start", Class(t)).May = "";
  /// Somebody uses a static field. The methods of a class whose initializer runs at an exact time know that it has run.
  void StartField(Ty t) { if (t.Def.Starter != null && !(m.Owner == t && (m.D.Name == ".cctor" || Exactly(t) && !t.IsValue && !t.IsInterface))) Start(t); }

  // ---- the instructions

  Ty TypeAt(int token) => m.D.Mod.Type(MetadataTokens.EntityHandle(token)).With(m.Owner.Args, m.Args);
  (Ty, FDef) FieldAt(int token) { var (o, f) = m.D.Mod.Field(MetadataTokens.EntityHandle(token)); return (o.With(m.Owner.Args, m.Args), f); }
  object MethodAt(int token) {
    var x = m.D.Mod.Method(MetadataTokens.EntityHandle(token));
    if (x is ArrayMeth a) return new ArrayMeth { Array = a.Array.With(m.Owner.Args, m.Args), Name = a.Name, Params = a.Params.Select(p => p.With(m.Owner.Args, m.Args)).ToArray(), Ret = a.Ret.With(m.Owner.Args, m.Args) };
    return x is Meth r ? r.With(m.Owner.Args, m.Args) : throw new Exception($"no method {token:x}");
  }
  int next;     // where the block behind this one begins
  void One(int b) {
    block = b; stack = new(entry[b]);
    // Objects of structs can be there without a constructor.
    if (b == 0 && !m.D.IsStatic && m.D.Name != ".ctor" && (m.Owner.IsValue || m.Owner.IsInterface) && Exactly(m.Owner)) Start(m.Owner);
    // Something in here can throw, so the handlers around it can run.
    foreach (var h in body.Handlers) if (h.Try <= at[b] && at[b] < h.TryEnd) {
      if (h.Filter >= 0) Reach(starts[h.Filter], new() { Val.Of(Obj) });
      Reach(starts[h.At], h.Kind switch { ExceptionRegionKind.Catch => new() { Val.Of(h.Type.With(m.Owner.Args, m.Args)) }, ExceptionRegionKind.Filter => new() { Val.Of(Obj) }, _ => new() });
    }
    next = b + 1 < at.Length ? at[b + 1] : body.Size;
    int k = body.Code.FindIndex(i => i.At == at[b]);
    bool isVolatile = false; Ty constrained = null; bool isReadonly = false;
    for (; ; k++) {
      if (k >= body.Code.Count) throw new Exception("the code ends without an end");
      var i = body.Code[k];
      if (i.At >= next) { onlyTo[b] = b + 1; Jump(b + 1); return; }
      now = i.At; reached[k] = true;
      switch (i.Op) {
        case ILOpCode.Volatile: isVolatile = true; continue;
        case ILOpCode.Constrained: constrained = TypeAt(i.Token); continue;
        case ILOpCode.Readonly: isReadonly = true; continue;
        case ILOpCode.Nop or ILOpCode.Unaligned or ILOpCode.Tail or (ILOpCode)0xfe19 or ILOpCode.Break: continue;
      }
      bool end = Step(i, isVolatile, constrained, isReadonly);
      isVolatile = false; constrained = null; isReadonly = false;
      if (end || Stuck != null) return;
    }
  }
  readonly List<(int Block, Val On, int Yes, int No)> branches = new();
  /// For each block, where it goes on if there is only one way, and whether it writes to a variable. What else it does is in `Facts`.
  readonly Dictionary<int, int> onlyTo = new(); readonly HashSet<int> writes1 = new();
  /// Conditions whose two ways lead to the same place. Nothing depends on them, so what they compute is not needed. What they call still is.
  void Idle() {
    var busy = new HashSet<int>(writes1);
    var gone = new HashSet<int>();
    for (bool more = true; more;) {
      more = false;
      var acts = new HashSet<int>(busy);
      foreach (var f in Facts) if (f.May == null && f.Block >= 0) acts.Add(f.Block);
      int End(int b) { for (int n = 0; n < 50 && !acts.Contains(b) && onlyTo.TryGetValue(b, out int t); n++) b = t; return b; }
      foreach (var (b, c, x, y) in branches) if (!gone.Contains(b) && End(x) == End(y)) { gone.Add(b); Drop(c); onlyTo[b] = x; more = true; Hit("nothing depends on a condition whose two ways lead to the same place"); }
    }
  }
  /// For each condition: what it comes from, and what the program does first on each of the two ways. Null if that is not known.
  public IEnumerable<(Fact Test, bool Neg, HashSet<string> Yes, HashSet<string> No)> Tests() {
    var by = Facts.Where(f => f.Block >= 0 && Compared(f)).GroupBy(f => f.Block).ToDictionary(g => g.Key, g => g.ToList());
    HashSet<string> First(int b) {
      var r = new HashSet<string>();
      for (int n = 0; n < 50; n++) { if (by.TryGetValue(b, out var l)) { r.UnionWith(l.Select(f => f.Text)); if (l.Exists(f => f.May == null)) return r; } if (End(b) is { } end) { r.Add(end); return r; } if (!onlyTo.TryGetValue(b, out b)) return null; }
      return null;
    }
    string End(int b) { int next = b + 1 < at.Length ? at[b + 1] : body.Size; return body.Code[body.Code.FindLastIndex(i => i.At < next)].Op switch { ILOpCode.Ret => "return", ILOpCode.Endfinally => "end of finally", _ => null }; }
    foreach (var (_, c, x, y) in branches) yield return (c.Test ?? c.Src, c.Neg, First(x), First(y));
  }
  /// Facts that look the same on both sides without more.
  public static bool Compared(Fact f) => f.K switch {
    "call" or "virtual" or "new" or "invoke" or "delegate" or "text" or "number" or "op" or "throw" or "rethrow" or "cast" or "as" or "box" or "unbox" or "newarr" or "switch" or "typeof" or "length" or "element" or "set element" => !f.T.StartsWith("copy"),
    "null" or "zero" => f.T == "return", _ => false };
  bool Branch(Val c, int to) {
    if (c.Lit == 'n') { int t = c.N != 0 ? starts[to] : block + 1; onlyTo[block] = t; Jump(t); return true; }
    branches.Add((block, c, starts[to], block + 1));
    Jump(starts[to]); Jump(block + 1);
    return true;
  }
  bool Goto(int to) { onlyTo[block] = starts[to]; Jump(starts[to]); return true; }
  static Prim ElementOf(ILOpCode o) => o switch {
    ILOpCode.Ldelem_i1 or ILOpCode.Stelem_i1 or ILOpCode.Ldind_i1 or ILOpCode.Stind_i1 => Prim.I1, ILOpCode.Ldelem_u1 or ILOpCode.Ldind_u1 => Prim.U1, ILOpCode.Ldelem_i2 or ILOpCode.Stelem_i2 or ILOpCode.Ldind_i2 or ILOpCode.Stind_i2 => Prim.I2, ILOpCode.Ldelem_u2 or ILOpCode.Ldind_u2 => Prim.U2,
    ILOpCode.Ldelem_i4 or ILOpCode.Stelem_i4 or ILOpCode.Ldind_i4 or ILOpCode.Stind_i4 => Prim.I4, ILOpCode.Ldelem_u4 or ILOpCode.Ldind_u4 => Prim.U4, ILOpCode.Ldelem_i8 or ILOpCode.Stelem_i8 or ILOpCode.Ldind_i8 or ILOpCode.Stind_i8 => Prim.I8,
    ILOpCode.Ldelem_i or ILOpCode.Stelem_i or ILOpCode.Ldind_i or ILOpCode.Stind_i => Prim.I, ILOpCode.Ldelem_r4 or ILOpCode.Stelem_r4 or ILOpCode.Ldind_r4 or ILOpCode.Stind_r4 => Prim.R4, ILOpCode.Ldelem_r8 or ILOpCode.Stelem_r8 or ILOpCode.Ldind_r8 or ILOpCode.Stind_r8 => Prim.R8, _ => Prim.None };
  /// What the elements of an array are: what the array is known to have, or else what the instruction says.
  Ty Element(Val a, Prim said) => a.K == 'o' && a.T.K == Kind.Array ? a.T.Args[0] : said == Prim.None ? Obj : Type(said);
  Val Variable(Place p, bool isLent) {
    if (isLent) return At(new Place { Base = 'v', T = p.T.Args[0] });
    return p.T.K == Kind.ByRef ? At(new Place { Base = 'l', T = p.T.Args[0] }) : Val.Of(Plain(p.T));
  }

  bool Step(Ins i, bool isVolatile, Ty constrained, bool isReadonly) {
    var op = i.Op; ends = false;
    int n;
    switch (op) {
      case >= ILOpCode.Ldarg_0 and <= ILOpCode.Ldarg_3: n = op - ILOpCode.Ldarg_0; goto arg;
      case ILOpCode.Ldarg or ILOpCode.Ldarg_s: n = (int)i.N;
      arg: Push(Variable(new Place { T = args[n] }, lent[n])); stack[^1].Arg0 = n == 0 && !m.D.IsStatic; stack[^1].Arg = n; break;
      case ILOpCode.Ldarga or ILOpCode.Ldarga_s: n = (int)i.N; Push(At(new Place { Base = 'v', T = args[n], Arg = n })); break;
      case ILOpCode.Starg or ILOpCode.Starg_s: n = (int)i.N; Store(new Place { Base = 'v', T = args[n] }, Pop(), false); break;
      case >= ILOpCode.Ldloc_0 and <= ILOpCode.Ldloc_3 or ILOpCode.Ldloc or ILOpCode.Ldloc_s: n = Local(i, out _); Push(Variable(new Place { T = locals[n] }, false)); if (stack[^1].K == 'o') stack[^1].Var = n; break;
      case ILOpCode.Ldloca or ILOpCode.Ldloca_s: n = (int)i.N; Push(At(new Place { Base = 'v', T = locals[n], Var = n })); break;
      case >= ILOpCode.Stloc_0 and <= ILOpCode.Stloc_3 or ILOpCode.Stloc or ILOpCode.Stloc_s: n = Local(i, out _); Store(new Place { Base = 'v', T = locals[n], Var = n }, Pop(), false); break;
      case ILOpCode.Ldnull: Push(Val.Null); break;
      case >= ILOpCode.Ldc_i4_m1 and <= ILOpCode.Ldc_i4_8: Push(Val.Num(Prim.I4, (ulong)((long)op - (long)ILOpCode.Ldc_i4_0))); break;
      case ILOpCode.Ldc_i4 or ILOpCode.Ldc_i4_s: Push(Val.Num(Prim.I4, (ulong)i.N)); break;
      case ILOpCode.Ldc_i8: Push(Val.Num(Prim.I8, (ulong)i.N)); break;
      case ILOpCode.Ldc_r4: Push(Val.Num(Prim.R4, (ulong)i.N)); break;
      case ILOpCode.Ldc_r8: Push(Val.Num(Prim.R8, (ulong)i.N)); break;
      case ILOpCode.Ldstr: Push(Val.Text(m.D.Mod.Md.GetUserString(MetadataTokens.UserStringHandle(i.Token & 0xffffff)))); break;
      case ILOpCode.Dup: {
        var v = Pop();
        if (v.K == 'b') { Box(v); v = Val.Of(Obj); }
        v = new Val { K = v.K, T = v.T, P = v.P, F = v.F, Virt = v.Virt, D = v.D, In = v.In, Lit = v.Lit, Prim = v.Prim, N = v.N, S = v.S };
        Push(v); Push(v); break;
      }
      case ILOpCode.Pop: Drop(Pop()); break;
      case ILOpCode.Br or ILOpCode.Br_s: return Goto(i.To[0]);
      case ILOpCode.Brtrue or ILOpCode.Brtrue_s: return Branch(Condition(Pop()), i.To[0]);
      case ILOpCode.Brfalse or ILOpCode.Brfalse_s: { var c = Condition(Pop()); return Branch(c.Lit == 'n' ? Val.Truth(c.N == 0) : Not(c), i.To[0]); }
      case >= ILOpCode.Beq_s and <= ILOpCode.Blt_un_s or >= ILOpCode.Beq and <= ILOpCode.Blt_un: {
        int x = op >= ILOpCode.Beq ? op - ILOpCode.Beq : op - ILOpCode.Beq_s;
        var b = Pop(); var a = Pop();
        return Branch(Compare(new[] { "==", ">=", ">", "<=", "<", "!=", ">=", ">", "<=", "<" }[x], x > 5, a, b), i.To[0]);
      }
      case ILOpCode.Switch: {
        var v = Pop();
        if (v.Lit == 'n') { ulong x = Stacked(v.Prim) == Prim.I4 ? (uint)v.N : v.N; Hit("a `switch` on a constant"); return Goto(x < (ulong)i.To.Length ? i.To[x] : next); }
        // Which numbers go to one place, without those that go where all others go.
        var l = Enumerable.Range(0, i.To.Length).Where(x => i.To[x] != next).GroupBy(x => i.To[x]).Select(g => string.Join("|", g)).OrderBy(g => g, StringComparer.Ordinal);
        Add("switch", string.Join(" ", l));
        foreach (int t in i.To) Jump(starts[t]);
        Jump(block + 1);
        return true;
      }
      case ILOpCode.Ret: if (!m.Ret.Is("System.Void")) Value("return", Pop(), m.Ret); return true;
      case ILOpCode.Throw: { var v = Pop(); Use(v, Obj); Add("throw"); return true; }
      case ILOpCode.Rethrow: Add("rethrow"); return true;
      case ILOpCode.Leave or ILOpCode.Leave_s: stack.Clear(); onlyTo[block] = starts[i.To[0]]; ways[starts[i.To[0]]] = ways.GetValueOrDefault(starts[i.To[0]]) + 1; Reach(starts[i.To[0]], new()); return true;
      case ILOpCode.Endfinally: return true;
      case ILOpCode.Endfilter: Condition(Pop()); return true;
      case ILOpCode.Add or ILOpCode.Sub or ILOpCode.Mul or ILOpCode.Div or ILOpCode.Div_un or ILOpCode.Rem or ILOpCode.Rem_un or ILOpCode.And or ILOpCode.Or or ILOpCode.Xor or ILOpCode.Shl or ILOpCode.Shr or ILOpCode.Shr_un
        or ILOpCode.Add_ovf or ILOpCode.Add_ovf_un or ILOpCode.Mul_ovf or ILOpCode.Mul_ovf_un or ILOpCode.Sub_ovf or ILOpCode.Sub_ovf_un: {
        var b = Pop(); var a = Pop();
        // `Clear` counts what it has to clear in addresses of 8 bytes. Here a reference takes four.
        if (op is ILOpCode.Div or ILOpCode.Div_un && b.Lit == 'n' && b.N == 8 && m.D.Name == "Clear" && m.Owner.Def.Full is "System.Array" or "System.Span`1" && b.Lit == 'n') { b = Val.Num(b.Prim, 4); Hit("a reference takes 4 bytes, not 8"); }
        Push(Binary(op, a, b)); break;
      }
      case ILOpCode.Neg or ILOpCode.Not: {
        var v = Pop(); var p = PrimOf(v) == Prim.None ? Prim.U : Stacked(PrimOf(v));
        if (v.Lit == 'n' && !p.Real()) { ulong x = Convert(v.N, v.Prim, p); Push(Val.Num(p, Extend(p, op == ILOpCode.Neg ? 0 - x : ~x))); } else { if (v.K == 'a') Use(v, Ty.ByRef(v.T)); Add("op", op == ILOpCode.Neg ? "- _" : "~ _"); Push(Type(p)); }
        break;
      }
      case ILOpCode.Ceq: { var b = Pop(); var a = Pop(); Push(Compare("==", false, a, b)); break; }
      case ILOpCode.Cgt or ILOpCode.Cgt_un: { var b = Pop(); var a = Pop(); Push(Compare(">", op == ILOpCode.Cgt_un, a, b)); break; }
      case ILOpCode.Clt or ILOpCode.Clt_un: { var b = Pop(); var a = Pop(); Push(Compare("<", op == ILOpCode.Clt_un, a, b)); break; }
      case ILOpCode.Ckfinite: { Pop(); Add("op", "finite"); Push(Type(Prim.R8)); break; }
      case ILOpCode.Conv_r_un: { var v = Pop(); var s = Stacked(PrimOf(v)) == Prim.I4 ? Prim.U4 : Prim.U8; if (v.Lit == 'n') Push(Val.Num(Prim.R8, Convert(Convert(v.N, v.Prim, s), s, Prim.R8))); else Push(Type(Prim.R8)); break; }
      case ILOpCode.Conv_i1 or ILOpCode.Conv_i2 or ILOpCode.Conv_i4 or ILOpCode.Conv_i8 or ILOpCode.Conv_r4 or ILOpCode.Conv_r8 or ILOpCode.Conv_u1 or ILOpCode.Conv_u2 or ILOpCode.Conv_u4 or ILOpCode.Conv_u8 or ILOpCode.Conv_i or ILOpCode.Conv_u: Conv(op, Pop()); break;
      case >= ILOpCode.Conv_ovf_i1_un and <= ILOpCode.Conv_ovf_u_un or ILOpCode.Conv_ovf_i1 or ILOpCode.Conv_ovf_i2 or ILOpCode.Conv_ovf_i4 or ILOpCode.Conv_ovf_i8 or ILOpCode.Conv_ovf_u1 or ILOpCode.Conv_ovf_u2 or ILOpCode.Conv_ovf_u4 or ILOpCode.Conv_ovf_u8 or ILOpCode.Conv_ovf_i or ILOpCode.Conv_ovf_u: ConvExact(op, Pop()); break;
      case >= ILOpCode.Ldind_i1 and <= ILOpCode.Ldind_ref: Push(Load(Deref(Pop(), ElementOf(op) is var p1 && p1 == Prim.None ? null : Type(p1)), isVolatile)); break;
      case >= ILOpCode.Stind_ref and <= ILOpCode.Stind_r8 or ILOpCode.Stind_i: { var x = Pop(); var v = Pop(); Store(Deref(v, ElementOf(op) is var p2 && p2 == Prim.None ? null : Type(p2)), x, isVolatile); break; }
      case ILOpCode.Ldobj: Push(Load(Deref(Pop(), TypeAt(i.Token)), isVolatile)); break;
      case ILOpCode.Stobj: { var x = Pop(); Store(Deref(Pop(), TypeAt(i.Token)), x, isVolatile); break; }
      case ILOpCode.Cpobj: { var from = Pop(); var to = Pop(); var t = TypeAt(i.Token); var v = Load(Deref(from, t), false); Store(Deref(to, t), v, false); break; }
      case ILOpCode.Initobj: { var p = Deref(Pop(), TypeAt(i.Token)); if (p.Base == 'v' && p.Var >= 0) dropped[p.Var] = dropped.GetValueOrDefault(p.Var) + 1; Store(p, Zero(p.T), false); break; }
      case ILOpCode.Ldfld or ILOpCode.Ldflda or ILOpCode.Ldsfld or ILOpCode.Ldsflda: {
        var (o, f) = FieldAt(i.Token);
        var v = op is ILOpCode.Ldfld or ILOpCode.Ldflda ? Pop() : null;
        if (f.IsStatic) {
          if (op is ILOpCode.Ldsfld or ILOpCode.Ldfld && ConstantField(o, f) is { } c) { Push(c); break; }
          StartField(o);
          if (f.Rva != 0) { Add("data", tables.Data(f)); var at = At(new Place { Base = 'l', T = f.Type }); Push(op is ILOpCode.Ldsfld ? Load(at.P, isVolatile) : at); break; }
          var s = new Place { Base = 's', T = f.Type.With(o.Args, null), Static = f, StaticOwner = o };
          Push(op is ILOpCode.Ldsfld or ILOpCode.Ldfld ? Load(s, isVolatile) : At(s));
        } else if (op == ILOpCode.Ldflda) Push(At(Field(v, o, f)));
        else if (v.Lit == 'z') Push(Zero(f.Type.With(o.Args, null)));
        else Push(Load(Field(v, o, f), isVolatile));
        break;
      }
      case ILOpCode.Stfld or ILOpCode.Stsfld: {
        var (o, f) = FieldAt(i.Token);
        var x = Pop(); var v = op == ILOpCode.Stfld ? Pop() : null;
        if (f.IsStatic) StartField(o);
        if (f.IsStatic) Store(new Place { Base = 's', T = f.Type.With(o.Args, null), Static = f, StaticOwner = o }, x, isVolatile); else Store(Field(v, o, f), x, isVolatile);
        break;
      }
      case ILOpCode.Newarr: { var t = TypeAt(i.Token); var v = Pop(); Value("newarr", v, Type(Prim.I)); Add("newarr", Class(Ty.Array(t))); Push(Ty.Array(t)); break; }
      case ILOpCode.Ldlen: Use(Pop(), Obj); Add("length"); Push(Int); break;
      case >= ILOpCode.Ldelem_i1 and <= ILOpCode.Ldelem_ref or ILOpCode.Ldelem: {
        var x = Pop(); var a = Pop(); var t = op == ILOpCode.Ldelem ? TypeAt(i.Token) : Element(a, ElementOf(op));
        Value("index", x, Type(Prim.I)); Use(a, Obj); Push(Val.Of(Plain(t), Add("element", Letter(t).ToString()))); break;
      }
      case >= ILOpCode.Stelem_i and <= ILOpCode.Stelem_ref or ILOpCode.Stelem: {
        var v = Pop(); var x = Pop(); var a = Pop(); var t = op == ILOpCode.Stelem ? TypeAt(i.Token) : Element(a, ElementOf(op));
        string c = Use(v, t);
        Value("index", x, Type(Prim.I)); Use(a, Obj); Add("set element", Letter(t).ToString()); Constant("element", v, c); break;
      }
      case ILOpCode.Ldelema: { var x = Pop(); var a = Pop(); var t = TypeAt(i.Token); Value("index", x, Type(Prim.I)); Use(a, Obj); Add("element address"); Push(At(new Place { Base = 'l', T = t })); break; }
      case ILOpCode.Box: { var t = TypeAt(i.Token); if (t.IsValue) Push(new Val { K = 'b', T = t, In = Pop() }); break; }
      case ILOpCode.Unbox: { var t = TypeAt(i.Token); Use(Pop(), Obj); Add("unbox", Class(t)); Push(At(new Place { Base = 'l', T = t })); break; }
      case ILOpCode.Unbox_any: {
        var t = TypeAt(i.Token);
        if (t.IsRef) { Cast(t); break; }
        var v = Pop();
        if (v.K == 'b' && v.T == t) { Hit("a value that goes into a box and out again"); Push(v.In); break; }
        Use(v, Obj); Add("unbox value", Class(t.Nullable ?? t)); Push(Val.Of(Plain(t))); break;
      }
      case ILOpCode.Castclass: Cast(TypeAt(i.Token)); break;
      case ILOpCode.Isinst: {
        var t = TypeAt(i.Token); t = t.Nullable ?? t;
        var v = Pop();
        if (v.K == 'b' && v.T.Nullable is null && (v.T.Fits(t) || !v.T.Shared && !t.Shared)) { Hit("what a value is, is known"); if (!v.T.Fits(t)) Drop(v); Push(v.T.Fits(t) ? v : Val.Null); break; }
        if (v.Lit == '0') { Push(Val.Null); break; }
        if (v.K == 'o' && v.T.IsRef && t.IsRef && v.T.Fits(t)) { Hit("a cast to what the value is known to be"); Push(new Val { K = 'o', T = t, Lit = v.Lit, S = v.S }); break; }
        Use(v, Obj); Push(Val.Of(t.IsValue ? Obj : t, Add("as", Class(t)))); break;
      }
      case ILOpCode.Sizeof: Size(TypeAt(i.Token)); break;
      case ILOpCode.Ldtoken: {
        var h = MetadataTokens.EntityHandle(i.Token);
        if (h.Kind is HandleKind.TypeDefinition or HandleKind.TypeReference or HandleKind.TypeSpecification) Push(new Val { K = 't', T = TypeAt(i.Token) });
        else if (h.Kind == HandleKind.FieldDefinition || h.Kind == HandleKind.MemberReference && m.D.Mod.Md.GetMemberReference((MemberReferenceHandle)h).GetKind() == MemberReferenceKind.Field) Push(new Val { K = 'd', T = Obj, D = FieldAt(i.Token).Item2 });
        else Push(new Val { K = 'm', T = Obj, F = (Meth)MethodAt(i.Token) });
        break;
      }
      case ILOpCode.Ldftn: Push(new Val { K = 'f', T = UInt, F = (Meth)MethodAt(i.Token) }); break;
      case ILOpCode.Ldvirtftn: Pop(); Push(new Val { K = 'f', T = UInt, F = (Meth)MethodAt(i.Token), Virt = true }); break;
      case ILOpCode.Call or ILOpCode.Callvirt: if (MethodAt(i.Token) is ArrayMeth am) ArrayCall(am, isReadonly); else Call((Meth)MethodAt(i.Token), op == ILOpCode.Callvirt, constrained); return ends;
      case ILOpCode.Newobj: New(MethodAt(i.Token)); return ends;
      case ILOpCode.Localloc: Value("room", Pop(), UInt); Add("room"); Push(UInt); break;
      case ILOpCode.Cpblk or ILOpCode.Initblk: Value("bytes", Pop(), Type(Prim.U4)); Value("bytes", Pop(), op == ILOpCode.Cpblk ? UInt : Type(Prim.U1)); Value("bytes", Pop(), UInt); Add(op == ILOpCode.Cpblk ? "copy bytes" : "fill bytes"); break;
      default: Add("gap"); ends = true; Hit($"a gap: {op}"); return true;
    }
    return false;
  }
  bool ends;
  Val Zero(Ty t) => t.Number is not (Prim.None or Prim.Void) ? Val.Num(t.Number, 0) is var z && t.K == Kind.Ptr ? new Val { K = 'o', T = t, Lit = 'n', Prim = Prim.U } : z : t.IsRef ? new Val { K = 'o', T = t, Lit = '0' } : new Val { K = 'o', T = t, Lit = 'z' };
  void Size(Ty t) { int n = tables.Size(t); if (n < 0) { Stuck = $"the size of {t}"; return; } if (t.IsRef) Hit("a reference takes 4 bytes, not 8"); Push(Val.Num(Prim.I4, (ulong)n)); }
  void Conv(ILOpCode op, Val v) {
    Prim to = op switch { ILOpCode.Conv_i1 => Prim.I1, ILOpCode.Conv_i2 => Prim.I2, ILOpCode.Conv_i4 => Prim.I4, ILOpCode.Conv_i8 => Prim.I8, ILOpCode.Conv_r4 => Prim.R4, ILOpCode.Conv_r8 => Prim.R8, ILOpCode.Conv_u1 => Prim.U1, ILOpCode.Conv_u2 => Prim.U2, ILOpCode.Conv_u4 => Prim.U4, ILOpCode.Conv_u8 => Prim.U8, ILOpCode.Conv_i => Prim.I, _ => Prim.U };
    if (v.Lit == '0') { Push(Val.Num(to, 0)); return; }
    if (v.Lit == 'n' && (!v.Prim.Real() || to.Real())) {
      // Without a sign, 32 bits get zeros in front of them.
      ulong x = Stacked(v.Prim) == Prim.I4 && to is Prim.U8 or Prim.U && Stacked(v.Prim) == Prim.I4 ? (uint)v.N : v.N;
      Push(Val.Num(to, Stacked(v.Prim) == Prim.I4 && to is Prim.U8 or Prim.U && Stacked(v.Prim) == Prim.I4 ? x : Convert(x, v.Prim, to))); return;
    }
    if (v.K == 'a') Use(v, Type(Prim.U));
    if (v.K == 'f') { Push(v); return; }
    Push(new Val { K = 'o', T = Type(to), Src = v.Src, From = v.From, Var = v.Var });
  }
  void ConvExact(ILOpCode op, Val v) {
    bool un = op >= ILOpCode.Conv_ovf_i1_un && op <= ILOpCode.Conv_ovf_u_un;
    Prim to = op.ToString().Replace("Conv_ovf_", "").Replace("_un", "") switch { "i1" => Prim.I1, "i2" => Prim.I2, "i4" => Prim.I4, "i8" => Prim.I8, "u1" => Prim.U1, "u2" => Prim.U2, "u4" => Prim.U4, "u8" => Prim.U8, "i" => Prim.I, _ => Prim.U };
    if (v.Lit == 'n' && !v.Prim.Real()) {
      bool narrow = Stacked(v.Prim) == Prim.I4;
      var x = un ? narrow ? (Int128)(uint)v.N : (Int128)v.N : narrow ? (Int128)(int)v.N : (Int128)(long)v.N;
      bool signed = to is Prim.I1 or Prim.I2 or Prim.I4 or Prim.I8 or Prim.I; int bits = to.Size() * 8;
      if (x >= (signed ? -(Int128.One << bits - 1) : 0) && x < Int128.One << (signed ? bits - 1 : bits)) { Push(Val.Num(to, (ulong)(x & ulong.MaxValue))); return; }
    }
    if (v.K == 'a') Use(v, Type(Prim.U));
    Prim from = PrimOf(v) == Prim.None ? Prim.U : PrimOf(v), f = from.Real() ? from : Stacked(from) == Prim.I4 ? un ? Prim.U4 : Prim.I4 : un ? Prim.U8 : Prim.I8;
    if (f.Blood() != to.Blood()) Add("op", $"fit {f.Blood()} {to.Blood()}");
    Push(Type(to));
  }
  void Cast(Ty t) {
    var v = Pop();
    if (v.K == 'b' && v.T.Nullable is null && v.T.Fits(t)) { Push(v); return; }
    if (v.Lit == '0') { Push(Val.Null); return; }
    if (v.K == 'o' && v.T.IsRef && v.T.Fits(t)) { Hit("a cast to what the value is known to be"); Push(new Val { K = 'o', T = t, Lit = v.Lit, S = v.S, Src = v.Src }); return; }
    if (v.K == 'T' && RType.Fits(t)) { Push(v); return; }
    Use(v, Obj); Add("cast", Class(t)); Push(t);
  }
  Val ConstantField(Ty o, FDef f) {
    Val v = (o.Def.Full, f.Name) switch { ("System.String", "Empty") => Val.Text(""), ("System.IntPtr", "Zero") => Val.Num(Prim.I, 0), ("System.UIntPtr", "Zero") => Val.Num(Prim.U, 0), ("System.BitConverter", "IsLittleEndian") => Val.Truth(true), _ => null };
    if (v == null || !o.Def.Mod.IsCore) return null;
    Hit($"a constant: {o.Def.Full}.{f.Name}");
    return v;
  }

  // ---- calls

  void ArrayCall(ArrayMeth a, bool isReadonly) {
    var e = a.Array.Args[0];
    if (a.Array.K != Kind.Multi) { Add("gap"); ends = true; return; }
    var x = a.Name == "Set" ? Pop() : null;
    string c = x == null ? "_" : Use(x, e);
    for (int i = 0; i < a.Array.N; i++) Value("index", Pop(), Int);
    Use(Pop(), Obj);
    Add("element of several");
    var p = new Place { Base = 'l', T = e };
    if (a.Name == "Set") { var f = Access("store", p, c, false); f.Off = 0; if (c == "text") Add("text", "store " + Facts_.Quote(x.S)); } else if (a.Name == "Get") Push(Load(p, false)); else Push(At(p));
  }
  /// The name of a method on both sides: that of the function that somebody wrote for it, or its own with the types that matter.
  string Target(Meth t) => tables.HandFor(t.D) is { } h ? h : t.Canon;
  void New(object x) {
    if (x is ArrayMeth a) { for (int i = a.Params.Length - 1; i >= 0; i--) Value("newarr", Pop(), Int); Add("newarr", Class(a.Array)); Push(a.Array); return; }
    var c = (Meth)x; var t = c.Owner; var ps = c.Params;
    var vals = stack.GetRange(stack.Count - ps.Length, ps.Length); stack.RemoveRange(stack.Count - ps.Length, ps.Length);
    if (t.IsDelegate) {
      if (vals[1].K != 'f') { Add("gap"); ends = true; return; }
      // Who calls a delegate does not know which class has to be started. So that happens when it is made, as in front of a call.
      if (vals[1].F.D.IsStatic && m.Owner != vals[1].F.Owner && Exactly(vals[1].F.Owner)) Start(vals[1].F.Owner);
      Value("delegate", vals[0], Obj);
      var (f, virt) = (vals[1].F, vals[1].Virt && vals[1].F.D.IsVirtual && !vals[1].F.Owner.IsValue);
      var fact = Add("delegate", $"{Class(t)} {(virt ? "virtual " + f.Canon : Target(f))}"); fact.Callee = f;
      Push(t); return;
    }
    if (t == Str) {
      // The methods named Ctor make the strings.
      var d = t.Def.Methods.First(y => y.Name == "Ctor" && y.Params.SequenceEqual(ps));
      Hit("`new string` calls a method named Ctor");
      if (!d.IsStatic) vals.Insert(0, Val.Null);
      Finish(new Meth(d, t), vals, false); return;
    }
    if (t.IsValue) {
      vals.Insert(0, At(new Place { Base = 'v', T = t }));
      Constant("copy", Zero(t), Use(Zero(t), t)); Facts[^1].May = "the place for a new struct begins with zeros";
      if (!Known(c, vals)) Finish(c, vals, false);
      Push(Val.Of(Plain(t))); return;
    }
    Arguments(c.Canon, vals, ps);
    { var f = Add("new", c.Canon); f.Callee = c; f.With = vals.Select(Name).ToArray(); }
    Push(t);
  }
  void Arguments(string who, List<Val> vals, Ty[] takes) { for (int i = 0; i < takes.Length; i++) Value($"{who}#{i}", vals[i], takes[i]); }
  /// The variable that a value is, or whose address it is.
  static string Name(Val v) => v.Lit != 0 ? null : v.K == 'a' ? v.P.Base == 'v' && v.P.Deep == 0 ? v.P.Var >= 0 ? "v" + v.P.Var : v.P.Arg >= 0 ? "a" + v.P.Arg : null : null : v.K != 'o' ? null : v.Var >= 0 ? "v" + v.Var : v.Arg >= 0 ? "a" + v.Arg : null;
  void Finish(Meth t, List<Val> vals, bool byClass) {
    string who = byClass ? t.Canon : Target(t);
    Arguments(who, vals, t.Takes);
    var f = Add(byClass ? "virtual" : "call", who); f.Callee = t; f.With = vals.Select(Name).ToArray();
    Result(t.Ret);
  }
  void Result(Ty t) { if (t.Is("System.Void")) return; var v = t.K == Kind.ByRef ? At(new Place { Base = 'l', T = t.Args[0] }) : Val.Of(Plain(t)); if (Facts.Count > 0 && Facts[^1].K is "call" or "virtual" or "invoke") v.Test = Facts[^1]; Push(v); }

  void Call(Meth t, bool virt, Ty constrained) {
    ends = false;
    var ps = t.Params;
    var vals = stack.GetRange(stack.Count - ps.Length, ps.Length); stack.RemoveRange(stack.Count - ps.Length, ps.Length);
    var self = t.D.IsStatic ? null : Pop();
    bool byClass = virt && t.D.IsVirtual;
    if (constrained is not null) {
      if (t.D.IsStatic) {
        var r = constrained.RunsStatic(t);
        if (r == null) { Add("gap"); ends = true; return; }
        t = r;
      } else {
        var p = Deref(self, constrained);
        if (constrained.IsRef) self = Load(p, false);
        else {
          byClass = false;
          var r = constrained.Runs(t);
          if (r == null) { Add("gap"); ends = true; return; }
          t = r;
          self = t.Owner == constrained ? At(p) : new Val { K = 'b', T = constrained, In = Load(p, false) };
        }
      }
    }
    if (self != null) vals.Insert(0, self);
    if (byClass) {
      if (self.K == 'b') {
        if (self.T.Nullable is null) {
          t = self.T.Runs(t) ?? throw new Exception($"{self.T} has no {t}"); byClass = false;
          Hit("the class of a value in a box is known, so the call is a direct one");
          if (t.Owner == self.T) { if (self.In.Lit != 0) Constant("copy", self.In, Use(self.In, self.T)); vals[0] = At(new Place { Base = 'v', T = self.T }); }
        }
      } else if (t.D.IsFinal || t.Owner.Def.Sealed) { byClass = false; Hit("nobody can override the method, so the call is a direct one"); }
    }
    if (Nothing(t)) { vals.ForEach(Drop); return; }
    if (t.D.Import != null) for (int i = 0; i < vals.Count; i++) if (vals[i].K == 'f') { Add("callback", vals[i].F.Canon); vals[i] = Val.Of(UInt); }
    if (tables.HandInside(m.D, t) is { } inside) { Arguments(inside, vals, t.Takes); Add("call", inside).Callee = t; Result(t.Ret); return; }
    if (Known(t, vals)) return;
    if (t.Owner.IsDelegate && t.D.Name == "Invoke") { Arguments("invoke", vals, t.Takes); Add("invoke", t.Owner.Canon); Result(t.Ret); return; }
    if ((t.D.IsStatic || t.D.Name == ".ctor") && m.Owner != t.Owner && Exactly(t.Owner)) Start(t.Owner);
    Finish(t, vals, byClass);
  }
  /// Methods that do nothing.
  bool Nothing(Meth t) {
    if (!t.Owner.Def.Mod.IsCore) return false;
    string n = t.D.Name, o = t.Owner.Def.Full;
    bool r = o == "System.Object" && n is ".ctor" or "Finalize" && o == "System.Object" || o is "System.ValueType" or "System.Enum" or "System.Attribute" && n == ".ctor" || o == "System.Gen2GcCallback" && n == "Register";
    if (r) Hit($"does nothing: {o}.{n}");
    return r;
  }

  /// Questions whose answer is the same each time here.
  Val Answer(Meth t) {
    var d = t.D; string o = d.Owner.Full, n = d.Name; var outer = d.Owner; while (outer.Outer != null) outer = outer.Outer;
    if (n == "get_IsSupported" && (outer.Ns.StartsWith("System.Runtime.Intrinsics.") || d.Owner.Name == "MetadataUpdater") || n == "get_IsHardwareAccelerated") { Hit("no special instructions of the processor: .NET's library has the same in plain code"); return Val.Truth(false); }
    Val v = (o, n) switch {
      ("System.Diagnostics.Tracing.EventSource", "IsEnabled" or "get_IsSupported") => Val.Truth(false),
      ("System.Runtime.InteropServices.Marshal", "get_SystemDefaultCharSize") => Val.Num(Prim.I4, 1),
      ("System.Threading.AutoreleasePool", "get_EnableAutoreleasePool") => Val.Truth(false),
      ("System.Threading.ThreadPool", "get_UseWindowsThreadPool") => Val.Truth(false),
      ("System.Globalization.GlobalizationMode", "get_UseNls") => Val.Truth(false),
      ("System.Globalization.CultureData", "get_ShouldUseUserOverrideNlsData") => Val.Truth(false),
      ("System.OperatingSystem", "IsBrowser" or "IsAndroid" or "IsIOS" or "IsTvOS" or "IsMacCatalyst" or "IsWasi" or "IsFreeBSD" or "IsWatchOS" or "IsWindows" or "IsMacOS") when d.Params.Length == 0 => Val.Truth(false),
      ("System.OperatingSystem", "IsLinux") => Val.Truth(true),
      _ => null };
    if (v != null) Hit($"the answer is always the same: {o}.{n}");
    return v;
  }
  /// What .NET's compiler for machine code knows by itself, and the translator does, too. True if this was one.
  bool Known(Meth t, List<Val> a) {
    var d = t.Owner.Def; string n = t.D.Name;
    if (d.Name == "SR" && d.Outer == null && d.Methods.Exists(x => x.Name == "GetResourceString")) {
      string key = n == "GetResourceString" && a.Count > 0 && a[0].Lit == 's' ? a[0].S : n.StartsWith("get_") ? n[4..] : "";
      if (tables.TextOf(d.Mod, key) is { } text) { Hit("a text from the library's own file stands where the program asks for it by its name"); Push(Val.Text(text)); return true; }
      if (n == "UsingResourceKeys") { Hit("SR.UsingResourceKeys is off"); Push(Val.Truth(false)); return true; }
    }
    if (tables.NamedTexts(m.D.Owner) is { } own) {
      if (n == "get_ResourceManager" && d == m.D.Owner) { Push(new Val { K = 'o', T = t.Ret, Lit = '0' }); return true; }
      if (d.Name == "ResourceManager" && n == "GetString" && a.Count > 1 && a[1].Lit == 's' && own.TryGetValue(a[1].S, out var text)) { a.ForEach(Drop); Hit("a text from the library's own file stands where the program asks for it by its name"); Push(Val.Text(text)); return true; }
    }
    if (!d.Mod.IsCore) return false;
    if (Answer(t) is { } yes) { a.ForEach(Drop); Push(yes); return true; }
    bool Did(string why) { Hit(why); return true; }
    string self = d.Full + "." + n, by = "done by the translator: " + self;
    switch (d.Full) {
      case "System.Runtime.CompilerServices.Unsafe": return Unsafe(n, t, a) && Did(by);
      case "System.Runtime.CompilerServices.RuntimeHelpers":
        switch (n) {
          case "IsReferenceOrContainsReferences": Push(Val.Truth(HasRefs(t.Args[0]))); return Did(by);
          case "IsBitwiseEquatable": Push(Val.Truth(t.Args[0].Number is not (Prim.None or Prim.R4 or Prim.R8))); return Did(by);
          case "IsKnownConstant": Push(Val.Truth(false)); return Did(by);
          case "RunClassConstructor": if (a[0].K != 't') return false; if (a[0].T.K == Kind.Def && a[0].T.Def.Starter != null) Start(a[0].T); return Did(by);
          case "InitializeArray": if (a[1].K != 'd') return false; Use(a[0], Obj); Add("fill", tables.Data(a[1].D)); return Did(by);
          case "CreateSpan": if (a[0].K != 'd') return false; Add("data", tables.Data(a[0].D)); Made(t.Ret, ("_reference", "_"), ("_length", Number(Prim.I4, (ulong)(Tables.DataSize(a[0].D) / tables.Size(t.Args[0]))))); Push(Val.Of(t.Ret)); return Did(by);
        }
        return false;
      case "System.Type":
        if (a.Count == 0) return false;
        if (n == "GetTypeFromHandle" && a[0].K == 't') { Push(new Val { K = 'T', T = a[0].T }); return true; }
        if (n is "op_Equality" or "op_Inequality" && a[0].K == 'T' && a[1].K == 'T') { Push(Compare(n == "op_Equality" ? "==" : "!=", false, a[0], a[1])); return true; }
        if (a[0].K != 'T') return false;
        if (n == "get_IsValueType") { Push(Val.Truth(a[0].T.IsValue)); return Did(by); }
        if (n == "get_IsEnum") { Push(Val.Truth(a[0].T.K == Kind.Def && a[0].T.Def.IsEnum)); return Did(by); }
        if (n == "get_TypeHandle") { Push(new Val { K = 't', T = a[0].T }); return true; }
        if (n is "IsAssignableFrom" or "IsAssignableTo" && a[1].K == 'T' && a[0].T.K == Kind.Def && a[1].T.K == Kind.Def) { Push(Val.Truth(n == "IsAssignableFrom" ? a[1].T.Fits(a[0].T) : a[0].T.Fits(a[1].T))); return Did(by); }
        return false;
      case "System.Reflection.Assembly": if (n == "GetExecutingAssembly" || n == "GetCallingAssembly" && m.D.IsPrivate) { Add("assembly", m.D.Mod.Name); Push(t.Ret); a.ForEach(Drop); return Did(by); } return false;
      case "System.RuntimeTypeHandle":
        if (n != "CreateInstanceForAnotherGenericParameter" || a.Exists(v => v.K != 'T') || a[0].T.K != Kind.Def) return false;
        Construct(Ty.Of(a[0].T.Def, a.Skip(1).Select(v => v.T).ToArray())); return Did(by);
      case "System.Object":
        if (n != "GetType") return false;
        if (a[0].K == 'b' && a[0].T.Nullable is null) { Push(new Val { K = 'T', T = a[0].T }); return Did(by); }
        Use(a[0], Obj); Add("class of"); Push(RType); return true;
      case "System.Array": if (n != "get_Length") return false; Use(a[0], Obj); Add("length"); Push(Int); return true;
      case "System.IntPtr" or "System.UIntPtr": if (n != "get_Size") return false; Push(Val.Num(Prim.I4, 8)); return Did(by);
      case "System.GC": if (n != "KeepAlive") return false; Use(a[0], Obj); return Did(by);
      case "System.Activator":
        if (n != "CreateInstance" || t.Args.Length != 1) return false;
        if (t.Args[0].Shared && t.Args[0].IsRef) { Push(Val.Null); return true; }
        if (t.Args[0].IsRef) Construct(t.Args[0]); else Push(Zero(t.Args[0]));
        return Did(by);
      case "System.Runtime.InteropServices.MemoryMarshal": if (n != "GetArrayDataReference" || t.Args.Length != 1) return false; Use(a[0], Obj); Add("first element"); Push(At(new Place { Base = 'l', T = t.Args[0] })); return true;
      case "System.Threading.Interlocked": if (n == "Exchange" && a[0].K == 'a' && a[0].P.Last?.Name == "_trimCallbackCreated") { Push(Val.Num(Prim.I4, 1)); return Did("the library never asks for a finalizer that drops arrays which it keeps"); } return false;
      case "System.Threading.Volatile":
        if (n == "Read") { Push(Load(Deref(a[0], t.Ret), true)); return true; }
        if (n == "Write") { Store(Deref(a[0], t.Params[1]), a[1], true); return true; }
        return false;
      case "System.Collections.Generic.ComparerHelpers":
        if (a.Count == 0 || a[0].K != 'T' || a[0].T.Shared || n is not ("CreateDefaultEqualityComparer" or "CreateDefaultComparer")) return false;
        Construct(n == "CreateDefaultEqualityComparer" ? Equality(a[0].T) : Ordering(a[0].T)); return Did(by);
    }
    return false;
  }
  bool HasRefs(Ty t) => t.IsRef || t.K == Kind.ByRef || t.Number == Prim.None && t.K == Kind.Def && t.Def.Fields.Exists(f => !f.IsStatic && HasRefs(f.Type.With(t.Args, null)));
  void Construct(Ty t) {
    var c = t.K == Kind.Def && (t.Def.Flags & System.Reflection.TypeAttributes.Abstract) == 0 ? t.Def.Methods.Find(x => x.Name == ".ctor" && x.Params.Length == 0) : null;
    if (c == null) { Add("gap"); ends = true; return; }
    var r = new Meth(c, t);
    Add("new", r.Canon).Callee = r;
    Push(t);
  }
  /// The class of `EqualityComparer<T>.Default`, as .NET chooses it in `ComparerHelpers`.
  static Ty Equality(Ty t) {
    Ty G(string n, params Ty[] a) => Ty.Of(World.Core("System.Collections.Generic." + n).Def, a);
    bool Has(Ty x) => x.Fits(Ty.Of(World.Core("System.IEquatable`1").Def, x));
    return t.Is("System.Byte") ? G("ByteEqualityComparer") : t == Str || Has(t) ? G("GenericEqualityComparer`1", t) : t.Nullable is { } u && Has(u) ? G("NullableEqualityComparer`1", u) : t.K == Kind.Def && t.Def.IsEnum ? G("EnumEqualityComparer`1", t) : G("ObjectEqualityComparer`1", t);
  }
  static Ty Ordering(Ty t) {
    Ty G(string n, params Ty[] a) => Ty.Of(World.Core("System.Collections.Generic." + n).Def, a);
    bool Has(Ty x) => x.Fits(Ty.Of(World.Core("System.IComparable`1").Def, x));
    return Has(t) ? G("GenericComparer`1", t) : t.Nullable is { } u && Has(u) ? G("NullableComparer`1", u) : t.K == Kind.Def && t.Def.IsEnum ? G("EnumComparer`1", t) : G("ObjectComparer`1", t);
  }

  /// Other ways to look at the same memory.
  bool Unsafe(string n, Meth t, List<Val> a) {
    var ts = t.Args;
    Val To(Ty x, Val v) { Use(v, Ty.ByRef(x)); return At(new Place { Base = 'l', T = x }); }
    Place Anywhere(Val v, Ty x) {
      if (v.K == 'a' && Plain(v.P.T) == Plain(x) && v.P.Base is not ('l' or 'p') || tables.Size(x) == 1) return Deref(v, x);
      if (v.K == 'a') Use(v, Type(Prim.U));
      return new Place { Base = 'p', T = x, Odd = true };
    }
    switch (n, a.Count) {
      case ("As", 1) when ts.Length == 1: Push(new Val { K = 'o', T = ts[0], Lit = a[0].Lit, S = a[0].S, Src = a[0].Src }); if (a[0].K != 'o') Use(a[0], Obj); return true;
      case ("As", 1): {
        var p = Deref(a[0], null);
        if (Plain(p.T) == Plain(ts[1]) || p.T.IsRef && ts[1].IsRef) Push(At(new Place { Base = p.Base, T = ts[1], Off = p.Off, Known = p.Known, Open = p.Open, Last = p.Last, LastOwner = p.LastOwner, Static = p.Static, StaticOwner = p.StaticOwner, Deep = p.Deep, Var = p.Var })); else Push(To(ts[1], At(p)));
        return true;
      }
      case ("AsRef", 1): if (a[0].K == 'a') Push(a[0]); else Push(To(ts[0], a[0])); return true;
      case ("AsPointer", 1): if (a[0].K == 'a') Use(a[0], Type(Prim.U)); Push(Ty.Ptr(World.Core("System.Void"))); return true;
      case ("SizeOf", 0): Size(ts[0]); return true;
      case ("NullRef", 0): Push(At(new Place { Base = 'l', T = ts[0] })); return true;
      case ("IsNullRef", 1): Use(a[0], Type(Prim.U)); Add("op", "_ == 0"); Push(Bool); return true;
      case ("AreSame", 2): foreach (var v in a) Use(v, Ty.ByRef(ts[0])); Add("op", "_ == _"); Push(Bool); return true;
      case ("IsAddressLessThan" or "IsAddressGreaterThan", 2): foreach (var v in a) Use(v, Type(Prim.U)); Add("op", n == "IsAddressLessThan" ? "_ < _" : "_ > _"); Push(Bool); return true;
      case ("Add" or "Subtract" or "AddByteOffset" or "SubtractByteOffset", 2): {
        bool back = n[0] == 'S'; int size = n.EndsWith("ByteOffset") ? 1 : tables.Size(ts[0]);
        if (size < 0) { Stuck = $"the size of {ts[0]}"; return true; }
        var k = a[1];
        if (!n.EndsWith("ByteOffset")) { if (k.Lit != 'n') k = Val.Of(Type(Prim.I)); k = Binary(ILOpCode.Mul, k, Val.Num(Prim.I, (ulong)size)); }
        if (a[0].K != 'a') { Push(Binary(back ? ILOpCode.Sub : ILOpCode.Add, a[0], k)); return true; }
        Use(a[0], Ty.ByRef(a[0].T));
        if (back) k = Binary(ILOpCode.Sub, Val.Num(Prim.I, 0), k);
        if (k.Lit == 'n') Add("number", "move " + (long)Convert(k.N, k.Prim, Prim.I)); else Add("op", "move");
        Push(At(new Place { Base = 'l', T = ts[0] })); return true;
      }
      case ("ByteOffset", 2): Use(a[0], Ty.ByRef(ts[0])); Use(a[1], Ty.ByRef(ts[0])); Add("op", "between"); Push(Type(Prim.I)); return true;
      case ("ReadUnaligned" or "Read", 1): Push(Load(Anywhere(a[0], ts[0]), false)); return true;
      case ("WriteUnaligned" or "Write", 2): Store(Anywhere(a[0], ts[0]), a[1], false); return true;
      case ("BitCast", 1): if (ts[0].Number == Prim.None || ts[1].Number == Prim.None) return false; Use(a[0], ts[0]); Push(Plain(ts[1])); return true;
      case ("SkipInit", 1): return true;
      case ("Unbox", 1): Use(a[0], Obj); Add("unbox", Class(ts[0])); Push(At(new Place { Base = 'l', T = ts[0] })); return true;
      case ("CopyBlockUnaligned" or "CopyBlock", 3): Value("bytes", a[2], Type(Prim.U4)); Value("bytes", a[0], UInt); Value("bytes", a[1], UInt); Add("copy bytes"); return true;
      case ("InitBlockUnaligned" or "InitBlock", 3): Value("bytes", a[2], Type(Prim.U4)); Value("bytes", a[0], UInt); Value("bytes", a[1], Type(Prim.U1)); Add("fill bytes"); return true;
    }
    return false;
  }

  // ---- handlers

  /// Each handler of a `try` that the method can get into.
  void Handlers() {
    foreach (var h in body.Handlers) {
      if (!starts.TryGetValue(h.Try, out int b) || entry[b] == null) { Hit("a `try` in code that is never reached"); continue; }
      now = h.At;
      var f = h.Kind switch { ExceptionRegionKind.Catch => Add("catch", h.Type.With(m.Owner.Args, m.Args) is var t && t.Is("System.Object") || t.Is("System.Exception") ? "all" : Class(t)), ExceptionRegionKind.Filter => Add("filter"), ExceptionRegionKind.Finally => Add("finally"), _ => Add("fault") };
      f.Block = starts[h.At];
      regions.Add((f, h));
    }
  }
  readonly List<(Fact, Handler)> regions = new();
  public List<(Fact Fact, Handler Handler)> Regions => regions;
}
