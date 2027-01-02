// Arrays of two dimensions, also in handlers, through references, and with other lower bounds.
using System;
static class P
{
    static int[,] Make() { var a = new int[2, 3]; for (int i = 0; i < 2; i++) for (int j = 0; j < 3; j++) a[i, j] = i * 3 + j + 1; return a; }
    static void Show(string n, int[,] a) { Console.Write(n + ":"); for (int i = 0; i < a.Rank; i++) for (int j = 0; j < a.Length / a.Rank; j++) Console.Write(" " + a[i, j]); Console.WriteLine(); }
    static void Main()
    {
        var a = Make(); Console.WriteLine(a.Rank + " " + a.Length + " " + a.GetLength(0) + a.GetLength(1)); Show("before", a); a.Initialize(); Show("after Initialize", a);
        try { try { throw new Exception("x"); } finally { int i = 0; while (i < a.Rank) { int j = 0; while (j < a.Length / a.Rank) { Console.Write(" " + a[i, j]); j++; } i++; } Console.WriteLine(); } } catch (Exception) { Show("caught", a); } finally { Show("finally", a); }
        object o = a; Show("cast", (int[,])o); ref int r = ref a[1, 2]; r = 60; Show("ref", a); Console.WriteLine(((int[,])a.Clone())[1, 2]); var b = Array.CreateInstance(typeof(int), new[] { 2, 3 }, new[] { 1, 1 }); b.SetValue(5, 1, 1); Console.WriteLine(b.GetValue(1, 1) + " " + b.GetLowerBound(0) + " " + b.GetUpperBound(1) + " " + b.GetType());
        try { Console.WriteLine(a[2, 0]); } catch (IndexOutOfRangeException e) { Console.WriteLine(e.Message); } try { Console.WriteLine(a[0, 3]); } catch (IndexOutOfRangeException e) { Console.WriteLine(e.Message); } try { Console.WriteLine(a[-1, 0]); } catch (IndexOutOfRangeException e) { Console.WriteLine(e.Message); }
    }
}
