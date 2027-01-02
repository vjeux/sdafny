// References in all kinds of places, while several threads make garbage.
using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.CompilerServices;
using System.Text;
class N { public N next; public string s; public int[] big = new int[8]; public N(string s, N n = null) { this.s = s; next = n; } public override string ToString() => s + (next == null ? "" : "." + next); }
struct V { public N a; public int i; public N b; public V(int k) { a = new N("a" + k); i = k; b = new N("b" + k); } public override string ToString() => a + "," + i + "," + b; public N Swap() { var t = a; a = new N("sw" + i, t); return b; } }
struct W { public V v; public string t; }
ref struct RS { public Span<N> sp; public ref N r; }
static class P {
  static string G(string p, int k) { var sb = new StringBuilder(); for (int i = 0; i < 3; i++) sb.Append(p).Append(k); return sb.ToString(); }
  static N Mk(string s) { for (int i = 0; i < 5; i++) new N("junk" + i); return new N(G(s, 1)); }
  static void Chg(ref N r, int k) { var old = r; r = Mk("chg" + k); r.next = old; if (k > 0) Chg(ref r, k - 1); }
  static void Out(out N r, out V v) { r = Mk("o"); v = new V(5); v.b = Mk(r.s); }
  static V RetV(int k) { var v = new V(k); Mk("x"); return v; }
  static string Cat(N a, N b, V v, string c, W w) => a + "|" + b + "|" + v + "|" + c + "|" + w.v + w.t;
  static (N, string, V) Tup(int k) => (Mk("t" + k), G("u", k), RetV(k));
  static N Thr(int k) { if (k == 0) throw new Exception(Mk("ex").ToString()); return Thr(k - 1); }
  static IEnumerable<N> It(int n) { for (int i = 0; i < n; i++) { var l = Mk("it" + i); yield return new N("y" + i, l); Mk("z"); } }
  static string Fin(int k) { N a = Mk("fa"); string r = ""; try { a = new N("in", a); Thr(k); } catch (Exception e) when (Filt(e, a)) { Mk("g"); r = e.Message + a; try { throw new InvalidOperationException(Mk("inner").s, e); } catch (Exception f) { Mk("h"); r += f.Message + f.InnerException.Message + a; } } finally { a = Mk("fin"); r += a; } return r + a; }
  static bool Filt(Exception e, N a) { Mk("filter"); return e.Message.Length > 0 && a.s == "in"; }
  static int FinRet(ref N n) { try { n = Mk("r1"); return n.s.Length; } finally { n = new N("after", n); Mk("k"); } }
  static N Elem(N[] arr, int i) { ref N r = ref arr[i]; arr = null; Mk("e"); r = new N("el", r); Mk("e"); return r; }
  static string SpanT(int n) { Span<N> s = new N[] { Mk("s0"), Mk("s1"), Mk("s2") }; var t = s.Slice(1); s = default; Mk("q"); t[0] = Mk("ns"); var rs = new RS { sp = t, r = ref t[1] }; t = default; Mk("w"); rs.r = new N("viaref", rs.r); return rs.sp[0] + "" + rs.sp[1]; }
  static object Box(int k) { object o = RetV(k); Mk("m"); object p = new W { v = RetV(k), t = G("w", k) }; return o + "" + ((W)p).v + ((W)p).t; }
  static string Coal(N a) => (a ?? Mk("coal")).s + (a?.next ?? Mk("c2")).s;
  static string Cond(bool b, int k) => Cat(b ? Mk("t") : new N("f", Mk("ff")), Mk("2"), b ? RetV(k) : new V(k + 1), b ? G("g", k) : null, new W { v = RetV(9), t = Mk("last").s });
  static string Gen<T>(T t, Func<T> f) { var l = new List<T> { t, f() }; Mk("l"); T u = f(); Mk("l"); l.Add(u); var d = new Dictionary<string, T> { [G("k", 1)] = f(), [G("k", 2)] = t }; return string.Join(";", l) + string.Join(";", d.Select(x => x.Key + x.Value)); }
  static string Loop(int n) { N a = null, b = Mk("b"); V v = new V(0); for (int i = 0; i < n; i++) { N c = a; a = Mk("a" + i); if (i % 3 == 1) { b = c; v.Swap(); } else if (i % 3 == 2) { v = RetV(i); b = new N("bb", b?.next); } else v.a.next = a; } return a + "|" + b + "|" + v; }
  static string Lam() { N cap = Mk("cap"); V vc = RetV(3); Func<N, string> f = x => { cap = new N("n", cap); var q = vc.Swap(); return x + "" + cap + q + vc; }; Mk("p"); return f(Mk("arg")) + f(Mk("arg2")); }
  static string Arr2() { var m = new N[2, 2]; m[0, 1] = Mk("m"); m[1, 0] = new N("m2", m[0, 1]); var j = new V[3]; j[1] = RetV(1); j[2].a = Mk("ja"); j[1].Swap(); ref V rv = ref j[2]; j = null; Mk("zz"); rv.b = Mk("jb"); return m[1, 0] + "" + m[0, 1] + rv; }
  static string Inst(int k) { var t = Tup(k); var (a, b, c) = Tup(k + 1); Mk("u"); return t.Item1 + t.Item2 + t.Item3 + a + b + c + Tup(k + 2); }
  static string Interp(int k) => $"{Mk("i1")} {k} {RetV(k)} {G("i", k)} {Mk("i2").next?.s ?? "nul"}";
  static object Sta; static V StV; [ThreadStatic] static N Ts;
  static string Stat() { Sta = Mk("st"); StV = RetV(8); Ts = Mk("ts"); Mk("a"); StV.Swap(); Chg(ref Ts, 2); return Sta + "" + StV + Ts; }
  static string NestTry(int k) { var s = ""; for (int i = 0; i < 4; i++) { N l = Mk("lp" + i); try { try { if (i == 1) continue; if (i == 3) break; s += l; if (i == 2) Thr(1); } finally { l = new N("F", l); s += l; Mk("x"); } s += "E" + l; } catch (Exception e) { Mk("c"); s += "C" + e.Message + l; } } return s; }
  static void Main() {
    for (int q = 0; q < 3; q++) {
      N n = Mk("n"); Chg(ref n, 3); Console.WriteLine(n); Out(out n, out V v); Console.WriteLine(n + " " + v); Console.WriteLine(Fin(2)); Console.WriteLine(FinRet(ref n) + " " + n);
      Console.WriteLine(Elem(new[] { Mk("0"), Mk("1") }, 1)); Console.WriteLine(SpanT(1)); Console.WriteLine(Box(4)); Console.WriteLine(Coal(null) + Coal(new N("a")) + Coal(new N("b", new N("c")))); Console.WriteLine(Cond(true, 1) + Cond(false, 2));
      Console.WriteLine(Gen(Mk("g"), () => Mk("gg")) + Gen(new V(2), () => RetV(6)) + Gen("s", () => G("sg", 2)) + Gen((1, "x"), () => (2, G("sg", 2)))); Console.WriteLine(Loop(8)); Console.WriteLine(Lam()); Console.WriteLine(Arr2()); Console.WriteLine(Inst(1)); Console.WriteLine(Interp(3)); Console.WriteLine(Stat()); Console.WriteLine(NestTry(1)); Console.WriteLine(string.Join("/", It(4)));
    }
  }
}
