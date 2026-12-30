using System; using System.Collections.Generic; using System.Linq; using System.Runtime.InteropServices;
struct Two { public string A; public int B; public Two(string a, int b) { A = a; B = b; } public override string ToString() => $"{A ?? "-"}:{B}"; }
struct Three { public string A; public long B; public string C; public override string ToString() => $"{A ?? "-"}:{B}:{C ?? "-"}"; }
static class P {
  static string S<T>(IEnumerable<T> l) => string.Join(",", l.Select(x => x == null ? "-" : x.ToString()));
  static string[] A(int n) => Enumerable.Range(0, n).Select(i => "s" + i).ToArray();
  static Two[] B(int n) => Enumerable.Range(0, n).Select(i => new Two("t" + i, i)).ToArray();
  static Three[] C(int n) => Enumerable.Range(0, n).Select(i => new Three { A = "u" + i, B = i, C = "v" + i }).ToArray();
  static void Main() {
    for (int n = 0; n < 20; n++) {
      var a = A(n); Array.Clear(a); Console.WriteLine(n + " " + S(a)); a = A(n); a.AsSpan().Clear(); Console.WriteLine("  " + S(a)); a = A(n); a.AsSpan(n / 3).Clear(); Console.WriteLine("  " + S(a)); a = A(n); Array.Clear(a, n / 3, n / 2); Console.WriteLine("  " + S(a));
      a = A(n); a.AsSpan(n / 4).Fill("x"); Console.WriteLine("  " + S(a)); a = A(n); Array.Fill(a, "y"); Console.WriteLine("  " + S(a)); a = A(n); a.AsSpan(0, n / 2).CopyTo(a.AsSpan(n / 2)); Console.WriteLine("  " + S(a)); a = A(n); a.AsSpan(n / 2).CopyTo(a.AsSpan()); Console.WriteLine("  " + S(a));
      var b = B(n); Array.Clear(b); Console.WriteLine("  " + S(b)); b = B(n); b.AsSpan().Clear(); Console.WriteLine("  " + S(b)); b = B(n); b.AsSpan(n / 3).Clear(); Console.WriteLine("  " + S(b)); b = B(n); Array.Clear(b, n / 3, n / 2); Console.WriteLine("  " + S(b)); b = B(n); b.AsSpan(n / 3).Fill(new Two("z", 9)); Console.WriteLine("  " + S(b)); b = B(n); Array.Copy(b, 0, b, n / 3, n - n / 3); Console.WriteLine("  " + S(b));
      var c = C(n); Array.Clear(c); Console.WriteLine("  " + S(c)); c = C(n); c.AsSpan().Clear(); Console.WriteLine("  " + S(c)); c = C(n); c.AsSpan(n / 3).Clear(); Console.WriteLine("  " + S(c)); c = C(n); Array.Clear(c, n / 3, n / 2); Console.WriteLine("  " + S(c));
      var l = A(n).ToList(); l.Clear(); Console.WriteLine("  " + l.Count + S(CollectionsMarshal.AsSpan(l).ToArray())); l.AddRange(A(n / 2)); Console.WriteLine("  " + S(l)); var q = new Queue<string>(A(n)); q.Clear(); q.Enqueue("e"); Console.WriteLine("  " + S(q)); var st = new Stack<Two>(B(n)); st.Clear(); st.Push(new Two("p", 1)); Console.WriteLine("  " + S(st));
      var h = new HashSet<string>(A(n)); h.Clear(); Console.WriteLine("  " + h.Contains("s1") + S(h)); h.Add("k"); Console.WriteLine("  " + S(h)); var d = A(n).ToDictionary(x => x, x => 1); d.Clear(); Console.WriteLine("  " + d.ContainsKey("s2")); d["w"] = 1; Console.WriteLine("  " + S(d));
      a = A(n); Array.Reverse(a); Console.WriteLine("  " + S(a)); a.AsSpan().Reverse(); Console.WriteLine("  " + S(a)); b = B(n); b.AsSpan().Reverse(); Console.WriteLine("  " + S(b)); c = C(n); Array.Reverse(c); Console.WriteLine("  " + S(c)); Array.Resize(ref c, n + 2); Console.WriteLine("  " + S(c)); a = A(n); Array.Resize(ref a, n / 2); Console.WriteLine("  " + S(a));
      Console.WriteLine("  " + Array.IndexOf(A(n), "s3") + " " + Array.LastIndexOf(A(n), "s1") + " " + A(n).AsSpan().IndexOf("s2") + " " + A(n).AsSpan().SequenceEqual(A(n)) + " " + A(n).AsSpan().Contains("s0"));
    }
    var m = new string[3, 5]; for (int i = 0; i < 3; i++) for (int j = 0; j < 5; j++) m[i, j] = i + "" + j; Array.Clear(m, 2, 9); Console.WriteLine(S(m.Cast<string>())); Array.Clear(m); Console.WriteLine(S(m.Cast<string>()));
    foreach (var t in new Func<object>[] { () => (Two)(object)new Three(), () => (int)(object)(uint)3, () => (Three)(object)new Two(), () => (DayOfWeek)(object)3, () => (int)(object)DayOfWeek.Friday, () => (long)(object)3, () => (Two)(object)new Two("q", 4), () => { object[,] o = new string[1, 1]; o[0, 0] = "ok"; return o[0, 0]; }, () => { object[,] o = new string[1, 1]; o[0, 0] = 5; return o[0, 0]; }, () => { object[,] o = new string[1, 1]; o[0, 0] = null; return o[0, 0]; } })
      try { Console.WriteLine("got " + t()); } catch (Exception e) { Console.WriteLine(e.GetType() + ": " + e.Message); }
    int x = -1; nint y = 5; ulong big = 0xffffffffffffffff; Console.WriteLine((y + x) + " " + (y > x) + " " + (y < x) + " " + unchecked((long)big + x) + " " + ((nuint)5 > (uint)x));
    for (long k = -1; k < 3; k++) switch (k) { case 0: Console.WriteLine("zero"); break; case 1: Console.WriteLine("one"); break; default: Console.WriteLine("other " + k); break; } switch (0x100000000L) { case 0: Console.WriteLine("wrong"); break; case 1: Console.WriteLine("wrong 1"); break; default: Console.WriteLine("right"); break; }
    Fin(); Console.WriteLine("end");
  }
  static void Fin() { int i = 0; bool seen = false; again: try { if (!seen) throw new Exception(); Console.WriteLine("body"); } catch { Console.WriteLine("caught"); seen = true; goto again; } finally { do { Console.WriteLine("finally " + i); i++; } while (i % 3 != 0); } Console.WriteLine("behind"); foreach (var k in new[] { 1, 2, 3 }) { try { if (k == 2) continue; if (k == 3) break; Console.WriteLine("k" + k); } finally { for (int j = 0; j < k; j++) Console.Write(j); Console.WriteLine(); } } }
}
