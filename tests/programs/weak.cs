using System;
using System.Collections.Generic;
using System.Runtime.CompilerServices;
// References that don't keep an object, with all kinds of data in front of the objects.
public class P {
  class Node { public int V; public Node(int v) { V = v; } public override string ToString() => "n" + V; }
  static int[] Mess(int i) { var a = new int[1 + i % 7]; for (int k = 0; k < a.Length; k++) a[k] = (i * 0x2345671 + k * 0x1f123bb5) | (i % 3 == 0 ? 0x08000000 : 0); return a; }
  [MethodImpl(MethodImplOptions.NoInlining)] static WeakReference<Node> Lost() => new(new Node(-1));
  public static void Main() {
    var keep = new List<object>(); var refs = new List<WeakReference<Node>>(); var old = new List<WeakReference>(); long sum = 0;
    for (int i = 0; i < 50000; i++) {
      var m = Mess(i); var n = new Node(i); if (i % 10 == 0) keep.Add(m); keep.Add(n);
      refs.Add(new WeakReference<Node>(n)); old.Add(new WeakReference(n, i % 2 == 0));
      if (i % 5 == 0) { refs[i].SetTarget(new Node(i + 1)); keep.Add(refs[i].TryGetTarget(out var q) ? q : "none"); old[i].Target = q; }
    }
    int there = 0; foreach (var r in refs) if (r.TryGetTarget(out var n)) { there++; sum += n.V; }
    foreach (var r in old) if (r.Target is Node n) sum += n.V;
    Console.WriteLine($"{there} {sum} {old[4].IsAlive} {old[4].TrackResurrection} {old[5].Target}");
    var lost = Lost(); GC.Collect(); GC.WaitForPendingFinalizers(); GC.Collect(); Console.WriteLine(lost.TryGetTarget(out _));
    var t = new ConditionalWeakTable<Node, string>(); var k = new Node(7); t.Add(k, "seven"); GC.Collect(); Console.WriteLine(t.TryGetValue(k, out var s) ? s : "none");
    try { new WeakReference<Node>(null).SetTarget(null); Console.WriteLine("null is fine"); } catch (Exception e) { Console.WriteLine(e.GetType().Name); }
    GC.KeepAlive(keep);
  }
}
