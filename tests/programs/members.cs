// Types, methods, properties and attributes as objects: what Dafny's language server and the libraries below it ask while they run.
using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Threading.Tasks;

[AttributeUsage(AttributeTargets.All, AllowMultiple = true)]
class NoteAttribute : Attribute {
  public string Text { get; }
  public Type Kind { get; set; }
  public int Level { get; set; }
  public Color Shade;
  public object Any { get; set; }
  public NoteAttribute(string text) { Text = text; }
  public NoteAttribute(string text, int level, params string[] more) { Text = text + string.Join("+", more); Level = level; }
  public override string ToString() => $"Note({Text}, {Level}, {Kind}, {Shade}, {Any})";
}
[AttributeUsage(AttributeTargets.Class | AttributeTargets.Interface, Inherited = false)]
class OnceAttribute : Attribute { }
enum Color : byte { Red = 1, [Note("sky")] Blue = 7, Green = 9 }

interface IHandler<in T, TR> { Task<TR> Handle(T request); }
interface IRequest<out T> { }
[Note("from the interface")] interface INamed { [Note("name")] string Name { get; } }
[Note("base", Level = 3), Once] abstract class Base : INamed {
  public abstract string Name { get; }
  protected virtual int Hidden { get; set; } = 5;
  public int? Count { get; set; }
  private int secret = 42;
  public static int Shared { get; private set; } = 11;
  public static readonly string Words = "some " + Shared; public static int? Maybe = 3, None; internal static Derived.Point Where = new(7, 8); static readonly Base One = new Derived();
}
[Note("derived", Kind = typeof(List<string>), Shade = Color.Green, Any = Color.Blue)]
class Derived : Base, IRequest<string>, IEquatable<Derived> {
  public Derived() { Title = "none"; }
  public Derived(string title, int count = 4, Color color = Color.Blue) { Title = title; Count = count; Shade = color; }
  [Note("title", 2, "a", "b")] public string Title { get; set; }
  public Color Shade { get; init; }
  public override string Name => "derived " + Title;
  protected override int Hidden { get; set; } = 6;
  public long this[int i] => i * 10L;
  public bool Equals(Derived other) => other?.Title == Title;
  [Note("plain")] public string Say(string a, int b, double c) => $"{Title} {a} {b} {c}";
  public void Fail() => throw new InvalidOperationException("it failed");
  public static T Same<T>(T x) where T : class => x;
  [Note("many")] public static string Many(string a, int b, Point c, object d, int? e, Color f, int g, long h) { return $"{a} {b} {c} {d} {e} {f} {g} {h}"; }
  public Derived(string a, string b, int c, IEnumerable<string> d, double e, string f) { Title = a + b + c + string.Join("", d) + e + f; }
  public static string Pair<T, U>(T a, U b) => $"{typeof(T).Name} {a}, {typeof(U).Name} {b}";
  public struct Point { public int X { get; set; } public int Y { get; set; } public Point(int x, int y) { X = x; Y = y; } public override string ToString() => $"({X}, {Y})"; }
}
class Handler : IHandler<Derived, string> { public Task<string> Handle(Derived r) => Task.FromResult("handled " + r.Title); }
class Box<T> { public T Value { get; set; } public Box() { } public Box(T v) { Value = v; } public override string ToString() => $"Box<{typeof(T).Name}>({Value})"; }

class ManyAttribute : Attribute {
  public ManyAttribute(bool a, char b, sbyte c, byte d, short e, ushort f, int g, uint h, long i, ulong j, float k, double l) { }
  public ManyAttribute(object a, object b, Type c, string d, Color e, Shade f) { }
  public ManyAttribute(int[] a, string[] b, Type[] c, object[] d, Color[] e) { }
  public object Any; public Shade[] Shades { get; set; } public long Big { get; set; }
}
enum Shade : long { Dark = -1, Light = 1L << 40 }
[Many(true, 'x', -3, 250, -30000, 60000, -2, 4000000000, -1L << 50, ulong.MaxValue, 1.1f, -0.1)]
class Values {
  [Many(5, "text", typeof(Dictionary<string, int[]>), null, Color.Green, Shade.Light, Any = Shade.Dark)] public int A;
  [Many(new[] { 1, -2 }, new[] { "a", null, "" }, new[] { typeof(int), typeof(Box<>), null }, new object[] { 1.5f, 'c', null, Color.Red, typeof(Values), new[] { 3L } }, new[] { Color.Blue, Color.Red }, Shades = new[] { Shade.Dark, Shade.Light }, Any = new byte[] { 1, 200 }, Big = long.MinValue)] public int B;
  [Many((int[])null, null, null, new object[0], null, Any = null)] public int C;
}

[StructLayout(LayoutKind.Explicit)] struct Placed { [FieldOffset(8)] public int A; [FieldOffset(4), Note("p")] public int B; public static int C; }

