// What .NET's files define, read with .NET's own library for that (System.Reflection.Metadata): types, methods, fields, and which method a
// call reaches. Nothing here comes from the translator, which has a reader of its own.

using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Collections.Immutable;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Reflection.Metadata;
using System.Reflection.Metadata.Ecma335;
using System.Reflection.PortableExecutable;

/// The types that the processor knows.
enum Prim { None, Void, Bool, Char, I1, U1, I2, U2, I4, U4, I8, U8, R4, R8, I, U }
enum Kind { Def, Array, Multi, ByRef, Ptr, Var, MVar, Any, Fn, Missing }

static class Prims {
  static readonly string[] blood = { "", "()", "bool", "u16", "i8", "u8", "i16", "u16", "i32", "u32", "i64", "u64", "f32", "f64", "i64", "u64" };
  static readonly int[] sizes = { 0, 0, 1, 2, 1, 1, 2, 2, 4, 4, 8, 8, 4, 8, 8, 8 };
  public static string Blood(this Prim p) => blood[(int)p];
  public static int Size(this Prim p) => sizes[(int)p];
  public static bool Real(this Prim p) => p is Prim.R4 or Prim.R8;
  public static readonly Dictionary<string, Prim> Named = new() {
    ["System.Void"] = Prim.Void, ["System.Boolean"] = Prim.Bool, ["System.Char"] = Prim.Char, ["System.SByte"] = Prim.I1, ["System.Byte"] = Prim.U1, ["System.Int16"] = Prim.I2, ["System.UInt16"] = Prim.U2,
    ["System.Int32"] = Prim.I4, ["System.UInt32"] = Prim.U4, ["System.Int64"] = Prim.I8, ["System.UInt64"] = Prim.U8, ["System.Single"] = Prim.R4, ["System.Double"] = Prim.R8, ["System.IntPtr"] = Prim.I, ["System.UIntPtr"] = Prim.U,
  };
}

/// A type with its arguments. `$T0` stands for any class in code that classes share, and `$T0.1` for one inside of a struct.
sealed class Ty : IEquatable<Ty> {
  public readonly Kind K;
  public readonly TDef Def;
  public readonly Ty[] Args;      // for an array, an address or a pointer: what it is of
  public readonly int N;          // rank, or number of a parameter
  public readonly string Name;    // as the translator writes it in front of a function
  readonly string id;             // the same, and where two types have one name, their assembly
  public readonly bool Open, Shared;
  static readonly Ty[] none = new Ty[0];
  static readonly ConcurrentDictionary<string, Ty> all = new();

  Ty(Kind k, TDef d, Ty[] args, int n, string name, string id) {
    K = k; Def = d; Args = args; N = n; Name = name; this.id = id;
    Open = k is Kind.Var or Kind.MVar || args.Any(a => a.Open);
    Shared = k == Kind.Any || args.Any(a => a.Shared);
  }
  static Ty Get(Kind k, TDef d, Ty[] args, int n, string name, string id) => all.TryGetValue(id, out var t) ? t : all.GetOrAdd(id, new Ty(k, d, args, n, name, id));
  public static Ty Of(TDef d, params Ty[] args) {
    string a = args.Length == 0 ? "" : "<" + string.Join(",", args.Select(x => x.Name)) + ">", i = args.Length == 0 ? "" : "<" + string.Join(",", args.Select(x => x.id)) + ">";
    return Get(Kind.Def, d, args, 0, d.Full + a, d.Id + i);
  }
  public static Ty Array(Ty t) => Get(Kind.Array, null, new[] { t }, 1, t.Name + "[]", t.id + "[]");
  public static Ty Multi(Ty t, int r) => Get(Kind.Multi, null, new[] { t }, r, t.Name + "[" + new string(',', r - 1) + "]", t.id + "[" + new string(',', r - 1) + "]");
  public static Ty ByRef(Ty t) => Get(Kind.ByRef, null, new[] { t }, 0, t.Name + "&", t.id + "&");
  public static Ty Ptr(Ty t) => Get(Kind.Ptr, null, new[] { t }, 0, t.Name + "*", t.id + "*");
  public static Ty Var(int n) => Get(Kind.Var, null, none, n, "!" + n, "!" + n);
  public static Ty MVar(int n) => Get(Kind.MVar, null, none, n, "!!" + n, "!!" + n);
  public static Ty Any(string n) => Get(Kind.Any, null, none, 0, n, n);
  public static Ty Fn(string n) => Get(Kind.Fn, null, none, 0, "fn" + n, "fn" + n);
  public static Ty Missing(string n) => Get(Kind.Missing, null, none, 0, "?" + n, "?" + n);

  public bool Equals(Ty o) => ReferenceEquals(this, o) || o is not null && id == o.id;
  public override bool Equals(object o) => o is Ty t && Equals(t);
  public override int GetHashCode() => id.GetHashCode();
  public override string ToString() => Name;
  public static bool operator ==(Ty a, Ty b) => a is null ? b is null : a.Equals(b);
  public static bool operator !=(Ty a, Ty b) => !(a == b);

