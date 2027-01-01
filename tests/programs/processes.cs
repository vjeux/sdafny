using System; using System.Collections.Generic; using System.Linq; using System.Text; using System.Diagnostics; using System.IO; using System.Threading; using System.Threading.Tasks; using System.Numerics;
abstract class Node { public abstract T Accept<T>(IVis<T> v); }
class Num : Node { public BigInteger V; public override T Accept<T>(IVis<T> v) => v.Num(this); }
class Add : Node { public Node A, B; public override T Accept<T>(IVis<T> v) => v.Add(this); }
interface IVis<T> { T Num(Num n); T Add(Add a); }
class Eval : IVis<BigInteger> { public BigInteger Num(Num n) => n.V; public BigInteger Add(Add a) => a.A.Accept(this) + a.B.Accept(this); }
class Show : IVis<string> { public string Num(Num n) => n.V.ToString(); public string Add(Add a) => $"({a.A.Accept(this)} + {a.B.Accept(this)})"; }
class Res : IDisposable, IAsyncDisposable { public void Dispose() => Console.Write("disposed "); public ValueTask DisposeAsync() { Console.Write("async-disposed "); return default; } }
static class P {
  static void T(string n, Action a) { try { Console.Write(n + ": "); a(); } catch (Exception e) { Console.WriteLine($"!! {e.GetType().FullName}: {e.Message}"); } }
  static async IAsyncEnumerable<int> Agen() { for (int i = 0; i < 4; i++) { await Task.Delay(1); yield return i; } }
  static async Task<string> Work() { await using var r = new Res(); int s = 0; await foreach (var i in Agen()) s += i; try { await Task.FromException(new ArgumentException("bad")); } catch (ArgumentException e) { s += e.Message.Length; } return "s" + s; }
  static int Fib(int n) => n < 2 ? n : Fib(n - 1) + Fib(n - 2);
  static void Main() {
    T("visitor", () => { Node t = new Add { A = new Num { V = 3 }, B = new Add { A = new Num { V = BigInteger.Pow(10, 30) }, B = new Num { V = -5 } } }; Console.WriteLine(t.Accept(new Show()) + " = " + t.Accept(new Eval())); });
    T("async", () => Console.WriteLine(Work().GetAwaiter().GetResult()));
    T("using", () => { using (new Res()) Console.Write("in "); Console.WriteLine(); });
    T("process", () => { var p = Process.Start(new ProcessStartInfo("/bin/sh", "-c \"cat; echo err >&2; exit 4\"") { RedirectStandardInput = true, RedirectStandardOutput = true, RedirectStandardError = true }); p.StandardInput.WriteLine("hello process"); p.StandardInput.Close(); var o = p.StandardOutput.ReadToEnd(); var e = p.StandardError.ReadToEnd(); p.WaitForExit(); Console.WriteLine($"{o.Trim()}|{e.Trim()}|{p.ExitCode}"); });
    T("process2", () => { var p = new Process { StartInfo = new ProcessStartInfo("/bin/echo", "a b") { RedirectStandardOutput = true }, EnableRaisingEvents = true }; var done = new ManualResetEvent(false); p.Exited += (s, e) => done.Set(); var sb = new StringBuilder(); p.OutputDataReceived += (s, e) => { if (e.Data != null) sb.Append(e.Data); }; p.Start(); p.BeginOutputReadLine(); p.WaitForExit(); Console.WriteLine(done.WaitOne(5000) + " " + sb); });
    T("collect", () => { var l = new System.Collections.Generic.List<object>(); for (var i = 0; i < 3; i++) { using var p = Process.Start(new ProcessStartInfo("/bin/echo", "c" + i) { RedirectStandardOutput = true }); l.Add(p.StandardOutput.ReadToEnd().Trim()); p.WaitForExit(); GC.Collect(); l.Add(new int[1000]); } GC.Collect(); Console.WriteLine(string.Join(",", l)); });
    T("process3", () => Process.Start("/nonexistent/program"));
    T("env", () => { Environment.SetEnvironmentVariable("SD_X", "1"); Console.WriteLine(Environment.GetEnvironmentVariable("SD_X") + " " + (Environment.GetEnvironmentVariable("NOPE") == null) + " " + Environment.NewLine.Length + " " + (Environment.CurrentDirectory == Directory.GetCurrentDirectory())); });
    T("dirs", () => { var d = Path.Combine(Path.GetTempPath(), "sdafny-test"); if (Directory.Exists(d)) Directory.Delete(d, true); Directory.CreateDirectory(Path.Combine(d, "x/y")); File.WriteAllText(Path.Combine(d, "x/b.txt"), "b"); File.WriteAllText(Path.Combine(d, "a.txt"), "a"); Console.WriteLine(string.Join(" ", Directory.EnumerateFiles(d, "*.txt", SearchOption.AllDirectories).Select(f => Path.GetRelativePath(d, f)).OrderBy(x => x, StringComparer.Ordinal))); Directory.Delete(d, true); Console.WriteLine(Directory.Exists(d)); });
    T("reader", () => { using var r = new StringReader("l1\nl2\r\nl3"); string l; while ((l = r.ReadLine()) != null) Console.Write(l + ";"); Console.WriteLine(); });
    T("stream", () => { var m = new MemoryStream(); using (var w = new StreamWriter(m, new UTF8Encoding(false), 128, true)) { w.Write("héllo ∀x"); } Console.WriteLine(m.Length + " " + BitConverter.ToString(m.ToArray())); m.Position = 0; Console.WriteLine(new StreamReader(m).ReadToEnd()); });
    T("linq2", () => { var a = new[] { ("a", 1), ("b", 2), ("a", 3) }; Console.WriteLine(string.Join(" ", from x in a join y in new[] { "a", "b" } on x.Item1 equals y orderby x.Item2 descending select x) + " " + a.ToLookup(x => x.Item1)["a"].Count() + " " + a.Aggregate(0, (s, x) => s + x.Item2) + " " + a.Max(x => x.Item2) + " " + a.Zip(new[] { 1.5, 2.5 }).Count() + " " + string.Join(",", a.Select(x => x.Item1).Distinct()) + " " + a.Any(x => x.Item2 > 2) + " " + a.All(x => x.Item2 > 2) + " " + string.Join(",", Enumerable.Range(0, 5).Chunk(2).Select(c => c.Length))); });
    T("stack", () => { var s = new Stack<int>(new[] { 1, 2, 3 }); s.Pop(); var q = new Queue<string>(); q.Enqueue("x"); var ll = new LinkedList<int>(new[] { 1, 2 }); ll.AddFirst(0); var h = new HashSet<string> { "p", "q" }; h.UnionWith(new[] { "r" }); h.Remove("p"); h.Add("z"); var pq = new PriorityQueue<string, int>(); pq.Enqueue("lo", 5); pq.Enqueue("hi", 1); Console.WriteLine($"{s.Peek()} {q.Count} {string.Join(",", ll)} {string.Join(",", h)} {pq.Dequeue()}"); });
    T("fib", () => Console.WriteLine(Fib(30)));
    T("stopwatch", () => { var w = Stopwatch.StartNew(); Thread.Sleep(20); Console.WriteLine(w.ElapsedMilliseconds >= 19); });
    T("random", () => { var r = new Random(42); Console.WriteLine(r.Next(100) + " " + r.Next(100) + " " + r.NextDouble()); });
    T("bits", () => Console.WriteLine($"{BitOperations.PopCount(255u)} {BitOperations.LeadingZeroCount(1UL)} {Convert.ToString(10, 2)} {Convert.ToInt32("ff", 16)} {Convert.ToBase64String(new byte[] { 1, 2, 3 })} {string.Concat(Encoding.UTF8.GetBytes("é").Select(b => b.ToString("x2")))}"));
    T("hash", () => { var h = "abc".GetHashCode() == "abc".GetHashCode(); Console.WriteLine(h + " " + 5.GetHashCode() + " " + 1.5.GetHashCode() + " " + true.GetHashCode() + " " + 'a'.GetHashCode() + " " + 10000000000L.GetHashCode()); });
    T("unwind", () => { try { try { throw new Exception("1"); } finally { Console.Write("f1 "); } } catch { Console.Write("c "); try { throw; } catch (Exception e) { Console.WriteLine(e.Message); } } });
    T("aggregate", () => { try { Task.WaitAll(Task.Run(() => throw new Exception("t1")), Task.Run(() => { })); } catch (AggregateException e) { Console.WriteLine(e.InnerExceptions.Count + " " + e.Message); } });
    T("cancel", () => { var c = new CancellationTokenSource(); c.Cancel(); c.Token.ThrowIfCancellationRequested(); });
    T("cancel2", () => { var c = new CancellationTokenSource(20); try { Task.Delay(5000, c.Token).Wait(); } catch (AggregateException e) { Console.WriteLine(e.InnerException.GetType().Name); } });
    T("dynamic-ish", () => { object o = 5; Console.WriteLine(o switch { int i when i > 4 => "big", int => "int", string s => s, null => "null", _ => "other" }); });
    T("overflow", () => { try { Rec(0); } catch (InsufficientExecutionStackException) { Console.WriteLine("deep"); } });
    T("tostring", () => { Console.WriteLine($"{1.0:0.00} {1234.5:#,##0.0} {-5:D3} {255:x} {0.000001} {123456789012345678.0} {1e15} {1e16} {(decimal)1.10m} {double.MaxValue} {(float)0.1} {100.0} {5e-324}"); });
    T("exstr", () => { try { throw new InvalidOperationException("msg", new Exception("in")); } catch (Exception e) { var s = e.ToString(); Console.WriteLine(s.Split('\n')[0]); } });
  }
  static int Rec(int n) { System.Runtime.CompilerServices.RuntimeHelpers.EnsureSufficientExecutionStack(); return Rec(n + 1) + 1; }
}
