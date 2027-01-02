// `new T()` for a struct with a constructor of its own.
using System; using System.Collections.Generic;
class Thr { public Thr() { throw new InvalidOperationException("ctor"); } } struct SC { public int a; public string s; public SC() { a = 9; s = "made"; } } struct Plain { public int a; } class Ok { public int v = 4; } struct G<T> { public T t; public int n; public G() { n = 3; t = default; } }
static class P
{
    static T Mk<T>() where T : new() => new T(); static T Act<T>() => Activator.CreateInstance<T>(); static List<T> Many<T>(int n) where T : new() { var l = new List<T>(); for (int i = 0; i < n; i++) l.Add(new()); return l; }
    static void Main()
    {
        Console.WriteLine(Mk<SC>().a + Mk<SC>().s + Act<SC>().a + Mk<Plain>().a + Mk<Ok>().v + Act<Ok>().v + Mk<int>() + Mk<G<string>>().n + Mk<G<int>>().n + default(SC).a + (new SC[1])[0].a + Many<SC>(3)[2].s + Mk<DateTime>() + Mk<(int, string)>());
        try { Mk<Thr>(); } catch (Exception e) { Console.WriteLine((e.InnerException ?? e).Message); }
    }
}
