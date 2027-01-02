// The capital and the small form of every letter.
using System; using System.Globalization; using System.Linq; using System.Text;
public class Cas {
    static string Hex(string s) => string.Concat(s.Select(c => $"{(int)c:x} "));
    public static void Main() {
        var en = new CultureInfo("en-US"); var inv = CultureInfo.InvariantCulture;
        for (int c = 0; c < 0x10000; c++) {
            char x = (char)c; 
            char a = char.ToUpperInvariant(x), b = char.ToLowerInvariant(x), d = char.ToUpper(x, en), e = char.ToLower(x, en), f = char.ToUpper(x), g = char.ToLower(x);
            var s = "a" + x + "é"; string S = s.ToUpperInvariant(), T = s.ToLowerInvariant(), U = s.ToUpper(en), V = s.ToLower(en), W = s.ToUpper(), X = s.ToLower();
            if (a != x || b != x || d != x || e != x || f != x || g != x || S[1] != x || T[1] != x || U[1] != x || V[1] != x) Console.WriteLine($"{c:x}: {(int)a:x} {(int)b:x} {(int)d:x} {(int)e:x} {(int)f:x} {(int)g:x} {Hex(S)} {Hex(T)} {Hex(U)} {Hex(V)} {Hex(W)} {Hex(X)}");
        }
        for (int c = 0x10000; c < 0x110000; c++) {
            var s = char.ConvertFromUtf32(c); string S = s.ToUpperInvariant(), T = s.ToLowerInvariant(), U = s.ToUpper(en), V = s.ToLower(en);
            if (S != s || T != s || U != s || V != s) Console.WriteLine($"{c:x}: {Hex(S)} {Hex(T)} {Hex(U)} {Hex(V)} {Rune.ToUpperInvariant(new Rune(c))} {Rune.ToLowerInvariant(new Rune(c))} {Rune.ToUpper(new Rune(c), en)}");
        }
        // equality without case
        for (int c = 128; c < 0x10000; c++) for (int k = 0; k < 2; k++) {
            var s = ((char)c).ToString(); var t = k == 0 ? s.ToUpperInvariant() : s.ToLowerInvariant(); var u = k == 0 ? s.ToUpper(en) : s.ToLower(en);
            if (t == s && u == s) continue;
            Console.WriteLine($"{c:x} {k}: {s.Equals(t, StringComparison.OrdinalIgnoreCase)} {Math.Sign(string.Compare(s, t, StringComparison.OrdinalIgnoreCase))} {("x" + s + "y").IndexOf(t, StringComparison.OrdinalIgnoreCase)} {("x" + s + "y").LastIndexOf(t, StringComparison.OrdinalIgnoreCase)} {(s + "y").StartsWith(t, StringComparison.OrdinalIgnoreCase)} {StringComparer.OrdinalIgnoreCase.GetHashCode(s) == StringComparer.OrdinalIgnoreCase.GetHashCode(t)}");
        }
        for (int c = 0; c < 0x1000; c++) { var s = ((char)c).ToString(); var l = ""; for (int d = 0; d < 0x600; d++) if (d != c && s.Equals(((char)d).ToString(), StringComparison.OrdinalIgnoreCase)) l += $" {d:x}"; if (l != "") Console.WriteLine($"{c:x} ={l}"); }
    }
}
