// A variable that is lent to a call, and read or lent once more in the same expression: each argument has the value from when it is its turn.
using System;
static class P
{
    struct S { public int a, b; public string s; }
    static int G(ref int x) { x++; return x; }
    static int Gs(ref S x) { x.a += 10; x.s += "!"; return x.a; }
    static string H(ref string s) { s += "x"; return s; }
    static int Reads(ref int a, int b) => a * 100 + b;
    static int Reads2(in int a, int b, in int c) => a * 10000 + b * 100 + c;
    static int ReadsS(in S a, int b) => a.a * 1000 + a.s.Length * 100 + b;
    static string ReadsT(ref string a, string b) => a + "|" + b;
    static int Writes(ref int a, int b) { a += b; return a; }
    static int WritesS(ref S a, int b) { a.b += b; return a.b + a.a; }
    static long Wide(ref int a, long b) => a * 1000L + b;
    static void Main()
    {
        int x = 1; Console.WriteLine(Reads(ref x, G(ref x))); x = 1; Console.WriteLine(Reads(ref x, G(ref x) + 5)); x = 1; Console.WriteLine(Reads(ref x, -(G(ref x) * 2 + 5)));
        x = 1; Console.WriteLine(Reads2(x, G(ref x) + 1, G(ref x) + 2)); x = 1; Console.WriteLine(Reads2(in x, G(ref x) + 1, in x));
        x = 1; Console.WriteLine(Writes(ref x, G(ref x) + 5)); Console.WriteLine(x); x = 1; Console.WriteLine(Wide(ref x, (long)G(ref x) + 7)); x = 1; Console.WriteLine(Wide(ref x, (byte)(G(ref x) + 300)));
        var s = new S { a = 1, b = 2, s = "s" }; Console.WriteLine(ReadsS(in s, Gs(ref s))); Console.WriteLine(ReadsS(in s, Gs(ref s) + 3)); Console.WriteLine(WritesS(ref s, Gs(ref s) + 3)); Console.WriteLine(s.b); Console.WriteLine(Reads(ref s.a, G(ref s.a) + 3)); Console.WriteLine(Reads(ref s.a, Gs(ref s) * 2));
        string t = "t"; Console.WriteLine(ReadsT(ref t, H(ref t))); Console.WriteLine(ReadsT(ref t, H(ref t).ToUpper())); Console.WriteLine(ReadsT(ref t, (string)(object)H(ref t)));
        int y = 3; Console.WriteLine(y + G(ref y) * 2 + y); y = 3; Console.WriteLine((y << 1) + Reads(ref y, G(ref y) ^ 1) + y); var z = new int[] { 1, 2, 3, 4, 5, 6, 7, 8, 9 }; y = 3; Console.WriteLine(z[y] + z[G(ref y) + 1] + Reads(ref y, z[G(ref y) + 1]));
        Inner(4, ref x); Console.WriteLine(x);
    }
    static void Inner(int p, ref int q) { Console.WriteLine(Reads(ref p, G(ref p) + 5)); Console.WriteLine(Reads(ref q, G(ref q) + 5)); Console.WriteLine(Writes(ref p, G(ref p) + 5)); Console.WriteLine(Writes(ref q, (int)(long)G(ref q) * 3)); Console.WriteLine(p); }
}