  public Ty With(Ty[] c, Ty[] m) {
    if (!Open) return this;
    switch (K) {
      case Kind.Var: return c != null && N < c.Length ? c[N] : this;
      case Kind.MVar: return m != null && N < m.Length ? m[N] : this;
      case Kind.Def: return Of(Def, Args.Select(a => a.With(c, m)).ToArray());
      case Kind.Array: return Array(Args[0].With(c, m));
      case Kind.Multi: return Multi(Args[0].With(c, m), N);
      case Kind.ByRef: return ByRef(Args[0].With(c, m));
      case Kind.Ptr: return Ptr(Args[0].With(c, m));
    }
    return this;
  }
  public bool IsValue => K == Kind.Def && Def.IsValue || K is Kind.Ptr or Kind.Fn;
  /// A class, an interface, an array, or any of them.
  public bool IsRef => K switch { Kind.Def => !Def.IsValue, Kind.Array or Kind.Multi or Kind.Any or Kind.Missing => true, _ => false };
  public bool IsInterface => K == Kind.Def && Def.IsInterface;
  public bool Is(string full) => K == Kind.Def && Def.Full == full && Def.Mod.IsCore;
  /// The number that it is: one of the processor's types, what an enum is of, or an address.
  public Prim Number => K switch { Kind.Def => Def.Number, Kind.Ptr or Kind.Fn => Prim.U, _ => Prim.None };
  public Ty Nullable => K == Kind.Def && Args.Length == 1 && Def.Full == "System.Nullable`1" ? Args[0] : null;
  public bool IsDelegate => K == Kind.Def && Def.Parent is { } p && p.Is("System.MulticastDelegate");
  public Ty Parent => K switch { Kind.Def => Def.Parent?.With(Args, null), Kind.Array or Kind.Multi => World.Core("System.Array"), _ => null };
  public IEnumerable<Ty> Chain() { for (var t = this; t is not null; t = t.Parent) yield return t; }
  /// The same for all classes that share its code: each class among the arguments is a `$`.
  string canon;
  public string Canon => canon ??= K switch {
    Kind.Def when Args.Length > 0 => Def.Id + "<" + string.Join(",", Args.Select(a => a.IsRef ? "$" : a.Canon)) + ">",
    Kind.Def => Def.Id,
    Kind.Any => "$",
    Kind.Array => (Args[0].IsRef ? "$" : Args[0].Canon) + "[]",
    Kind.ByRef => Args[0].Canon + "&",
    _ => id,
  };
  /// Without the difference between classes that only the running program knows.
  string exact;
  public string Exact => exact ??= Shared ? Def == null && Args.Length == 0 ? Name : Def != null ? Def.Id + "<" + string.Join(",", Args.Select(a => a.Exact)) + ">" : Args[0].Exact + Name.Substring(Args[0].Name.Length) : id;

  // ---- what fits what

  List<Ty> interfaces;
  static readonly string[] ofArrays = { "System.Collections.Generic.IList`1", "System.Collections.Generic.ICollection`1", "System.Collections.Generic.IEnumerable`1", "System.Collections.Generic.IReadOnlyList`1", "System.Collections.Generic.IReadOnlyCollection`1" };
  public List<Ty> Interfaces {
    get {
      if (interfaces != null) return interfaces;
      var v = new List<Ty>();
      void Add(Ty t) { foreach (var i in t.Def.Interfaces) { var x = i.With(t.Args, null); if (!v.Contains(x)) { v.Add(x); if (x.K == Kind.Def) Add(x); } } }
      if (Parent is { } p) v.AddRange(p.Interfaces);
      if (K == Kind.Def) Add(this);
      if (K == Kind.Array) foreach (var n in ofArrays) v.Add(Of(World.Core(n).Def, Args[0]));
      return interfaces = v;
    }
  }
  List<Ty> Declared() {
    var v = new List<Ty>();
    void Add(Ty t) { foreach (var i in t.Def.Interfaces) { var x = i.With(t.Args, null); if (!v.Contains(x)) { v.Add(x); if (x.K == Kind.Def) Add(x); } } }
    if (K == Kind.Def) Add(this);
    return v;
  }
  public bool Varies(Ty to, int deep = 0) {
    if (this == to) return true;
    if (K != Kind.Def || to.K != Kind.Def || Def != to.Def || Args.Length == 0) return false;
    for (int i = 0; i < Args.Length; i++) {
      if (Args[i] == to.Args[i]) continue;
      var v = Def.Variance[i];
      if (v == 0 || !Args[i].IsRef || !to.Args[i].IsRef) return false;
      if (!(v == 1 ? Args[i].Fits(to.Args[i], deep + 1) : to.Args[i].Fits(Args[i], deep + 1))) return false;
    }
    return true;
  }
  /// Whether an object of this type can stand where the other one is wanted.
  public bool Fits(Ty to, int deep = 0) {
    if (this == to) return true;
    if (deep > 60) return false;
    if (to.Nullable is { } n) return this == n;
    if (to.Is("System.Object")) return K is not (Kind.ByRef or Kind.Ptr);
    if (to.IsInterface) {
      if (Varies(to, deep) || Interfaces.Any(i => i.Varies(to, deep))) return true;
      return K == Kind.Array && ofArrays.Contains(to.Def.Full) && Args[0].ElementFits(to.Args[0], deep + 1);
    }
    if (K == to.K && K is Kind.Array or Kind.Multi) return K == to.K && N == to.N && Args[0].ElementFits(to.Args[0], deep + 1);
    return Chain().Any(t => t.Varies(to, deep));
  }
  bool ElementFits(Ty to, int deep) {
    if (this == to) return true;
    if (IsRef && to.IsRef) return Fits(to, deep);
    static Prim Plain(Prim p) => p switch { Prim.U1 => Prim.I1, Prim.U2 => Prim.I2, Prim.U4 => Prim.I4, Prim.U8 => Prim.I8, Prim.U => Prim.I, _ => p };
    return IsValue && to.IsValue && Number != Prim.None && Plain(Number) == Plain(to.Number);
  }

