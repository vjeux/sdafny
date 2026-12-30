using System;
public class P {
  enum E { A, B, C } struct S { public int X, Y; public override bool Equals(object o) => false; public override int GetHashCode() => 0; }
  static E? F(int i) => i == 0 ? null : (E?)(i - 1);
  static string All(int i, int j) {
    E? a = F(i), b = F(j); var s = "";
    if (a != b) s += "1"; if (a == b) s += "2"; if (!(a == b)) s += "3"; if (a != null && b != null && a != b) s += "4"; if (!(a == null || b == null || a == b)) s += "5";
    bool q = (i == 1) & (j == 2); if (!q) s += "6"; bool r = (i == 1) | (j != 2); if (!r) s += "7"; if (!((i == 1) & (j == 2) & (i != j))) s += "8"; if (((i == 1) | (j == 2)) == false) s += "9";
    int? x = i == 3 ? null : i, y = j == 3 ? null : j; if (x < y) s += "a"; if (!(x < y)) s += "b"; if (x >= y) s += "c"; if (!(x >= y)) s += "d"; if ((x == y) != (a == b)) s += "e"; if (!((x == y) ^ (a != b))) s += "f";
    bool? u = i == 0 ? null : i == 1, v = j == 0 ? null : j == 1; if ((u & v) == true) s += "g"; if ((u | v) == true) s += "h"; if ((u & v) == null) s += "i"; if (u != v) s += "j"; if (!(u == v)) s += "k";
    double d = i == 3 ? double.NaN : i, e = j == 2 ? double.NaN : j; if (!(d == e)) s += "l"; if (!(d != e)) s += "m"; if (!(d < e)) s += "n"; if (!(d >= e)) s += "o"; if (!((d < e) & (e == j))) s += "p";
    return s;
  }
  public static void Main() { for (int i = 0; i < 4; i++) for (int j = 0; j < 4; j++) Console.WriteLine($"{i} {j} {All(i, j)}"); }
}
