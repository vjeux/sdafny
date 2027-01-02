// Events that nobody closes: the collector has to do it in time.
using System; using System.Threading;
public class P { public static void Main() { for (int i = 0; i < 600000; i++) new ManualResetEvent(false); Console.WriteLine("done"); } }
