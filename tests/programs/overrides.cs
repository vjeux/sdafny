// Which method runs where a method overrides one with a wider result, or where only the arguments of a class make two methods the same. The default comparers. And delegates for a method of nothing.
using System; using System.Collections.Generic;
class V0 { public virtual object F() => "V0"; } class V1 : V0 { public override Exception F() => new Exception("V1"); } class V2 : V1 { public override ArgumentException F() => new ArgumentException("V2"); } class V3 : V2 { public override ArgumentNullException F() => new ArgumentNullException("V3"); } class V4 : V3 { public override ArgumentNullException F() => new ArgumentNullException("V4"); }
class V5 : V3 { public new virtual object F() => "V5"; } class V6 : V5 { public override string F() => "V6"; }
class T2<A, B> { public virtual string P(A a) => "P(A)"; public virtual string P(B b) => "P(B)"; } interface IP { string P(int i); } interface IQ<X> { string P(X i); } class T3 : T2<int, int>, IP, IQ<int> { } class T4 : T2<string, string>, IQ<string> { }
class T5<A, B> : T2<A, B> { public override string P(A a) => "T5.P(A)"; } class T6 : T5<int, int>, IP { } class T7<A, B, C> : T5<A, B> { public virtual string P(C a) => "P(C)"; } class T8 : T7<int, int, int>, IP, IQ<int> { }
class Box<T> { public T v; public override string ToString() => "Box " + typeof(T).Name + " " + v; } class Box2<T> : Box<T> { } class Box3<T, U> : Box2<T> { public U u; }
abstract class G0<U, V> { public abstract Box<U> M(V v); public virtual IEnumerable<U> L() => new U[0]; public virtual Box<V> N() => new Box<V>(); }
class G1<U, V> : G0<U, V> { public override Box2<U> M(V v) => new Box2<U>(); public override List<U> L() => new List<U>(); public override Box2<V> N() => new Box2<V>(); }
class G2<U, V> : G1<V, U> { public override Box3<V, string> M(U v) => new Box3<V, string> { u = "" + v }; public override Box3<U, V> N() => new Box3<U, V>(); }
class G3 : G2<string, int> { public override Box3<int, string> M(string v) => new Box3<int, string> { v = 3, u = v }; }
interface IC { object C(); } class C1 : IC { public virtual object C() => "C1"; } class C2 : C1 { public override string C() => "C2"; } class C3 : C2, IC { public override string C() => "C3"; } class C4 : C3 { public override string C() => "C4"; }
abstract class R0 { public abstract R0 Clone(); } class R1 : R0 { public override R1 Clone() => new R1(); } class R2 : R1 { public override R2 Clone() => new R2(); } sealed class R3 : R2 { public override R3 Clone() => new R3(); }
enum E1 : sbyte { } enum E2 : ulong { } struct S { }
static class P
{
    static void T(string n, Func<object> f) { try { Console.WriteLine(n + ": " + f()); } catch (Exception e) { Console.WriteLine(n + ": " + e.GetType().Name + " " + e.Message); } }
    static string M(Exception e) => e.GetType().Name + " " + e.Message;
    static void Main()
    {
        foreach (V0 v in new V0[] { new V0(), new V1(), new V2(), new V3(), new V4(), new V5(), new V6() }) { var r = v.F(); Console.Write((r is Exception e ? M(e) : r) + "; "); if (v is V1 a) Console.Write(M(a.F()) + "; "); if (v is V2 b) Console.Write(M(b.F()) + "; "); if (v is V3 c) Console.Write(M(c.F()) + "; "); if (v is V5 d) Console.Write(d.F() + "; "); Console.WriteLine(); }
        Console.WriteLine(((IP)new T3()).P(1) + ((IQ<int>)new T3()).P(1) + ((IQ<string>)new T4()).P("") + ((IP)new T6()).P(1) + ((IP)new T8()).P(1) + ((IQ<int>)new T8()).P(1));
        G0<string, int> g = new G1<string, int>(); Console.WriteLine(g.M(1) + " " + g.L().GetType() + " " + g.N()); G0<int, string> h = new G2<string, int>(); Console.WriteLine(h.M("x").GetType() + " " + h.N().GetType() + " " + h.L().GetType() + " " + ((G1<int, string>)h).M("y").GetType() + " " + ((G2<string, int>)h).M("z").u);
        h = new G3(); Console.WriteLine(h.M("x") + " " + ((G1<int, string>)h).M("y") + " " + ((G3)h).M("z").u + " " + h.N().GetType());
        foreach (C1 c in new C1[] { new C1(), new C2(), new C3(), new C4() }) Console.Write(c.C() + " " + ((IC)c).C() + "; "); Console.WriteLine();
        foreach (R0 r in new R0[] { new R1(), new R2(), new R3() }) Console.Write(r.Clone() + " " + ((R1)r).Clone() + "; "); Console.WriteLine();
        Console.WriteLine(EqualityComparer<E1?>.Default.GetType() + "\n" + EqualityComparer<byte>.Default.GetType() + "\n" + Comparer<E2?>.Default.GetType() + "\n" + EqualityComparer<S?>.Default.GetType() + "\n" + Comparer<S?>.Default.GetType() + "\n" + EqualityComparer<E1?>.Default.Equals((E1)2, null) + EqualityComparer<E1?>.Default.GetHashCode((E1)3) + Comparer<E2?>.Default.Compare((E2)5, (E2)7) + EqualityComparer<S?>.Default.Equals(new S(), new S()));
        int[] a0 = null; string t = null; List<int> l = null; T("array", () => { Func<object> f = a0.Clone; return f; }); T("list", () => { Action<int> f = l.Add; return f; }); T("text", () => { Func<object> f = t.Clone; return f; });
    }
}
