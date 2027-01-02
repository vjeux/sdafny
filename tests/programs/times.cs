// Waiting for no time, for ever, and for times that do not exist.
using System; using System.Threading; using System.Threading.Tasks; using System.Diagnostics;
class P {
  static string Try(Func<object> a) { try { return a().ToString(); } catch (Exception e) { return e.GetType().Name + ": " + e.Message; } }
  static void Main() {
    var l = new object(); var e = new ManualResetEvent(false);
    foreach (var ms in new[] { 0, -1, -2, int.MinValue, int.MaxValue, 1 }) {
      if (ms != -1 && ms != int.MaxValue) { Console.WriteLine(ms + " wait " + Try(() => { lock (l) return Monitor.Wait(l, ms); })); Console.WriteLine("event " + Try(() => e.WaitOne(ms))); Console.WriteLine("join " + Try(() => Thread.CurrentThread.Join(ms))); Console.WriteLine("sleep " + Try(() => { Thread.Sleep(ms); return "x"; })); Console.WriteLine("any " + Try(() => WaitHandle.WaitAny(new[] { e }, ms))); Console.WriteLine("slim " + Try(() => new SemaphoreSlim(0).Wait(ms))); Console.WriteLine("delay " + Try(() => Task.Delay(ms).Wait(1000))); }
      Console.WriteLine("try " + Try(() => { var b = Monitor.TryEnter(l, ms); if (b) Monitor.Exit(l); return b; }));
      bool big = false; var t = new Thread(() => { big = Monitor.TryEnter(l, ms < 0 ? -1 : ms); if (big) Monitor.Exit(l); }); Monitor.Enter(l); t.Start(); Thread.Sleep(30); Monitor.Exit(l); t.Join(); Console.WriteLine("contended " + big);
    }
    foreach (var d in new[] { 0.4, -0.5, -1.0, 2147483647.0, 2147483648.0, 1e12, -1e12 }) { Console.WriteLine(d + " " + Try(() => Monitor.TryEnter(l, TimeSpan.FromMilliseconds(d)))); if (Monitor.IsEntered(l)) Monitor.Exit(l); Console.WriteLine(Try(() => { e.Set(); return e.WaitOne(TimeSpan.FromMilliseconds(d)); })); Console.WriteLine(Try(() => { var x = Task.Delay(TimeSpan.FromMilliseconds(d)); return d < 0 ? "" : x.Wait(2).ToString() == "x" ? "": "y"; })); }
    var w = new Thread(() => { lock (l) Console.WriteLine("max " + Monitor.Wait(l, int.MaxValue)); }); w.Start(); Thread.Sleep(50); lock (l) Monitor.Pulse(l); w.Join();
    w = new Thread(() => { try { Thread.Sleep(int.MaxValue); } catch (ThreadInterruptedException) { Console.WriteLine("intr"); } }); w.Start(); Thread.Sleep(50); w.Interrupt(); w.Join();
    Console.WriteLine(Try(() => { Monitor.Exit(l); return 1; })); Console.WriteLine(Try(() => { Monitor.Pulse(l); return 1; })); Console.WriteLine(Try(() => { Monitor.Wait(l); return 1; })); Console.WriteLine(Try(() => { Monitor.Enter(null); return 1; })); Console.WriteLine(Try(() => { Monitor.Exit(null); return 1; })); Console.WriteLine(Try(() => { Monitor.PulseAll(null); return 1; })); Console.WriteLine(Try(() => { Monitor.Wait(null); return 1; })); Console.WriteLine(Try(() => Monitor.IsEntered(null))); Console.WriteLine(Try(() => { bool b = true; Monitor.Enter(l, ref b); return b; })); Console.WriteLine(Try(() => { bool b = false; Monitor.TryEnter(null, 5, ref b); return b; }));
  }
}
