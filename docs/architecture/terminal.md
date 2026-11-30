# First-party interactive Terminal — alpha.40 / Issue #47

## Ownership

Alpha.41's direct Editor presentation uses the host's measured usable Bottom viewport,
including real port padding and visible-owner clipping, instead of independent CSS insets.
The existing resize observer fits xterm within that rectangle after region changes; the
Bottom has no outer scrollbar. Native ownership, bridge and emulator continuity are unchanged.

`main/terminal.ts` owns one persistent native `node-pty` session per app window. Windows uses
the OS ConPTY implementation, preferring the existing Program Files PowerShell 7 executable,
otherwise System32 Windows PowerShell. Since alpha.47 the initial directory is the Main-validated
active [Workspace root](workspace.md), otherwise actual OS user home. Captured root/owner generations
are checked after asynchronous resolution and immediately before native spawn. Changing a project
leaves an existing PTY untouched. Startup cwd is reported truthfully; later user `cd` is not tracked.
PSModulePath is rebuilt from absolute trusted machine/shell module directories so the project cwd
cannot supply an automatically imported PSReadLine module. `-NoLogo -NoProfile` avoids executing a user
profile. The fixed `-NoExit -Command` launch configuration sets the existing PSReadLine module to
`SaveNothing` with `HistorySavePath NUL` before the first prompt: no owner history is loaded or saved.
Configuration failure exits with a real failure rather than silently enabling history. No user/project
command, build, task or saved history is automatically submitted. Shell commands run
with the application's actual OS privileges and can affect the machine like ordinary PowerShell.

`shared/terminal.ts` defines five fixed typed operations and bounded state/output contracts.
`main/terminal-bridge.ts` binds calls to the exact window WebContents/main frame/app URL. No path,
executable, arguments, environment, channel or plugin identity is accepted from the renderer.
Session UUIDs are generation-bound; input/resize require running state. Repeated Start during
starting/running/closing is idempotent. Restart is explicit after exit/failure/close. Real shell
exit codes are distinct from user termination. A failed command inside a running shell does not
become a process-exit failure or project diagnostic.

`renderer/terminal/session.ts` owns one xterm emulator, parsed screen, bounded scrollback and DOM,
independently of `TerminalView`. The Code panel and Workbench widget attach that DOM one at a time; temporarily
unmounted DOM and continuous output remain session-owned. No partial raw ANSI replay is used to
reconstruct a view. Changing modes, placement, collapse or theme never spawns or kills a process.
Live font/screen measurements and ResizeObserver derive rows/columns without addon-fit, using
public terminal dimensions/DOM. Resize changes the existing PTY. Ctrl+C goes through native input;
selection/Copy/Ctrl+Shift+C and native Ctrl+V paste use the emulator. Copy uses a synchronous
user-initiated native copy event; the global browser-permission denial is unchanged. OSC 52 clipboard writes are
explicitly consumed without effect. No URL opener, HTML surface or clipboard-read bridge is added.

## Presentations

The essential `host:terminal` catalog widget is single-view, eligible in Main and Bottom. Placement
is explicit through ordinary host commands; individual gestures require Edit. No saved composition
is automatically changed. Essential packaging/distribution remains provisional, as for Files & Editor.

Editor has a direct terminal in the existing Bottom surface with the same region splitter and
collapse/reveal path. Widgets Bottom content remains mounted/inert behind that presentation; Workers
are independent. `Mostrar Terminal` and the contextual status item reveal/focus the direct view,
without inserting a widget. Explicit Bottom resizing/reveal retains existing host chrome persistence;
switching modes alone writes no confirmed geometry, bar or document bytes. Showing Terminal does
not automatically Start it. A nonzero-exit indicator reveals the preserved output and Restart action.

## Budgets and teardown

The renderer synchronizes once when it connects. A confirmed empty session has no read timer.
Starting or closing a PTY wakes the reader, and an active PTY continues to drain while its view
is hidden. After exit, the reader stops when the last output page has been consumed. A failed
initial discovery gets one retry before waiting for an explicit reconnect or start.

Native output retains the most recent 262,144 UTF-16 units. Cursor reads carry at most 32,768 units
and report a gap explicitly. The renderer polls with only one outstanding read and waits for xterm's
write callback before the next page; this bounds the transport/parser queue instead of accumulating
unacknowledged IPC output events. An overrun resets the parser and displays loss feedback. This is
a conservative lossy overflow strategy, not lossless logging or crash restoration. xterm retains at
most 2,000 scrollback lines; resize is clamped to 2–500 columns / 1–200 rows. Input is capped at 8,192
units per call/renderer pending buffer and 65,536 units per second in Core. Excess input is refused,
not silently queued. Natural terminal output and command memory/CPU remain subject to OS resources;
there is no hostile-process resource sandbox.

Explicit Close cancels a pending Start or kills the running PTY and waits for its exit callback.
Main-frame navigation, renderer loss, actual window closure and application shutdown revoke/kill
the native owner. A canceled document-close decision leaves the window and shell alive. node-pty
owns ConPTY handles and attached-console teardown. Detached processes deliberately launched outside
the console are not a general job-management guarantee. No public Worker/process SDK, cross-plugin
grants, durable history, multiple profiles, SSH, tasks or per-command diagnostics are implemented.

## Native host (GPUI)

The native host keeps one terminal session per window (`native/crates/geppio/src/terminal_view.rs`,
`terminal_session.rs`), shared by GeppIO Code's Bottom card and the `host:terminal` widget.
`geppio-core::terminal` holds the pure contract: phases and labels (`terminalLabel`), the toolbar
rules, the input budget (65,536 UTF-16 units per second), the output ring (262,144 units, 32,768
per page), the shell paths, the fixed arguments, the environment filter and the xterm key encoding.

