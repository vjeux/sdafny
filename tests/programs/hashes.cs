// Hashes of blocks of all sizes: at once, and in parts.
using System;
using System.Security.Cryptography;
using System.Text;

public class Hashes {
    static byte[] Data(int n) { var b = new byte[n]; for (int i = 0; i < n; i++) b[i] = (byte)(i * 7 + i / 256); return b; }
    static void All(string name, HashAlgorithm h) {
        foreach (var n in new[] { 0, 1, 3, 55, 56, 57, 63, 64, 65, 119, 120, 127, 128, 1000, 100000 }) {
            var d = Data(n);
            var once = Convert.ToHexString(h.ComputeHash(d));
            h.Initialize();
            for (int i = 0; i < n; i += 37) h.TransformBlock(d, i, Math.Min(37, n - i), null, 0);
            h.TransformFinalBlock(new byte[0], 0, 0);
            Console.WriteLine($"{name} {n} {once} {once == Convert.ToHexString(h.Hash)} {h.HashSize}");
        }
        h.Dispose();
        try { h.ComputeHash(new byte[1]); } catch (ObjectDisposedException) { Console.WriteLine("disposed"); }
    }
    public static void Main() {
        All("MD5", MD5.Create()); All("SHA1", SHA1.Create()); All("SHA256", SHA256.Create());
        Console.WriteLine(BitConverter.ToString(MD5.Create().ComputeHash(Encoding.UTF8.GetBytes("method M() returns (é: int)"))));
        try { MD5.Create().ComputeHash((byte[])null); } catch (ArgumentNullException e) { Console.WriteLine(e.ParamName); }
        var part = SHA256.Create().ComputeHash(Data(50), 10, 20);
        Console.WriteLine(Convert.ToHexString(part));
    }
}
