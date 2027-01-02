// Arrays as lists, also of other types: whom `Contains` asks, numbers of the same size, enums.
using System; using System.Collections; using System.Collections.Generic; using System.Linq;
class K : IEquatable<K> { public string a = "x"; public K(string s) { a = s; } public bool Equals(K o) { Console.Write("IEq:" + (o == null ? "null" : o.a) + " "); return o != null && o.a == a; } public override bool Equals(object o) { Console.Write("Obj:" + (o is K k ? k.a : o) + " "); return o is K k2 && k2.a == a; } public override int GetHashCode() => a.Length; }
class K2 : K { public K2(string s) : base(s) { } }
enum E1 { A, B, C } enum E2 { X, Y, Z }
static class P
{
    static void Say(string n, Func<object> f) { string s; try { s = (f() ?? "null").ToString(); } catch (Exception e) { s = e.GetType().Name + " " + e.Message; } Console.WriteLine(n + ": " + s); }
    static string All<T>(IEnumerable<T> l) => string.Join(",", l) + " " + l.Count();
    static void Main()
    {
        K[] ks = { new K("1"), new K2("2"), null, new K("3") }; K[] k2 = new K2[] { new K2("5"), new K2("6") };
        IList<K> l = ks; IList<object> lo = ks; ICollection<object> co = k2; IReadOnlyList<object> ro = k2; IList<K> lk2 = k2;
        Say("own", () => l.Contains(new K("3"))); Say("own index", () => l.IndexOf(new K("3"))); Say("array index", () => Array.IndexOf(ks, new K("3"))); Say("null", () => l.Contains(null)); Say("null index", () => l.IndexOf(null));
        Say("object", () => lo.Contains("text")); Say("object k", () => lo.Contains(new K("3"))); Say("object index", () => lo.IndexOf(5)); Say("collection", () => co.Contains(new K("6"))); Say("collection text", () => co.Contains("6")); Say("linq", () => ks.Contains(new K("3"))); Say("linq object", () => ((IEnumerable<object>)ks).Contains("3"));
        Say("get", () => lo[1].GetType().Name + ro[0].GetType().Name + lo.Count + ro.Count); Say("set", () => { lo[0] = new K("9"); return ks[0].a; }); Say("set bad", () => { lo[0] = "text"; return 1; }); Say("set narrow", () => { lk2[0] = new K("no"); return 1; });
        Say("copy", () => { var a = new object[6]; lo.CopyTo(a, 1); return a.Count(x => x != null); }); Say("copy strings", () => { var a = new string[6]; ((IList)ks).CopyTo(a, 1); return 1; }); Say("add", () => { lo.Add(1); return 1; }); Say("remove", () => lo.Remove(1)); Say("at", () => lo[7]); Say("read only", () => lo.IsReadOnly);
        Say("each", () => { int n = 0; foreach (object o in lo) n += o == null ? 100 : 1; foreach (K k in l) n += 10; return n; });
        string[] s = { "a", null, "b" }; IList<object> so = s; Say("text", () => so.Contains("b") + " " + so.Contains(1) + " " + so.IndexOf(null) + " " + so.IndexOf("b") + " " + ((IList<string>)s).IndexOf("b") + ((IReadOnlyCollection<IComparable>)s).Count + ((IList<IComparable>)s).Contains("b"));
        uint[] u = { 1, uint.MaxValue, 3 }; IList<int> ui = (IList<int>)(object)u; Say("uint", () => All(ui) + " " + ui.Contains(-1) + ui.IndexOf(3) + ui[1]); Say("uint set", () => { ui[0] = -5; return u[0]; });
        E1[] e = { E1.A, E1.C }; Say("enum", () => All((IEnumerable<int>)(object)e) + " " + ((IList<E2>)(object)e).Contains(E2.Z) + ((IList<E2>)(object)e)[1] + All((IEnumerable<E2>)(object)e)); Say("values", () => All(Enum.GetValues(typeof(E1)).Cast<int>()) + All(Enum.GetValues(typeof(E1)).Cast<E1>()));
        int[][] j = { new[] { 1 }, null, new[] { 2, 3 } }; IList<IEnumerable<int>> ji = j; Say("jagged", () => ji.Count + " " + ji.Contains(j[2]) + ji.IndexOf(null) + ((IList<IList<int>>)j)[2].Contains(3) + ((IList<object>)(object)j).IndexOf(j[2]));
        Say("structs", () => All(new (int, string)[] { (1, "a") }) + ((IList<(int, string)>)new (int, string)[] { (1, "a"), (2, null) }).IndexOf((2, null)));
        Say("segment", () => new ArraySegment<K>(ks, 1, 3).Contains(new K("3"))); Say("list of", () => new List<object>(ks).Contains(new K("3"))); Say("is", () => (ks is IList<object>) + " " + (ks is IList<string>) + ((object)u is IList<int>) + ((object)u is IList<long>) + ((object)e is IList<byte>));
    }
}
