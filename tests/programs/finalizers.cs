// Finalizers: which objects get one and when, `SuppressFinalize` and `ReRegisterForFinalize`, weak references before and after, and what .NET's library does with its own. The order of those that come at the same time is nobody's business.
using System; using System.Collections.Generic; using System.Runtime.CompilerServices; using System.Runtime.ConstrainedExecution; using System.Threading;
class F { public int N; public F Next; public F(int n) { N = n; } ~F() { P.Say("F" + N + (Next == null ? "" : "->" + Next.N)); } }
class C : CriticalFinalizerObject { public int N; public C(int n) { N = n; } ~C() { P.Say("C" + N); } }
class S : F { public S(int n) : base(n) { } ~S() { P.Say("S" + N); } }
class R { public static R Kept; public int T; ~R() { P.Say("R" + T); if (++T < 3) { Kept = this; GC.ReRegisterForFinalize(this); } } }
class X { public int N; public X(int n) { N = n; if (n == 2) throw new Exception("no"); } ~X() { P.Say("X" + N); } }
class M : ICloneable { public int N; public object Clone() => MemberwiseClone(); ~M() { P.Say("M" + N); } }
public class P {
  static readonly List<string> said = new(); public static void Say(string s) { lock (said) said.Add(s + (Thread.CurrentThread.IsBackground ? "" : " in front") + (Thread.CurrentThread.IsThreadPoolThread ? " pool" : "")); }
  static void Done(string what) { GC.Collect(); GC.WaitForPendingFinalizers(); lock (said) { said.Sort(string.CompareOrdinal); Console.WriteLine(what + ": " + string.Join(" ", said)); said.Clear(); } }
  [MethodImpl(MethodImplOptions.NoInlining)] static void Order() { for (int i = 0; i < 5; i++) { new F(i); new C(i); } new S(9); }
  [MethodImpl(MethodImplOptions.NoInlining)] static WeakReference[] Chain() { var a = new F(1); var b = new F(2); var c = new F(3); a.Next = b; b.Next = c; c.Next = a; return new[] { new WeakReference(a), new WeakReference(b, true), new WeakReference(c, true) }; }
  [MethodImpl(MethodImplOptions.NoInlining)] static void Quiet() { var a = new F(1); var b = new F(2); var c = new F(3); GC.SuppressFinalize(a); GC.SuppressFinalize(b); GC.ReRegisterForFinalize(b); GC.SuppressFinalize("text"); GC.ReRegisterForFinalize("text"); GC.KeepAlive(c); }
  [MethodImpl(MethodImplOptions.NoInlining)] static void Again() { new R(); }
  [MethodImpl(MethodImplOptions.NoInlining)] static void Broken() { for (int i = 1; i < 4; i++) try { new X(i); } catch (Exception e) { Console.WriteLine(e.Message); } }
  [MethodImpl(MethodImplOptions.NoInlining)] static void Copies() { var a = new M { N = 1 }; var b = (M)a.Clone(); b.N = 2; var c = Make<M>(); c.N = 3; var d = (M)RuntimeHelpers.GetUninitializedObject(typeof(M)); d.N = 4; GC.SuppressFinalize(a); var e = (M)a.Clone(); e.N = 5; }
  [MethodImpl(MethodImplOptions.NoInlining)] static void Table(ConditionalWeakTable<object, F> t, object keep) { t.Add(new object(), new F(1)); t.Add(keep, new F(2)); var f = new F(3); t.Add(f, new F(4)); }
  [MethodImpl(MethodImplOptions.NoInlining)] static void Tables() { var t = new ConditionalWeakTable<object, F>(); var k = new object(); Table(t, k); Done("table"); Done("table again"); GC.KeepAlive(k); GC.KeepAlive(t); }
  // Two that lead to each other: the finalizer that runs first says that the other one has nothing to do any more.
  class Q { public int N; public Q Other; public bool Ran; ~Q() { Ran = true; if (!Other.Ran) GC.SuppressFinalize(Other); P.Say("Q"); } }
  [MethodImpl(MethodImplOptions.NoInlining)] static void Waiting() { for (int i = 0; i < 10; i++) { var a = new Q { N = i }; var b = new Q { N = i, Other = a }; a.Other = b; } }
  [MethodImpl(MethodImplOptions.NoInlining)] static WeakReference Ticking(int[] n) { var t = new Timer(_ => Interlocked.Increment(ref n[0]), null, 5, 5); return new WeakReference(t); }
  [MethodImpl(MethodImplOptions.NoInlining)] static void Unclosed(string f) { var w = System.IO.File.Create(f); w.Write(new byte[] { 65, 66, 67 }); }
  static T Make<T>() where T : new() => new T();
  static int Count(List<WeakReference> l) { int n = 0; foreach (var w in l) if (w.IsAlive) n++; return n; }
  [MethodImpl(MethodImplOptions.NoInlining)] static List<WeakReference> Locals() { var l = new List<WeakReference>(); for (int i = 0; i < 2000; i++) { var v = new byte[100]; var t = new ThreadLocal<byte[]>(() => v); _ = t.Value; l.Add(new WeakReference(v)); var b = new System.Collections.Concurrent.ConcurrentBag<byte[]> { v }; } return l; }
  public static void Main() {
    Order(); Done("order"); var w = Chain(); Done("chain"); Console.WriteLine($"{w[0].IsAlive} {w[1].IsAlive} {w[2].IsAlive}"); Done("again"); Console.WriteLine($"{w[0].IsAlive} {w[1].IsAlive} {w[2].IsAlive}");
    Quiet(); Done("quiet"); Again(); Done("first"); R.Kept = null; Done("second"); R.Kept = null; Done("third"); R.Kept = null; Done("fourth");
    Broken(); Done("broken"); Copies(); Done("copies");
    Tables(); Done("no table"); Done("no table again"); Waiting(); Done("waiting"); Done("waiting again");
    var n = new int[1]; var tick = Ticking(n); Thread.Sleep(100); Done("timer"); Thread.Sleep(50); Console.WriteLine($"{n[0] > 0} {tick.IsAlive}"); int had = n[0]; Thread.Sleep(100); Console.WriteLine(n[0] == had);
    var f = System.IO.Path.GetTempFileName(); Unclosed(f); Done("file"); Console.WriteLine(new System.IO.FileInfo(f).Length); System.IO.File.Delete(f);
    var l = Locals(); Done("locals"); Done("locals again"); Console.WriteLine(Count(l) < 10);
    for (int i = 0; i < 300000; i++) { new F(0); if (i % 50000 == 0) { lock (said) said.Clear(); } } GC.Collect(); GC.WaitForPendingFinalizers(); lock (said) Console.WriteLine(said.Count > 1000);
    for (int i = 0; i < 1500000; i++) new WeakReference(said); GC.Collect(); GC.WaitForPendingFinalizers(); Console.WriteLine("many weak ones");
    new F(77); Console.WriteLine("the end");
  }
}
