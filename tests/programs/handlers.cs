// Handlers of all kinds with references in structs, lent arguments, iterators and `async`.
using System;
using System.Collections.Generic;
using System.Threading;
using System.Threading.Tasks;
using System.Linq;
class N { public string s; public N(string s) { this.s = s; } public override string ToString() => s; ~N() { } }
class Ex1 : Exception { public N n; public Ex1(N n, Exception i = null) : base("m" + n, i) { this.n = n; } }
struct Disp : IDisposable { public N n; public List<string> l; public void Dispose() { P.J(); l.Add("d" + n); n = null; } }
static class P {
  public static void J() { for (int i = 0; i < 6; i++) new N("j" + i).ToString(); }
  static N Mk(string s) { J(); var n = new N(s + "!"); J(); return n; }
  static string A(int k) { var l = new List<string>(); try { using (new Disp { n = Mk("x"), l = l }) { using var q = new Disp { n = Mk("y"), l = l }; if (k == 1) throw new Ex1(Mk("e")); if (k == 2) return string.Join(",", l) + "ret" + Mk("r"); l.Add("end"); } } catch (Ex1 e) when (e.n.s.Length > 0 && Mk("f") != null) { J(); l.Add("c" + e.n + e.Message); } finally { l.Add("fin" + Mk("z")); } return string.Join(",", l); }
  static string B(int k) { N a = Mk("a"), b = null; for (; ; ) { try { try { b = Mk("b" + k); if (k-- > 0) continue; throw new Ex1(b, new Exception(Mk("in").s)); } finally { J(); a = new N(a + "+" + b); J(); } } catch (Exception e) { J(); try { J(); throw; } catch (Ex1 f) { J(); return a + "|" + (ReferenceEquals(e, f)) + f.InnerException.Message + f.n + b; } } } }
  static string C() { N loc = Mk("o"); string r = ""; try { Act(() => { J(); throw new Ex1(loc); }); } catch (Exception e) when (F1(e, ref r, ref loc)) { r += "no"; } catch (Ex1 e) { J(); r += "yes" + e.n + loc; } return r; }
  static bool F1(Exception e, ref string r, ref N loc) { J(); r += "flt" + ((Ex1)e).n; loc = Mk("chg"); return false; }
  static void Act(Action a) { N k = Mk("k"); try { a(); } finally { J(); last = k + "L"; } } static string last;
  static async Task<string> D(int n) { N a = Mk("as"); V2 v = new V2 { a = Mk("v1"), b = n, c = Mk("v2") }; string r = ""; for (int i = 0; i < n; i++) { J(); await Task.Yield(); N t = a; a = Mk("t" + i); r += t; try { await Th(i); } catch (Ex1 e) { await Task.Delay(1); J(); r += e.n; } finally { await Task.Yield(); r += v.a + "" + v.c; v.a = Mk("n" + i); } } return r; }
  static async Task<N> Th(int i) { var x = Mk("th" + i); await Task.Yield(); J(); if (i % 2 == 1) throw new Ex1(x); return x; }
  struct V2 { public N a; public int b; public N c; }
  static IEnumerable<string> E(IEnumerable<N> src) { N p = null; foreach (var x in src) { J(); if (p != null) yield return p + "" + x; p = x; J(); } try { yield return Mk("last").s; } finally { J(); last += Mk("dispo"); } }
  static string G<T>(T a, T b, Func<T, T, string> f) where T : class { T c = a; try { a = b; J(); b = null; J(); throw new Ex1(Mk("g")); } catch (Ex1) { J(); return f(a, c); } }
  static string H() { var a = new (N, string, (N, int)[])[3]; for (int i = 0; i < 3; i++) { a[i] = (Mk("h" + i), "s" + i, new[] { (Mk("q" + i), i) }); } J(); ref var r = ref a[1].Item3[0]; a = null; J(); r.Item1 = Mk("set"); return r.Item1 + "" + r.Item2; }
  static string I(params object[] o) { J(); return string.Concat(o.Select(x => { J(); return x + ";"; })); }
  static string K() { object o = (Mk("t1"), 5, Mk("t2")); J(); var (x, y, z) = ((N, int, N))o; o = null; J(); object b2 = new KeyValuePair<N, V2>(x, new V2 { a = z, c = Mk("t3") }); J(); var k = (KeyValuePair<N, V2>)b2; return k.Key + "" + k.Value.a + k.Value.c; }
  static string M(int d) { if (d == 0) { J(); return "."; } N a = Mk("d" + d); string s = M(d - 1); return a + s + M(d - 1); }
  static string Q() { var t = Enumerable.Range(0, 8).Select(i => new Thread(() => { for (int k = 0; k < 30; k++) { var s = A(k % 3) + B(2) + C(); lock (res) res[i] = s; } })).ToList(); t.ForEach(x => x.Start()); t.ForEach(x => x.Join()); return res.Distinct().Count() + ""; } static string[] res = new string[8];
  static void Main() { for (int i = 0; i < 2; i++) { Console.WriteLine(A(0)); Console.WriteLine(A(1)); Console.WriteLine(A(2)); Console.WriteLine(B(2)); Console.WriteLine(C() + last); Console.WriteLine(D(4).Result); Console.WriteLine(string.Join("/", E(new[] { Mk("1"), Mk("2"), Mk("3") })) + last); Console.WriteLine(G("a" + i, "b" + i, (x, y) => { J(); return x + y; })); Console.WriteLine(H()); Console.WriteLine(I(Mk("p1"), 5, Mk("p2"), new V2 { a = Mk("p3") }.a)); Console.WriteLine(K()); Console.WriteLine(M(4)); Console.WriteLine(Q()); } }
}
