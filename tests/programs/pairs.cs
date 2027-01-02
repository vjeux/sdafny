// Dependent handles whose first object is gone.
using System; using System.Runtime; using System.Runtime.CompilerServices; using System.Collections.Generic;
public class P {
  class N { public int V; public N(int v) { V = v; } public override string ToString() => "n" + V; }
  [MethodImpl(MethodImplOptions.NoInlining)] static DependentHandle Make(object k) => new DependentHandle(k, new N(7));
  static string S(object o) => o == null ? "null" : o.ToString();
  public static void Main() {
    var k = new object(); var d = Make(k);
    Console.WriteLine(S(d.Dependent)); d.Target = null;
    Console.WriteLine("dependent " + S(d.Dependent)); var (a, b) = d.TargetAndDependent; Console.WriteLine("both " + S(a) + " " + S(b)); b = null; a = null;
    GC.Collect(); var l = new List<object>(); for (int i = 0; i < 100000; i++) l.Add(new long[2] { i, i });
    Console.WriteLine("after " + S(d.Dependent)); GC.KeepAlive(k); GC.KeepAlive(l);
  }
}
