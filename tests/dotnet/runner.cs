// Runs one of .NET's tests with .NET: its `Main`, or all of its methods that are marked as facts. The exit code is what `Main` gives, or 100 if every fact holds.
using System;
using System.Linq;
using System.Reflection;

static class Runner
{
    const BindingFlags Any = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Static | BindingFlags.Instance | BindingFlags.DeclaredOnly;
    static int Main(string[] args)
    {
        var a = Assembly.LoadFrom(args[0]);
        var facts = a.ManifestModule.GetTypes().SelectMany(t => t.GetMethods(Any)).Where(m => m.GetCustomAttributesData().Any(d => d.AttributeType.Name == "FactAttribute")).OrderBy(m => m.MetadataToken).ToList();
        if (facts.Count == 0)
        {
            var main = a.EntryPoint;
            var r = main.Invoke(null, BindingFlags.DoNotWrapExceptions, null, main.GetParameters().Length == 0 ? null : new object[] { new string[0] }, null);
            return main.ReturnType == typeof(int) ? (int)r : 0;
        }
        foreach (var m in facts)
        {
            var o = m.IsStatic ? null : Activator.CreateInstance(m.DeclaringType);
            var r = m.Invoke(o, BindingFlags.DoNotWrapExceptions, null, null, null);
            if (r is int i && i != 100) return i;
        }
        return 100;
    }
}
