// `Monitor.Wait` for an object that another thread asks for its hash at the same moment.
using System; using System.Threading; using System.Runtime.CompilerServices;
// Monitor.Wait on an object that another thread hashes at the same moment.
class P { static void Main(string[] a) {
  int n = 300000, bad = 0; object o = null; int at = -1; 
  var t = new Thread(() => { int seen = -1; while (true) { int k; while ((k = Volatile.Read(ref at)) == seen) { } if (k == -2) return; seen = k; var x = Volatile.Read(ref o); for (int i = k % 64; i > 0; i--) Thread.SpinWait(1); RuntimeHelpers.GetHashCode(x); } }); t.IsBackground = true; t.Start();
  for (int i = 0; i < n; i++) {
    var l = new object(); Volatile.Write(ref o, l); Monitor.Enter(l); Monitor.Enter(l); Monitor.Enter(l); Volatile.Write(ref at, i); for (int j = i / 64 % 64; j > 0; j--) Thread.SpinWait(1);
    Monitor.Wait(l, 0);
    Monitor.Exit(l); Monitor.Exit(l); if (!Monitor.IsEntered(l)) bad++; else { Monitor.Exit(l); if (Monitor.IsEntered(l)) bad++; }
    if ((i & 8191) == 0) GC.Collect();
  }
  Volatile.Write(ref at, -2); Console.WriteLine("bad " + bad);
} }
