using System;
using System.Collections.Concurrent;
using System.Diagnostics.Tracing;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Reflection.Emit;
using System.Runtime.CompilerServices;

/// Makes two runs of a .NET program comparable, and says what its memory costs. Set DOTNET_STARTUP_HOOKS to the built hook.dll.
///
/// HOOK_SEED: .NET gives System.HashCode a random seed in each process. Boogie sorts the axioms by hashes that come from it
/// if a number of 2^31 or more stands in them, so Dafny sends Z3 the same lines in another order in each run. Here the seed
/// is HOOK_SEED (0 if there is none), before the program starts. Dafny can have every such order by chance, too.
///
/// HOOK_STATS=FILE: at the end, one line with bytes, collections and pauses.
/// HOOK_ALLOC=FILE: at the end, which types the memory went to. .NET reports the type of one object every 100 KB or so.
internal class StartupHook {
  public static void Initialize() {
    RuntimeHelpers.RunClassConstructor(typeof(HashCode).TypeHandle);
    var field = typeof(HashCode).GetField("s_seed", BindingFlags.NonPublic | BindingFlags.Static) ?? throw new Exception("System.HashCode has no field s_seed");
    var set = new DynamicMethod("set", null, new[] { typeof(uint) }, typeof(HashCode).Module, true);
    var code = set.GetILGenerator();
    code.Emit(OpCodes.Ldarg_0);
    code.Emit(OpCodes.Stsfld, field);
    code.Emit(OpCodes.Ret);
    ((Action<uint>)set.CreateDelegate(typeof(Action<uint>)))(uint.Parse(Environment.GetEnvironmentVariable("HOOK_SEED") ?? "0"));
    if (Environment.GetEnvironmentVariable("HOOK_STATS") is { } file) {
      AppDomain.CurrentDomain.ProcessExit += (_, _) => File.AppendAllText(file,
        $"allocated {GC.GetTotalAllocatedBytes(true)} bytes, collections {GC.CollectionCount(0)} {GC.CollectionCount(1)} {GC.CollectionCount(2)}, pauses {GC.GetTotalPauseDuration().TotalMilliseconds:F0} ms\n");
    }
    if (Environment.GetEnvironmentVariable("HOOK_ALLOC") is { } types) {
      var listener = new Allocations();
      AppDomain.CurrentDomain.ProcessExit += (_, _) => { listener.Dispose(); Allocations.Write(types); };
    }
  }
}

internal sealed class Allocations : EventListener {
  private static readonly ConcurrentDictionary<string, long> bytes = new();

  protected override void OnEventSourceCreated(EventSource source) {
    if (source.Name == "Microsoft-Windows-DotNETRuntime") {
      EnableEvents(source, EventLevel.Verbose, (EventKeywords)1);
    }
  }

  protected override void OnEventWritten(EventWrittenEventArgs e) {
    if (e.EventName?.StartsWith("GCAllocationTick") != true) {
      return;
    }
    var (type, amount) = ("", 0L);
    for (var i = 0; i < e.PayloadNames!.Count; i++) {
      switch (e.PayloadNames[i]) {
        case "TypeName": type = (string)e.Payload![i]!; break;
        case "AllocationAmount64": amount = (long)(ulong)e.Payload![i]!; break;
      }
    }
    bytes.AddOrUpdate(type, amount, (_, v) => v + amount);
  }

  public static void Write(string file) {
    var all = bytes.Values.Sum();
    File.WriteAllLines(file, bytes.OrderByDescending(b => b.Value).Select(b => $"{100.0 * b.Value / all:F2}\t{b.Value}\t{b.Key}").Prepend($"100\t{all}\tall"));
  }
}
