// An extension for a test of VS Code. It opens a file, waits for what the extension for Dafny shows about it, asks some things, corrects
// the file, and writes down what it has seen: into the file PROBE_OUT, about `try.dfy` in the directory PROBE_DIR.
const vscode = require('vscode'), fs = require('fs'), path = require('path');
const sleep = ms => new Promise(r => setTimeout(r, ms));
const say = s => fs.appendFileSync(process.env.PROBE_OUT, s + '\n');
const show = d => `${d.range.start.line + 1}:${d.range.start.character + 1} ${vscode.DiagnosticSeverity[d.severity]} ${d.message.replace(/\s+/g, ' ')}` + (d.relatedInformation ?? []).map(r => ` [${r.location.range.start.line + 1}:${r.location.range.start.character + 1} ${r.message}]`).join('');
const until = async (what, f, ms) => {
  for (const t = Date.now(); Date.now() - t < ms;) { const r = await f(); if (r) return r; await sleep(100); }
  say(`${what}: waited in vain`);
  return null;
};
const ask = (command, ...args) => vscode.commands.executeCommand(command, ...args);
const text = l => (l ?? []).flatMap(x => x.contents.map(c => c.value ?? c)).join(' | ').replace(/\s+/g, ' ');

exports.activate = () => {};
exports.run = async () => {
  try {
    const e = vscode.extensions.getExtension('dafny-lang.ide-vscode');
    say(`the extension for Dafny: ${e.packageJSON.version}`);
    const u = vscode.Uri.file(path.join(process.env.PROBE_DIR, 'try.dfy')), doc = await vscode.workspace.openTextDocument(u), editor = await vscode.window.showTextDocument(doc);
    await e.activate();
    const messages = () => vscode.languages.getDiagnostics(u);
    await until('messages', () => messages().length >= 2, 120000);
    say('messages:'); messages().map(show).sort().forEach(m => say('  ' + m));
    const at = (l, c) => new vscode.Position(l, c);
    say('hover: ' + text(await until('hover', async () => { const r = await ask('vscode.executeHoverProvider', u, at(4, 6)); return r?.length ? r : null; }, 20000)));
    say('hover at a message: ' + text(await ask('vscode.executeHoverProvider', u, at(7, 9))));
    say('symbols: ' + (await ask('vscode.executeDocumentSymbolProvider', u) ?? []).map(x => `${x.name}(${x.children.map(c => c.name)})`).join(' '));
    say('definition: ' + (await ask('vscode.executeDefinitionProvider', u, at(4, 13)) ?? []).map(x => { const r = (x.range ?? x.targetRange).start; return `${r.line + 1}:${r.character + 1}`; }).join(' '));
    say('uses: ' + (await ask('vscode.executeReferenceProvider', u, at(4, 6)) ?? []).map(x => `${x.range.start.line + 1}:${x.range.start.character + 1}`).sort().join(' '));
    say('names: ' + (await ask('vscode.executeCompletionItemProvider', u, at(4, 6)) ?? { items: [] }).items.length);
    say('formatted: ' + (await ask('vscode.executeFormatDocumentProvider', u, { tabSize: 2, insertSpaces: true }) ?? []).map(x => JSON.stringify(x.newText)).join(' '));
    await editor.edit(b => b.replace(new vscode.Range(at(2, 0), at(3, 0)), '{ r := n + n; }\n'));
    // Until the proof is done again, its old message stays there as "Outdated".
    await until('one message less', () => messages().length === 1 && !messages()[0].message.startsWith('Outdated'), 60000);
    say('after a change:'); messages().map(show).sort().forEach(m => say('  ' + m));
    await editor.edit(b => b.delete(new vscode.Range(at(7, 0), at(8, 0))));
    await until('no message', () => messages().length === 0, 60000);
    say('after another one: ' + (messages().map(show).join(' / ') || 'no messages'));
    say('the end');
  } catch (x) {
    say(`it failed: ${x?.stack ?? x}`);
  }
};
