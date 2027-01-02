// Places where blocks become structured code: a condition that nothing depends on, the end of a `finally` in front of a `throw`, and a `try` whose code cannot fail and returns, so that nobody gets behind it.
using System;
static class Program {
    static bool Say(string s) { Console.WriteLine(s); return true; }
    static int Zero() => 0;
    static void Empty(int k) { if (k >= 0 && Say("asked")) { if (IntPtr.Size == 4) Console.WriteLine("32 bits"); } Console.WriteLine("behind"); }
    static void Fails(int[] a) { if (a[Zero()] > 1) { if (IntPtr.Size == 4) Console.WriteLine("32 bits"); } Console.WriteLine("not here"); }
    static void Ends2(ref bool a, bool b) {
        try { Console.WriteLine("try"); }
        finally {
            if (!a && !b) { try { Console.WriteLine("inner"); } finally { Console.WriteLine("innermost"); } }
            else throw new InvalidOperationException("thrown in finally");
        }
        Console.WriteLine("good");
    }
    struct S { public bool z; }
    static void Ends3(S s) {
        try { try { Console.WriteLine("try"); }
        finally {
            if (s.z || s.z) throw new InvalidOperationException("thrown in finally");
            try { Console.WriteLine("inner"); } finally { Console.WriteLine("innermost"); }
        } s.z = true; } finally { Say("" + s.z); }
        Console.WriteLine("good");
    }
    static void Ends(bool a, bool b) {
        try { Console.WriteLine("try"); }
        finally {
            if (a || b) throw new InvalidOperationException("thrown in finally");
            Console.WriteLine("inner");
            if (!a) Console.WriteLine("innermost");
        }
        Console.WriteLine("good");
    }
    struct T { public int n; public string s; }
    static T Other(string s) => new T { n = 9, s = s };
    static int count;
    static string Never(T t) {
        t.n++;
        try { return t.s; }
        catch (Exception) when (count == 0) { Say("caught"); t.s = "x"; }
        t = Other(t.s + count); Say(t.s);
        return t.s + t.n;
    }
    static void Main() {
        Console.WriteLine(Never(Other("never")));
        Empty(1);
        try { Fails(new int[0]); } catch (IndexOutOfRangeException) { Console.WriteLine("index"); }
        try { Ends(false, false); } catch (Exception e) { Console.WriteLine(e.Message); }
        bool no = false;
        try { Ends2(ref no, false); } catch (Exception e) { Console.WriteLine(e.Message); }
        try { Ends3(default); } catch (Exception e) { Console.WriteLine(e.Message); }
        try { Ends(false, true); } catch (Exception e) { Console.WriteLine(e.Message); }
    }
}
