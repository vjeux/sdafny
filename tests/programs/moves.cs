using System; using System.Collections.Generic; using System.Linq;
class Blk { public string L; public Blk(string l) { L = l; } public override string ToString() => L; }
static class P {
  static void Main() {
    for (int n = 1; n < 40; n++) for (int k = 0; k <= n; k += 1 + n / 6) {
      IList<Blk> bs = new List<Blk>(n + 3); for (int i = 0; i < n; i++) bs.Add(new Blk("b" + i)); bs.Insert(k, new Blk("z")); Console.WriteLine(n + " " + k + ": " + string.Join(",", bs));
      bs.RemoveAt(k / 2); Console.WriteLine("  " + string.Join(",", bs)); var a = bs.ToArray(); if (n > 2) { Array.Copy(a, 0, a, 2, a.Length - 2); Console.WriteLine("  " + string.Join(",", (object[])a)); Array.Copy(a, 2, a, 0, a.Length - 2); Console.WriteLine("  " + string.Join(",", (object[])a)); }
      var s = new List<string>(n + 9); for (int i = 0; i < n; i++) s.Add("s" + i); s.Insert(k, "y"); s.InsertRange(k, new[] { "p", "q" }); Console.WriteLine("  " + string.Join(",", s));
      var ints = new List<int>(n + 9); for (int i = 0; i < n; i++) ints.Add(i); ints.Insert(k, -1); ints.RemoveAt(k / 2); Console.WriteLine("  " + string.Join(",", ints));
    }
  }
}