  // ---- which method runs

  sealed class Slot { public Meth Decl, Runs; public List<MDef> Also = new(); }
  List<Slot> slots;
  List<Slot> Slots {
    get {
      if (slots != null) return slots;
      var up = Parent?.Slots ?? new List<Slot>();
      var v = up.Select(s => new Slot { Decl = s.Decl, Runs = s.Runs, Also = s.Also.ToList() }).ToList();
      if (K != Kind.Def) return slots = v;
      // The names and types are those of the definition: in `B<U> : A<U>`, `F(U)` is another method than `F(int)`, also if `U` is `int`.
      if (Args.Length > 0 && this != Def.Own) return slots = Def.Own.Slots.Select(s => new Slot { Decl = s.Decl.With(Args, null), Runs = s.Runs.With(Args, null), Also = s.Also }).ToList();
      foreach (var m in Def.Methods.Where(m => m.IsVirtual && !m.IsStatic)) {
        var me = new Meth(m, this);
        int old = m.NewSlot ? -1 : up.FindLastIndex(s => s.Decl.D.Name == m.Name && s.Decl.SameSignature(me));
        if (old >= 0) { v[old].Runs = me; v[old].Also.Add(m); } else v.Add(new Slot { Decl = me, Runs = me });
      }
      foreach (var (body, decl) in Def.Impls) if (!decl.Owner.IsInterface && !decl.D.IsStatic && SlotOf(decl.Owner == this ? v : decl.Owner.Slots, decl.D) is >= 0 and var i) v[i].Runs = body;
      // A method that stands in a second place gives way there when somebody overrides it in its own (`MethodTableBuilder::SetupMethodTable2`).
      for (bool more = true; more;) {
        more = false;
        foreach (var s in v) if (SlotOf(v, s.Runs.D) is >= 0 and var k && v[k].Runs.D != s.Runs.D) { s.Runs = v[k].Runs; more = true; }
      }
      // With the attribute, one that overrides a method in one place does so in all (`ClassLoader::PropagateCovariantReturnMethodImplSlots`).
      for (int i = 0; i < up.Count; i++) {
        var (had, now) = (up[i].Runs.D, v[i].Runs);
        if (had == now.D || !now.D.StandsIn || !Chain().Select(k => k == this ? v : k.Slots).TakeWhile(l => l.Count > i).Any(l => l[i].Runs.D is { StandsIn: true } x && x.Has("PreserveBaseOverridesAttribute"))) continue;
        for (int k = i; k < up.Count; k++) if (v[k].Runs.D == had) v[k].Runs = now;
      }
      return slots = v;
    }
  }
  static int SlotOf(List<Slot> v, MDef d) => v.FindLastIndex(s => s.Decl.D == d || s.Also.Contains(d));
  /// What runs when this method of an object of this type is called, or nothing.
  public Meth Runs(Meth m) {
    if (!m.Owner.IsInterface) {
      if (!m.D.IsVirtual) return m;
      int i = SlotOf(m.Owner.Slots, m.D);
      if (i < 0 || i >= Slots.Count) return null;
      var r = Slots[i].Runs;
      return r.D.IsAbstract ? null : new Meth(r.D, r.Owner, m.Args);
    }
    if (K == Kind.Array && m.Owner.Args.Length == 1 && m.Owner.Def.Full.StartsWith("System.Collections.Generic.")) {
      // `GetActualImplementationForArrayGenericIListOrIReadOnlyListMethod` in .NET: the type of the interface counts, not that of the array, and for classes all but the enumerator is the code for `object`.
      var h = World.Core("System.SZArrayHelper");
      var x = h.Def.Methods.FirstOrDefault(x => x.Name == m.D.Name);
      var of = m.Owner.Args[0];
      return x == null ? null : new Meth(x, h, new[] { !of.IsValue && m.D.Name != "GetEnumerator" ? World.Core("System.Object") : of });
    }
    foreach (var k in Chain().Where(k => k.K == Kind.Def)) {
      Meth What(Ty i) {
        foreach (var (b, d) in k.Def.Impls) if (d.D == m.D && d.Owner.With(k.Args, null) == i) return new Meth(b.D, b.Owner.With(k.Args, null));
        if (!k.Declared().Contains(i)) return null;
        var want = new Meth(m.D, i);
        // A class that names an interface again only looks in itself for what its base class has already: `MethodTableBuilder::PlaceInterfaceMethods` in .NET.
        if (k.Parent is { } up && up.Interfaces.Contains(i)) return k.Def.Methods.Where(x => x.IsVirtual && !x.IsStatic && x.IsPublic && x.Name == m.D.Name).Select(x => new Meth(x, k)).FirstOrDefault(f => f.SameSignature(want));
        foreach (var x in k.Def.Methods) if (x.IsVirtual && !x.IsStatic && x.IsPublic && x.Name == m.D.Name && new Meth(x, k) is var f && f.SameSignature(want)) return f;
        // Above, the last place whose name and types fit.
        if (k.Parent?.Slots.FindLast(s => s.Decl.D.Name == m.D.Name && (s.Also.Count > 0 ? s.Also[^1] : s.Decl.D).IsPublic && s.Decl.SameSignature(want)) is { } p) return p.Decl;
        return null;
      }
      var found = What(m.Owner) ?? k.Interfaces.Where(i => i != m.Owner && i.Varies(m.Owner)).Select(What).FirstOrDefault(x => x != null);
      if (found == null) continue;
      if (found.D.IsVirtual) { int i = SlotOf(Slots, found.D); if (i >= 0) found = Slots[i].Runs; }
      return found.D.IsAbstract ? null : new Meth(found.D, found.Owner, m.Args);
    }
    var at = Interfaces.Contains(m.Owner) ? m.Owner : Interfaces.FirstOrDefault(i => i.Varies(m.Owner));
    return at is null ? null : Default(new Meth(m.D, at), m.Args);
  }
  Meth Default(Meth want, Ty[] args) {
    var l = new List<(Ty, Meth)>();
    foreach (var i in Interfaces.Where(i => i.K == Kind.Def)) {
      if (i == want.Owner && !want.D.IsAbstract) l.Add((i, want));
      foreach (var (b, d) in i.Def.Impls) if (d.D == want.D && d.Owner.With(i.Args, null) == want.Owner) l.Add((i, new Meth(b.D, b.Owner.With(i.Args, null))));
    }
    var best = l.FirstOrDefault(x => !l.Any(y => y.Item1 != x.Item1 && y.Item1.Interfaces.Contains(x.Item1))).Item2;
    return best == null || best.D.IsAbstract ? null : new Meth(best.D, best.Owner, args);
  }
  /// The method that a type has for a static one of an interface.
  public Meth RunsStatic(Meth m) {
    var want = new Meth(m.D, m.Owner);
    foreach (var k in Chain().Where(k => k.K == Kind.Def)) {
      foreach (var (b, d) in k.Def.Impls) if (d.D == m.D && d.Owner.With(k.Args, null) == m.Owner) return new Meth(b.D, b.Owner.With(k.Args, null), m.Args);
      foreach (var x in k.Def.Methods) if (x.IsStatic && x.IsPublic && x.Name == m.D.Name && new Meth(x, k).SameSignature(want)) return new Meth(x, k, m.Args);
    }
    return Default(want, m.Args);
  }
}

