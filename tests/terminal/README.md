# In a terminal

Everything else here gives programs a file or a pipe to write to. In a terminal, Dafny does some things in another way: messages have colors, and .NET changes settings of the terminal and has to put them back.

`terminal` in [tools](../../tools/README.md) starts both programs in a terminal of their own and compares all that they write, letter for letter with the colors, the exit code, and the settings of the terminal afterwards. [jobs.tsv](jobs.tsv) has 63 command lines: different commands, kinds of terminals (`TERM`), and sizes, and somebody who types Ctrl-C.

```
cp -r work WORK
terminal --jobs jobs.tsv --dir WORK --out OUT -- DAFNY-RELEASE/dafny -- sdafny
```

It also runs on Macs and Windows. Windows draws the text again as it likes before it gives it away, so there only the letters and the colors are compared.
