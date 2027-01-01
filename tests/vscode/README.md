# VS Code

Does [VS Code](https://code.visualstudio.com) with its [extension for Dafny](https://github.com/dafny-lang/ide-vscode) show the same with sDafny as with Dafny? `vscode` in [tools](../../tools/README.md) starts it twice, with these settings:

```json
"dafny.version": "custom",
"dafny.cliPath": "/path/to/sdafny/sdafny",
"dafny.dotnetExecutablePath": "/path/to/sdafny/sdafny"
```

Before anything else, the extension calls `dotnet --list-runtimes`, and does nothing if that fails. With the last setting it asks sDafny, [which answers](../../dafny/vscode.blood). So no .NET is needed, and the test takes it out of the path.

[probe](probe/probe.js) is an extension that opens [a file with two mistakes](work/try.dfy), writes down what VS Code shows about it and what it says to some questions, corrects the mistakes one after the other, and waits for the messages to go away.

```
code --extensions-dir ext --install-extension dafny-lang.ide-vscode
vscode PATH-OF-VSCODE ext PATH-OF-SDAFNY PATH-OF-DAFNY OUT
```

On a computer without a screen: `xvfb-run -a vscode ...`.