/// A method with the type that it belongs to, and its own arguments.
sealed class Meth {
  public readonly MDef D;
  public readonly Ty Owner;
  public readonly Ty[] Args;
  static readonly Ty[] none = new Ty[0];
  public Meth(MDef d, Ty owner, Ty[] args = null) { D = d; Owner = owner; Args = args ?? none; }
  public Meth With(Ty[] c, Ty[] m) => new(D, Owner.With(c, m), Args.Select(a => a.With(c, m)).ToArray());
  Ty[] ps; Ty ret;
  public Ty[] Params => ps ??= D.Params.Select(p => p.With(Owner.Args, Args.Length > 0 ? Args : null)).ToArray();
  public Ty Ret => ret ??= D.Ret.With(Owner.Args, Args.Length > 0 ? Args : null);
  public bool SameSignature(Meth o) => D.Generic == o.D.Generic && D.IsStatic == o.D.IsStatic && Params.Length == o.Params.Length && Ret == o.Ret && Params.SequenceEqual(o.Params);
  /// What it takes, with the object in front.
  public Ty[] Takes => D.IsStatic ? Params : Params.Prepend(Owner.IsValue ? Ty.ByRef(Owner) : Owner).ToArray();
  public string Signature => "(" + string.Join(",", Params.Select(p => p.Name)) + "):" + Ret.Name;
  string ArgsText => Args.Length == 0 ? "" : "<" + string.Join(",", Args.Select(a => a.Name)) + ">";
  public override string ToString() => $"{Owner}.{D.Name}{ArgsText}{Signature}";
  /// The definition, and the arguments without the difference between classes.
  public string Canon => $"{D.Id} {Owner.Canon}{(Args.Length == 0 ? "" : "<" + string.Join(",", Args.Select(a => a.IsRef ? "$" : a.Canon)) + ">")}";
  public string Exact => $"{Owner.Exact}{(Args.Length == 0 ? "" : "<" + string.Join(",", Args.Select(a => a.Exact)) + ">")}";
  public bool Shared => Owner.Shared || Args.Any(a => a.Shared);
}

