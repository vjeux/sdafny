// A small language server with OmniSharp's libraries: what Dafny's has of them, without Dafny.
using System; using System.IO; using System.Linq; using System.Collections.Generic; using System.Threading; using System.Threading.Tasks;
using MediatR; using Microsoft.Extensions.DependencyInjection; using Microsoft.Extensions.Logging;
using OmniSharp.Extensions.JsonRpc; using OmniSharp.Extensions.LanguageServer.Protocol; using OmniSharp.Extensions.LanguageServer.Protocol.Client.Capabilities;
using OmniSharp.Extensions.LanguageServer.Protocol.Document; using OmniSharp.Extensions.LanguageServer.Protocol.Models; using OmniSharp.Extensions.LanguageServer.Protocol.Server; using OmniSharp.Extensions.LanguageServer.Protocol.Server.Capabilities;
using OmniSharp.Extensions.LanguageServer.Server;
using LS = OmniSharp.Extensions.LanguageServer.Server.LanguageServer;
using Range = OmniSharp.Extensions.LanguageServer.Protocol.Models.Range;

public class Texts { public readonly Dictionary<string, string> Of = new(); }
public class MyHover : HoverHandlerBase {
  private readonly Texts texts; private readonly ILogger<MyHover> log;
  public MyHover(Texts texts, ILogger<MyHover> log) { this.texts = texts; this.log = log; }
  public override Task<Hover> Handle(HoverParams r, CancellationToken c) {
    var t = texts.Of[r.TextDocument.Uri.ToString()].Split('\n')[r.Position.Line];
    return Task.FromResult(new Hover { Contents = new MarkedStringsOrMarkupContent(new MarkupContent { Kind = MarkupKind.Markdown, Value = "**" + t + "**" }), Range = new Range((r.Position.Line, 0), (r.Position.Line, t.Length)) });
  }
  protected override HoverRegistrationOptions CreateRegistrationOptions(HoverCapability capability, ClientCapabilities client) => new() { DocumentSelector = DocumentSelector.ForLanguage("dafny") };
}
public class MyText : TextDocumentSyncHandlerBase {
  private readonly Texts texts; private readonly ILanguageServerFacade server;
  public MyText(Texts texts, ILanguageServerFacade server) { this.texts = texts; this.server = server; }
  public override TextDocumentAttributes GetTextDocumentAttributes(DocumentUri uri) => new(uri, "dafny");
  public override Task<Unit> Handle(DidOpenTextDocumentParams p, CancellationToken c) {
    texts.Of[p.TextDocument.Uri.ToString()] = p.TextDocument.Text;
    server.TextDocument.PublishDiagnostics(new PublishDiagnosticsParams { Uri = p.TextDocument.Uri, Version = p.TextDocument.Version, Diagnostics = new Container<Diagnostic>(new Diagnostic { Severity = DiagnosticSeverity.Warning, Code = "c1", Message = "lines: " + p.TextDocument.Text.Split('\n').Length, Range = new Range((0, 0), (0, 3)), Source = "mini" }) });
    return Unit.Task;
  }
  public override Task<Unit> Handle(DidChangeTextDocumentParams p, CancellationToken c) => Unit.Task;
  public override Task<Unit> Handle(DidSaveTextDocumentParams p, CancellationToken c) => Unit.Task;
  public override Task<Unit> Handle(DidCloseTextDocumentParams p, CancellationToken c) => Unit.Task;
  protected override TextDocumentSyncRegistrationOptions CreateRegistrationOptions(SynchronizationCapability capability, ClientCapabilities client) => new() { DocumentSelector = DocumentSelector.ForLanguage("dafny"), Change = TextDocumentSyncKind.Incremental };
}
static class P {
  static async Task Main() {
    var server = await LS.From(o => o.WithInput(Console.OpenStandardInput()).WithOutput(Console.OpenStandardOutput())
      .WithServices(s => s.AddSingleton<Texts>()).ConfigureLogging(b => b.ClearProviders()).WithHandler<MyHover>().WithHandler<MyText>()
      .WithUnhandledExceptionHandler(e => Console.Error.WriteLine("unhandled: " + e.GetType() + " " + e.Message)));
    await server.WaitForExit;
  }
}
