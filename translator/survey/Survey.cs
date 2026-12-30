using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp;
using Microsoft.CodeAnalysis.CSharp.Syntax;
using Microsoft.CodeAnalysis.Operations;

/// What a translator has to know: reads C# sources with the C# compiler's own library and counts what is in them.
///
///     survey NAME REFERENCES-DIR IMPLICIT-USINGS(yes|no) [-x PART]... SOURCE-DIR...
///
/// REFERENCES-DIR has the assemblies that the program was built with; -x leaves out files with PART in their path.
/// It prints the errors (there have to be none: then every name and type is known), each kind of operation with how often
/// it occurs, and the members of other assemblies that are used.
internal static class Survey {
  private static void Main(string[] args) {
    var (name, references, usings) = (args[0], args[1], args[2] == "yes");
    var (without, dirs) = (new List<string>(), new List<string>());
    for (var i = 3; i < args.Length; i++) {
      if (args[i] == "-x") { without.Add(args[++i]); } else { dirs.Add(args[i]); }
    }
    var options = new CSharpParseOptions(LanguageVersion.Latest, preprocessorSymbols: new[] { "TRACE", "NET8_0", "NET8_0_OR_GREATER", "NETCOREAPP", "NET" });
    var files = dirs.SelectMany(d => File.Exists(d) ? new[] { d } : Directory.GetFiles(d, "*.cs", SearchOption.AllDirectories))
      .Where(f => !f.Contains("/obj/") && !f.Contains("/bin/") && !without.Any(f.Contains)).OrderBy(f => f, StringComparer.Ordinal).ToList();
    var trees = files.Select(f => CSharpSyntaxTree.ParseText(File.ReadAllText(f), options, f)).ToList();
    if (usings) {
      trees.Add(CSharpSyntaxTree.ParseText("global using System; global using System.IO; global using System.Linq; global using System.Collections.Generic; global using System.Threading; global using System.Threading.Tasks; global using System.Net.Http;", options, "usings.cs"));
    }
    var own = new HashSet<string>(args[0].Split('+'));
    var libraries = Directory.GetFiles(references, "*.dll").Where(f => !own.Contains(Path.GetFileNameWithoutExtension(f))).Where(IsManaged).Select(f => MetadataReference.CreateFromFile(f));
    var compilation = CSharpCompilation.Create(own.First(), trees, libraries, new CSharpCompilationOptions(OutputKind.DynamicallyLinkedLibrary, allowUnsafe: true, nullableContextOptions: NullableContextOptions.Disable));
    var errors = compilation.GetDiagnostics().Where(d => d.Severity == DiagnosticSeverity.Error).ToList();
    Console.WriteLine($"== {name}: {files.Count} files, {files.Sum(f => File.ReadLines(f).Count())} lines, errors {errors.Count}");
    foreach (var e in errors.GroupBy(e => e.Id).OrderByDescending(g => g.Count()).Take(8)) { Console.WriteLine($"   {e.Count()} x {e.First()}"); }

    var kinds = new Dictionary<string, int>();
    var used = new Dictionary<string, HashSet<string>>();
    var things = new Dictionary<string, int>();
    void Count(Dictionary<string, int> d, string k) => d[k] = d.GetValueOrDefault(k) + 1;
    void Use(ISymbol s) {
      if (s == null) { return; }
      s = s.OriginalDefinition;
      if (s is IMethodSymbol { ReducedFrom: { } r }) { s = r.OriginalDefinition; }
      if (s.ContainingAssembly is { } a && !SymbolEqualityComparer.Default.Equals(a, compilation.Assembly)) {
        if (!used.TryGetValue(a.Name, out var set)) { used[a.Name] = set = new HashSet<string>(); }
        set.Add(s.ToDisplayString());
      }
    }
    foreach (var tree in compilation.SyntaxTrees) {
      var model = compilation.GetSemanticModel(tree);
      foreach (var node in tree.GetRoot().DescendantNodes()) {
        switch (node) {
          case BaseMethodDeclarationSyntax or AccessorDeclarationSyntax or LocalFunctionStatementSyntax: Count(things, "methods, constructors, operators, accessors, local functions"); break;
          case ClassDeclarationSyntax: Count(things, "classes"); break;
          case RecordDeclarationSyntax: Count(things, "records"); break;
          case StructDeclarationSyntax: Count(things, "structs"); break;
          case InterfaceDeclarationSyntax: Count(things, "interfaces"); break;
          case EnumDeclarationSyntax: Count(things, "enums"); break;
          case DelegateDeclarationSyntax: Count(things, "delegate types"); break;
          case YieldStatementSyntax: Count(things, "yield"); break;
          case AwaitExpressionSyntax: Count(things, "await"); break;
          case AnonymousFunctionExpressionSyntax: Count(things, "lambdas"); break;
          case QueryExpressionSyntax: Count(things, "queries (from ... in)"); break;
          case LockStatementSyntax: Count(things, "lock"); break;
          case GotoStatementSyntax: Count(things, "goto"); break;
          case CatchFilterClauseSyntax: Count(things, "catch ... when"); break;
          case FinallyClauseSyntax: Count(things, "finally"); break;
          case UnsafeStatementSyntax or PointerTypeSyntax or FixedStatementSyntax or StackAllocArrayCreationExpressionSyntax: Count(things, "unsafe, pointers, stackalloc"); break;
          case RefTypeSyntax: Count(things, "ref returns and ref locals"); break;
        }
        // the outermost operation of each body: everything else hangs below it
        if (model.GetOperation(node) is { Parent: null } top) {
          foreach (var o in top.DescendantsAndSelf()) {
            Count(kinds, o.Kind == OperationKind.None ? "None: " + o.Syntax.Kind() : o.Kind.ToString());
            switch (o) {
              case IInvocationOperation c: Use(c.TargetMethod); break;
              case IObjectCreationOperation c: Use(c.Constructor); break;
              case IPropertyReferenceOperation c: Use(c.Property); break;
              case IFieldReferenceOperation c: Use(c.Field); break;
              case IMethodReferenceOperation c: Use(c.Method); break;
              case IEventReferenceOperation c: Use(c.Event); break;
              case IBinaryOperation { OperatorMethod: { } m }: Use(m); break;
              case IConversionOperation { OperatorMethod: { } m }: Use(m); break;
              case IForEachLoopOperation: break;
            }
          }
        }
      }
    }
    Console.WriteLine("   " + string.Join(", ", things.OrderByDescending(k => k.Value).Select(k => $"{k.Key} {k.Value}")));
    Console.WriteLine($"   {kinds.Count} kinds of operations: " + string.Join(", ", kinds.OrderByDescending(k => k.Value).Select(k => $"{k.Key} {k.Value}")));
    Console.WriteLine("   members of other assemblies: " + string.Join(", ", used.OrderByDescending(k => k.Value.Count).Select(k => $"{k.Key} {k.Value.Count}")));
  }

  private static bool IsManaged(string f) {
    try { System.Reflection.AssemblyName.GetAssemblyName(f); return true; } catch (BadImageFormatException) { return false; }
  }
}