sealed class TDef {
  public Mod Mod; public int Row; public string Full, Ns, Name, Id; public TDef Outer;
  public TypeAttributes Flags; public int Arity; public int[] Variance;
  public List<MDef> Methods = new(); public List<FDef> Fields = new(); public Dictionary<string, TDef> Nested = new();
  public bool IsInterface => (Flags & TypeAttributes.Interface) != 0;
  public bool Sealed => (Flags & TypeAttributes.Sealed) != 0;
  public bool BeforeFieldInit => (Flags & TypeAttributes.BeforeFieldInit) != 0;
  TypeDefinition def => Mod.Md.GetTypeDefinition(MetadataTokens.TypeDefinitionHandle(Row));
  Ty parent; volatile bool parentKnown;
  public Ty Parent { get { if (!parentKnown) { var b = def.BaseType; parent = b.IsNil ? null : Mod.Type(b); parentKnown = true; } return parent; } }
  int value = -1;
  public bool IsValue { get { if (value < 0) { var p = Parent?.Def; value = p != null && p.Mod.IsCore && (p.Full == "System.ValueType" && Full != "System.Enum" || p.Full == "System.Enum") ? 1 : 0; } return value == 1; } }
  public bool IsEnum => IsValue && Parent.Def.Full == "System.Enum";
  Prim number; volatile bool numberKnown;
  public Prim Number {
    get {
      if (!numberKnown) {
        if (Mod.IsCore && Prims.Named.TryGetValue(Full, out var p)) number = p; else if (IsEnum) number = Fields.First(f => !f.IsStatic).Type.Number;
        numberKnown = true;
      }
      return number;
    }
  }
  List<Ty> interfaces;
  public List<Ty> Interfaces => interfaces ??= def.GetInterfaceImplementations().Select(h => Mod.Type(Mod.Md.GetInterfaceImplementation(h).Interface)).ToList();
  List<(Meth, Meth)> impls;
  /// Which method stands for which other one.
  public List<(Meth Body, Meth Decl)> Impls => impls ??= def.GetMethodImplementations().Select(h => Mod.Md.GetMethodImplementation(h)).Select(i => (Mod.Method(i.MethodBody) as Meth, Mod.Method(i.MethodDeclaration) as Meth)).Where(x => x.Item1 != null && x.Item2 != null).ToList();
  public MDef Starter => Methods.Find(m => m.Name == ".cctor");
  public Ty Own => Ty.Of(this, Enumerable.Range(0, Arity).Select(Ty.Var).ToArray());
}
sealed class MDef {
  public Mod Mod; public int Row; public TDef Owner; public string Name; public MethodAttributes Flags; public MethodImplAttributes How; public int Rva; public MethodDefinitionHandle H;
  public bool IsStatic => (Flags & MethodAttributes.Static) != 0;
  public bool IsVirtual => (Flags & MethodAttributes.Virtual) != 0;
  public bool IsAbstract => (Flags & MethodAttributes.Abstract) != 0;
  public bool IsFinal => (Flags & MethodAttributes.Final) != 0;
  public bool NewSlot => (Flags & MethodAttributes.NewSlot) != 0;
  public bool IsPublic => (Flags & MethodAttributes.MemberAccessMask) == MethodAttributes.Public;
  /// Whether its class says that it stands for another one.
  public bool StandsIn => Owner.Impls.Any(i => i.Body.D == this);
  public bool IsPrivate => (Flags & MethodAttributes.MemberAccessMask) == MethodAttributes.Private;
  public bool Synchronized => (How & MethodImplAttributes.Synchronized) != 0;
  public string Id => $"{Owner.Id}.{Name}#{Row}";
  object sig;     // in a box, because several threads look at once
  MethodSignature<Ty> Sig => (MethodSignature<Ty>)(sig ??= Mod.Md.GetMethodDefinition(H).DecodeSignature(Mod.Provider, null));
  Ty[] ps; public Ty[] Params => ps ??= Sig.ParameterTypes.ToArray();
  public Ty Ret => Sig.ReturnType;
  public int Generic => Sig.GenericParameterCount;
  public bool Has(string attribute) => Mod.Md.GetMethodDefinition(H).GetCustomAttributes().Any(a => Mod.AttributeName(a) == attribute);
  string key;
  /// The name that the parts written by hand know it by.
  public string Key => key ??= $"{Owner.Full}.{Name}({string.Join(",", Params.Select(p => p.Name))})";
  /// The library and the function in it, for a method that has no code here.
  public (string, string)? Import { get { if ((Flags & MethodAttributes.PinvokeImpl) == 0) return null; var i = Mod.Md.GetMethodDefinition(H).GetImport(); if (i.Module.IsNil) return null; return (Mod.Md.GetString(Mod.Md.GetModuleReference(i.Module).Name), Mod.Md.GetString(i.Name)); } }
  public bool HasCode => Rva != 0 && (How & MethodImplAttributes.CodeTypeMask) == MethodImplAttributes.IL;
  Body body; public Body Body => body ??= new Body(this);
}
sealed class FDef {
  public Mod Mod; public int Row; public TDef Owner; public string Name; public FieldAttributes Flags; public FieldDefinitionHandle H;
  public bool IsStatic => (Flags & FieldAttributes.Static) != 0;
  Ty type; public Ty Type => type ??= Mod.Md.GetFieldDefinition(H).DecodeSignature(Mod.Provider, null);
  public int Rva => (Flags & FieldAttributes.HasFieldRVA) == 0 ? 0 : Mod.Md.GetFieldDefinition(H).GetRelativeVirtualAddress();
  int own = -1;
  /// Whether each thread has one of its own.
  public bool PerThread { get { if (own < 0) own = Mod.Md.GetFieldDefinition(H).GetCustomAttributes().Any(a => Mod.AttributeName(a) == "ThreadStaticAttribute") ? 1 : 0; return own == 1; } }
  public string Id => $"{Owner.Id}.{Name}";
}
/// Get, Set, Address or the constructor of an array with several dimensions: no file defines them.
sealed class ArrayMeth { public Ty Array; public string Name; public Ty[] Params; public Ty Ret; }

/// An assembly.
sealed class Mod {
  public string Name; public MetadataReader Md; public PEReader Pe; public bool IsCore; public Provider Provider;
  public TDef[] Types; public MDef[] Methods; public FDef[] Fields;
  public Dictionary<string, TDef> ByName = new();
  readonly Dictionary<string, string> forwards = new();      // types that moved to another assembly
  readonly ConcurrentDictionary<int, Ty> types = new();
  readonly ConcurrentDictionary<int, object> methods = new();
  readonly ConcurrentDictionary<int, (Ty, FDef)> fields = new();

