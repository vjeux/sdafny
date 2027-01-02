// 200,000 objects with a lock and a hash.
using System;
public class P { public static void Main() { int n = 0; for (int i = 0; i < 200000; i++) { var o = new object(); n ^= o.GetHashCode() & 0; lock (o) n++; } Console.WriteLine(n); } }
