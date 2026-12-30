// Fields of which each thread has its own copy, in generic types: each type with other arguments has its own.
using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Linq;
using System.Threading;

class Own<T> where T : class {
    [ThreadStatic] static T last;
    [ThreadStatic] static int times;
    public static string Set(T x) { var had = last; last = x; times++; return $"{typeof(T).Name}: {had?.ToString() ?? "nothing"} after {times}"; }
}
class A { public override string ToString() => "an A"; }
class B { public override string ToString() => "a B"; }

static class Program {
    static void Main() {
        Console.WriteLine(Own<A>.Set(new A()));
        Console.WriteLine(Own<B>.Set(new B()));
        Console.WriteLine(Own<string>.Set("text"));
        Console.WriteLine(Own<A>.Set(null));
        Console.WriteLine(Own<B>.Set(null));
        var t = new Thread(() => { Console.WriteLine(Own<A>.Set(new A())); Console.WriteLine(Own<A>.Set(null)); });
        t.Start();
        t.Join();
        // Each of these has a queue for each thread, in a `ThreadLocal` of its own.
        var a = new ConcurrentBag<A>();
        var b = new ConcurrentBag<B>();
        var s = new ConcurrentBag<string>();
        for (int i = 0; i < 3; i++) { a.Add(new A()); b.Add(new B()); s.Add("text " + i); }
        Console.WriteLine($"{a.Count} {b.Count} {s.Count}");
        Console.WriteLine(string.Join(", ", a.Select(x => x.ToString())));
        Console.WriteLine(string.Join(", ", b.Select(x => x.ToString())));
        Console.WriteLine(string.Join(", ", s.Select(x => x.ToString())));
        while (b.TryTake(out var x)) Console.WriteLine(x);
        Console.WriteLine($"{a.Count} {b.Count} {s.Count}");
        var l = new ThreadLocal<A>(() => new A());
        var m = new ThreadLocal<B>(() => new B());
        var n = new ThreadLocal<List<int>>(() => new List<int> { 1, 2 });
        Console.WriteLine($"{l.Value} {m.Value} {n.Value.Count}");
    }
}
