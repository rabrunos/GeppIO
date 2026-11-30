# Local single-root Workspace — alpha.47 / Issue #54

## Identity and transitions

`WorkspaceOwner` coordinates the existing Main-owned `DirectoryStore`, independent
`DocumentStore` grants and `GitStore`. There is one selected root per window. Native folder
selection creates/replaces that grant; cancel leaves it unchanged. Root switch/close revoke
old Explorer nodes, Git snapshots and action IDs, while retaining every open file draft and
the existing PTY. No implicit Save, Discard, `cd`, process restart or project command occurs.
An unavailable unchanged root uses home for a newly started terminal, with visible feedback.
A root generation change during asynchronous Start refuses that start before native spawn.
The displayed terminal directory describes startup, not subsequent user-issued `cd` commands.

The existing context bar displays the actual root and current Git state, and opens a top-layer
project menu. Illustrative workbench names remain layout metadata; renaming a layout cannot
rename a native folder. The direct Editor/Explorer are revealed without creating widget placements
or rewriting saved layout bytes. Project-relative documents show `No projeto`; other held grants
show `Arquivo avulso`. Opening an outside file never implicitly adds it to the selected root.
The explicit standalone picker closes project context only after successful file authorization.
Picker cancellation leaves the project and all drafts intact. Tab close and native window close
retain the existing per-file/all-drafts Save/Discard/Cancel protections.

## Remembered metadata and explicit restoration

The local `Lembrar projeto e abas salvas` preference defaults on. Its UI explains that only
project/tab metadata is stored. Disable it or choose `Esquecer recuperação local` to remove
remembered identity/view data without closing files, killing the terminal or touching the project.
App-owned `workspace-session.v1.json` is limited to 512 KiB: version, preference, Main-only
absolute root/ancestor identity, at most eight validated relative file names, confirmed SHA-256
fingerprints, active index, dirty flags, language and bounded primary selection/scroll coordinates.
The optional tab arrangement records two bounded lists of file indices, their selected indices,
the focused group and pinned indices. Older records without this field restore one group.
Explicit restoration maps file indices to freshly authorized documents. If a file is unavailable,
its prior metadata remains eligible for a later restoration. If keeping both available and missing
files exceeds eight entries, the previous record stays on disk and the close dialog reports the
incomplete metadata save. Disabling or forgetting recovery removes the retained missing entries.
Source, drafts, undo stacks, opaque grants, terminal output/processes and credentials are absent.
Absolute paths are private local plaintext metadata, not a credential vault or encrypted storage.
Only root basename/tab counts and ordinary bounded document DTOs reach the renderer.

First launch has no project. Restart offers the remembered project instead of opening it
automatically. A native dialog shows the exact path and requests permission again. Main validates
the complete unchanged root/ancestor chain before and after consent, then traverses through the
existing bounded Explorer checks and creates fresh file/root IDs and revisions. Old session IDs
cannot save or stage. An existing selected root or explicit open file prevents recovery from
replacing current work. No recovery path is accepted from the renderer or a Worker.

Changed bytes require a native `Abrir atual` / `Ignorar` / `Cancelar` decision (Cancel by default).
Current opens the validated disk version without writing it; selection/language are restored only
for unchanged clean files. Cancel revokes all newly created restoration grants and preserves the
remembered history. Missing/unsupported individual files are skipped with visible counts. A moved,
replaced or unavailable root is refused; the user can explicitly select its new location. Recovery
never searches the disk, follows links or broadens an existing grant. Native file/grant budgets remain.

Workspace restoration reads project files from disk. Its dirty marker identifies tabs that had
unsaved edits. The editor separately offers confirmed [plaintext draft copies](documents.md#local-draft-recovery).
Normal project transitions retain open buffers. Undo, secondary cursors, processes and tasks
remain session-local.

## Persistence and native boundary

Six fixed exact-owner/main-frame/URL operations (`read`, `restore`, `standalone`, `configure`,
`forget`, `remember`) join the existing broker. Requests contain only boolean preference or bounded
ID/revision/view metadata, never paths, source, cwd, shell arguments or generic FS commands.
Main validates a complete current document set before remembering it. Updates coalesce with one
renderer and one Main request in flight, and native close flushes even an empty project tab registry.
Rootless startup does not erase offered history. Standalone files are excluded from project recovery.
Project roots containing the app profile are refused to preserve the no-project-state-write rule.

Reads are bounded descriptor reads with identity/time/size checks. Fixed app-owned regular
single-link metadata and its ancestors are checked before/after IO. One exclusive fixed staging
slot bounds abandoned recovery files; write/sync/close precede same-directory rename and exact
readback. Corruption, future schemas, external changes, links and failed IO preserve the existing
file and show an error. Explicit Forget can reset an oversized ordinary file using stat-only
witnesses; it never reads unbounded bytes or follows linked metadata. Stale-frame/root queued
writes are canceled. No app state is written into an authorized project.

This remains path-based Node IO with TOCTOU exposure to same-user native processes. Flush/rename
is not verified power-loss durability, a cross-process transaction, encryption or a backup.
Multiple independently launched instances sharing a profile have no coordinated recovery writer;
failures are reported rather than claiming cross-window consistency. Native window routing remains
separate work. Windows x64 is the tested application platform; Linux and unusual/remote storage
are not certified. Existing document replacement ACL/ADS/metadata limits still apply.

## Native host (GPUI)

The native host remembers the project and its documents as the reference does.
`workspace-session.v1.json` lives in the native profile beside `workbench.json`, never in
Electron's `%APPDATA%\geppio`. `geppio-core` (`workspace.rs`) holds the schema, the strict
validator, the serializer and the popover status; `tools/native-fixtures.ts` replays the
reference `parseWorkspaceRecord` (`fixtures/workspace.json`). The validator accepts the full
reference schema, but refuses a non-drive project path as damaged metadata (the reference
refuses it later, at restoration). `native/crates/geppio/src/workspace_fs.rs` keeps the
reference's read and write sequence. The write witness is the identity key plus the bytes
already held. A hard-linked or linked session file is refused.

The record is built from the window's documents (`WorkspaceRecord::of_tabs`, the reference's
`record`): up to eight project files by their names below the root, the SHA-256 of their
confirmed bytes, the active file, the dirty marks, the chosen languages, the primary selection
(UTF-16 offsets of the LF model) and the scroll (whole CSS px), and the two-group arrangement.
Untitled documents, files outside the root and `.git` names are left out; a standalone file the
project closes for is excluded. The SHA-256 is Windows CNG (`BCryptOpenAlgorithmProvider`,
`BCryptHash`, `BCryptCloseAlgorithmProvider` in `platform.rs`, the D1a-1 decision), computed
once when a file is read (`Evidence.fingerprint`). Files a restoration could not open stay
remembered (`Missing`, `retainMissing`) until they open again, the preference is turned off or
the memory is forgotten; when they and the open files exceed eight, the previous record stays
and the notice reports it. A candidate the schema would refuse is not written and never puts
the file in error. `tools/native-fixtures.ts` replays the reference's `record` (with
`retainMissing`) and the end of `restore` into `fixtures/workspace.json`.