  public static Mod Open(string path) {
    var pe = new PEReader(ImmutableArray.Create(File.ReadAllBytes(path)));
    if (!pe.HasMetadata) return null;
    var md = pe.GetMetadataReader();
    if (!md.IsAssembly) return null;
    var m = new Mod { Name = md.GetString(md.GetAssemblyDefinition().Name), Md = md, Pe = pe };
    m.IsCore = m.Name == "System.Private.CoreLib";
    m.Provider = new Provider { M = m };
    m.Types = new TDef[md.TypeDefinitions.Count + 1]; m.Methods = new MDef[md.MethodDefinitions.Count + 1]; m.Fields = new FDef[md.FieldDefinitions.Count + 1];
    foreach (var h in md.TypeDefinitions) {
      var d = md.GetTypeDefinition(h);
      int row = MetadataTokens.GetRowNumber(h);
      var t = new TDef { Mod = m, Row = row, Name = md.GetString(d.Name), Ns = md.GetString(d.Namespace), Flags = d.Attributes };
      var gs = d.GetGenericParameters();
      t.Arity = gs.Count;
      t.Variance = gs.Select(g => (int)(md.GetGenericParameter(g).Attributes & GenericParameterAttributes.VarianceMask)).ToArray();
      var o = d.GetDeclaringType();
      // The type around another one always stands in front of it in the file.
      if (!o.IsNil) { t.Outer = m.Types[MetadataTokens.GetRowNumber(o)]; t.Outer.Nested.TryAdd(t.Name, t); }
      t.Full = t.Outer != null ? t.Outer.Full + "+" + t.Name : t.Ns == "" ? t.Name : t.Ns + "." + t.Name;
      t.Id = t.Full;
      m.Types[row] = t;
      m.ByName.TryAdd(t.Full, t);
      foreach (var x in d.GetMethods()) {
        var i = md.GetMethodDefinition(x);
        var r = new MDef { Mod = m, Row = MetadataTokens.GetRowNumber(x), Owner = t, Name = md.GetString(i.Name), Flags = i.Attributes, How = i.ImplAttributes, Rva = i.RelativeVirtualAddress, H = x };
        t.Methods.Add(r); m.Methods[r.Row] = r;
      }
      foreach (var x in d.GetFields()) {
        var i = md.GetFieldDefinition(x);
        var r = new FDef { Mod = m, Row = MetadataTokens.GetRowNumber(x), Owner = t, Name = md.GetString(i.Name), Flags = i.Attributes, H = x };
        t.Fields.Add(r); m.Fields[r.Row] = r;
      }
    }
    foreach (var h in md.ExportedTypes) {
      var e = md.GetExportedType(h);
      if (e.Implementation.Kind == HandleKind.AssemblyReference) m.forwards.TryAdd(Join(md.GetString(e.Namespace), md.GetString(e.Name)), md.GetString(md.GetAssemblyReference((AssemblyReferenceHandle)e.Implementation).Name));
    }
    return m;
  }
  static string Join(string ns, string n) => ns == "" ? n : ns + "." + n;
  TDef Find(string full, int deep = 0) => ByName.TryGetValue(full, out var t) ? t : deep < 8 && forwards.TryGetValue(full, out var a) && World.Mods.TryGetValue(a, out var m) ? m.Find(full, deep + 1) : null;
  Ty Ref(TypeReferenceHandle h) {
    var r = Md.GetTypeReference(h);
    string n = Md.GetString(r.Name), full = Join(Md.GetString(r.Namespace), n);
    TDef d = null;
    switch (r.ResolutionScope.Kind) {
      case HandleKind.AssemblyReference:
        if (World.Mods.TryGetValue(Md.GetString(Md.GetAssemblyReference((AssemblyReferenceHandle)r.ResolutionScope).Name), out var m)) d = m.Find(full);
        break;
      case HandleKind.TypeReference: var o = Ref((TypeReferenceHandle)r.ResolutionScope); full = o.Name.TrimStart('?') + "+" + n; o.Def?.Nested.TryGetValue(n, out d); break;
      default: d = Find(full); break;
    }
    return d == null ? Ty.Missing(full) : Ty.Of(d);
  }
  /// A type by its token, with the parameters of the type and method around it where it has some.
  public Ty Type(EntityHandle h) => types.GetOrAdd(MetadataTokens.GetToken(h), _ => h.Kind switch {
    HandleKind.TypeDefinition => Ty.Of(Types[MetadataTokens.GetRowNumber(h)]),
    HandleKind.TypeReference => Ref((TypeReferenceHandle)h),
    HandleKind.TypeSpecification => Md.GetTypeSpecification((TypeSpecificationHandle)h).DecodeSignature(Provider, null),
    _ => throw new Exception($"{Name}: {h.Kind} is no type"),
  });
  /// A `Meth` or an `ArrayMeth`, or null if no assembly here has it.
  public object Method(EntityHandle h) => methods.GetOrAdd(MetadataTokens.GetToken(h), _ => {
    switch (h.Kind) {
      case HandleKind.MethodDefinition: var d = Methods[MetadataTokens.GetRowNumber(h)]; return new Meth(d, d.Owner.Own, Enumerable.Range(0, d.Generic).Select(Ty.MVar).ToArray());
      case HandleKind.MethodSpecification:
        var s = Md.GetMethodSpecification((MethodSpecificationHandle)h);
        var args = s.DecodeSignature(Provider, null).ToArray();
        return Method(s.Method) is Meth g ? new Meth(g.D, g.Owner, args) : null;
      case HandleKind.MemberReference:
        var r = Md.GetMemberReference((MemberReferenceHandle)h);
        if (r.Parent.Kind == HandleKind.MethodDefinition) return Method(r.Parent);
        var t = Type(r.Parent);
        var sig = r.DecodeMethodSignature(Provider, null);
        string n = Md.GetString(r.Name);
        if (t.K is Kind.Array or Kind.Multi) return new ArrayMeth { Array = t, Name = n, Params = sig.ParameterTypes.ToArray(), Ret = sig.ReturnType };
        foreach (var c in t.Chain().Where(c => c.K == Kind.Def))
          foreach (var x in c.Def.Methods)
            if (x.Name == n && x.IsStatic == !sig.Header.IsInstance && x.Generic == sig.GenericParameterCount && x.Params.Length == sig.ParameterTypes.Length && x.Ret == sig.ReturnType && x.Params.SequenceEqual(sig.ParameterTypes))
              return new Meth(x, c, Enumerable.Range(0, x.Generic).Select(Ty.MVar).ToArray());
        return null;
    }
    throw new Exception($"{Name}: {h.Kind} is no method");
  });
  public (Ty, FDef) Field(EntityHandle h) => fields.GetOrAdd(MetadataTokens.GetToken(h), _ => {
    if (h.Kind == HandleKind.FieldDefinition) { var d = Fields[MetadataTokens.GetRowNumber(h)]; return (d.Owner.Own, d); }
    var r = Md.GetMemberReference((MemberReferenceHandle)h);
    string n = Md.GetString(r.Name);
    var ft = r.DecodeFieldSignature(Provider, null);
    foreach (var c in Type(r.Parent).Chain().Where(c => c.K == Kind.Def)) foreach (var x in c.Def.Fields) if (x.Name == n && x.Type == ft) return (c, x);
    throw new Exception($"{Name}: no field {n} in {Type(r.Parent)}");
  });
  public string AttributeName(CustomAttributeHandle h) {
    var c = Md.GetCustomAttribute(h).Constructor;
    if (c.Kind == HandleKind.MethodDefinition) return Methods[MetadataTokens.GetRowNumber(c)].Owner.Name;
    var p = Md.GetMemberReference((MemberReferenceHandle)c).Parent;
    return p.Kind == HandleKind.TypeReference ? Md.GetString(Md.GetTypeReference((TypeReferenceHandle)p).Name) : p.Kind == HandleKind.TypeDefinition ? Types[MetadataTokens.GetRowNumber(p)].Name : "";
  }
  /// What the file has at an address: the first value of a field.
  public byte[] Data(int rva, int size) => Pe.GetSectionData(rva).GetReader(0, size).ReadBytes(size);
  Dictionary<string, byte[]> resources;
  /// The files in the assembly.
  public Dictionary<string, byte[]> Resources {
    get {
      if (resources != null) return resources;
      var v = new Dictionary<string, byte[]>();
      foreach (var h in Md.ManifestResources) {
        var r = Md.GetManifestResource(h);
        if (!r.Implementation.IsNil) continue;
        var b = Pe.GetSectionData(Pe.PEHeaders.CorHeader.ResourcesDirectory.RelativeVirtualAddress).GetReader((int)r.Offset, Pe.PEHeaders.CorHeader.ResourcesDirectory.Size - (int)r.Offset);
        v[Md.GetString(r.Name)] = b.ReadBytes(b.ReadInt32());
      }
      return resources = v;
    }
  }
}

