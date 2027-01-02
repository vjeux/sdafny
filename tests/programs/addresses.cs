// 17 ways to get a `ref` into something that nobody else has. The collector must not free it.
using System;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Collections.Generic;
ref struct R1 { public ref int f; public ref int G() => ref f; public R1(ref int x) { f = ref x; } public ref int At(int i) => ref Unsafe.Add(ref f, i); }
ref struct R2 { public R1 a; public Span<int> s; public Span<int> Sl(int i) => s.Slice(i).Slice(1); }
static class P {
  static int[] Mk(int k) { var a = new int[40]; Array.Fill(a, k); return a; }
  static ref int First(int[] a) => ref a[0];
  static long Work(int n) { long s = 0; for (int i = 0; i < n; i++) { s += new int[30 + i % 9].Length; } return s; }
  static ref int Cond(int k, bool b) { int[] x = Mk(k), y = Mk(k); return ref Unsafe.Add(ref b ? ref x[1] : ref First(y), 5); }
  static ref int Loop(int k) { ref int r = ref First(Mk(k)); for (int i = 0; i < 5; i++) r = ref Unsafe.Add(ref r, 2); return ref r; }
  static ref int Fld(int k) { var r = new R1(ref Mk(k)[3]); return ref r.At(4); }
  static ref int Fld2(int k) { var r = new R1(ref Mk(k)[3]); return ref Unsafe.Subtract(ref Unsafe.Add(ref r.G(), 4), 2); }
  static ref int Fld3(int k) { var r = new R2 { a = new R1(ref Mk(k)[3]) }; return ref Unsafe.AddByteOffset(ref r.a.f, (nint)8); }
  static Span<int> Sl(int k) { var r = new R2 { s = Mk(k) }; return r.Sl(3); }
  static Span<byte> By(int k) => MemoryMarshal.AsBytes(Mk(k).AsSpan(2)).Slice(4, 8);
  static ReadOnlySpan<char> Ch(int k) => MemoryMarshal.CreateReadOnlySpan(ref MemoryMarshal.GetReference(new string((char)k, 30).AsSpan(3)), 10);
  static Memory<int> Mem(int k) => Mk(k).AsMemory().Slice(3).Slice(2, 5);
  static Span<int> Coll(int k) { var l = new List<int>(Mk(k)); return CollectionsMarshal.AsSpan(l)[5..9]; }
  static ref int Arr(int k) => ref MemoryMarshal.GetArrayDataReference(Mk(k));
  static ref int Arr2(int k) => ref Unsafe.Add(ref MemoryMarshal.GetArrayDataReference(Mk(k)), 7);
  static ref int Cast(int k) => ref Unsafe.As<byte, int>(ref Unsafe.Add(ref Unsafe.As<int, byte>(ref Mk(k)[0]), 8));
  static ref int Md(int k) { var m = new int[5, 5]; for (int i = 0; i < 25; i++) m[i / 5, i % 5] = k; return ref Unsafe.Add(ref m[1, 1], 1); }
  static ref int En(int k) { foreach (ref int x in Mk(k).AsSpan(4)) return ref Unsafe.Add(ref x, 1); throw new Exception(); }
  static ref int Dic(int k) { var d = new Dictionary<int, int>(); for (int i = 0; i < 20; i++) d[i] = k; return ref CollectionsMarshal.GetValueRefOrNullRef(d, 7); }
  static bool All(ReadOnlySpan<int> s, int c) { foreach (var x in s) if (x != c) return false; return s.Length > 0; }
  static void Main() {
    var bad = new int[20];
    for (int k = 50; k < 56; k++) {
      ref int a = ref Cond(k, true); ref int b = ref Cond(k, false); ref int c = ref Loop(k); ref int d = ref Fld(k); ref int e = ref Fld2(k); ref int f = ref Fld3(k); var g = Sl(k); var h = By(k); var i = Ch(k); var j = Mem(k); var l = Coll(k); ref int m = ref Arr(k); ref int n = ref Arr2(k); ref int o = ref Cast(k); ref int p = ref Md(k); ref int q = ref En(k); ref int r = ref Dic(k);
      Work(6000000);
      if (a != k) bad[0]++; if (b != k) bad[1]++; if (c != k) bad[2]++; if (d != k) bad[3]++; if (e != k) bad[4]++; if (f != k) bad[5]++; if (!All(g, k)) bad[6]++; if (!All(MemoryMarshal.Cast<byte, int>(h), k)) bad[7]++; if (i.ToString() != new string((char)k, 10)) bad[8]++; if (!All(j.Span, k)) bad[9]++; if (!All(l, k)) bad[10]++; if (m != k) bad[11]++; if (n != k) bad[12]++; if (o != k) bad[13]++; if (p != k) bad[14]++; if (q != k) bad[15]++; if (r != k) bad[16]++;
    }
    Console.WriteLine(string.Join(" ", bad));
  }
}