- **Process.** A project-owned ConPTY in `platform.rs`, the only FFI file. It uses kernel32 only;
  `conpty.dll` is never loaded:
  - `CreatePseudoConsole`;
  - `CreateProcessW` with an absolute application name (`%ProgramFiles%\PowerShell\7\pwsh.exe`,
    else `%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe`, never `PATH`), a
    command line quoted from the reference's fixed arguments (`-NoLogo -NoProfile -NoExit -Command`
    plus the PSReadLine `SaveNothing` script), an explicit sorted environment block, an explicit
    working directory and no handle inheritance.
- **Environment.** It drops:
  - the reference's keys;
  - every `GEPPIO_NATIVE_TEST_*` key;
  - the hidden `=X:` drive variables;
  - every spelling of `PSModulePath`, which is rebuilt first.
- **Working directory.** It is the open project's root after a revalidation; a root Win32 would
  re-normalize (a trailing dot or space, a device name) falls back to home with the reference note.
- **Lifecycle.**
  - "Encerrar" closes the pseudoconsole off the UI thread, then waits, then terminates.
  - The window close and the app quit dispose the session explicitly, so no shell or conhost
    remains.
  - Emulator replies share the input budget.
  - The writer queue is bounded and never blocks the UI.
  - A wheel turn in alternate-screen mode is clamped to one screen.
- **Emulation.** `alacritty_terminal` `=0.26.0` (default features off) provides the grid, parser,
  scrollback (2,000 lines) and selection. Its `tty` and `event_loop` modules are never used, and
  `tools/check-modules.ts` refuses them in first-party sources. OSC 52 is ignored.
- **Drawing.** Consolas 13 px drawn with GPUI, the 16 ANSI colours plus 256 and truecolor, the
  reference's xterm theme for both themes, a block cursor (hollow when unfocused or ended), the
  selection, Ctrl+Shift+C copy and Ctrl+V paste (bracketed paste strips ESC). The cell is xterm's:
  the font's 'W' advance at 13 CSS px, unhinted (7.1475 px, Chromium's `measureText`), so the
  columns and rows match xterm's for the same area at every zoom (123×7 at 1280×800, 213×7 at
  1920×800).
- **Scrollbar.** xterm 6's overlay scrollbar (VS Code's `ScrollbarState`): 14 px at the right
  edge, a slider at least 20 px long in the foreground colour at 20 % (40 % under the pointer, 50 %
  while dragged), shown while the pointer is over the terminal, while dragged and for 500 ms after
  a scroll (100 ms fade in, 800 ms fade out). The slider drags and the track jumps it under the
  pointer.
- **Mouse reporting.** A program that enables X10, normal, button or any-event tracking receives
  the pointer (press, release, drag, motion and wheel, xterm's filters) as SGR reports through the
  input path; Shift keeps the selection. The protocol is followed in the output in one place,
  as xterm does (the emulator ignores X10 and keeps normal tracking after a later `?9l`). The default (byte) encoding is swallowed, as the reference does: xterm hands it to
  `onBinary`, which the reference does not wire.
- **Keys.** Electron's zoom accelerators (Ctrl+0, Ctrl+Plus as Ctrl+Shift+=, Ctrl+-, exact
  modifiers) win over the terminal, because xterm leaves them unhandled; F11, Ctrl+M and Ctrl+W
  reach the shell (`ESC [ 23 ~`, CR, ETB), as in the reference.
- **Toolbar.** It scrolls sideways when it overflows (`overflow-x: auto`): the phase label gives
  way first, then Chromium's classic 15 px scrollbar shows below it.
- **Trace.** The test trace carries the phase, shell name, columns, rows, exit code, the mouse
  protocol a program asked for, the scrollback position and the scrollbar's state only.

## Dependencies and runtime

Owner approval: [Issue #47 decision](https://github.com/rabrunos/GeppIO/issues/47#issuecomment-6882178786).
Exact runtime packages: `@xterm/xterm@6.0.0` (MIT), `node-pty@1.1.0` (MIT); sole added transitive
package `node-addon-api@7.1.1` (MIT). The lock records registry integrity; [license notices](../legal/terminal-dependencies.txt)
are retained in source. Retain their bundled LICENSE
files and node-pty third-party notices/binaries when distributing a future app. No telemetry client,
network service or other deliberate dependency is introduced. No source was copied from VS Code.

node-pty is explicitly external in Main's small Rollup configuration; xterm is bundled only into the
renderer. A built `out/main/index.cjs` resolves the complete installed production node-pty package,
including its `lib`, workers, prebuilds and license files. `out/` alone is not a distributable app.
There is still no installer/packager/release workflow in this repository. A future packager must
retain/unpack native binaries and helper files and test that artifact separately.

The Windows x64 1.1.0 package includes Node-API prebuilds. With Electron 44.11.6 / Node 24.22.3 /
ABI 149 / Node-API 10, the selected prebuild loads and spawns real ConPTY in the built production
application without C++ compilation or an Electron-specific rebuild tool. `pnpm rebuild node-pty`
runs the reviewed prebuild check and postinstall preparation; it does not claim source compilation.
The exact install scripts are allowlisted. No @electron/rebuild, addon-fit, compiler or native-build
dependency was adopted. Unsupported/missing prebuilds or a later incompatible Electron must be
re-evaluated before adding tooling; do not install extra packages silently. Linux uses the same
interface but compilation, packaging and physical runtime validation are outside this delivery.

Primary references: [node-pty](https://github.com/microsoft/node-pty),
[xterm 6](https://github.com/xtermjs/xterm.js/releases/tag/6.0.0),
[Electron native modules](https://www.electronjs.org/docs/latest/tutorial/using-native-node-modules).
