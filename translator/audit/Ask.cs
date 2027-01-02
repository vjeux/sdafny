// Asks .NET itself which method runs. The rules for that stand in `Types.cs` and in the translator, and whoever misreads the one can misread the other.
// The answer has to come from the .NET that Dafny brings along, with the very same libraries. So this runs there, as a startup hook:
//
//   DOTNET_STARTUP_HOOKS=audit.dll AUDIT=PROGRAM dafny --version

using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Threading.Tasks;

class StartupHook {
  public static void Initialize() {
    if (Environment.GetEnvironmentVariable("AUDIT") is not { } program) return;
    int r = 2; var t = new System.Threading.Thread(() => r = Ask.Run(Path.GetDirectoryName(typeof(object).Assembly.Location), program), 1 << 30); t.Start(); t.Join();
    Environment.Exit(r);
  }
}
static class Ask {
  const BindingFlags hidden = BindingFlags.Static | BindingFlags.NonPublic | BindingFlags.Public | BindingFlags.Instance;
  static readonly ConcurrentDictionary<string, Module> modules = new();
  static readonly ConcurrentDictionary<Ty, Type> types = new();
  static readonly ConcurrentDictionary<(Type, Type), InterfaceMapping?> maps = new();
  static readonly Func<Type, int, MethodBase> at = Slots();
  static readonly ConcurrentDictionary<string, int> not = new();

  /// The method in a slot of a class. .NET has that, but not for everybody.
  static Func<Type, int, MethodBase> Slots() {
    var type = typeof(object).GetType(); var handle = typeof(RuntimeTypeHandle).GetMethod("GetMethodAt", hidden); var get = type.GetMethods(hidden).First(m => m.Name == "GetMethodBase" && m.GetParameters() is { Length: 2 } p && p[0].ParameterType == type && p[1].ParameterType.Name == "RuntimeMethodHandleInternal");
    return (t, n) => (MethodBase)get.Invoke(null, new[] { t, handle.Invoke(null, new object[] { t, n }) });
  }
  /// The method that an array has for one of a list. That is none of the array, so nobody gets to see it.
  static readonly Func<Type, Type, MethodBase, MethodBase> asList = Lists();
  static Func<Type, Type, MethodBase, MethodBase> Lists() {
    var type = typeof(object).GetType(); var find = typeof(RuntimeTypeHandle).GetMethods(hidden).First(m => m.Name == "GetInterfaceMethodImplementation" && !m.IsStatic);
    var get = type.GetMethods(hidden).First(m => m.Name == "GetMethodBase" && m.GetParameters() is { Length: 2 } p && p[0].ParameterType == type && p[1].ParameterType.Name == "RuntimeMethodHandleInternal");
    var inner = typeof(RuntimeMethodHandle).GetProperty("Value"); var made = find.GetParameters()[1].ParameterType;
    return (t, i, m) => { var h = Activator.CreateInstance(made, hidden, null, new object[] { m.MethodHandle.Value }, null); return (MethodBase)get.Invoke(null, new[] { typeof(object).Assembly.GetType("System.SZArrayHelper"), find.Invoke(t.TypeHandle, new[] { i.TypeHandle, h }) }); };
  }
  static readonly Func<MethodBase, int> slot = SlotOf();
  static Func<MethodBase, int> SlotOf() {
    var m = typeof(RuntimeMethodHandle).GetMethods(hidden).First(m => m.Name == "GetSlot" && m.GetParameters()[0].ParameterType.Name == "IRuntimeMethodInfo");
    return x => (int)m.Invoke(null, new object[] { x });
  }

  static Module Of(Mod m) => modules.GetOrAdd(m.Name, n => Assembly.Load(new AssemblyName(n)).ManifestModule);
  /// The same type in .NET, or null if it has none.
  static Type Real(Ty t) => types.GetOrAdd(t, t => {
    switch (t.K) {
      case Kind.Def: {
        var d = Of(t.Def.Mod).ResolveType(0x02000000 | t.Def.Row); if (t.Args.Length == 0) return d;
        var a = t.Args.Select(Real).ToArray(); return a.Contains(null) ? null : d.MakeGenericType(a);
      }
      case Kind.Array: return Real(t.Args[0])?.MakeArrayType();
      case Kind.Multi: return Real(t.Args[0])?.MakeArrayType(t.N);
      case Kind.ByRef: return Real(t.Args[0])?.MakeByRefType();
      case Kind.Ptr: return Real(t.Args[0])?.MakePointerType();
      default: return null;
    }
  });
  static string Name(MethodBase m) => m == null ? "nothing" : $"{m.Module.Assembly.GetName().Name}:{m.DeclaringType}.{m.Name}#{m.MetadataToken & 0xffffff}{Of(m is { IsConstructor: false, IsGenericMethodDefinition: false, IsGenericMethod: true } ? m.GetGenericArguments() : null)}";
  static string Name(Meth m) => m == null ? "nothing" : $"{m.D.Mod.Name}:{Real(m.Owner)}.{m.D.Name}#{m.D.Row}{Of(m.Owner.Is("System.SZArrayHelper") ? m.Args.Select(Real) : null)}";
  static string Of(IEnumerable<Type> l) => l == null ? "" : "<" + string.Join(",", l) + ">";

