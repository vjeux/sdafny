// What a program of Fuzzlyn needs besides: a `Main`, and the object that it gives all its values to. This one makes one number of them, and prints it from time to time.
// With the variable SITES it prints each value.
using System;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;

namespace Fuzzlyn.ExecutionServer
{
    public interface IRuntime
    {
        void Checksum<T>(string id, T val) where T : unmanaged;
        void ChecksumSingle(string id, float val);
        void ChecksumDouble(string id, double val);
        void ChecksumSingles<T>(string id, T val) where T : unmanaged;
        void ChecksumDoubles<T>(string id, T val) where T : unmanaged;
    }
    unsafe class Runtime : IRuntime
    {
        static readonly bool All = Environment.GetEnvironmentVariable("SITES") != null;
        ulong sum = 14695981039346656037;
        long n;
        public void Say() => Console.WriteLine(n + " " + sum.ToString("X16"));
        void Bytes(string id, ReadOnlySpan<byte> b)
        {
            foreach (var x in b) { sum ^= x; sum *= 1099511628211; }
            n++;
            if (All) Console.WriteLine(id + " " + Convert.ToHexString(b)); else if (n % 4096 == 0) Say();
        }
        public void Checksum<T>(string id, T val) where T : unmanaged => Bytes(id, MemoryMarshal.CreateReadOnlySpan(ref Unsafe.As<T, byte>(ref val), sizeof(T)));
        // Which bits a NaN has is left open.
        public void ChecksumSingle(string id, float val) => Checksum(id, float.IsNaN(val) ? 0x7fc00000u : BitConverter.SingleToUInt32Bits(val));
        public void ChecksumDouble(string id, double val) => Checksum(id, double.IsNaN(val) ? 0x7ff8000000000000ul : BitConverter.DoubleToUInt64Bits(val));
        public void ChecksumSingles<T>(string id, T val) where T : unmanaged { foreach (var x in MemoryMarshal.CreateReadOnlySpan(ref Unsafe.As<T, float>(ref val), sizeof(T) / 4)) ChecksumSingle(id, x); }
        public void ChecksumDoubles<T>(string id, T val) where T : unmanaged { foreach (var x in MemoryMarshal.CreateReadOnlySpan(ref Unsafe.As<T, double>(ref val), sizeof(T) / 8)) ChecksumDouble(id, x); }
    }
}
static class Start
{
    static int Main()
    {
        var r = new Fuzzlyn.ExecutionServer.Runtime();
        try { Program.Main(r); } catch (Exception e) { Console.WriteLine(e.GetType() + ": " + e.Message); }
        r.Say();
        return 100;
    }
}