sealed class Provider : ISignatureTypeProvider<Ty, object> {
  public Mod M;
  public Ty GetPrimitiveType(PrimitiveTypeCode c) => World.Core("System." + c);
  public Ty GetTypeFromDefinition(MetadataReader r, TypeDefinitionHandle h, byte k) => M.Type(h);
  public Ty GetTypeFromReference(MetadataReader r, TypeReferenceHandle h, byte k) => M.Type(h);
  public Ty GetTypeFromSpecification(MetadataReader r, object c, TypeSpecificationHandle h, byte k) => M.Type(h);
  public Ty GetSZArrayType(Ty t) => Ty.Array(t);
  public Ty GetArrayType(Ty t, ArrayShape s) => Ty.Multi(t, s.Rank);
  public Ty GetByReferenceType(Ty t) => Ty.ByRef(t);
  public Ty GetPointerType(Ty t) => Ty.Ptr(t);
  public Ty GetFunctionPointerType(MethodSignature<Ty> s) => Ty.Fn("(" + string.Join(",", s.ParameterTypes.Select(p => p.Name)) + "):" + s.ReturnType.Name);
  public Ty GetGenericInstantiation(Ty g, ImmutableArray<Ty> a) => g.K == Kind.Def ? Ty.Of(g.Def, a.ToArray()) : g;
  public Ty GetGenericMethodParameter(object c, int i) => Ty.MVar(i);
  public Ty GetGenericTypeParameter(object c, int i) => Ty.Var(i);
  public Ty GetModifiedType(Ty m, Ty t, bool required) => t;
  public Ty GetPinnedType(Ty t) => t;
}

