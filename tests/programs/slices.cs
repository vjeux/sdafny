// A slice of a text or an array is all that is left of it. The collector must not free it.
using System;
using System.Collections.Generic;
static class P {
  static ReadOnlySpan<char> Text(int k) => new string((char)('a' + k), 40).AsSpan().Slice(3);
  static ReadOnlySpan<char> Trimmed(int k) => ("  " + new string((char)('a' + k), 40) + "  ").AsSpan().Trim();
  static Span<int> Nums(int k) { var a = new int[50]; Array.Fill(a, k); return a.AsSpan(10, 20).Slice(2); }
  static long Work(int n) { long s = 0; for (int i = 0; i < n; i++) { var x = new string('#', 20 + i % 50); s += x.Length + new int[30].Length; } return s; }
  static bool All<T>(ReadOnlySpan<T> s, T c) where T : IEquatable<T> { foreach (var x in s) if (!x.Equals(c)) return false; return true; }
  static void Main() {
    int bad1 = 0, bad2 = 0, bad3 = 0; long w = 0;
    for (int k = 0; k < 6; k++) {
      var a = Text(k); var b = Trimmed(k); var c = Nums(k);
      w += Work(8000000);
      if (!All(a, (char)('a' + k))) bad1++; if (!All(b, (char)('a' + k))) bad2++; if (!All<int>(c, k)) bad3++;
    }
    Console.WriteLine(w + " " + bad1 + " " + bad2 + " " + bad3);
  }
}
