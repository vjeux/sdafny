// Calls that go deep, in many threads at once, with objects that only their frames know. Exceptions come from far below, and the collector runs meanwhile.
using System;
using System.Collections.Generic;
using System.Threading;

public class Stacks {
    class Node { public Node Next; public int Value; }
    static Node Build(int n) { if (n == 0) return null; var me = new Node { Value = n }; me.Next = Build(n - 1); if (n % 5000 == 0) GC.Collect(0); return me; }
    static long Sum(Node a) { long s = 0; for (; a != null; a = a.Next) s += a.Value; return s; }
    static int Fail(int n, object keep) { if (n == 0) throw new InvalidOperationException("bottom"); var mine = new int[] { n, n }; int r = Fail(n - 1, mine); return r + mine[0] + keep.GetHashCode(); }
    static long Up(int n) {
        // Goes down and comes back again and again, around the places where a stack gets another piece.
        long s = 0;
        for (int i = 0; i < 40; i++) { s += Sum(Build(n + i * 97)); }
        return s;
    }
    static long Tree(int depth, object a, object b, object c) { if (depth == 0) return a.ToString().Length + b.ToString().Length + c.ToString().Length; string s = "x" + depth; return Tree(depth - 1, s, a, b) + (depth % 1000 == 0 ? Tree(20, s, b, c) : 0) + s.Length; }
    public static void Main() {
        Console.WriteLine(Sum(Build(20000)));
        try { Fail(10000, new object()); } catch (InvalidOperationException e) { Console.WriteLine(e.Message); }
        Console.WriteLine(Sum(Build(3000)));
        var all = new List<Thread>();
        var results = new long[200];
        for (int i = 0; i < results.Length; i++) {
            int k = i;
            var t = new Thread(() => {
                long r = Sum(Build(2000 + k * 20)) + Tree(1000 + k, "a", "bb", "ccc");
                try { Fail(1000 + k * 10, "keep"); } catch (InvalidOperationException) { r++; }
                results[k] = r + Sum(Build(1000));
            }, 64 * 1024 * 1024);
            all.Add(t);
            t.Start();
        }
        all.ForEach(t => t.Join());
        long sum = 0; foreach (var r in results) sum = sum * 31 + r;
        Console.WriteLine(sum);
        long far = 0; int bottom = 0;
        var deep = new Thread(() => { far = Sum(Build(400000)); far += Up(3000); try { Fail(200000, "keep"); } catch (InvalidOperationException) { bottom++; } far += Sum(Build(50000)); }, 1024 * 1024 * 1024);
        deep.Start(); deep.Join();
        Console.WriteLine(far + " " + bottom);
    }
}