/// All assemblies.
static class World {
  public static readonly Dictionary<string, Mod> Mods = new();
  static readonly ConcurrentDictionary<string, Ty> core = new();
  static Mod coreLib;
  public static Dictionary<string, List<TDef>> ByName = new();
  public static Ty Core(string full) => core.GetOrAdd(full, n => Ty.Of(coreLib.ByName[n]));
  public static void Load(string dir) {
    var l = Directory.GetFiles(dir, "*.dll").OrderBy(f => f, StringComparer.Ordinal).ToArray();
    var ms = new Mod[l.Length];
    System.Threading.Tasks.Parallel.For(0, l.Length, i => { try { ms[i] = Mod.Open(l[i]); } catch (BadImageFormatException) { } });
    foreach (var m in ms) if (m != null) Mods.TryAdd(m.Name, m);
    coreLib = Mods["System.Private.CoreLib"];
    foreach (var m in Mods.Values) foreach (var t in m.Types.Skip(1)) { if (!ByName.TryGetValue(t.Full, out var v)) ByName[t.Full] = v = new(); v.Add(t); }
    foreach (var v in ByName.Values) if (v.Count > 1) foreach (var t in v) if (!t.Mod.IsCore) t.Id = t.Full + "@" + t.Mod.Name + (t.Mod.ByName[t.Full] == t ? "" : "@" + t.Row);
  }
}

/// Reads the names in front of the functions.
sealed class Names {
  readonly Mod mod; readonly string s; int i;
  Names(Mod m, string t) { mod = m; s = t; }
  const string ends = ",<>[]&*():.";
  /// A type: the longest name that some assembly has, its arguments, and what stands behind it.
  Ty Type() {
    Ty t;
    if (s[i] == '$' || s[i] == '!') {
      int a = i++;
      while (i < s.Length && (char.IsDigit(s[i]) || s[i] == 'T' || s[i] == 'M' || s[i] == '!' || s[i] == '.' && char.IsDigit(s[i + 1]))) i++;
      t = s[a] == '$' ? Ty.Any(s[a..i]) : s[a + 1] == '!' ? Ty.MVar(int.Parse(s[(a + 2)..i])) : Ty.Var(int.Parse(s[(a + 1)..i]));
    } else if (string.CompareOrdinal(s, i, "fn(", 0, 3) == 0) {
      int a = i; i += 3;
      while (s[i] != ')') { Type(); if (s[i] == ',') i++; }
      i += 2; Type();
      t = Ty.Fn(s[(a + 2)..i]);
    } else if (s[i] == '?') {
      int a = ++i; while (i < s.Length && ends.IndexOf(s[i]) < 0 || i < s.Length && s[i] == '.') i++;
      t = Ty.Missing(s[a..i]);
    } else {
      TDef d = null; int e = i;
      for (int k = i; k <= s.Length; k++) {
        if (k < s.Length && ends.IndexOf(s[k]) < 0) continue;
        if (World.ByName.TryGetValue(s[i..k], out var l)) { d = l.Find(x => x.Mod == mod) ?? l[0]; e = k; }
        if (d != null && k < s.Length && s[k] is ',' or '(' or ')' && d != null) break;
      }
      if (d == null) throw new Exception($"no type at {s[i..Math.Min(s.Length, i + 60)]}");
      i = e;
      t = Ty.Of(d, d.Arity > 0 && i < s.Length && s[i] == '<' ? Args() : new Ty[0]);
    }
    for (; i < s.Length; i++) {
      if (s[i] == '&') t = Ty.ByRef(t); else if (s[i] == '*') t = Ty.Ptr(t);
      else if (s[i] == '[') { int r = 1; while (s[++i] == ',') r++; t = r > 1 ? Ty.Multi(t, r) : Ty.Array(t); } else break;
    }
    return t;
  }
  Ty[] Args() {
    var v = new List<Ty>();
    do { i++; v.Add(Type()); } while (s[i] == ',');
    if (s[i] != '>') throw new Exception($"no end of arguments at {s[i..]}");
    i++;
    return v.ToArray();
  }
  public static Ty Type(Mod m, string t) { var n = new Names(m, t); var r = n.Type(); return n.i == t.Length ? r : throw new Exception($"{t}: {t[n.i..]} is left"); }
  /// The methods of an assembly that are written like that. Two are, where a generic type has one for `T` and one for a number.
  public static List<Meth> Method(Mod m, string t) {
    var found = new List<Meth>();
    // Without an assembly, all that have such a type.
    for (int k = t.Length - 1; k > 0 && found.Count == 0; k--) {
      if (t[k] != '.' && t[k] != '<' || !World.ByName.TryGetValue(t[..k], out var l)) continue;
      foreach (var d in l) {
        if (m != null && d.Mod != m || d.Arity > 0 != (t[k] == '<')) continue;
        var n = new Names(d.Mod, t) { i = k };
        Ty o;
        try { o = Ty.Of(d, d.Arity > 0 ? n.Args() : new Ty[0]); } catch (Exception) { continue; }
        if (n.i >= t.Length || t[n.i] != '.') continue;
        int at = n.i + 1;
        foreach (var x in d.Methods) {
          if (string.CompareOrdinal(t, at, x.Name, 0, x.Name.Length) != 0) continue;
          n.i = at + x.Name.Length;
          if (n.i >= t.Length || t[n.i] != (x.Generic > 0 ? '<' : '(')) continue;
          Ty[] a = null;
          if (x.Generic > 0) try { a = n.Args(); } catch (Exception) { continue; }
          if (a != null && a.Length != x.Generic) continue;
          var r = new Meth(x, o, a);
          if (string.CompareOrdinal(t, n.i, r.Signature, 0, int.MaxValue) == 0) found.Add(r);
        }
      }
    }
    return found;
  }
}
