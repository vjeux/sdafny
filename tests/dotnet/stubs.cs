// What .NET's tests use of xunit, so that they need no packages. All of it is in one assembly that has the name which the tests in IL ask for.
using System;
using System.Collections;
using System.Collections.Generic;
using System.Linq;

[assembly: System.Reflection.AssemblyVersion("2.4.1.0")]

namespace Xunit
{
    [AttributeUsage(AttributeTargets.Method)]
    public class FactAttribute : Attribute { public string DisplayName { get; set; } public string Skip { get; set; } public int Timeout { get; set; } }
    public class TheoryAttribute : FactAttribute { }
    public class ConditionalFactAttribute : FactAttribute { public ConditionalFactAttribute(Type type, params string[] names) { } public ConditionalFactAttribute(params string[] names) { } }
    public class ConditionalTheoryAttribute : FactAttribute { public ConditionalTheoryAttribute(Type type, params string[] names) { } public ConditionalTheoryAttribute(params string[] names) { } }
    [AttributeUsage(AttributeTargets.Method, AllowMultiple = true)]
    public class InlineDataAttribute : Attribute { public InlineDataAttribute(params object[] data) { } }
    [AttributeUsage(AttributeTargets.Method, AllowMultiple = true)]
    public class MemberDataAttribute : Attribute { public MemberDataAttribute(string name, params object[] args) { } public Type MemberType { get; set; } }
    [Flags]
    public enum TestPlatforms { Windows = 1, Linux = 2, OSX = 4, FreeBSD = 8, NetBSD = 16, illumos = 32, Solaris = 64, iOS = 128, tvOS = 256, Android = 512, Browser = 1024, MacCatalyst = 2048, AnyUnix = 0xffe, Any = ~0 }
    [Flags]
    public enum TestRuntimes { CoreCLR = 1, Mono = 2, Any = ~0 }
    [Flags]
    public enum TargetFrameworkMonikers { Netcoreapp = 1, NetFramework = 2, Any = ~0 }
    [AttributeUsage(AttributeTargets.All, AllowMultiple = true)]
    public class ActiveIssueAttribute : Attribute { public ActiveIssueAttribute(string issue, TestPlatforms p = TestPlatforms.Any, TargetFrameworkMonikers f = TargetFrameworkMonikers.Any, TestRuntimes r = TestRuntimes.Any) { } public ActiveIssueAttribute(string issue, TestRuntimes r) { } public ActiveIssueAttribute(string issue, Type type, params string[] names) { } }
    [AttributeUsage(AttributeTargets.All, AllowMultiple = true)]
    public class SkipOnMonoAttribute : Attribute { public SkipOnMonoAttribute(string reason, TestPlatforms p = TestPlatforms.Any) { } }
    [AttributeUsage(AttributeTargets.All, AllowMultiple = true)]
    public class SkipOnCoreClrAttribute : Attribute { public SkipOnCoreClrAttribute(string reason) { } }
    [AttributeUsage(AttributeTargets.All, AllowMultiple = true)]
    public class PlatformSpecificAttribute : Attribute { public PlatformSpecificAttribute(TestPlatforms p) { } }
    [AttributeUsage(AttributeTargets.All, AllowMultiple = true)]
    public class OuterLoopAttribute : Attribute { public OuterLoopAttribute() { } }

    public class XunitException : Exception { public XunitException(string m) : base(m) { } }

