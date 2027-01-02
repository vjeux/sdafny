// Copies between all kinds of arrays, and values that do not fit.
using System;
using System.Collections.Generic;
using System.Linq;
public enum EB : byte { A, B = 200 } public enum ES : sbyte { A = -3, B = 5 } public enum EI { A = -1, B = 70000 } public enum EL : ulong { A = ulong.MaxValue, B = 3 } public enum EI2 { X = 7 }
public struct S1 : IComparable { public int a; public long b; public override string ToString() => $"S1({a},{b})"; public int CompareTo(object o) => 0; }
public struct S2 { public string a; public byte b; public override string ToString() => $"S2({a},{b})"; }
public struct S3 { public int a; public long b; public override string ToString() => $"S3({a},{b})"; }
public interface IA { } public interface IB { } public class CA : IA { public override string ToString() => "CA"; } public sealed class CB : CA, IB { public override string ToString() => "CB"; } public class CC : IB { public override string ToString() => "CC"; }
public class P {
    static string Show(Array a) { var l = new List<string>(); foreach (var x in a) l.Add(x == null ? "null" : x is float f ? "f" + BitConverter.SingleToInt32Bits(f) : x is double d ? "d" + BitConverter.DoubleToInt64Bits(d) : x is char c ? "c" + (int)c : x is Array y ? "[" + Show(y) + "]" : x.GetType().Name + ":" + x.ToString()); return string.Join(",", l); }
    static string Try(Func<string> f) { try { return f(); } catch (Exception e) { return e.GetType().Name + ": " + e.Message; } }
    public static void Main() {
        var all = new List<(string, Func<Array>)>();
        void Add(string n, Func<Array> f) => all.Add((n, f));
        Add("bool", () => new bool[] { true, false, true, true });
        Add("char", () => new char[] { 'a', '\uffff', '\0', 'z' });
        Add("sbyte", () => new sbyte[] { -1, 127, -128, 0 });
        Add("byte", () => new byte[] { 1, 255, 128, 0 });
        Add("short", () => new short[] { -1, 32767, -32768, 5 });
        Add("ushort", () => new ushort[] { 1, 65535, 32768, 5 });
        Add("int", () => new int[] { -1, int.MaxValue, int.MinValue, 16777217 });
        Add("uint", () => new uint[] { 1, uint.MaxValue, 0x80000000, 16777217 });
        Add("long", () => new long[] { -1, long.MaxValue, long.MinValue, 9007199254740993 });
        Add("ulong", () => new ulong[] { 1, ulong.MaxValue, 0x8000000000000401, 9007199254740993 });
        Add("float", () => new float[] { -1.5f, float.NaN, float.PositiveInfinity, 1e-45f });
        Add("double", () => new double[] { -1.5, double.NaN, double.NegativeInfinity, 5e-324 });
        Add("nint", () => new nint[] { -1, 5, nint.MinValue, 7 });
        Add("nuint", () => new nuint[] { 1, 5, nuint.MaxValue, 7 });
        Add("decimal", () => new decimal[] { 1, 5, 2.50m, 7 });
        Add("EB", () => new EB[] { EB.A, EB.B, (EB)7, EB.A });
        Add("ES", () => new ES[] { ES.A, ES.B, (ES)7, ES.A });
        Add("EI", () => new EI[] { EI.A, EI.B, (EI)7, EI.A });
        Add("EI2", () => new EI2[] { EI2.X, EI2.X, (EI2)7, 0 });
        Add("EL", () => new EL[] { EL.A, EL.B, (EL)7, EL.A });
        Add("S1", () => new S1[] { new S1 { a = 1, b = 2 }, default, new S1 { a = 3, b = 4 }, default });
        Add("S2", () => new S2[] { new S2 { a = "x", b = 2 }, default, new S2 { a = "y", b = 4 }, default });
        Add("S3", () => new S3[] { new S3 { a = 1, b = 2 }, default, new S3 { a = 3, b = 4 }, default });
        Add("int?", () => new int?[] { 1, null, 3, 4 });
        Add("S2?", () => new S2?[] { new S2 { a = "q", b = 2 }, null, new S2 { a = "r", b = 2 }, null });
        Add("EB?", () => new EB?[] { EB.A, null, EB.B, null });
        Add("object", () => new object[] { 1, 2, 3, 4 });
        Add("object mixed", () => new object[] { 1, "x", null, 4 });
        Add("object null", () => new object[] { 1, null, 5, 4 });
        Add("object nulls", () => new object[] { null, null, null, null });
        Add("object S2", () => new object[] { new S2 { a = "q", b = 2 }, new S2 { a = "q", b = 2 }, new S2 { a = "q", b = 2 }, new S2 { a = "q", b = 2 } });
        Add("object EB", () => new object[] { EB.B, EB.A, (byte)1, EB.B });
        Add("object str", () => new object[] { "a", "b", "c", "d" });
        Add("object arr", () => new object[] { new int[] { 1 }, new uint[] { 2 }, new string[] { "s" }, new object[] { 3 } });
        Add("string", () => new string[] { "a", null, "c", "d" });
        Add("IComparable", () => new IComparable[] { 1, "b", 3L, null });
        Add("IComparable S1", () => new IComparable[] { new S1 { a = 1 }, new S1 { a = 1 }, new S1 { a = 1 }, new S1 { a = 1 } });
        Add("IFormattable", () => new IFormattable[] { 1, 2, 3, 4 });
        Add("IA", () => new IA[] { new CB(), new CB(), null, new CA() });
        Add("IB", () => new IB[] { new CB(), new CB(), null, new CC() });
        Add("CA", () => new CA[] { new CB(), new CB(), null, new CA() });
        Add("CB", () => new CB[] { new CB(), new CB(), null, new CB() });
        Add("CC", () => new CC[] { new CC(), new CC(), null, new CC() });
        Add("int[]", () => new int[][] { new int[] { 1 }, new int[] { 2 }, null, new int[] { 4 } });
        Add("uint[]", () => new uint[][] { new uint[] { 1 }, new uint[] { 2 }, null, new uint[] { 4 } });
        Add("string[]", () => new string[][] { new string[] { "1" }, null, null, new string[] { "4" } });
        Add("object[]", () => new object[][] { new string[] { "1" }, null, null, new object[] { "4" } });
        Add("EI[]", () => new EI[][] { new EI[] { EI.A }, null, null, null });
        Add("IEnumerable<int>", () => new IEnumerable<int>[] { new List<int> { 1 }, new int[] { 1 }, null, null });
        Add("IEnumerable<object>", () => new IEnumerable<object>[] { new List<string> { "1" }, new string[] { "1" }, null, null });
        Add("Array", () => new Array[] { new int[] { 1 }, new string[] { "s" }, null, null });
        Add("Enum", () => new Enum[] { EB.A, EI.A, null, null });
        Add("ValueType", () => new ValueType[] { 1, 2, 3, 4 });
        Add("2d int", () => new int[,] { { 1, 2 }, { 3, 4 } });
        Add("2d long", () => new long[,] { { 1, 2 }, { 3, 4 } });
        Add("2d object", () => new object[,] { { 1, 2 }, { 3, 4 } });
        Add("2d string", () => new string[,] { { "1", "2" }, { "3", "4" } });
        foreach (var (n, f) in all) foreach (var (m, g) in all) {
            var a = f(); var b = g();
            var r = Try(() => { Array.Copy(a, b, 4); return "ok"; });
            Console.WriteLine($"{n} -> {m}: {r} {Show(b)}");
            a = f(); b = g();
            if (a.Rank == 1 && b.Rank == 1) {
                r = Try(() => { Array.Copy(a, 1, b, 2, 2); return "ok"; });
                Console.WriteLine($"   part: {r} {Show(b)}");
                r = Try(() => { Array.ConstrainedCopy(a, 0, b, 0, 2); return "ok"; });
                Console.WriteLine($"   constrained: {r} {Show(b)}");
                r = Try(() => { a.CopyTo(b, 0); return "ok"; });
                Console.WriteLine($"   to: {r} {Show(b)}");
                r = Try(() => { Array.Copy(a, 0, b, 0, 0); return "ok"; });
                Console.WriteLine($"   none: {r}");
            }
        }
        // SetValue
        var things = new object[] { null, true, 'x', (sbyte)-1, (byte)200, (short)-2, (ushort)65535, -5, 5u, -6L, ulong.MaxValue, 1.5f, 2.5, (nint)(-3), (nuint)4, 5m, EB.B, ES.A, EI.B, EI2.X, EL.A, new S1 { a = 1 }, new S2 { a = "k" }, "str", new object(), new CA(), new CB(), new CC(), new int[] { 1 }, new uint[] { 1 }, new string[] { "1" }, new object[] { 1 }, new List<int>(), new List<string>() };
        foreach (var (n, f) in all) foreach (var t in things) {
            var a = f();
            if (a.Rank == 1) Console.WriteLine($"{n}[1] = {t ?? "null"}: {Try(() => { a.SetValue(t, 1); return "ok"; })} {Show(a)}");
            else Console.WriteLine($"{n}[1,1] = {t ?? "null"}: {Try(() => { a.SetValue(t, 1, 1); return "ok"; })} {Show(a)}");
        }
    }
}
