// Calls, delegates, and values that may be missing, where there is no object.
using System;
class C { public virtual int V() => 1; public int N() => 2; public static int S() => 3; } interface I { int F(); } struct S : I { public int a; public int F() => a; public override string ToString() => "S" + a; } static class X { public static int E(this C c) => c == null ? 4 : 5; }
static class P
{
    static void T(string n, Func<object> f) { try { Console.WriteLine(n + ": " + f()); } catch (Exception e) { Console.WriteLine(n + ": " + e.GetType().Name + " " + e.Message); } }
    static void Main()
    {
        C c = null; I i = null; S? s = null; object o = null; string t = null; Func<int> none = null; int[] a = null;
        T("virtual", () => { Func<int> f = c.V; return f; }); T("not virtual", () => { Func<int> f = c.N; return f; }); T("interface", () => { Func<int> f = i.F; return f; }); T("extension", () => { Func<int> f = c.E; return f(); });
        T("call", () => c.N()); T("nullable", () => s.ToString() + "|" + s.GetHashCode() + "|" + s.Equals(null)); T("nullable 2", () => s.Value.F()); T("struct", () => { Func<int> f = new S { a = 7 }.F; return f(); }); T("object", () => { Func<string> f = o.ToString; return f; }); T("text", () => { Func<int, char> f = t.get_; return f; }); T("delegate", () => none()); T("delegate 2", () => { Func<int> f = none.Invoke; return f; }); T("array", () => { Func<object> f = a.Clone; return f; });
    }
    static char get_(this string s, int i) => 'x';
}
