// LINQ's `Select` and `Where` on everything that they have classes for, one behind the other, with references, numbers and structs as sources and results.
using System;
using System.Collections;
using System.Collections.Generic;
using System.Linq;

interface IAnimal { string Name { get; } }
class Animal : IAnimal { public string Name { get; } public Animal(string n) { Name = n; } public override string ToString() => "animal " + Name; }
sealed class Dog : Animal { public Dog(string n) : base(n) { } }
struct Pair { public int A; public string B; public Pair(int a, string b) { A = a; B = b; } public override string ToString() => A + "/" + B; }
// A list that says what somebody asks of it.
class Loud<T> : IList<T> {
  readonly List<T> l; public Loud(IEnumerable<T> e) { l = e.ToList(); }
  public T this[int i] { get { Console.Write($"[{i}]"); return l[i]; } set => throw new NotSupportedException(); }
  public int Count { get { Console.Write("#"); return l.Count; } }
  public bool IsReadOnly => true; public void Add(T x) { } public void Clear() { } public bool Contains(T x) => l.Contains(x); public void CopyTo(T[] a, int i) => l.CopyTo(a, i);
  public IEnumerator<T> GetEnumerator() { Console.Write("~"); return l.GetEnumerator(); } IEnumerator IEnumerable.GetEnumerator() => GetEnumerator(); public int IndexOf(T x) => l.IndexOf(x); public void Insert(int i, T x) { } public bool Remove(T x) => false; public void RemoveAt(int i) { }
}

static class Program {
  static void Show<T>(string what, IEnumerable<T> e) {
    Console.Write(what + ": ");
    Console.Write(string.Join(",", e)); Console.Write(" n=" + e.Count());
    var a = e.ToArray(); var l = e.ToList(); Console.Write($" {a.GetType().Name} {a.Length} {l.GetType().GetGenericArguments()[0].Name} {l.Count}");
    Console.Write(" first=" + e.FirstOrDefault() + " last=" + e.LastOrDefault() + " at1=" + e.ElementAtOrDefault(1) + " at9=" + e.ElementAtOrDefault(9));
    Console.Write(" skip=" + string.Join(",", e.Skip(1)) + " take=" + string.Join(",", e.Take(2).ToList()) + " mid=" + string.Join(",", e.Skip(1).Take(1).ToArray()) + " none=" + e.Skip(10).Count());
    try { Console.Write(" " + e.Skip(20).First()); } catch (InvalidOperationException x) { Console.Write(" " + x.Message); }
    Console.WriteLine();
  }
  static IEnumerable<T> Slow<T>(IEnumerable<T> e) { foreach (var x in e) yield return x; }
  static void All<T>(string n, T[] items) {
    var list = new List<T>(items);
    foreach (var (kind, source) in new (string, IEnumerable<T>)[] { ("array", items), ("list", list), ("loud", new Loud<T>(items)), ("slow", Slow(items)), ("skip", list.Skip(1)), ("order", items.OrderBy(x => x.ToString(), StringComparer.Ordinal)), ("queue", new Queue<T>(items)), ("empty", new T[0]) }) {
      var w = n + " " + kind;
      Show(w + " text", source.Select(x => x.ToString()));
      Show(w + " length", source.Select(x => x.ToString().Length));
      Show(w + " pair", source.Select(x => new Pair(x.GetHashCode() & 1 & 0, x.ToString())));
      Show(w + " text length", source.Select(x => x.ToString()).Select(s => s.Length));
      Show(w + " text animal", source.Select(x => x.ToString()).Select(s => (IAnimal)new Dog(s)).Select(a => a.Name.ToUpperInvariant()));
      Show(w + " where", source.Where(x => x.ToString().Length > 1).Select(x => (object)x));
      Show(w + " where pair", source.Where(x => x.ToString().Length > 1).Select(x => new Pair(1, x.ToString())).Select(p => p.B));
      Show(w + " index", source.Select((x, i) => i + ":" + x).Select(s => s + "!"));
      Show(w + " many", source.SelectMany(x => new[] { x, x }).Select(x => x.ToString()).Distinct());
      Show(w + " bool", source.Select(x => x.ToString().Length % 2 == 0).Select(b => b ? "even" : "odd"));
      Show(w + " bytes", source.Select(x => (byte)x.ToString().Length).Select(b => (char)('a' + b)));
      Show(w + " cast", source.Select(x => (object)x).Cast<T>().OfType<T>().Select(x => "c" + x));
    }
  }
  static void Main() {
    All("text", new[] { "one", "two", "three", "x" });
    All("number", new[] { 5, 12, 7, 300 });
    All("dog", new[] { new Dog("rex"), new Dog("a") });
    All("pair", new[] { new Pair(1, "q"), new Pair(22, "r") });
    All("list", new[] { new List<string> { "l" }, new List<string>() });
    // A source of subclasses behind an interface, an array of a subclass as one of the class above it, and a source that changes.
    IEnumerable<Animal> dogs = new Dog[] { new("d1"), new("d2") };
    Show("variant array", dogs.Select(a => a.Name)); Show("variant list", ((IEnumerable<IAnimal>)new List<Dog> { new("d3") }).Select(a => a.Name));
    object[] objects = new string[] { "s", "t" }; Show("array of texts as objects", objects.Select(o => o + "?"));
    var grow = new List<string> { "g" }; var later = grow.Select(s => s + s); grow.Add("h"); Show("later", later);
    try { foreach (var x in later) grow.Add(x); } catch (InvalidOperationException e) { Console.WriteLine(e.Message); }
    try { ((List<string>)null).Select(x => x); } catch (ArgumentNullException e) { Console.WriteLine(e.Message); }
    try { Show("throws", new[] { "a", null }.Select(x => x.Length)); } catch (NullReferenceException e) { Console.WriteLine(e.Message); }
    var it = new List<string> { "1", "2" }.Select(x => int.Parse(x)); using (var e1 = it.GetEnumerator()) using (var e2 = it.GetEnumerator()) { e1.MoveNext(); e2.MoveNext(); e2.MoveNext(); Console.WriteLine(e1.Current + " " + e2.Current + " " + ReferenceEquals(e1, it) + " " + ReferenceEquals(e2, it)); }
    Console.WriteLine(Enumerable.Range(3, 4).Select(i => "r" + i).Skip(1).ToArray().Length + " " + Enumerable.Repeat("z", 3).Select(s => s + s).Last() + " " + (new[] { "a" }.Select(x => x) is ICollection<string>) + " " + (new[] { "a" }.Select(x => x) is IEnumerable<object>) + " " + new[] { "a" }.Select(x => x).Equals(null));
    var made = new[] { 1, 2 }.Select(x => "s" + x).GetType(); Console.WriteLine(made.GetGenericTypeDefinition().FullName + " " + made.Name + " " + made.IsGenericType + " " + typeof(IEnumerable<string>).IsAssignableFrom(made) + " " + typeof(IEnumerable<int>).IsAssignableFrom(made));
    Console.WriteLine(new[] { "b", "a" }.Select(x => x + "1").OrderBy(x => x).Select(x => x.Length + x).Aggregate((a, b) => a + b) + " " + new[] { 1.5, 2.5 }.Select(x => x * 2).Sum() + " " + new[] { "1", "22" }.Select(x => (long)x.Length).Max());
  }
}
