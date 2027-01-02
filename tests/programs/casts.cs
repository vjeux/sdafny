// Casts and `is` for many kinds of objects and types.
using System;
using System.Collections;
using System.Collections.Generic;
using System.Linq;
enum EI { A, B } enum EU : uint { A, B } enum EB : byte { A = 1, B = 2 } enum ESB : sbyte { A = -1 } enum EL : long { X = 5 } enum EC : ushort { Q = 65 }
struct S { public int x; } class Ca { } class Cb : Ca { } interface IX { } class Cx : Ca, IX { }
delegate T DO<out T>(); delegate void DI<in T>(T t); delegate R DF<in A, out R>(A a);
interface Cov<out T> { } interface Con<in T> { } interface Inv<T> { } class Impl : Cov<Cb>, Con<Ca>, Inv<Cb> { } class G<T> { } class GS<T> : Cov<T> { }
struct SI : IX, Cov<Cb> { }
static class P {
  static string N(object o) => o == null ? "null" : o.GetType().ToString();
  static bool Is<T>(object o) => o is T;
  static string As<T>(object o) where T : class => (o as T) != null ? "Y" : "n";
  static string Cast<T>(object o) { try { var t = (T)o; return "Y"; } catch (Exception e) { return e.GetType().Name; } }
  static void Row(object o) {
    Console.Write(N(o) + ": ");
    Console.Write(Is<object>(o)+" "+Is<Array>(o)+" "+Is<int[]>(o)+" "+Is<uint[]>(o)+" "+Is<EI[]>(o)+" "+Is<EU[]>(o)+" "+Is<byte[]>(o)+" "+Is<sbyte[]>(o)+" "+Is<EB[]>(o)+" "+Is<ESB[]>(o)+" "+Is<bool[]>(o)+" "+Is<char[]>(o)+" "+Is<ushort[]>(o)+" "+Is<short[]>(o)+" "+Is<EC[]>(o)+" "+Is<long[]>(o)+" "+Is<ulong[]>(o)+" "+Is<IntPtr[]>(o)+" "+Is<UIntPtr[]>(o)+" "+Is<EL[]>(o)+" ");
    Console.Write("| "+Is<object[]>(o)+" "+Is<Ca[]>(o)+" "+Is<Cb[]>(o)+" "+Is<IX[]>(o)+" "+Is<object[][]>(o)+" "+Is<int[][]>(o)+" "+Is<uint[][]>(o)+" "+Is<Array[]>(o)+" "+Is<IEnumerable[]>(o)+" "+Is<IEnumerable<int>[]>(o)+" "+Is<IEnumerable<uint>[]>(o)+" "+Is<IEnumerable<object>[]>(o)+" "+Is<IList<object>[]>(o)+" "+Is<Enum[]>(o)+" "+Is<ValueType[]>(o)+" ");
    Console.Write("| "+Is<IEnumerable<int>>(o)+" "+Is<IEnumerable<uint>>(o)+" "+Is<IList<int>>(o)+" "+Is<IList<uint>>(o)+" "+Is<ICollection<EI>>(o)+" "+Is<IReadOnlyList<EU>>(o)+" "+Is<IReadOnlyCollection<byte>>(o)+" "+Is<IList<EB>>(o)+" "+Is<IEnumerable<object>>(o)+" "+Is<IList<object>>(o)+" "+Is<IList<Ca>>(o)+" "+Is<IReadOnlyList<Ca>>(o)+" "+Is<IList<IX>>(o)+" "+Is<IEnumerable<object[]>>(o)+" "+Is<IList<IEnumerable<object>>>(o)+" "+Is<IList<char>>(o)+" "+Is<IList<ushort>>(o)+" ");
    Console.WriteLine("| "+Is<int[,]>(o)+" "+Is<uint[,]>(o)+" "+Is<object[,]>(o)+" "+Is<Ca[,]>(o)+" "+Is<int[,,]>(o)+" "+Is<IList>(o)+" "+Is<ICloneable>(o)+" "+Is<IStructuralEquatable>(o));
  }
  static void Main() {
    object[] all = { new int[1], new uint[1], new EI[1], new EU[1], new byte[1], new sbyte[1], new EB[1], new ESB[1], new bool[1], new char[1], new ushort[1], new short[1], new EC[1], new long[1], new ulong[1], new IntPtr[1], new UIntPtr[1], new EL[1],
      new object[1], new Ca[1], new Cb[1], new Cx[1], new IX[1], new string[1], new S[1], new S?[1], new int?[1], new int[1][], new uint[1][], new EI[1][], new object[1][], new string[1][], new Cb[1][], new string[1][][], new int[1,1], new EU[1,1], new string[1,1], new Cb[1,1], new int[1,1,1], new List<int>[1], new List<string>[1], new List<Cb>(), new Enum[1], new ValueType[1], new Delegate[1], new Array[1], new List<object>(), new List<EI>() };
    foreach (var o in all) Row(o);
    // enum / int boxes
    object ei = EI.B, i = 1, u = 1u, eu = EU.B;
    Console.WriteLine($"{ei is int} {ei is EI} {ei is Enum} {ei is IComparable} {i is EI} {i is uint} {Cast<int>(ei)} {Cast<EI>(i)} {Cast<uint>(eu)} {Cast<EU>(u)} {Cast<uint>(i)} {Cast<int>(u)} {Cast<int?>(i)} {Cast<EI?>(ei)} {Cast<EI?>(i)} {Cast<int?>(ei)} {Cast<int?>(null)} {Cast<int>(null)} {Cast<long>(i)}");
    try { Console.WriteLine((int)ei); } catch (Exception e) { Console.WriteLine(e.GetType().Name); }
    try { Console.WriteLine((EI)i); } catch (Exception e) { Console.WriteLine(e.GetType().Name); }
    try { Console.WriteLine((EI?)i); } catch (Exception e) { Console.WriteLine(e.GetType().Name); }
    // delegates
    DO<Cb> d = () => new Cb(); DI<Ca> di = x => { }; DF<Ca, Cb> df = x => new Cb(); Func<string> fs = () => "s"; Action<object> ao = x => { }; Func<int> fi = () => 1;
    Console.WriteLine($"{Is<DO<Ca>>(d)} {Is<DO<object>>(d)} {Is<DO<Cx>>(d)} {Is<DI<Cb>>(di)} {Is<DI<object>>(di)} {Is<DF<Cb,Ca>>(df)} {Is<DF<object,Ca>>(df)} {Is<Func<object>>(fs)} {Is<Func<object>>(fi)} {Is<Action<string>>(ao)} {Is<Action<int>>(ao)} {Is<MulticastDelegate>(ao)} {Is<Delegate>(ao)}");
    object im = new Impl(), gs = new GS<Cb>(), gg = new GS<GS<Cb>>(), si = new SI();
    Console.WriteLine($"{Is<Cov<Ca>>(im)} {Is<Cov<object>>(im)} {Is<Con<Cb>>(im)} {Is<Con<object>>(im)} {Is<Inv<Ca>>(im)} {Is<Inv<Cb>>(im)} {Is<Cov<Ca>>(gs)} {Is<Cov<Cov<Ca>>>(gg)} {Is<Cov<Cov<object>>>(gg)} {Is<Cov<object>>(gg)} {Is<Con<Con<object>>>(im)} {Is<IX>(si)} {Is<Cov<Ca>>(si)} {Is<Cov<int>>(new GS<int>())} {Is<Cov<object>>(new GS<int>())} {Is<Cov<uint>>(new GS<int>())} {Is<Cov<EI>>(new GS<int>())}");
    Console.WriteLine($"{Is<Cov<IEnumerable<object>>>(new GS<string[]>())} {Is<Cov<object[]>>(new GS<string[]>())} {Is<Cov<int[]>>(new GS<uint[]>())} {Is<Cov<IList<int>>>(new GS<uint[]>())}");
    foreach (var t in new[] { Cast<string>(1), Cast<int[]>(new uint[1]), Cast<object[]>(new int[1]), Cast<IList<int>>(new List<uint>()), Cast<IEnumerable<object>>(new List<string>()) }) Console.WriteLine(t);
    Console.WriteLine(typeof(int[]).IsAssignableFrom(typeof(uint[])) + " " + typeof(IEnumerable<int>).IsAssignableFrom(typeof(uint[])) + " " + typeof(object).IsAssignableFrom(typeof(int)) + " " + typeof(int?).IsAssignableFrom(typeof(int)) + " " + typeof(Enum).IsAssignableFrom(typeof(EI)) + " " + typeof(int).IsAssignableFrom(typeof(EI)) + " " + typeof(IEnumerable<object>).IsAssignableFrom(typeof(int[])) + " " + typeof(IList<object>).IsAssignableFrom(typeof(string[])));
  }
}