  /// What .NET runs for a method of an object of this type. Null if it cannot be asked.
  static string Runs(Ty y, Meth m) {
    Type type = Real(y), owner = Real(m.Owner);
    if (type == null || owner == null) { Not("a type that only stands for others"); return null; }
    if (m.Owner.IsInterface) {
      if (y.K == Kind.Array && m.Owner.Args.Length == 1) return Name(asList(type, owner, MethodBase.GetMethodFromHandle(Of(m.D.Mod).ResolveMethod(0x06000000 | m.D.Row).MethodHandle, owner.TypeHandle)));
      if (maps.GetOrAdd((type, owner), _ => { try { return type.GetInterfaceMap(owner); } catch (ArgumentException) { return null; } }) is not { } map) { Not("an interface that only fits"); return null; }
      int i = Array.FindIndex(map.InterfaceMethods, x => (x.MetadataToken & 0xffffff) == m.D.Row);
      return Name(map.TargetMethods[i] is { IsAbstract: false } r ? r : null);
    }
    var decl = MethodBase.GetMethodFromHandle(Of(m.D.Mod).ResolveMethod(0x06000000 | m.D.Row).MethodHandle, owner.TypeHandle);
    if (!decl.IsVirtual) return Name(decl);
    return Name(at(type, slot(decl)) is { IsAbstract: false } f ? f : null);
  }
  static void Not(string why) => not.AddOrUpdate(why, 1, (_, n) => n + 1);

  public static int Run(string library, string program) {
    World.Load(library);
    var t = new Tables(program); var wrong = new ConcurrentBag<string>(); long asked = 0, pairs = 0;
    Console.WriteLine($".NET {Environment.Version} with the libraries in {library}");
    var made = Enumerable.Range(1, t.ClassCount - 1).Where(i => t.Made[i]).Select(t.Class).Where(y => y is { IsInterface: false, Shared: false } && !Tables.Twice(y)).ToArray();
    var by = made.SelectMany(y => y.Chain().Concat(y.Interfaces).Where(x => x.Def != null).Select(x => (x.Def, y)).Distinct()).ToLookup(x => x.Def, x => x.y);
    Parallel.ForEach(t.Virtual.Keys, name => {
      var m = t.VirtualOf(name);
      foreach (var y in by[m.Owner.Def]) foreach (var o in y.Chain().Concat(y.Interfaces).Where(o => o.Def == m.Owner.Def && o.Canon == m.Owner.Canon).Distinct()) {
        System.Threading.Interlocked.Increment(ref pairs);
        var call = new Meth(m.D, o, m.Args); string real;
        try { real = Runs(y, call); } catch (Exception e) { Not($"{e.GetBaseException().GetType().Name}: {e.GetBaseException().Message.Split('\n')[0]}"); continue; }
        if (real == null) continue;
        System.Threading.Interlocked.Increment(ref asked);
        if (Name(y.Runs(call)) is var own && own != real) wrong.Add($"{call} of {y}: .NET runs {real}, and here it is {own}");
      }
    });
    Console.WriteLine($"{pairs} pairs of a class and a virtual method that the program calls: {asked} asked, {wrong.Count} not the same");
    int before = wrong.Count, comparers = 0;
    foreach (var (n, rule) in new (string, Func<Ty, Ty>)[] { ("System.Collections.Generic.EqualityComparer`1", Eval.Equality), ("System.Collections.Generic.Comparer`1", Eval.Ordering) })
      foreach (var y in Enumerable.Range(1, t.ClassCount - 1).Select(t.Class).Where(y => y is { Shared: false, K: Kind.Def, Args.Length: 1 } && y.Def.Full == n).Select(y => y.Args[0]).Distinct()) {
        if (Real(y) is not { } x) continue;
        try {
          var real = typeof(object).Assembly.GetType(n).MakeGenericType(x).GetProperty("Default").GetValue(null).GetType(); comparers++;
          if (Real(rule(y)) != real) wrong.Add($"the default comparer for {y}: .NET has {real}, and here it is {rule(y)}");
        } catch (Exception e) { Not($"{e.GetBaseException().GetType().Name}: {e.GetBaseException().Message.Split('\n')[0]}"); }
      }
    Console.WriteLine($"{comparers} default comparers asked, {wrong.Count - before} not the same");
    foreach (var (why, n) in not.OrderByDescending(x => x.Value).Take(20)) Console.WriteLine($"  {n} not asked: {why}");
    foreach (var g in wrong.GroupBy(w => w.Split(" of ")[0]).OrderByDescending(g => g.Count()).Take(40)) { Console.WriteLine($"  {g.Count()} times, such as {g.First()}"); }
    return wrong.Count == 0 ? 0 : 1;
  }
}
