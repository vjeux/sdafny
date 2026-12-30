// Finds the places in DafnyCore.dll that report an error or a warning, and writes a copy that notes which of them are reached.
//
//   places DafnyCore.dll COPY.dll places.tsv SOURCE DAFNY
//
// DafnyCore.dll needs its .pdb next to it. SOURCE is the directory whose name is cut off from the names of the source files, and
// DAFNY is where the other DLLs are. The copy appends the number of a place to the file $FAKEZ3_HASHES.cover when it is reached
// for the first time. dafbench sets FAKEZ3_HASHES to a file of its own for each program.
//
// A place is a call of a method that reports, in a method that doesn't. The methods that report are SemErr, SynErr,
// ErrorReporter.Error, .Warning and .Deprecated, UnsupportedFeatureError, the constraints of the type inference, which get
// their message when they are made and print it later ("later" in places.tsv), and all methods that get a message as a
// parameter and call one of these.

using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using Mono.Cecil;
using Mono.Cecil.Cil;
using Mono.Cecil.Rocks;

static class Places {
  static readonly HashSet<string> MessageParameters = new() {
    "msg", "message", "errFormat", "errMsg", "errMsgFormat", "msgFormat", "errorFormatString", "errorMessageFormat", "errorFormat",
    "format", "messageParts", "msgParts", "errorMsg", "error", "errorMessage"
  };

  // the methods that report, by their full name: "error", "warning" or "later"
  static readonly Dictionary<string, string> Reports = new();

  static string Name(MethodReference m) => m.GetElementMethod().FullName;

  static string KindByName(MethodReference m) {
    var type = m.DeclaringType.Name;
    return m.Name switch {
      "SemErr" or "SynErr" or "UnsupportedFeatureError" => "error",
      "Error" when type == "ErrorReporter" => "error",
      "Warning" or "Deprecated" when type == "ErrorReporter" => "warning",
      ".ctor" when type is "ErrorMsgWithToken" or "ErrorMsgWithBase" => "later",
      ".ctor" when type.StartsWith("PreType") && type.EndsWith("Constraint") => "later",
      _ => null
    };
  }

  static bool GetsMessage(MethodDefinition m) => m.Parameters.Any(p => MessageParameters.Contains(p.Name) &&
    (p.ParameterType.FullName is "System.String" or "System.Object[]" or "System.FormattableString" || p.ParameterType.FullName.StartsWith("System.Func")));

  static bool IsCall(Instruction i) => i.OpCode == OpCodes.Call || i.OpCode == OpCodes.Callvirt || i.OpCode == OpCodes.Newobj;

  static IEnumerable<TypeDefinition> All(IEnumerable<TypeDefinition> types) => types.SelectMany(t => All(t.NestedTypes).Prepend(t));

  static void FindMethods(List<MethodDefinition> methods) {
    foreach (var m in methods.Concat<MethodReference>(methods.Where(m => m.HasBody).SelectMany(m => m.Body.Instructions).Where(IsCall).Select(i => (MethodReference)i.Operand))) {
      if (KindByName(m) is { } kind) {
        Reports[Name(m)] = kind;
      }
    }
    for (var more = true; more;) {
      more = false;
      foreach (var m in methods.Where(m => m.HasBody && !Reports.ContainsKey(Name(m)) && GetsMessage(m))) {
        var kinds = m.Body.Instructions.Where(IsCall).Select(i => Reports.GetValueOrDefault(Name((MethodReference)i.Operand))).Where(k => k != null).ToList();
        if (kinds.Count > 0) {
          Reports[Name(m)] = kinds.Contains("error") ? "error" : kinds[0];
          more = true;
        }
      }
    }
  }

