// Which method runs: overloads that only become the same for one type argument, interfaces named again, default methods, variance.
using System;
using System.Collections;
using System.Collections.Generic;
using System.Linq;
class A<T> { public virtual string F(T x) => "A.F(T)"; public virtual string F(int x) => "A.F(int)"; }
class B<U> : A<U> { public override string F(U x) => "B.F(U)"; }
class A2<T> { public virtual string F(int x) => "A2.F(int)"; public virtual string F(T x) => "A2.F(T)"; }
class B2<U> : A2<U> { public override string F(int x) => "B2.F(int)"; }
class B3<U> : A2<U> { public override string F(U x) => "B3.F(U)"; }
interface I<T> { string F(T x); }
class C<T> : I<T> { public string F(int x) => "C.F(int)"; public string F(T x) => "C.F(T)"; }
class C2<T> : I<T> { public string F(T x) => "C2.F(T)"; public string F(int x) => "C2.F(int)"; }
interface J { string F(); }
class E1 : J { string J.F() => "explicit"; public virtual string F() => "public"; }
class E2 : E1, J { }
class E3 : E1, J { public override string F() => "E3 public"; }
class E4 : E1, J { public new string F() => "E4 new"; }
class E5 : E1 { public override string F() => "E5 public"; }
class V1 : J { public virtual string F() => "V1"; }
class V2 : V1 { public new virtual string F() => "V2 new"; }
class V3 : V1, J { public new virtual string F() => "V3 new"; }
class V4 : V3 { public override string F() => "V4 over"; }
class V5 : V2, J { }
interface IA { string M() => "IA"; }
interface IB : IA { string IA.M() => "IB"; }
interface IC : IA { string IA.M() => "IC"; }
interface ID : IB, IC { string IA.M() => "ID"; }
class D1 : ID { }
class D2 : IB { }
class D3 : IB, IC { public string M() => "D3"; }
class D4 : D2, IA { public string M() => "D4"; }
class D5 : D2, IC { string IA.M() => "D5"; }
interface IV<out T> { string W() => typeof(T).Name + " default"; }
class VV : IV<string>, IV<Exception> { }
class VV2 : IV<string>, IV<Exception> { string IV<Exception>.W() => "VV2 exception"; }
class Two : IEnumerable<string>, IEnumerable<Exception> {
  IEnumerator<string> IEnumerable<string>.GetEnumerator() { yield return "s"; }
  IEnumerator<Exception> IEnumerable<Exception>.GetEnumerator() { yield return new Exception("e"); }
  IEnumerator IEnumerable.GetEnumerator() { yield return 1; }
}
class Two2 : Two, IEnumerable<object> {
  IEnumerator<object> IEnumerable<object>.GetEnumerator() { yield return 2.5; }
}
interface IK<in T> { string K(T t); }
class K1 : IK<object>, IK<Exception> { string IK<object>.K(object t) => "obj"; string IK<Exception>.K(Exception t) => "exc"; }
class K2 : IK<Exception>, IK<object> { string IK<object>.K(object t) => "obj"; string IK<Exception>.K(Exception t) => "exc"; }
class K3 : K1, IK<ArgumentException> { string IK<ArgumentException>.K(ArgumentException t) => "arg"; }
class R0 { public virtual object G() => "R0"; }
class R1 : R0 { public override string G() => "R1"; }
class R2 : R1 { public override string G() => "R2"; }
class R3 : R2 { }
class R4 : R1 { public new virtual string G() => "R4 new"; }
abstract class Q0 { public abstract R0 H(); }
class Q1 : Q0 { public override R1 H() => new R1(); }
class Q2 : Q1 { public override R2 H() => new R2(); }
class Q3 : Q2 { public override R2 H() => new R3(); }
static class P {
  static string G<T>(A<T> a, T x) => a.F(x);
  static string G2<T>(A2<T> a, T x) => a.F(x);
  static string GI<T>(I<T> a, T x) => a.F(x);
  static string Try(Func<string> f) { try { return f(); } catch (Exception e) { return e.GetType().Name; } }
  static void Main() {
    var b = new B<int>();
    Console.WriteLine(G<int>(b, 1)); Console.WriteLine(((A<int>)b).F(1)); Console.WriteLine(G<string>(new B<string>(), "")); 
    Console.WriteLine(G2<int>(new B2<int>(), 1)); Console.WriteLine(((A2<int>)new B2<int>()).F(1));
    Console.WriteLine(G2<int>(new B3<int>(), 1)); Console.WriteLine(((A2<int>)new B3<int>()).F(1));
    Console.WriteLine(GI<int>(new C<int>(), 1)); Console.WriteLine(GI<int>(new C2<int>(), 1)); Console.WriteLine(GI<long>(new C<long>(), 1));
    foreach (J j in new J[] { new E1(), new E2(), new E3(), new E4(), new E5(), new V1(), new V2(), new V3(), new V4(), new V5() }) Console.WriteLine(j.GetType().Name + " " + j.F());
    foreach (V1 j in new V1[] { new V1(), new V2(), new V3(), new V4(), new V5() }) Console.WriteLine(j.GetType().Name + " " + j.F());
    foreach (IA j in new IA[] { new D1(), new D2(), new D3(), new D4(), new D5() }) Console.WriteLine(j.GetType().Name + " " + j.M());
    object vv = new VV(), vv2 = new VV2();
    Console.WriteLine(((IV<string>)vv).W()); Console.WriteLine(((IV<Exception>)vv).W()); Console.WriteLine(Try(() => ((IV<object>)vv).W()));
    Console.WriteLine(((IV<string>)vv2).W()); Console.WriteLine(((IV<Exception>)vv2).W()); Console.WriteLine(Try(() => ((IV<object>)vv2).W()));
    object two = new Two(), two2 = new Two2();
    foreach (object x in (IEnumerable<object>)two) Console.WriteLine(x is string ? "string" : x.GetType().Name);
    foreach (object x in (IEnumerable<object>)two2) Console.WriteLine(x is string ? "string" : x.GetType().Name);
    foreach (object x in (IEnumerable<IComparable>)two2) Console.WriteLine(x is string ? "string" : x.GetType().Name);
    foreach (object x in (IEnumerable)two2) Console.WriteLine(x is string ? "string" : x.GetType().Name);
    object k1 = new K1(), k2 = new K2(), k3 = new K3();
    Console.WriteLine(((IK<ArgumentException>)k1).K(null)); Console.WriteLine(((IK<ArgumentException>)k2).K(null)); Console.WriteLine(((IK<ArgumentException>)k3).K(null));
    Console.WriteLine(((IK<ArgumentNullException>)k3).K(null)); Console.WriteLine(((IK<string>)k3).K(null)); Console.WriteLine(((IK<object>)k3).K(null));
    foreach (R0 r in new R0[] { new R0(), new R1(), new R2(), new R3(), new R4() }) Console.WriteLine(r.G());
    foreach (R1 r in new R1[] { new R1(), new R2(), new R3(), new R4() }) Console.WriteLine(r.G());
    foreach (Q0 r in new Q0[] { new Q1(), new Q2(), new Q3() }) Console.WriteLine(r.H().GetType().Name);
    foreach (Q1 r in new Q1[] { new Q1(), new Q2(), new Q3() }) Console.WriteLine(r.H().GetType().Name);
  }
}
