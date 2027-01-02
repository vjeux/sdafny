// Reads the part of Blood that the translator writes: names, calls, conditions, loops, `match`, `try`. What it does not know is a mistake, not a gap.

using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Text;

/// A piece of a program. What `K` can be stands where it is made.
sealed class Node {
  public string K, S = "", T = ""; public List<Node> L = new(); public int Line;
  /// Where it stands in the code: from, to, and for a name behind a dot or an operator where that begins.
  public int From, To, Mid;
  public Node this[int i] => L[i];
  /// A name with its dots, if this is one: `vm.getL`, `List.Add`.
  public string Path => K == "id" ? S : K == "." && L[0].Path is { } p ? p + "." + S : null;
  public override string ToString() => $"{K}{(S != "" ? ":" + S : "")}{(L.Count > 0 ? "(" + string.Join(", ", L) + ")" : "")}";
}

sealed class Blood {
  struct Tok { public char K; public string S; public int Line, At; public bool First; }
  readonly List<Tok> t = new(); int i;
  static readonly string[] signs = { "=>", "->", "==", "!=", "<=", ">=", "&&", "||", "<<", ">>", "+=", "-=", "..", "::" };

  Blood(string s, int line) {
    int k = 0; bool first = true;
    while (k < s.Length) {
      char c = s[k];
      if (c == '\n') { line++; first = true; k++; continue; }
      if (c is ' ' or '\t' or '\r') { k++; continue; }
      if (c == '/' && k + 1 < s.Length && s[k + 1] == '/') { while (k < s.Length && s[k] != '\n') k++; continue; }
      int a = k;
      if (char.IsLetter(c) || c == '_' || c == '@') { k++; while (k < s.Length && (char.IsLetterOrDigit(s[k]) || s[k] == '_')) k++; t.Add(new Tok { K = 'i', S = s[a..k], Line = line, First = first, At = a }); }
      else if (char.IsDigit(c)) {
        while (k < s.Length && (char.IsLetterOrDigit(s[k]) || s[k] == '.' && k + 1 < s.Length && char.IsDigit(s[k + 1]))) k++;
        t.Add(new Tok { K = 'n', S = s[a..k], Line = line, First = first, At = a });
      } else if (c == '"') {
        k++; while (s[k] != '"') k += s[k] == '\\' ? 2 : 1; k++;
        t.Add(new Tok { K = 's', S = s[a..k], Line = line, First = first, At = a });
      } else if (c == '\'') {
        k++; while (s[k] != '\'') k += s[k] == '\\' ? 2 : 1; k++;
        t.Add(new Tok { K = 'c', S = s[a..k], Line = line, First = first, At = a });
      } else {
        string two = k + 1 < s.Length ? s.Substring(k, 2) : "";
        string g = Array.IndexOf(signs, two) >= 0 ? two : c.ToString();
        k += g.Length;
        t.Add(new Tok { K = 'p', S = g, Line = line, First = first, At = a });
      }
      first = false;
    }
    t.Add(new Tok { K = 'e', S = "", Line = line, First = true, At = s.Length });
  }
  bool Is(string s) => t[i].S == s && t[i].K is 'p' or 'i' && t[i].S == s;
  bool Eat(string s) { if (!Is(s)) return false; i++; return true; }
  void Need(string s) { if (!Eat(s)) throw new Exception($"line {t[i].Line}: {t[i].S} where {s} should be"); }
  Node New(string k, string s = "", params Node[] l) { var n = new Node { K = k, S = s, Line = t[Math.Max(0, Math.Min(i, t.Count - 1))].Line }; n.L.AddRange(l); if (i > 0) n.To = End; n.From = l.Length > 0 && l[0] != null ? Math.Min(l[0].From, n.To) : i > 0 ? t[i - 1].At : 0; return n; }
  /// Where the last piece that was read ends.
  int End => t[i - 1].At + t[i - 1].S.Length;

  /// The body of a function, from behind its `{`.
  public static Node Body(string s, int line) { var b = new Blood(s, line); var n = b.Block(); return n; }
  public static Node Expression(string s) { var b = new Blood(s, 0); return b.Expr(); }

