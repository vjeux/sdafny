// Generic types without arguments: their parameters, and the types that they become.
using System; using System.Collections.Generic; using System.Reflection;
class G<T> { public T f; } class G2<A, B> where A : class { }
static class P
{
    static void T(string n, Func<object> f) { object r = null; try { r = f(); Console.WriteLine(n + ": " + (r ?? "null")); } catch (Exception e) { Console.WriteLine(n + ": " + e.GetType().Name); } }
    static void Main()
    {
        T("open", () => typeof(G<>).Name); T("args", () => typeof(G<>).GetGenericArguments().Length); T("arg", () => typeof(G<>).GetGenericArguments()[0].Name); T("args2", () => typeof(Dictionary<,>).GetGenericArguments().Length); T("args3", () => typeof(G<int>).GetGenericArguments()[0]);
        T("def", () => typeof(G<int>).GetGenericTypeDefinition().GetGenericArguments().Length); T("make", () => typeof(G<>).MakeGenericType(typeof(int))); T("make2", () => typeof(G2<,>).MakeGenericType(typeof(int), typeof(string))); T("byref", () => typeof(int).MakeByRefType().Name); T("i128", () => Type.GetTypeCode(typeof(Int128)));
        foreach (var t in new[] { typeof(G<>).GetGenericArguments()[0] }) T("code", () => Type.GetTypeCode(t));
    }
}
