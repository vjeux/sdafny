// Generic classes that ask which class their argument is, in all ways that one can extend another. The code is shared by all classes, so each object has to say which one it is.
using System; using System.Collections.Generic; using System.Linq;
class Animal { } class Dog : Animal { } class Cat : Animal { } class Puppy : Dog { }
abstract class Walk<S> { public int Seen; public abstract bool One(object o, ref S st); public void All(IEnumerable<object> l, S st) { foreach (var o in l) if (One(o, ref st)) Seen++; } public virtual string Mine() => typeof(S).Name; }
// Extends a class for one certain class, for its own argument, for something with its argument in it, for a number, and for a struct with a class in it.
class OfObject<E> : Walk<object> { public override bool One(object o, ref object st) => o is E; public string Me() => typeof(E).Name + "/" + Mine(); }
class OfText<E> : Walk<string> { public override bool One(object o, ref string st) { st += "."; return o is E && st.Length > 1; } public string Me() => typeof(E).Name + "/" + Mine(); }
class OfOwn<E> : Walk<E> { public override bool One(object o, ref E st) => o is E; public string Me() => typeof(E).Name + "/" + Mine(); }
class OfList<E> : Walk<List<E>> { public override bool One(object o, ref List<E> st) { if (o is E e) { st.Add(e); return true; } return false; } public string Me() => typeof(E).Name + "/" + Mine(); }
class OfInt<E> : Walk<int> { public override bool One(object o, ref int st) { st++; return o is E; } public string Me() => typeof(E).Name + "/" + Mine(); }
class OfPair<E> : Walk<KeyValuePair<string, int>> { public override bool One(object o, ref KeyValuePair<string, int> st) => o is E; public string Me() => typeof(E).Name + "/" + Mine(); }
class OfArray<E> : Walk<object[]> { public override bool One(object o, ref object[] st) => o is E; public string Me() => typeof(E).Name + "/" + Mine(); }
// Longer chains, with classes in between that are no generic ones or have more arguments.
class Middle : Walk<string> { public override bool One(object o, ref string st) => false; }
class OverMiddle<E> : Middle { public override bool One(object o, ref string st) => o is E; public string Me() => typeof(E).Name + "/" + Mine(); }
class Two<A, B> : OfObject<B> { public override bool One(object o, ref object st) => base.One(o, ref st) || o is A; public string Us() => typeof(A).Name + "," + Me(); }
class Certain<E> : Two<Cat, E> { public override bool One(object o, ref object st) => base.One(o, ref st) && !(o is E); public string We() => typeof(E).Name + ";" + Us(); public E[] Make(int n) => new E[n]; }
class Turned<A, B> : Two<B, A> { public string We() => typeof(A).Name + "," + typeof(B).Name + ";" + Us(); public Func<object, bool> Ask() => o => o is A && !(o is B); }
class Outer<T> { public class In : Walk<object> { public override bool One(object o, ref object st) => o is T; } public class Deep<U> : Outer<string>.In { public override bool One(object o, ref object st) => o is T || o is U || base.One(o, ref st); public string Me() => typeof(T).Name + "," + typeof(U).Name; } }
static class P {
  static readonly object[] L = { new Dog(), new Cat(), new Animal(), new Puppy(), "text", 5, new object() };
  static int Count<S>(Walk<S> w, S st) { w.All(L, st); return w.Seen; }
  static bool Check<E>(object o, Predicate<E> p) where E : class { var c = new OfObject<E>(); object st = null; return c.One(o, ref st) && p((E)o); }
  static int Main() {
    Console.WriteLine($"{Count(new OfObject<Dog>(), null)} {Count(new OfObject<Animal>(), null)} {Count(new OfObject<object>(), null)} {Count(new OfObject<string>(), null)} {Count(new OfObject<int>(), null)} {new OfObject<Dog>().Me()} {new OfObject<int>().Me()}");
    Console.WriteLine($"{Count(new OfText<Dog>(), "")} {Count(new OfText<Cat>(), "")} {Count(new OfText<string>(), "x")} {new OfText<Cat>().Me()}");
    Console.WriteLine($"{Count(new OfOwn<Dog>(), null)} {Count(new OfOwn<string>(), null)} {Count(new OfOwn<int>(), 1)} {new OfOwn<Puppy>().Me()}");
    var l = new List<Dog>(); Console.WriteLine($"{Count(new OfList<Dog>(), l)} {l.Count} {l[1].GetType().Name} {Count(new OfList<Animal>(), new List<Animal>())} {new OfList<Dog>().Me()}");
    Console.WriteLine($"{Count(new OfInt<Dog>(), 3)} {Count(new OfInt<Animal>(), 3)} {new OfInt<Cat>().Me()} {Count(new OfPair<Cat>(), default)} {new OfPair<Cat>().Me()} {Count(new OfArray<Puppy>(), null)} {new OfArray<Puppy>().Me()}");
    Console.WriteLine($"{Count(new OverMiddle<Dog>(), "")} {Count(new OverMiddle<string>(), "")} {new OverMiddle<Dog>().Me()}");
    Console.WriteLine($"{Count(new Two<Dog, string>(), null)} {Count(new Two<string, Cat>(), null)} {new Two<Dog, string>().Us()}");
    var c = new Certain<Dog>(); Console.WriteLine($"{Count(c, null)} {c.We()} {c.Make(3).GetType()} {new Certain<string>().Make(1).GetType()}");
    var t = new Turned<Dog, Puppy>(); Console.WriteLine($"{Count(t, null)} {t.We()} {L.Count(t.Ask())} {L.Count(new Turned<Animal, Cat>().Ask())}");
    Console.WriteLine($"{Count(new Outer<Cat>.In(), null)} {Count(new Outer<Cat>.Deep<Puppy>(), null)} {new Outer<Cat>.Deep<Puppy>().Me()}");
    Console.WriteLine($"{Check<Dog>(new Dog(), d => false)} {Check<Dog>(new Dog(), d => true)} {Check<Dog>(new Cat(), d => true)} {Check<string>("a", s => s.Length == 1)}");
    return 0;
  }
}
