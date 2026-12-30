using System; using System.Threading; using System.Threading.Tasks; using System.Collections.Generic; using System.Linq;
class P {
  static int n; static object l = new object();
  static async Task<int> A(int k) { await Task.Yield(); await Task.Delay(5); return k * k; }
  static int Main() {
    var ts = new List<Thread>();
    for (int i = 0; i < 8; i++) { var t = new Thread(() => { for (int j = 0; j < 10000; j++) lock (l) n++; }); t.Start(); ts.Add(t); }
    foreach (var t in ts) t.Join();
    Console.WriteLine(n);
    var e = new ManualResetEvent(false); var a = new AutoResetEvent(false);
    new Thread(() => { e.WaitOne(); Console.WriteLine("set"); a.Set(); }).Start(); e.Set(); a.WaitOne(); Console.WriteLine("done");
    Console.WriteLine(a.WaitOne(20));
    var s = new SemaphoreSlim(2); s.Wait(); s.Wait(); Console.WriteLine(s.Wait(10)); s.Release(); Console.WriteLine(s.Wait(10));
    Console.WriteLine(Task.Run(() => 42).Result);
    Console.WriteLine(Task.WhenAll(Enumerable.Range(0, 10).Select(A)).Result.Sum());
    Parallel.For(0, 1000, i => Interlocked.Increment(ref n)); Console.WriteLine(n);
    try { Task.Run(() => throw new InvalidOperationException("x")).Wait(); } catch (AggregateException x) { Console.WriteLine(x.InnerException.Message); }
    var big = new Thread(() => Console.WriteLine(Deep(100000)), 256 << 20); big.Start(); big.Join();
    Environment.ExitCode = 7; return 5;
  }
  static int Deep(int k) => k == 0 ? 0 : 1 + Deep(k - 1);
}