static class Program {
  static string Said(CustomAttributeTypedArgument v) => v.ArgumentType + " " + (v.Value is IEnumerable<CustomAttributeTypedArgument> l ? "[" + string.Join(", ", l.Select(Said)) + "]" : v.Value == null ? "null" : v.Value.GetType() + " " + v.Value);
  const BindingFlags All = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance | BindingFlags.Static;
  static void Main() {
    var t = typeof(Derived);
    Console.WriteLine($"{t.Name} {t.FullName} {t.BaseType} {t.IsClass} {t.IsAbstract} {typeof(Base).IsAbstract} {t.Assembly.GetName().Name}");
    foreach (var i in t.GetInterfaces()) Console.WriteLine($"  interface {i} {i.IsGenericType} {(i.IsGenericType ? i.GetGenericTypeDefinition().FullName : "")}");
    foreach (var c in t.GetConstructors()) Console.WriteLine($"  constructor {c}: {string.Join(", ", c.GetParameters().Select(p => $"{p.ParameterType} {p.Name} {p.HasDefaultValue} {(p.HasDefaultValue ? p.DefaultValue : "-")}"))}");
    foreach (var p in t.GetProperties(All)) Console.WriteLine($"  property {p} in {p.DeclaringType.Name}: {p.CanRead} {p.CanWrite} {p.GetGetMethod(true)?.IsPublic} {p.GetSetMethod()?.Name} {p.GetIndexParameters().Length}");
    foreach (var m in t.GetMethods(All | BindingFlags.DeclaredOnly)) Console.WriteLine($"  method {m} {m.IsVirtual} {m.IsStatic} {m.IsGenericMethodDefinition} {m.IsSpecialName}");
    foreach (var f in typeof(Base).GetFields(All)) Console.WriteLine($"  field {f} {f.IsPrivate} {f.IsStatic}");
    foreach (var f in typeof(Color).GetFields()) Console.WriteLine($"  field {f} {f.IsLiteral} {(f.IsLiteral ? f.GetRawConstantValue() : "")} {string.Join(" ", f.GetCustomAttributes(typeof(NoteAttribute), false))}");

    Console.WriteLine("attributes");
    foreach (var a in t.GetCustomAttributes(true)) Console.WriteLine("  " + a);
    foreach (var a in t.GetCustomAttributes(typeof(NoteAttribute), false)) Console.WriteLine("  own " + a);
    Console.WriteLine($"  {t.IsDefined(typeof(OnceAttribute), true)} {typeof(Base).IsDefined(typeof(OnceAttribute), true)} {t.GetCustomAttribute<OnceAttribute>() == null}");
    Console.WriteLine("  " + string.Join("; ", t.GetProperty("Title").GetCustomAttributes<NoteAttribute>()));
    Console.WriteLine("  " + string.Join("; ", typeof(INamed).GetProperty("Name").GetCustomAttributes(true)));
    Console.WriteLine("  " + string.Join("; ", t.GetMethod("Say").GetCustomAttributes(true)));

    Console.WriteLine("calls");
    var d = (Derived)t.GetConstructor(new[] { typeof(string), typeof(int), typeof(Color) }).Invoke(new object[] { "one", 8, Color.Red });
    Console.WriteLine($"  {d.Title} {d.Count} {d.Shade}");
    t.GetProperty("Title").SetValue(d, "two");
    t.GetProperty("Count").SetValue(d, null);
    Console.WriteLine($"  {d.Title} {d.Count.HasValue} {t.GetProperty("Name").GetValue(d)} {t.GetProperty("Hidden", All).GetValue(d)} {t.GetProperty("Count").GetValue(d) == null}");
    t.GetProperty("Count").SetValue(d, 77);
    Console.WriteLine($"  {d.Count} {t.GetProperty("Count").GetValue(d)} {t.GetProperty("Item").GetValue(d, new object[] { 4 })} {typeof(Base).GetProperty("Shared").GetValue(null)}");
    Console.WriteLine("  " + t.GetMethod("Say").Invoke(d, new object[] { "x", 3, 2.5 }));
    var many = new object[] { "m", 1, new Derived.Point(5, 6), "obj", null, Color.Green, 40, 8L };
    Console.WriteLine("  " + t.GetMethod("Many").Invoke(null, many) + " " + many[6]);
    many[4] = 9; many[3] = null;
    Console.WriteLine("  " + t.GetMethod("Many").Invoke(null, many) + " " + many[6]);
    Console.WriteLine("  " + ((Derived)t.GetConstructors().Single(c => c.GetParameters().Length == 6).Invoke(new object[] { "a", "b", 3, new List<string> { "x", "y" }, 1.5, null })).Title);
    try { t.GetMethod("Fail").Invoke(d, null); } catch (TargetInvocationException e) { Console.WriteLine("  " + e.InnerException.GetType() + " " + e.InnerException.Message); }
    try { t.GetMethod("Say").Invoke(d, new object[] { 1, 2, 3 }); } catch (ArgumentException e) { Console.WriteLine("  " + e.Message); }
    try { t.GetMethod("Say").Invoke(d, new object[] { "1" }); } catch (TargetParameterCountException e) { Console.WriteLine("  " + e.Message); }
    try { t.GetMethod("Say").Invoke(null, new object[] { "1", 2, 3.0 }); } catch (TargetException e) { Console.WriteLine("  " + e.Message); }
    foreach (var f in typeof(Base).GetFields(All)) Console.WriteLine($"  {f.Name} = {f.GetValue(f.IsStatic ? null : d) ?? "null"}");
    typeof(Base).GetField("secret", All).SetValue(d, 43); t.GetField("<Title>k__BackingField", All).SetValue(d, "new title");
    Console.WriteLine("  " + typeof(Base).GetField("secret", All).GetValue(d) + " " + d.Title);
    Console.WriteLine("  " + Activator.CreateInstance(typeof(Derived.Point)) + " " + Activator.CreateInstance(typeof(Derived.Point), 3, 4) + " " + ((Derived)Activator.CreateInstance(t)).Title + " " + ((Derived)Activator.CreateInstance(t, "three", 1, Color.Green)).Name);

    Console.WriteLine("generic");
    Console.WriteLine("  " + t.GetMethod("Pair").MakeGenericMethod(typeof(string), typeof(int)).Invoke(null, new object[] { "p", 5 }));
    var box = typeof(Box<>).MakeGenericType(typeof(string));
    Console.WriteLine($"  {box} {box.GetConstructor(new[] { typeof(string) }).Invoke(new object[] { "v" })} {box == typeof(Box<string>)} {typeof(Box<>)} {typeof(Box<>).GetGenericArguments()[0]} {typeof(Box<>).FullName}");
    var open = typeof(IHandler<,>);
    Console.WriteLine($"  {open} {open.GetGenericArguments().Length} {string.Join(",", open.GetGenericArguments().Select(a => a.GenericParameterAttributes))} {typeof(Handler).GetInterfaces()[0].GetGenericArguments()[1]}");
    Console.WriteLine($"  {typeof(IHandler<object, string>).IsAssignableFrom(typeof(Handler))} {typeof(IHandler<Derived, string>).IsAssignableFrom(typeof(Handler))} {typeof(IRequest<object>).IsAssignableFrom(t)} {typeof(IEnumerable<object>).IsAssignableFrom(typeof(List<string>))} {typeof(IRequest<>).IsAssignableFrom(t)}");
    Console.WriteLine("  " + string.Join(" ", t.GetMethod("Same").GetGenericArguments()[0].GetGenericParameterConstraints().Length, t.GetMethod("Same").GetGenericArguments()[0].GenericParameterAttributes));
    Console.WriteLine("  " + typeof(Dictionary<,>).MakeGenericType(typeof(string), typeof(Derived)));
    try { Activator.CreateInstance(typeof(Base)); } catch (MissingMethodException e) { Console.WriteLine("  " + e.Message); }
    try { Activator.CreateInstance(typeof(NoteAttribute)); } catch (MissingMethodException e) { Console.WriteLine("  " + e.Message); }

    Console.WriteLine("attributes as data");
    foreach (var m in new MemberInfo[] { t, typeof(Base), typeof(Values) }.Concat(t.GetMembers(All)).Concat(typeof(Values).GetFields()).Concat(typeof(Color).GetFields()))
      foreach (var a in m.GetCustomAttributesData().Where(a => a.AttributeType.Assembly == t.Assembly)) {
        Console.WriteLine($"  {m.Name}: {a}");
        Console.WriteLine("    " + string.Join("; ", a.ConstructorArguments.Concat(a.NamedArguments.Select(n => n.TypedValue)).Select(Said)) + " " + string.Join(",", a.NamedArguments.Select(n => n.MemberName + n.IsField)));
      }

    foreach (var f in typeof(Placed).GetFields()) Console.WriteLine($"  {f.Name}: {string.Join(" ", f.GetCustomAttributesData())} {f.GetCustomAttribute<FieldOffsetAttribute>()?.Value} {string.Join(" ", f.GetCustomAttributes().Select(a => a.GetType().Name))}");

    Console.WriteLine("assembly");
    foreach (var x in t.Assembly.GetTypes().Where(x => !x.Name.StartsWith("<")).OrderBy(x => x.FullName, StringComparer.Ordinal)) Console.WriteLine($"  {x} {x.IsNested} {x.IsInterface} {x.IsValueType} {x.IsEnum} {x.DeclaringType?.Name} {typeof(INamed).IsAssignableFrom(x)}");
    Console.WriteLine(Type.GetType("System.String") + " " + Type.GetType("Derived+Point") + " " + (Type.GetType("No.Such") == null));
  }
}
