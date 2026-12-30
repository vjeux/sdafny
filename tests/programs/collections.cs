using System; using System.Collections.Generic; using System.Linq;
class Blk { public string L; public Blk(string l) { L = l; } public override string ToString() => L; }
static class P {
  static void Show(string n, IEnumerable<Blk> l) => Console.WriteLine(n + ": " + string.Join(",", l));
  static void Main() {
    IList<Blk> bs = new List<Blk>(); foreach (var s in new[] { "a", "b", "c", "d" }) bs.Add(new Blk(s));
    Show("0", bs); var l = (List<Blk>)bs;
    l.Insert(0, new Blk("z")); Show("insert", l);
    l.RemoveAt(2); Show("removeAt", l); l.Remove(l[1]); Show("remove", l);
    l.InsertRange(1, new[] { new Blk("x"), new Blk("y") }); Show("insertRange", l); l.InsertRange(2, new List<Blk>(l)); Show("insertRange2", l); l.InsertRange(1, l); Show("insertSelf", l);
    l.RemoveRange(1, 4); Show("removeRange", l); l.RemoveAll(b => b.L == "y"); Show("removeAll", l);
    l.Reverse(); Show("reverse", l); l = l.OrderBy(b => b.L).ToList(); Show("orderBy", l); l.Sort((a, b) => -string.CompareOrdinal(a.L, b.L)); Show("sort", l);
    var st = new Stack<Blk>(l); Show("stack", st); st.Push(new Blk("n")); Show("stack", st); st.Pop(); Show("pop", st); var arr = l.ToArray(); Array.Reverse(arr); Show("arr", arr); Array.Copy(arr, 0, arr, 1, 3); Show("copy", arr);
    var h = new HashSet<Blk>(l); h.Remove(l[0]); h.Add(new Blk("q")); Show("set", h); var q = new Queue<Blk>(l); q.Dequeue(); q.Enqueue(new Blk("e")); Show("queue", q);
    List<Blk> sp = [.. l, new Blk("s")]; Show("spread", sp); var ll = new LinkedList<Blk>(l); ll.RemoveFirst(); ll.AddLast(new Blk("t")); Show("linked", ll);
    var d = l.Distinct().ToDictionary(b => b, _ => 0); Show("dict", d.Keys); Show("concat", l.Concat(sp).Skip(2).Take(3)); Show("where", l.Where(b => b.L != "x").Append(new Blk("w")).Prepend(new Blk("p")));
    Show("list", new List<Blk>(l.Where(b => b.L != "x"))); Show("tolist", l.Select(b => new Blk(b.L + "1")).ToList()); Show("zip", l.Zip(sp, (a, b) => new Blk(a.L + b.L)));
    var g = l.GroupBy(b => b.L).Select(x => x.First()); Show("group", g); Show("union", l.Union(sp)); Show("except", sp.Except(l)); Show("intersect", sp.Intersect(l)); Show("rev", l.AsEnumerable().Reverse());
    var sl = new SortedList<int, Blk> { [3] = l[0], [1] = l[1] }; Show("sorted", sl.Values); sl.RemoveAt(0); Show("sorted", sl.Values); Show("range", l.GetRange(1, 2)); Console.WriteLine(l.IndexOf(l[1]) + " " + l.Contains(new Blk("a")) + " " + l.FindIndex(b => b.L == "x"));
  }
}
