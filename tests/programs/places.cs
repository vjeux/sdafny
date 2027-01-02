// `ref` parameters and variables that are given another place to point to.
using System;
struct S { public int A; public long B; public S(int a, long b) { A = a; B = b; } }
static class P
{
    static int s = 7; static string t = "t"; static S u = new S(1, 2); static int[] a = { 10, 20, 30 };
    static void One(ref int x) { x = ref x; x++; }
    static void Two(ref int x, ref int y) { x++; x = ref y; x += 10; y += 100; }
    static void Three(ref string x, bool b) { x += "1"; if (b) x = ref t; x += "2"; }
    static ref int Most(ref int x, ref int y, ref int z) { if (y > x) x = ref y; if (z > x) x = ref z; return ref x; }
    static void Struct(ref S x, ref S y) { x.A = 5; x = ref y; x.A = 6; x.B = y.A; x = new S(8, 9); }
    static void Loop(ref int x) { for (int i = 0; i < a.Length; i++) { x = ref a[i]; x *= 2; } }
    static long Lend(ref long x, ref long y, int n) { if (n == 0) { x = ref y; return x; } return Lend(ref y, ref x, n - 1) + x; }
    static void Main()
    {
        int i = 1, j = 2, k = 3; One(ref i); One(ref s); Console.WriteLine(i + " " + s);
        Two(ref i, ref j); Two(ref i, ref i); Two(ref s, ref a[1]); Console.WriteLine(i + " " + j + " " + s + " " + a[1]);
        string q = "q"; Three(ref q, true); Three(ref q, false); Three(ref t, true); Console.WriteLine(q + " " + t);
        Most(ref i, ref j, ref k) = 1000; Most(ref i, ref j, ref k) += 1; Console.WriteLine(i + " " + j + " " + k);
        var v = new S(3, 4); Struct(ref v, ref u); Console.WriteLine(v.A + " " + v.B + " " + u.A + " " + u.B); Struct(ref u, ref u); Console.WriteLine(u.A + " " + u.B);
        Loop(ref i); Console.WriteLine(i + " " + string.Join(",", a));
        long m = 5, n = 6; Console.WriteLine(Lend(ref m, ref n, 3) + " " + Lend(ref m, ref m, 2));
        ref int r = ref i; r++; r = ref j; r++; r = ref Most(ref r, ref k, ref s); r++; Console.WriteLine(i + " " + j + " " + k + " " + s);
    }
}