    public static class Assert
    {
        static void Check(bool ok, string what) { if (!ok) throw new XunitException(what); }
        public static void True(bool b) => Check(b, "Assert.True() Failure");
        public static void True(bool b, string m) => Check(b, m);
        public static void False(bool b) => Check(!b, "Assert.False() Failure");
        public static void False(bool b, string m) => Check(!b, m);
        static bool Same<T>(T a, T b)
        {
            if (a is null || b is null) return a is null && b is null;
            if (a is string || !(a is IEnumerable x) || !(b is IEnumerable y)) return EqualityComparer<T>.Default.Equals(a, b);
            var i = x.GetEnumerator(); var j = y.GetEnumerator();
            while (true) { bool p = i.MoveNext(), q = j.MoveNext(); if (p != q) return false; if (!p) return true; if (!Same<object>(i.Current, j.Current)) return false; }
        }
        public static void Equal<T>(T a, T b) => Check(Same(a, b), "Assert.Equal() Failure\nExpected: " + a + "\nActual:   " + b);
        public static void Equal(double a, double b, int digits) => Check(Math.Round(a, digits) == Math.Round(b, digits), "Assert.Equal() Failure\nExpected: " + a + "\nActual:   " + b);
        public static void Equal<T>(IEnumerable<T> a, IEnumerable<T> b) => Check(a.SequenceEqual(b), "Assert.Equal() Failure");
        public static void NotEqual<T>(T a, T b) => Check(!Same(a, b), "Assert.NotEqual() Failure");
        public static void Null(object o) => Check(o == null, "Assert.Null() Failure");
        public static void NotNull(object o) => Check(o != null, "Assert.NotNull() Failure");
        public static void Same(object a, object b) => Check(ReferenceEquals(a, b), "Assert.Same() Failure");
        public static void NotSame(object a, object b) => Check(!ReferenceEquals(a, b), "Assert.NotSame() Failure");
        public static void Fail(string m) => Check(false, m);
        public static T IsType<T>(object o) { Check(o != null && o.GetType() == typeof(T), "Assert.IsType() Failure"); return (T)o; }
        public static T IsAssignableFrom<T>(object o) { Check(o is T, "Assert.IsAssignableFrom() Failure"); return (T)o; }
        public static void Contains(string a, string b) => Check(b.Contains(a), "Assert.Contains() Failure");
        public static void Contains<T>(T a, IEnumerable<T> b) => Check(b.Contains(a), "Assert.Contains() Failure");
        public static void DoesNotContain(string a, string b) => Check(!b.Contains(a), "Assert.DoesNotContain() Failure");
        public static void StartsWith(string a, string b) => Check(b.StartsWith(a), "Assert.StartsWith() Failure");
        public static void EndsWith(string a, string b) => Check(b.EndsWith(a), "Assert.EndsWith() Failure");
        public static void Empty(IEnumerable c) => Check(!c.GetEnumerator().MoveNext(), "Assert.Empty() Failure");
        public static void NotEmpty(IEnumerable c) => Check(c.GetEnumerator().MoveNext(), "Assert.NotEmpty() Failure");
        public static void Single(IEnumerable c) { var i = c.GetEnumerator(); Check(i.MoveNext() && !i.MoveNext(), "Assert.Single() Failure"); }
        public static void All<T>(IEnumerable<T> c, Action<T> f) { foreach (var x in c) f(x); }
        public static void InRange<T>(T a, T lo, T hi) where T : IComparable => Check(a.CompareTo(lo) >= 0 && a.CompareTo(hi) <= 0, "Assert.InRange() Failure");
        static Exception Caught(Action f) { try { f(); } catch (Exception e) { return e; } return null; }
        public static T Throws<T>(Action f) where T : Exception { var e = Caught(f); Check(e != null && e.GetType() == typeof(T), "Assert.Throws() Failure\nExpected: " + typeof(T) + "\nActual:   " + e); return (T)e; }
        public static T Throws<T>(Func<object> f) where T : Exception => Throws<T>(() => { f(); });
        public static T Throws<T>(string name, Action f) where T : ArgumentException { var e = Throws<T>(f); Check(e.ParamName == name, "Assert.Throws() Failure: " + e.ParamName); return e; }
        public static T Throws<T>(string name, Func<object> f) where T : ArgumentException => Throws<T>(name, () => { f(); });
        public static T ThrowsAny<T>(Action f) where T : Exception { var e = Caught(f); Check(e is T, "Assert.ThrowsAny() Failure\nExpected: " + typeof(T) + "\nActual:   " + e); return (T)e; }
    }
}