The memory is shared by the Explorer's operations and a coalesced remember behind one lock
that only background threads take. An editor change or selection schedules a remember 600 ms
later and a 1.5 s tick schedules one too (the scroll has no event); an unchanged state (kept
as a digest, never as paths) is not written again. A remember runs only while no Explorer
operation holds the grant, no document operation, restoration, Edit or window close runs, and
is dropped when an Explorer operation started after it captured the documents (that one,
the window close's save included, writes its own newer record). Opening a folder, "Fechar
pasta"/"Fechar projeto", the preference and the window close write the current documents too.
The remembered files of the open project are bound for Explorer writes like open documents
(`hasFileBinding`): no create, rename or folder may touch them.

"Restaurar projeto anterior" is disabled while a document is open, with the reference's note.
After the consent (which shows the remembered drafts' count) the root is checked and selected
again, each remembered file is resolved under it through the Explorer's listing checks
(`DirectoryStore::resolve_file`: exact name, else a unique case-folded one; folders, then a
file) and read through the grant's frozen chain (`Binding::Granted`). Each changed file asks
"Abrir versão atual" / "Ignorar arquivo" / "Cancelar restauração" (Cancel by default) in
remembered order; Cancel revokes the new grant and keeps the record. The kept files are read
again and must be exactly what the first read saw, else they count as missing (as does a file
the registry's limits would refuse); a file renamed only in case is the same remembered file. The files open
with the remembered arrangement (an empty focused group hands the focus to the other one); the
language, selection and scroll come back only for unchanged clean files; the notice is the
reference's. The documents stay locked from the check to the commit. Nothing is written into
the project, and the trace sees only counts.

Startup reads the status only; the closed notice appears in the popover status line, as in
the reference. The window close saves first through the `close_requested` seam, off the UI
thread, with the drafts resolved (every dirty mark cleared). As in the reference, a save that
was not confirmed, a memory in error or draft copies whose retirement was not confirmed show
the "Sessão local" warning once before the window goes; so does the five-second close
deadline when the save had not ended. Restoration checks the identity chain before the
consent and again after it. The consent is a native `TaskDialogIndirect` in `platform.rs`.
It uses the reference's title, text and buttons, with "Cancelar" as the default and Escape
answer. It runs on its own thread, owned by the window that was active when the action
started; GPUI exposes no window handle without a new dependency. Without an active window
the dialog shows unowned. Format controls in the shown name and path (bidirectional marks,
embeddings, overrides and isolates included) display as U+FFFD; stored data is unchanged.
The staging file is written through an unshared handle. A window close waits at most five
seconds for an operation or the save, then closes without updating the memory. Every IO
operation runs on a background thread while the Explorer holds no other operation.

## Issue #37 journeys and deferred scope

| Journey | Bounded behavior delivered here |
| --- | --- |
| Normal launch, app closed | Offer last project; empty first use; explicit native consent and unavailable-root feedback |
| Manual standalone switch | Native picker, direct Editor, preserve held drafts and live PTY, close project after successful authorization |
| Deliberate second launch | Deferred: no new multi-window/process routing promise |
| File while project active | Internal document tab; independent outside-file grant, no implicit project expansion |
| Direct standalone file | In-app picker reveals direct Editor without widget setup or OS fullscreen; OS association/CLI delivery deferred |
| Explicit requested file precedence | An already opened file blocks restoration; startup/OS file request routing remains deferred |

No multi-root, watcher, project task runner, LSP, cloud/account/backend, database, public plugin
capability or library was added. Existing installed Workers and saved host compositions are
independent. Cold launch timing in smoke is diagnostic only, not a numeric performance guarantee.

See [documents](documents.md), [Explorer](explorer.md), [Git](git.md), [Terminal](terminal.md)
and [validation](../development/testing.md). Owner physical picker/DPI/visual acceptance remains separate.
