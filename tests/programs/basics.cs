using System; using System.Collections.Generic; using System.Linq; using System.Text; using System.Globalization; using System.IO; using System.Collections.Immutable; using System.Collections.Concurrent; using System.Numerics; using System.Text.RegularExpressions; using System.Threading.Tasks;
enum Color { Red, Green = 5, Blue } [Flags] enum F { A = 1, B = 2, C = 4 }
struct Pt { public int X; public string N; } struct Bits { public int A, B; } record R(int A, string B); record struct RS(int A, double B);
interface I { int M(); } class A1 : I { public virtual int M() => 1; } class B1 : A1 { public override int M() => base.M() + 10; }
class G<T> { public T V; public override string ToString() => $"G<{typeof(T).Name}>({V})"; }
static class P {
  static IEnumerable<int> Gen(int n) { for (int i = 0; i < n; i++) { if (i == 3) continue; yield return i * i; } }
  static void T(string n, Action a) { try { Console.Write(n + ": "); a(); } catch (Exception e) { Console.WriteLine($"!! {e.GetType().FullName}: {e.Message}"); } }
  static int Main() {
    T("enum", () => Console.WriteLine($"{Color.Green} {(Color)7} {F.A | F.C} {(F)9} {Enum.Parse<Color>("Blue")} {Enum.GetNames(typeof(Color)).Length} {string.Join(",", Enum.GetValues<Color>())} {Enum.IsDefined(Color.Red)}"));
    T("struct", () => { var a = new Pt { X = 1, N = "q" }; var b = a; b.X = 1; Console.WriteLine($"{a.Equals(b)} {new Bits { A = 1 }.Equals(new Bits { A = 1 })} {a.GetHashCode() == b.GetHashCode()}"); });
    T("record", () => Console.WriteLine($"{new R(1, "x")} {new R(1, "x") == new R(1, "x")} {new RS(2, 1.5)} {new R(1, "x") with { A = 3 }}"));
    T("virtual", () => { I i = new B1(); Console.WriteLine(i.M()); });
    T("generic", () => Console.WriteLine($"{new G<int> { V = 3 }} {new G<string> { V = "s" }} {typeof(G<List<int>>)} {typeof(Dictionary<string, int[]>).Name}"));
    T("yield", () => Console.WriteLine(string.Join(" ", Gen(8))));
    T("linq", () => Console.WriteLine(string.Join(" ", Enumerable.Range(1, 20).Where(x => x % 3 == 0).Select(x => x * 2).OrderByDescending(x => x).Skip(1).Take(3))));
    T("group", () => Console.WriteLine(string.Join(" ", "the quick brown fox jumps over the lazy dog".Split(' ').GroupBy(w => w.Length).OrderBy(g => g.Key).Select(g => $"{g.Key}:{string.Join("|", g)}"))));
    T("dict", () => { var d = new Dictionary<string, int>(); foreach (var w in "a b c a b a".Split()) d[w] = d.GetValueOrDefault(w) + 1; Console.WriteLine(string.Join(" ", d.Select(k => k.Key + "=" + k.Value))); Console.WriteLine(d["zz"]); });
    T("sorted", () => { var s = new SortedDictionary<string, int> { ["b"] = 1, ["a"] = 2, ["B"] = 3 }; Console.WriteLine(string.Join(" ", s)); var ss = new SortedSet<int> { 5, 1, 3 }; Console.WriteLine(string.Join(" ", ss)); });
    T("immutable", () => { var m = ImmutableDictionary<string, int>.Empty.Add("x", 1).SetItem("y", 2); Console.WriteLine(m.Count + " " + m["y"]); var l = ImmutableList.Create(1, 2, 3).Insert(1, 9); Console.WriteLine(string.Join(" ", l)); });
    T("concurrent", () => { var q = new ConcurrentQueue<int>(); q.Enqueue(4); q.TryDequeue(out var v); var cd = new ConcurrentDictionary<int, string>(); cd.GetOrAdd(1, k => "one"); Console.WriteLine(v + cd[1]); });
    T("format", () => Console.WriteLine(string.Format("{0,8:F3}|{1,-6}|{2:X4}|{3:N0}|{4:P1}|{5:E2}|{6:yyyy-MM-dd HH:mm:ss}|{7:c}", 3.14159, "ab", 255, 1234567, 0.256, 12345.678, new DateTime(2024, 2, 29, 13, 5, 9), 12.5m)));
    T("numbers", () => Console.WriteLine($"{int.MaxValue} {long.MinValue} {0.1 + 0.2} {1e20} {float.Epsilon} {double.NaN} {-0.0} {1m / 3} {unchecked((byte)300)} {unchecked((int)3000000000)} {7 / -2} {7 % -2} {-7 >> 1} {uint.MaxValue}"));
    T("checked", () => { int x = int.MaxValue; checked { x++; } });
    T("div", () => { int z = 0; Console.WriteLine(1 / z); });
    T("null", () => { string s = null; Console.WriteLine(s.Length); });
    T("cast", () => { object o = "s"; Console.WriteLine((int)o); });
    T("index", () => { var a = new int[2]; Console.WriteLine(a[2]); });
    T("arg", () => new List<int>().RemoveAt(3));
    T("big", () => { var b = BigInteger.Pow(2, 200) + 1; Console.WriteLine($"{b} {b % 97} {BigInteger.Parse("-123456789012345678901234567890") / 7}"); });
    T("sb", () => { var sb = new StringBuilder(); for (int i = 0; i < 30; i++) sb.Append(i).Append(','); sb.Insert(3, "<<").Replace("1", "one", 0, 20); Console.WriteLine(sb); });
    T("string", () => Console.WriteLine($"{"Hello".ToUpperInvariant()} {"a,b,,c".Split(',').Length} {" x ".Trim()} {"abcabc".IndexOf("ca")} {"abc".CompareTo("abd")} {string.Compare("a", "B", StringComparison.Ordinal)} {"é".Length} {"x".PadLeft(4, '.')} {"abc"[1..]} {"résumé".ToUpper()}"));
    T("regex", () => Console.WriteLine(string.Join(" ", Regex.Matches("k1=v1; k22=v22", @"(\w+)=(\w+)").Select(m => m.Groups[2].Value)) + " " + Regex.Replace("aXbX", "X", "-")));
    T("parse", () => Console.WriteLine($"{int.Parse("-42")} {double.Parse("1.5e3", CultureInfo.InvariantCulture)} {int.TryParse("x", out _)} {bool.Parse("True")} {long.Parse("ff", NumberStyles.HexNumber)}"));
    T("parse2", () => int.Parse("abc"));
    T("sort", () => { var a = new[] { 5, 3, 9, 1 }; Array.Sort(a); Console.WriteLine(string.Join(",", a) + " " + Array.BinarySearch(a, 9)); var l = new List<string> { "b", "A", "a", "B" }; l.Sort(); Console.WriteLine(string.Join(",", l)); l.Sort(StringComparer.Ordinal); Console.WriteLine(string.Join(",", l)); });
    T("tuple", () => { var (a, b) = (1, "two"); Console.WriteLine((a, b, 3.0)); });
    T("nullable", () => { int? n = null; Console.WriteLine($"{n.HasValue} {n ?? 7} {n + 1 == null}"); n = 5; object o = n; Console.WriteLine(o.GetType() + " " + n.Value); });
    T("io", () => { var f = Path.Combine(Path.GetTempPath(), "sdafny-test.txt"); File.WriteAllText(f, "line1\nline2 é\n"); Console.WriteLine(File.ReadAllLines(f).Length + " " + new FileInfo(f).Length + " " + Path.GetFileName(f)); File.Delete(f); Console.WriteLine(File.Exists(f)); });
    T("io2", () => File.ReadAllText("/nonexistent/x"));
    T("throw", () => { try { throw new InvalidOperationException("inner"); } catch (Exception e) when (e.Message == "inner") { throw new ApplicationException("outer", e); } finally { Console.Write("[finally] "); } });
    T("span", () => { Span<int> s = stackalloc int[4]; s.Fill(3); s[1] = 9; Console.WriteLine(s.ToArray().Sum() + " " + s.IndexOf(9)); });
    T("dyn", () => { Func<int, Func<int, int>> add = a => b => a + b; Console.WriteLine(add(3)(4)); Action m = () => Console.Write("1 "); m += () => Console.Write("2 "); m(); Console.WriteLine(m.GetInvocationList().Length); });
    T("multi", () => { var a = new int[2, 3]; a[1, 2] = 7; Console.WriteLine(a.Length + " " + a.GetLength(1) + " " + a.Cast<int>().Sum()); var j = new int[2][]; j[0] = new[] { 1 }; Console.WriteLine(j[0].Length); });
    T("date", () => Console.WriteLine(new DateTime(2020, 12, 31).AddDays(1).DayOfWeek + " " + TimeSpan.FromSeconds(3725) + " " + new DateTime(2020, 1, 2, 3, 4, 5).ToString(CultureInfo.InvariantCulture)));
    T("guid", () => Console.WriteLine(new Guid("0f8fad5b-d9cb-469f-a165-70867728950e")));
    T("lazy", () => { var l = new Lazy<int>(() => { Console.Write("once "); return 5; }); Console.WriteLine(l.Value + l.Value); });
    T("goto", () => { int i = 0; again: i++; if (i < 5) goto again; switch (i) { case 5: Console.WriteLine("five"); break; default: Console.WriteLine("?"); break; } switch ("k" + i) { case "k5": Console.WriteLine("k5!"); break; } });
    Console.Error.WriteLine("to stderr");
    return 3;
  }
}
