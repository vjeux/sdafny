// Which method runs: covariant results, `static abstract`, hidden and overridden methods.
using System;
using System.Collections.Generic;
interface INm { static abstract string Nm(); static virtual string Df() => "Df"; static abstract INm operator +(INm a, INm b); }
class SA : INm { public static string Nm() => "SA"; static INm INm.operator +(INm a, INm b) => a; }
class SB : SA { public static new string Nm() => "SB"; public static string Df() => "SB.Df"; }
class SC : SA, INm { public static new string Nm() => "SC"; public static string Df() => "SC.Df"; }
class SD<T> : SA, INm { static string INm.Nm() => "SD" + typeof(T).Name; }
struct StC : INm { static StC() { Console.WriteLine("StC.cctor"); N = "set"; } static string N; public static string Nm() => "StC " + (N ?? "null"); static INm INm.operator +(INm a, INm b) => b; }
interface I2 { string F(); } interface I1 : I2 { string G(); }
class A : I1 { public string F() => "A.F"; public string G() => "A.G"; }
class B : A, I1 { public new string F() => "B.F"; }
class B2 : A, I2 { public new string F() => "B2.F"; public new string G() => "B2.G"; }
interface IDm { string M() => "IDm.M"; string N() => "IDm.N"; }
abstract class Ab : IDm { } class Bb : Ab { public virtual string M() => "Bb.M"; public string N() => "Bb.N"; }
class Nb : IDm { } class Cb : Nb { public virtual string M() => "Cb.M"; }
interface IV<out T> { string W() => typeof(T).Name + " dflt"; }
class VA : IV<string> { } class VB : VA, IV<Exception> { } class VC : VB, IV<Version> { }
interface IV2 : IV<Version> { string IV<Version>.W() => "IV2"; } class VD : VA, IV2 { } class VE : IV<string>, IV2, IV<Exception> { }
interface IE<in T> { string E(T t) => typeof(T).Name; } class EA : IE<object>, IE<Exception> { } class EB : EA, IE<ArgumentException> { string IE<ArgumentException>.E(ArgumentException a) => "EB"; }
abstract class Abs { public abstract string P(); public virtual string Q() => "Abs.Q"; } class Mid : Abs { public sealed override string P() => "Mid.P"; public new virtual string Q() => "Mid.Q" + base.Q(); } class Low : Mid { public new string P() => "Low.P"; public override string Q() => "Low.Q" + base.Q(); } class Low2 : Low { public new virtual string Q() => "Low2.Q"; } class Low3 : Low2 { public override string Q() => "Low3.Q"; }
interface IProp { int X { get; set; } } class PA : IProp { int IProp.X { get; set; } = 3; public virtual int X { get; set; } = 4; } class PB : PA, IProp { public override int X { get => 10 + base.X; set => base.X = value * 2; } }
class Eq1<T> : IEquatable<T>, IEquatable<Eq1<T>> { public bool Equals(T t) => false; public bool Equals(Eq1<T> t) => true; }
class Cmp0<T> : IComparer<T> { int IComparer<T>.Compare(T a, T b) => 1; } class Cmp<T> : Cmp0<T>, IComparer<string> where T : class { int IComparer<string>.Compare(string a, string b) => 2; }
class Hnd : IH<int>, IH<string> { public string H(int a) => "int"; public string H(string a) => "string"; } interface IH<T> { string H(T a); string HH(T a) => "dh " + H(a); }
class Ov { public virtual string F(object o) => "obj"; public virtual string F(string s) => "str"; } class Ov2 : Ov { public override string F(object o) => "Ov2 obj"; } class Ov3 : Ov2 { public override string F(string o) => "Ov3 str"; public virtual string F(int i) => "int"; }
class RefK { public virtual string R(ref int a) => "ref"; public virtual string R(int a) => "val"; } class RefK2 : RefK { public override string R(int a) => "val2"; } class RefK3 : RefK2 { public override string R(ref int a) => "ref3"; }
static class P {
  static string Q<T>() where T : INm => T.Nm() + "/" + T.Df(); static string Try(Func<string> f) { try { return f(); } catch (Exception e) { return e.GetType().Name; } }
  static void Main() {
    Console.WriteLine(Q<SA>()); Console.WriteLine(Q<SB>()); Console.WriteLine(Q<SC>()); Console.WriteLine(Q<SD<int>>()); Console.WriteLine(Q<SD<string>>()); Console.WriteLine(Q<StC>());
    foreach (var a in new A[] { new A(), new B(), new B2() }) Console.WriteLine(((I2)a).F() + ((I1)a).F() + ((I1)a).G() + a.F());
    foreach (var a in new IDm[] { new Bb(), new Cb(), new Nb() }) Console.WriteLine(a.M() + a.N());
    foreach (var v in new object[] { new VA(), new VB(), new VC(), new VD(), new VE() }) { Console.WriteLine(((IV<object>)v).W() + " " + ((IV<string>)v).W()); if (v is IV<ICloneable> w) Console.WriteLine(w.W()); if (v is IV<Exception> x) Console.WriteLine(x.W()); }
    foreach (var v in new object[] { new EA(), new EB() }) Console.WriteLine(((IE<object>)v).E(null) + " " + ((IE<Exception>)v).E(null) + " " + ((IE<ArgumentException>)v).E(null) + " " + ((IE<string>)v).E(null)+ " " + ((IE<ArgumentNullException>)v).E(null));
    foreach (var v in new Abs[] { new Mid(), new Low(), new Low2(), new Low3() }) Console.WriteLine(v.P() + v.Q() + ((Mid)v).P() + ((Mid)v).Q()); Console.WriteLine(((Low2)new Low3()).Q() + new Low().P());
    foreach (var v in new PA[] { new PA(), new PB() }) { ((IProp)v).X += 1; v.X += 1; Console.WriteLine(((IProp)v).X + " " + v.X); }
    Console.WriteLine(((IEquatable<Eq1<int>>)new Eq1<int>()).Equals(null) + " " + ((IEquatable<int>)new Eq1<int>()).Equals(0) + ((IEquatable<string>)new Eq1<string>()).Equals(null) + ((IEquatable<Eq1<string>>)new Eq1<string>()).Equals(null) + new Eq1<Eq1<int>>().Equals(new Eq1<int>()));
    Console.WriteLine(((IComparer<Version>)new Cmp<Version>()).Compare(null, null) + "" + ((IComparer<string>)new Cmp<Version>()).Compare("", "") + ((IComparer<string>)new Cmp<object>()).Compare("", "") + ((IComparer<object>)new Cmp<object>()).Compare("", "") + ((IComparer<Exception>)new Cmp<object>()).Compare(null, null));
    Console.WriteLine(((IH<int>)new Hnd()).H(1) + ((IH<string>)new Hnd()).H("") + ((IH<int>)new Hnd()).HH(1) + ((IH<string>)new Hnd()).HH("")); Ov o = new Ov3(); Console.WriteLine(o.F("s") + o.F((object)"s") + ((Ov3)o).F(1)); int r = 0; RefK k = new RefK3(); Console.WriteLine(k.R(ref r) + k.R(r));
  }
}