  Node Block() {
    var n = New("block");
    while (!Is("}") && t[i].K != 'e') { n.L.Add(Statement()); while (Eat(";")) { } }
    if (t[i].K != 'e') i++;
    return n;
  }
  Node Statement() { int from = t[i].At; var n = Statement1(); n.From = from; n.To = End; return n; }
  Node Statement1() {
    int line = t[i].Line; Node n;
    if (t[i].K == 'i') switch (t[i].S) {
      case "let": {
        i++; string name = t[i++].S, type = "";
        if (Eat(":")) { int depth = 0; var b = new StringBuilder(); while (depth > 0 || !Is("=")) { if (Is("[")) depth++; if (Is("]")) depth--; b.Append(t[i++].S); } type = b.ToString(); }
        Need("=");
        n = New("let", name, Expr()); n.T = type; n.Line = line; return n;
      }
      case "if": return If();
      case "while": { i++; var c = Expr(); Need("{"); n = New("loop", "while", c, Block()); n.Line = line; return n; }
      case "loop": { i++; Need("{"); n = New("loop", "loop", Block()); n.Line = line; return n; }
      case "match": return Match();
      case "try": { i++; Need("{"); var b = Block(); Need("catch"); Need("{"); string e = t[i++].S; Need("=>"); Need("{"); var h = Block(); Need("}"); n = New("try", e, b, h); n.Line = line; return n; }
      case "return": i++; n = t[i].First || Is("}") || Is(";") ? New("return") : New("return", "", Expr()); n.Line = line; return n;
      case "fail": i++; n = New("fail", "", Expr()); n.Line = line; return n;
      case "break": i++; return New("break");
      case "continue": i++; return New("continue");
    }
    if (Is("{") && !(t[i + 1].K == 'i' && t[i + 2].S == ":")) { i++; n = Block(); n.Line = line; return n; }
    var x = Expr();
    foreach (string o in new[] { "=", "+=", "-=" }) if (Eat(o)) { n = New("set", o, x, Expr()); n.Line = line; return n; }
    n = New("do", "", x); n.Line = line; return n;
  }
  Node If() {
    int line = t[i++].Line; var c = Expr(); Need("{"); var a = Block(); Node b = null;
    if (Eat("else")) { if (Is("if")) b = New("block", "", If()); else { Need("{"); b = Block(); } }
    var n = b == null ? New("if", "", c, a) : New("if", "", c, a, b); n.Line = line; return n;
  }
  Node Match() {
    int line = t[i++].Line; var n = New("match", "", Expr()); n.Line = line; Need("{");
    while (!Eat("}")) {
      var l = new List<string>(); int at = t[i].At;
      do { l.Add(t[i++].S); } while (Eat("|"));
      int mid = End;
      Need("=>");
      Node b;
      if (Is("{")) { i++; b = Block(); } else if (Is("fail")) { b = New("block", "", Statement()); } else b = New("block", "", New("do", "", Expr()));
      var arm = New("arm", string.Join("|", l), b); arm.From = at; arm.Mid = mid; n.L.Add(arm); Eat(",");
    }
    return n;
  }
  static readonly string[] operators = { "||", "&&", "==", "!=", "<", "<=", ">", ">=", "+", "-", "*", "/", "%", "&", "|", "^", "<<", ">>" };
  Node Expr() {
    // All that the translator puts together has brackets, but for conditions of its own: `&&` and `||` bind less than comparisons, and these less than the others.
    return Or();
  }
  Node Left(Func<Node> next, params string[] ops) { var a = next(); while (t[i].K == 'p' && !t[i].First && Array.IndexOf(ops, t[i].S) >= 0) { int at = t[i].At; string o = t[i++].S; var b = next(); a = New("bin", o, a, b); a.Mid = at; } return a; }
  Node Or() => Left(And, "||");
  Node And() => Left(Cmp, "&&");
  Node Cmp() => Left(Sum, "==", "!=", "<", "<=", ">", ">=");
  Node Sum() => Left(Unary, "+", "-", "*", "/", "%", "&", "|", "^", "<<", ">>");
  Node Unary() {
    if (t[i].K == 'p' && t[i].S is "!" or "-" or "~") { int at = t[i].At; string o = t[i++].S; var x = Unary(); var u = New("un", o, x); u.From = at; return u; }
    if (Eat("mut")) return New("mut", "", Unary());
    return Postfix(Atom());
  }
  Node Postfix(Node n) {
    while (true) {
      if (t[i].First) return n;
      if (Eat("?")) n = New("?", "", n);
      else if (Eat(".")) { int at = t[i].At; n = New(".", t[i++].S, n); n.Mid = at; }
      else if (Is("(")) { i++; var c = New("call", "", n); while (!Eat(")")) { c.L.Add(Expr()); Eat(","); } n = c; }
      else if (Is("[")) { i++; var x = Expr(); Need("]"); n = New("idx", "", n, x); }
      else return n;
    }
  }
  Node Atom() {
    var k = t[i];
    switch (k.K) {
      case 'n': i++; return New("num", k.S);
      case 's': i++; return New("str", k.S);
      case 'c': i++; return New("chr", Char(k.S).ToString(CultureInfo.InvariantCulture));
      case 'i':
        Node n;
        if (k.S == "if") return If();
        if (k.S == "match") return Match();
        // A call that lends a copy of a variable, and what happens to the copy if it fails: `try { CALL } catch { f1 => { v0 = T { r: l1.r }; fail f1 } }`. See `Walk.Back`.
        if (k.S == "try") {
          i++; Need("{"); var a = Expr(); Need("}"); Need("catch"); Need("{"); string e = t[i++].S; Need("=>"); Need("{"); var h = Block(); Need("}");
          n = New("back", e, a, h); n.From = k.At; n.To = End; return n;
        }
        i++;
        // `Name { field: value }`, but not the block behind `if x {`.
        if (char.IsUpper(k.S[0]) && Is("{") && t[i + 1].K == 'i' && t[i + 2].S == ":") {
          i++; n = New("new", k.S);
          while (!Eat("}")) { string f = t[i++].S; Need(":"); n.L.Add(New("field", f, Expr())); Eat(","); }
          n.From = k.At; n.To = End; return n;
        }
        return New("id", k.S);
      case 'p':
        if (Eat("(")) { if (Eat(")")) return New("nothing"); var x = Expr(); Need(")"); return x; }
        if (Eat("[")) { var l = New("list"); while (!Eat("]")) { l.L.Add(Expr()); if (!Eat(",")) Eat(";"); } return l; }
        if (Eat("{")) return Block();
        break;
    }
    throw new Exception($"line {k.Line}: {k.S} is no beginning");
  }
  static int Char(string s) => s[1] != '\\' ? s[1] : s[2] switch { 'n' => 10, 't' => 9, 'r' => 13, '0' => 0, var c => c };
}
