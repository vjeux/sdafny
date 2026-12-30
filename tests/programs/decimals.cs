using System; using System.Globalization;
static class P {
  static void T(string n, Func<object> f) { try { Console.WriteLine(n + " = " + f()); } catch (Exception e) { Console.WriteLine(n + " !! " + e.GetType().Name); } }
  static void Main() {
    decimal a = 112.75552824827484409018782981M, b = 1318.917381M, c = 0.0000000000000000000000000001M, d = 79228162514264337593543950335M;
    T("a", () => a); T("mul", () => a * b); T("mul2", () => 12345m * a); T("i*", () => (decimal)66 * a); T("div", () => a / b); T("div2", () => 100m / 3m); T("div3", () => d / 7m); T("div4", () => a / 0.3m); T("div5", () => 1m / a); T("div6", () => 5m / (new decimal(1234L) * a));
    T("add", () => a + b); T("sub", () => a - d); T("add2", () => d + 1m); T("rem", () => a % b); T("rem2", () => d % 12345.678m); T("cmp", () => a < b); T("eq", () => 1.0m == 1.00m); T("neg", () => -a);
    T("int", () => Convert.ToInt32(a)); T("int2", () => (int)b); T("long", () => (long)d); T("dbl", () => (double)a); T("flt", () => (float)d); T("fromd", () => (decimal)3.14159); T("fromd2", () => (decimal)1e28); T("round", () => decimal.Round(2.5m)); T("round2", () => Math.Round(a, 5)); T("floor", () => decimal.Floor(-1.5m)); T("trunc", () => decimal.Truncate(a));
    T("parse", () => decimal.Parse("-1234.5678", CultureInfo.InvariantCulture)); T("fmt", () => a.ToString("N3")); T("bits", () => string.Join(",", decimal.GetBits(a))); T("hash", () => a.GetHashCode()); T("mulbig", () => d * 0.1m); T("ulong", () => new decimal(ulong.MaxValue) * 2m); T("scale", () => c * 10m);
    var r = new Random(7); decimal s = 1; for (int i = 0; i < 200; i++) { var x = new decimal(r.Next(), r.Next(), i % 3 == 0 ? r.Next() : 0, i % 2 == 0, (byte)(i % 29)); var y = new decimal(r.Next(), i % 4 == 0 ? r.Next() : 0, i % 7 == 0 ? r.Next() : 0, false, (byte)(i % 28)); T("r" + i, () => { try { return x * y + "|" + x / y + "|" + (x + y) + "|" + (x % y); } catch (OverflowException) { return x / y + "|" + (x - y); } }); }
  }
}
