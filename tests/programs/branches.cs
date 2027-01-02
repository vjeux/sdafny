// Conditions whose two ways go on at the same place: what the condition does has to happen all the same. Random programs have found that.
using System; using System.Threading.Tasks;
static class P
{
    static int n;
    static bool Say(string s) { Console.Write(s + " "); n++; return n % 2 == 0; }
    static string Text(string s) { Console.Write(s + " "); return null; }
    class Box { public int N; public bool Yes { get { Console.Write("get "); return true; } } }
    static async Task<int> Late(bool b)
    {
        if (!Say("a") && false) { await Task.Yield(); n += 100; }
        if (Say("b") || b) { } else { }
        await Task.Yield();
        if (Say("c") && Say("d") && false) { await Task.Delay(1); n += 100; }
        return n;
    }
    static void Now(Box x, int[] a, object o)
    {
        if (Say("e")) { }
        if (Say("f")) { } else { }
        if (!Say("g") && false) n += 100;
        if (x.Yes) { }
        if (Text("h") == "h") { }
        try { if (x.N == 1) { } Console.Write("no exception "); } catch (NullReferenceException) { Console.Write("null "); }
        try { if (a[n] == 1) { } } catch (IndexOutOfRangeException) { Console.Write("index "); }
        try { if (((string)o).Length == 1) { } } catch (InvalidCastException) { Console.Write("cast "); }
        try { if (n / a.Length == 1) { } } catch (DivideByZeroException) { Console.Write("zero "); }
        switch (Say("i") ? 1 : 2) { case 1: case 2: default: break; }
        switch (n) { case 1: break; case 2: break; }
        while (Say("j")) { }
        for (; Say("k"); ) { break; }
        do { } while (!Say("l"));
    }
    static void Main()
    {
        Now(new Box(), new int[0], 3); Console.WriteLine(n);
        try { Now(null, null, null); } catch (NullReferenceException) { Console.WriteLine("null " + n); }
        Console.WriteLine(Late(true).Result);
        Console.WriteLine(Late(false).Result);
    }
}
