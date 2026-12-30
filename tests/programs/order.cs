// The order of texts with all kinds of letters, their beginnings and their ends, for ICU's rules.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Text;

public class Order {
    static readonly CompareInfo Rules = CultureInfo.InvariantCulture.CompareInfo;
    static readonly string[] Letters = { "a", "A", "b", "B", "e", "E", "o", "z", "0", "1", "9", " ", "-", "_", "'", "#", "\"", "/", "\\", ".", "\n", "\t", "\0", "\u0001", "\u007f",
        "é", "É", "ä", "Ä", "å", "Å", "ß", "ẞ", "æ", "Æ", "œ", "ø", "ł", "ñ", "ş", "ı", "İ", "ﬁ", "ﬀ", "\u00ad", "\u00a0", "“", "”", "’", "–", "—", "…", "•", "€", "£", "∀", "∃", "∧", "∨", "⇒", "⟹", "≤", "≥", "≠", "∈", "∅", "∞",
        "\u0300", "\u0301", "\u0308", "\u0323", "\u0327", "\u030a", "\u0338", "\u0345", "\u05b0", "\u0591", "e\u0301", "a\u0323\u0308", "a\u0308\u0323", "o\u0302\u0301", "ộ", "ǖ", "ṩ", "s\u0307\u0323",
        "α", "Α", "ά", "β", "ω", "Ω", "ς", "σ", "ж", "Ж", "й", "и\u0306", "ё", "я", "ա", "א", "ב", "ا", "ب", "آ", "ا\u0653", "क", "ক", "ে", "ো", "ো", "ก", "เ", "เก", "ແ", "ລ", "ཀ", "\u0f71\u0f72", "\u0f73", "ᄀ", "가", "각", "ᄀ\u1161", "ᄀ\u1161\u11a8", "힣", "漢", "字", "一", "龥", "㐀", "𠀀", "あ", "ア", "が", "ガ", "か\u3099", "ー", "ｱ", "Ａ", "ａ", "！",
        "😀", "𝒜", "𐐀", "𐐨", "🇫🇷", "\ud800", "\udc00", "\ufffd", "\uffff", "\ufffe", "\ue000", "\U0010ffff", "\u200d", "\u200b", "\ufeff", "\u0378", "l·l", "L\u00b7", "l\u0387", "Ⅷ", "½", "²", "①", "ｶﾞ", "𑄱\U00011127", "\U0001d15f" };
    static string Hex(string s) => string.Concat(s.Select(c => c < 127 && c > 32 ? c.ToString() : $"\\{(int)c:x}"));
    public static void Main() {
        var random = new Random(12345);
        string Text(int most) { var b = new StringBuilder(); for (int n = random.Next(most + 1); n > 0; n--) b.Append(Letters[random.Next(Letters.Length)]); return b.ToString(); }
        uint sum = 0; int count = 0;
        void Say(string what) { count++; foreach (var c in what) sum = sum * 31 + c; Console.WriteLine(what); }
        foreach (var a in Letters) {
            // Each one with all others: as one line of signs.
            Say(Hex(a) + ": " + string.Concat(Letters.Select(b => "<=>"[Math.Sign(Rules.Compare(a, b, CompareOptions.None)) + 1])));
            Say(Hex(a) + " in front: " + string.Concat(Letters.Select(b => (a + b).StartsWith(a, StringComparison.InvariantCulture) ? '1' : '0')));
            Say(Hex(a) + " behind: " + string.Concat(Letters.Select(b => (b + a).EndsWith(a, StringComparison.InvariantCulture) ? '1' : '0')));
        }
        for (int i = 0; i < 20000; i++) {
            var a = Text(6); var b = random.Next(3) == 0 ? a + Text(3) : random.Next(3) == 0 ? Text(3) + a : Text(6);
            if (random.Next(2) == 0) (a, b) = (b, a);
            var r = Rules.IsPrefix(a, b, CompareOptions.None, out int n); var q = Rules.IsSuffix(a, b, CompareOptions.None, out int m);
            var line = $"{Hex(a)} {Hex(b)}: {Math.Sign(Rules.Compare(a, b, CompareOptions.None))} {r} {n} {q} {m}";
            if (!(a + b).Any(c => c >= 0x3041 && c <= 0x30ff || c >= 0xff00 && c != 0xfffd)) line += $" {Math.Sign(Rules.Compare(a, b, CompareOptions.IgnoreCase))} {Rules.IsPrefix(a, b, CompareOptions.IgnoreCase)} {Rules.IsSuffix(a, b, CompareOptions.IgnoreCase)}";
            if (i < 3000) Say(line); else { count++; foreach (var c in line) sum = sum * 31 + c; }
        }
        // All letters of the first plane next to each other, and each with an accent.
        int before = 0;
        for (int c = 1; c < 0x10000; c++) {
            if (c >= 0xd800 && c < 0xe000) continue;
            var s = ((char)c).ToString(); var t = ((char)before).ToString();
            var line = $"{Math.Sign(Rules.Compare(s, t, CompareOptions.None))}{Math.Sign(Rules.Compare(s + "\u0301", t + "\u0323", CompareOptions.None))}{Rules.IsPrefix("a" + s + "\u0308", "a" + s)}{Rules.IsSuffix(s + "\u0308b", "b")}{Rules.IsPrefix(s, t)}{Rules.IsSuffix(t + s, s)}";
            count++; foreach (var x in line) sum = sum * 31 + x;
            if (c % 4096 == 0) Console.WriteLine($"{c:x}: {sum}");
            before = c;
        }
        var all = new List<string>(); for (int i = 0; i < 3000; i++) all.Add(Text(4));
        foreach (var s in all.OrderBy(x => x, StringComparer.InvariantCulture)) Console.WriteLine(Hex(s));
        Console.WriteLine($"{count} {sum}");
    }
}
