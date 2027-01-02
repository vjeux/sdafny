// The exit code can change after `Main`.
using System; using System.Threading;
class P { static int Main(string[] a) { Environment.ExitCode = 77; Console.WriteLine(Environment.ExitCode); AppDomain.CurrentDomain.ProcessExit += (s, e) => Console.WriteLine("bye " + Environment.ExitCode); new Thread(() => { Thread.Sleep(50); Environment.Exit(6); }).Start(); return 5; } }
