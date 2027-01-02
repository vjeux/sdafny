// Values out of boxes, delegates without an object, and addresses of elements.
using System;
using System.Collections.Generic;
static class Program {
    static void T(string n, Func<object> f) { string s; try { s = f()?.ToString() ?? "null"; } catch (Exception e) { s = e.GetType().Name + ": " + e.Message; } Console.WriteLine(n + ": " + s); }
    static T Id<T>(T x) => x;
    static KeyValuePair<K, int>? Pair<K>(object o) => (KeyValuePair<K, int>?)o;
    static T? Un<T>(object o) where T : struct => (T?)o;
    class C { public int N() => 5; public virtual int V() => 6; }
    interface I { int F(); }
    static string Ext(this string s) => s ?? "nothing";
    static void Main() {
        object i = 5, e = DayOfWeek.Friday, l = 5L, p = new KeyValuePair<string, int>("a", 1);
        T("int? of int", () => (int?)i); T("int? of null", () => (int?)Id<object>(null)); T("int? of enum", () => (int?)e); T("int? of long", () => (int?)l); T("enum? of int", () => (DayOfWeek?)i); T("enum? of enum", () => (DayOfWeek?)e);
        T("generic", () => Un<DayOfWeek>(i)); T("generic 2", () => Un<int>(i)); T("generic 3", () => Un<uint>(i));
        T("pair", () => Pair<string>(p)); T("pair 2", () => Pair<object>(p)); T("pair 3", () => Pair<string>(null)); T("pair 4", () => Pair<string>(5));
        T("int of enum", () => (int)e); T("enum of int", () => (DayOfWeek)i);
        C c = Id<C>(null); I f = Id<I>(null); string s = Id<string>(null); object o = Id<object>(null);
        T("not virtual", () => (Func<int>)c.N == null); T("virtual", () => (Func<int>)c.V == null); T("interface", () => (Func<int>)f.F == null); T("extension", () => ((Func<string>)s.Ext)()); T("sealed", () => (Func<string>)s.Trim == null); T("object", () => (Func<string>)o.ToString == null);
        object[] a = new string[2]; object[] none = null;
        T("other class", () => { ref object r = ref a[Id(1)]; r = "x"; return a[1]; }); T("other class, no such element", () => { ref object r = ref a[Id(5)]; r = "x"; return r; }); T("no array", () => { ref object r = ref none[Id(5)]; r = "x"; return r; });
        object[,] m = new string[2, 2];
        T("two dimensions", () => { ref object r = ref m[Id(1), 0]; r = "x"; return r; }); T("two dimensions, no such element", () => { ref object r = ref m[Id(5), 0]; r = "x"; return r; }); T("two dimensions, none", () => { object[,] q = null; ref object r = ref q[Id(5), 0]; r = "x"; return r; }); T("set, no such element", () => m[Id(5), 0] = new object()); T("set", () => { m[Id(1), 0] = "y"; return m[1, 0]; });
    }
}