  // static class CoverPlaces { static bool[] seen; static void Hit(int n) { ... } }
  static MethodDefinition AddCounter(ModuleDefinition module) {
    var type = new TypeDefinition("Microsoft.Dafny", "CoverPlaces", TypeAttributes.Public | TypeAttributes.Abstract | TypeAttributes.Sealed, module.TypeSystem.Object);
    module.Types.Add(type);
    var seen = new FieldDefinition("seen", FieldAttributes.Public | FieldAttributes.Static, new ArrayType(module.TypeSystem.Boolean));
    type.Fields.Add(seen);
    var hit = new MethodDefinition("Hit", MethodAttributes.Public | MethodAttributes.Static | MethodAttributes.HideBySig, module.TypeSystem.Void) {
      ImplAttributes = MethodImplAttributes.Synchronized
    };
    type.Methods.Add(hit);
    hit.Parameters.Add(new ParameterDefinition("n", ParameterAttributes.None, module.TypeSystem.Int32));

    var text = module.TypeSystem.String;
    TypeReference Of(string ns, string name) => new(ns, name, module, module.AssemblyReferences.First(r => r.Name == "System.Runtime"));
    MethodReference Method(TypeReference t, string name, TypeReference result, params TypeReference[] parameters) {
      var m = new MethodReference(name, result, t);
      foreach (var p in parameters) {
        m.Parameters.Add(new ParameterDefinition(p));
      }
      return m;
    }
    var append = Method(Of("System.IO", "File"), "AppendAllText", module.TypeSystem.Void, text, text);
    var variable = Method(Of("System", "Environment"), "GetEnvironmentVariable", text, text);
    var concat = Method(text, "Concat", text, text, text);
    var toString = Method(module.TypeSystem.Int32, "ToString", text);
    toString.HasThis = true;

    var il = hit.Body.GetILProcessor();
    var end = il.Create(OpCodes.Ret);
    var look = il.Create(OpCodes.Ldsfld, seen);
    // if (seen == null) seen = new bool[6000];
    il.Emit(OpCodes.Ldsfld, seen);
    il.Emit(OpCodes.Brtrue, look);
    il.Emit(OpCodes.Ldc_I4, 6000);
    il.Emit(OpCodes.Newarr, module.TypeSystem.Boolean);
    il.Emit(OpCodes.Stsfld, seen);
    // if (seen[n]) return; seen[n] = true;
    il.Append(look);
    il.Emit(OpCodes.Ldarg_0);
    il.Emit(OpCodes.Ldelem_U1);
    il.Emit(OpCodes.Brtrue, end);
    il.Emit(OpCodes.Ldsfld, seen);
    il.Emit(OpCodes.Ldarg_0);
    il.Emit(OpCodes.Ldc_I4_1);
    il.Emit(OpCodes.Stelem_I1);
    // File.AppendAllText(Environment.GetEnvironmentVariable("FAKEZ3_HASHES") + ".cover", n.ToString() + "\n");
    il.Emit(OpCodes.Ldstr, "FAKEZ3_HASHES");
    il.Emit(OpCodes.Call, variable);
    il.Emit(OpCodes.Ldstr, ".cover");
    il.Emit(OpCodes.Call, concat);
    il.Emit(OpCodes.Ldarga_S, hit.Parameters[0]);
    il.Emit(OpCodes.Call, toString);
    il.Emit(OpCodes.Ldstr, "\n");
    il.Emit(OpCodes.Call, concat);
    il.Emit(OpCodes.Call, append);
    il.Append(end);
    return hit;
  }

  static string OneLine(string s) => s.Replace("\n", "\\n").Replace("\t", " ").Replace("\r", "");

  static void Main(string[] args) {
    var resolver = new DefaultAssemblyResolver();
    resolver.AddSearchDirectory(Path.GetDirectoryName(args[0]));
    resolver.AddSearchDirectory(args[4]);
    var module = ModuleDefinition.ReadModule(args[0], new ReaderParameters { ReadSymbols = true, AssemblyResolver = resolver });
    var methods = All(module.Types).SelectMany(t => t.Methods).ToList();
    FindMethods(methods);
    var hit = AddCounter(module);

    var rows = new List<string>();
    foreach (var m in methods.Where(m => m.HasBody && !Reports.ContainsKey(Name(m)))) {
      var calls = m.Body.Instructions.Where(i => IsCall(i) && Reports.ContainsKey(Name((MethodReference)i.Operand))).ToList();
      if (calls.Count == 0) {
        continue;
      }
      SequencePoint Line(Instruction i) => m.DebugInformation.GetSequencePoint(i) is { IsHidden: false } p ? p : null;
      m.Body.SimplifyMacros();
      var il = m.Body.GetILProcessor();
      foreach (var call in calls) {
        var number = rows.Count + 1;
        var target = (MethodReference)call.Operand;
        var line = m.Body.Instructions.TakeWhile(i => i != call).Append(call).Select(Line).LastOrDefault(p => p != null);
        // the texts in the same statement, before the call
        var texts = new List<string>();
        for (var i = call.Previous; i != null && texts.Count < 6; i = i.Previous) {
          if (i.OpCode == OpCodes.Ldstr) {
            texts.Insert(0, (string)i.Operand);
          }
          if (Line(i) != null) {
            break;
          }
        }
        rows.Add(string.Join("\t", number, Reports[Name(target)], line?.Document.Url.Replace(args[3], "") ?? "?", line?.StartLine,
          $"{m.DeclaringType.FullName.Replace("Microsoft.Dafny.", "")}.{m.Name}", $"{target.DeclaringType.Name}.{target.Name}", OneLine(string.Join(" | ", texts))));
        // The call itself becomes the beginning, so that a jump to it is counted, too.
        var original = il.Create(call.OpCode, target);
        call.OpCode = OpCodes.Ldc_I4;
        call.Operand = number;
        var count = il.Create(OpCodes.Call, hit);
        il.InsertAfter(call, count);
        il.InsertAfter(count, original);
      }
      m.Body.OptimizeMacros();
    }
    module.Write(args[1]);
    File.WriteAllLines(args[2], rows);
    foreach (var kind in rows.GroupBy(r => r.Split('\t')[1])) {
      Console.WriteLine($"{kind.Count()} {kind.Key}");
    }
  }
}
