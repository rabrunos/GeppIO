# Documents and basic Editor

The host coordinates independent document grants through a [single-root Workspace](workspace.md).
The current implementation includes untitled documents, Save As/Save All, two editing groups,
tab organization and explicit local draft recovery. Historical version labels identify when a
boundary was introduced; the current behavior is described below.
Project transitions retain drafts, while clean project tabs and bounded primary views can be
offered after restart with fresh native authorization. Draft text can be recovered separately from the local profile. Undo stays in memory.

## Multiple documents — alpha.46 / Issue #53

DocumentStore now retains up to eight independent native file grants, each with its own
opaque ID/revision, validated file/ancestor identity and confirmed bytes. EditorSession
retains one exact draft per grant, and one active-document facade for existing Status Bar,
Explorer and Git subscribers. Opening another file never saves or replaces a held draft;
opening the same canonical path activates its existing grant, including a conflicted draft.
Since alpha.66 the active tab also offers **Recarregar do disco** to reread its authorized file.

Compact internal tabs select by click or ArrowLeft/ArrowRight/Home/End; Delete or the close
button requests native Save/Discard/Cancel. Active close selects the preceding tab, otherwise
the next tab. Closing an inactive tab preserves the current model. Every open tab has its
own stable Monaco model, language override, undo/redo and saved multi-selection/scroll view.
Switching between GeppIO Code and the Workbench reattaches the same editor DOM and leaves all models alive. Only
confirmed close disposes the corresponding model and subscriptions; final teardown releases all.

The source cap remains 1 MiB including BOM per file, eight files and 8 MiB aggregate exact
source. Retained edit text/EOL metadata has a conservative 96 MiB session budget: 64 MiB
reserved in advance for initial EOL patterns and one corrective refusal recovery per slot,
plus a 32 MiB accepted edit/EOL ledger, with at most 20,000 accepted versions per model.
A corrective recovery or exhausted ledger makes that model read-only for new typing; retained
undo/redo, copying, saving and explicit close remain available. Feedback explains close/reopen
to continue. No silent history/model eviction occurs. This bounds retained text bookkeeping,
not total Electron/Monaco heap, transient clipboard input or language-service overhead.

Native window close receives the complete unique ID/revision/draft set under a one-use ticket.
Main validates every draft and its byte cap before any dialog/write, then resolves dirty files
sequentially. Cancel or failed/conflicted Save leaves every grant and draft open. Earlier
explicitly saved files remain saved and their acknowledged revisions are returned, so a later
Cancel does not incorrectly mark them dirty. Draft text stays renderer-owned until saved.

Explorer root select/release preserves independent file grants and drafts. A safe Main-derived
root-relative association lets Explorer follow the active tab through lazy ancestors; files
outside the current root clear the highlight. Root failure clears stale tree/Git state while
retaining file drafts. Renderer DTOs contain bounded basenames/parent labels or validated
relative names, never absolute paths. Only the native unsaved-changes dialog shows the full
path for disambiguation. The original alpha.46 batch did not add Workspace persistence or cwd;
the alpha.47 coordinator adds them without changing independent file authority.

## Monaco integration — alpha.42 / Issue #49

The official FileEditor now attaches a session-owned Monaco presentation from
`renderer/src/files-editor/monaco.ts`. It uses public ESM editor/model/worker APIs only.
EditorSession remains the single owner of exact editable drafts and functional document identities;
DocumentStore still owns native paths, revisions, confirmed bytes and file authority.
The LF Monaco model is an editing projection, not a second file service. It uses an opaque
`inmemory://geppio/<document UUID>` URI without a native path or basename.

The session-owned editor presentation is reattached between the direct Main and explicit widget
containers. It supports up to two group editor instances sharing the document-model registry;
changing workbench mode does not create a second independent draft or model registry.
Monaco owns its undo/redo stack, multi-selections, focus and scroll state during detachment.
The existing shared host viewport remains authoritative; ResizeObserver lays out Monaco inside
its actual container. Themes select stock `vs`/`vs-dark`. Monaco-specific code stays in this
small adapter; native document service and public plugin SDK do not import Monaco.

On confirmed document release the adapter disposes only that model and its format history.
Inactive open models remain alive. Save keeps the same model,
URI and undo history while EditorSession receives the confirmed revision. Canceled/failed
operations retain the draft and model. Final app teardown disposes observers, subscriptions,
editor/model and locally created Workers; React StrictMode effect replay does not dispose an
owner reconnected in the same turn. Language Workers are reused across mode changes and may
remain idle while no file is open until Monaco's worker lifecycle or app teardown ends them.

Runtime's [document edits](../../src/geppio-runtime/src/document-edits.ts) apply simultaneous LF-model change intervals to the exact draft,
preserving original CRLF/LF/CR bytes outside changed intervals. Inserted newlines use the first
existing draft convention, falling back to the confirmed file convention through native delete/insert
replacement events with a temporarily empty draft, otherwise LF. Monaco undo-version metadata retains newline-token sequences
so undo/redo can restore deleted mixed EOLs without retaining a second editable text buffer.
EditorSession validates every exact proposal against Unicode and the 1 MiB cap including BOM.
Rejected model edits are undone using public APIs and the accepted draft is reconciled if
Monaco grouped the refusal with preceding typing. Unchanged displayed content restores exact
confirmed bytes. No view/language/mode operation saves or normalizes the file on disk.

Normal stock features include text/JSON/JS/TS/HTML/CSS/Markdown modes, line numbers, selections,
multiple cursors, undo/redo, find/replace, indentation and folding. No project-wide LSP,
debugger, extension host or additional native capability is implied. The internal host DOM has
a read-only editor association for real built-runtime inspection, not a window/preload/plugin SDK.
See [Monaco dependency/asset boundary](monaco.md) for the explicit advisory exception and upgrades.

Issue #45 introduced one real selected file; Issue #53 extends it to bounded tabs. The essential official module
comprises `shared/files-editor.ts` (host registration) and renderer `files-editor/` (session/UI).
The GeppIO host owns native file access and grants in [documents.ts](../../src/geppio/src/main/documents.ts) and [document-bridge.ts](../../src/geppio/src/main/document-bridge.ts). Runtime supplies [document contracts](../../src/geppio-runtime/src/documents.ts) and [history operations](../../src/geppio-runtime/src/document-history.ts). Final essential-plugin packaging
is provisional: this bundled module is not installable/uninstallable and has no Worker or manifest.
Public API 1/2 is unchanged.

## Ownership and presentation

The [Status Bar](status-bar.md) subscribes to this same EditorSession for actual dirty/busy/
error, BOM/EOL and Monaco cursor state. Its language override is session-only and changes the
model language without editing document bytes. [Terminal](terminal.md) has a separate functional
owner and survives mode changes alongside the existing unsaved draft.

`DocumentStore` owns the absolute path, file/ancestor identities, exact confirmed bytes and opaque
UUID/revision per file. Only bounded text, display labels, relative association, BOM flag, ID and revision reach the renderer.
`EditorSession` owns per-file editable buffers and dirty/error state outside layout/plugin storage.
Main accepts a frozen draft only for an explicit operation, not another independently editable copy.
Both workbench-mode adapters reuse the same `FileEditor` presentation, including its optional
two groups; selection/scroll, undo/redo, shared draft, confirmed bytes and document identity survive.
Editor covers Main's usable presentation while the workbench, Sidebar/Bottom and Workers remain mounted.
Since alpha.38, `regionViewport` in `freeform/frame-layout.ts` supplies the same measured Main
rectangle to direct Editor, maximized widget projection and the maximize backdrop. The direct
container is a work-area sibling of Main in those shared coordinates, with the ordinary host card
border, radius and clipping. Host padding/borders (including the unpadded expanded right edge)
remain authoritative; content scrolling and Docked reservations do not shrink this rectangle.
This presentation does not invoke maximize or create a placement. Its optional two-group split
uses that measured content rectangle without changing workbench region geometry ownership.
Switching modes writes no layout bytes and is blocked during layout edits/gestures. Mode is
session-only. The Main-only single-view widget is catalogued but never automatically inserted.

## Native boundary

Nine fixed calls (`create`, `saveAs`, `saveAll`, `open`, `activate`, `save`, `reload`, `release`, `close`)
and one close-request subscription exist only in app preload. No renderer path/channel/directory argument or Worker facade exists. Main checks
exact WebContents/main-frame/app URL, argument count, fields, types and bounds. Native selection
authorizes one ordinary regular file. Release revokes that grant; navigation/renderer loss/destruction
revoke all handles and queued guards. Calls are serialized; closing cannot race an accepted operation.

The cap is 1,048,576 bytes including BOM. Fatal UTF-8 decoding and control-character rejection
refuse unsupported/binary inputs regardless of extension. Empty and ordinary TXT/JS/TS/JSON/other
UTF-8 files work. Unchanged spans preserve exact CRLF/LF/CR bytes; new lines use the first existing
convention, otherwise LF, with the empty-replacement fallback described above. Monaco supplies
selection, undo/redo and clipboard; the existing application shortcut retains explicit Ctrl+S.
No text is executed, parsed as HTML, sent to plugins or logged.

Bounded descriptor reads check before/after identity/size/time/mode. Save compares full confirmed
bytes and file/ancestor identities, detecting same-size edits and identical-byte replacements.
Links/junction ancestors, multiple hardlinks, special files, Windows UNC/device/alternate-stream
paths and read-only writes are refused. OS errors map to fixed bounded messages without paths.
Selection must already use a canonical path: a native dialog returning an 8.3 short-path alias
is refused too. Select the long canonical path explicitly; alias compatibility is not implemented.

## Explicit reload

Main serializes reload with open, save and close. It accepts only the active grant's draft and
a boolean requesting confirmation of unresolved work. Main also checks the revision, pending
save outcome and exact draft contents independently. Dirty and uncertain drafts require the
native discard decision. Cancel is the default. Reload reads an ordinary file at the same
authorized path. Its leaf identity may have changed before the request. Main checks all
ancestors against the original grant and checks the candidate before and after confirmation
and bounded UTF-8 reads. Both complete observations must agree before Main adopts the bytes,
BOM, line endings and file identity.

The renderer retains the draft and undo history until it receives a successful reply for
the current tab and intention. It reuses the Monaco model and language override and resets
the affected history when replacing the displayed text. A canceled request or a failed
read leaves the previous model available. One predecessor revision per live grant permits
explicit reload after losing a reply to a save or reload. That predecessor cannot save or
close the file. Retrying revalidates the current disk state and requires a discard decision.
A reload of a project file expires its tree entry and project result IDs. New queries and
tree enumeration are explicit. Reload never writes to the selected file.

## Editing groups, tabs and untitled documents

The optional two-group editor keeps tab occurrences and their view states in the renderer
session. Focus routes commands to a single active native grant. Both Monaco instances can
attach the same model, EOL ledger and undo stack. Removing a duplicate occurrence only
changes presentation. Closing the last occurrence invokes native draft resolution. A group
needs 230 measured CSS pixels and the separator needs eight. Below this width only the
focused group is shown. Switching groups or restoring the available width retains tabs and
the preferred divider position for the running session.

Each group has a visual tab order. Dragging within its tab strip, the Organizar abas menu
or Alt+Shift+Left/Right reorders an occurrence. A pin belongs to the document and applies
to both groups. Bulk close visits visible occurrences in group order, skips pinned
documents and requests native resolution only for the last occurrence. Confirmed closures
survive a later refusal or cancellation. An individual close also works on a pinned tab.

An unacknowledged activation requires another confirmed selection before a write. If a
release acknowledgment is lost, later native inventories retain the local draft. A missing
native grant leaves a local occurrence for copying and explicit discard. The window still
negotiates close after the last grant was released in its frame.

Alpha.71 adds untitled documents to the same eight-entry registry. Each receives a UUID,
revision and Monaco model. Its filesystem grant starts empty and it is excluded from clean
Workspace recovery until a destination is confirmed. Saving an untitled document opens the
native destination picker. Save As retains the document identity and undo stack.

Main checks the canonical parent, literal basename, protected profile and other live bindings.
A new destination is opened exclusively and verified through its handle and the final path.
Replacing a supported existing text file requires a native confirmation followed by a fresh
identity and full-byte comparison. A new revision is returned only after verification. A
possible but unconfirmed Save As keeps the draft and reserves the selected destination. The
user can inspect the file and explicitly authorize another Save As. Destination paths stay in Main.

Save All visits the native registry in creation/open order. Each grant receives one result
for this invocation. Saved revisions survive later cancellation or failure and remaining work
stays pending. The close transaction shares the same order and destination flow for untitled
drafts. A confirmed close still requires resolution of all dirty documents.

## Save integrity and Windows limitations

The original is never truncated. A random exclusive sibling temporary receives complete new bytes,
is flushed and closed; identity/content are checked again immediately before same-directory rename.
Validation/staging/rename failure retains the draft without deliberately deleting original bytes.
Cleanup removes only this operation's new temporary. No backup is created or automatically deleted.
From alpha.56, a rejected replacement and a completed replacement with failed verification
have distinct result codes. An inspection error, changed bytes or lost grant after replacement
returns `unconfirmed`. Main retains the last acknowledged revision while its grant is live.
The editor retains the draft and undo history, allowing the user to copy the text and check the
file before another explicit save. An expired frame receives no document snapshots. A multi-file
close stops at the first unresolved save and returns earlier confirmations to the current caller.
A process failure can leave a temporary; no automatic recovery cleanup exists.

**Use ordinary local text files in a user-private folder.** This is a disclosed usage restriction,
not technical ACL detection. On Windows, replacement uses the temporary's directory-inherited ACL;
custom file ACLs, alternate streams, special metadata and former file identity are not preserved.
The UI states this beside the editor. Mode bits do not preserve Windows DACLs. Files needing those
guarantees are outside this pilot. No library/native helper is adopted to imply otherwise.

TOCTOU remains between validation and rename; a submitted syscall cannot be recalled by later
revocation. This is not protection against hostile same-user native processes. Temporary flush is
not complete directory/OS crash durability. Remote/cloud-synchronized storage is not certified.
The editor keeps bounded plaintext recovery copies in the app profile. Alpha.47's explicit clean-session
restoration never writes a remembered draft over a disk file.

### Local draft recovery

Core observes dirty and untitled source independently of the mounted editor. It submits changed
documents after 500 ms of quiet or 2 seconds of continuous edits. Main validates the frame,
live identities, revisions and increasing submission sequence. A confirmed Save, reload or
discard retires only covered generations. An edit accepted after the operation keeps its copy.

The profile file `draft-recovery.v1` contains a versioned header and raw UTF-8 text. Only display
basenames, independent recovery keys and BOM flags accompany the source. Each generation is
limited to eight records, 1 MiB per document and 8 MiB total, including BOM. A fixed staging
slot and one previous generation protect replacement. Unrestored copies count toward the same
quota. A failed or interrupted write requires inspection. Recovery is enabled by default.
Disabling or clearing copies requires confirmation and leaves open editor buffers available.

After restart the editor offers individual copies. Opening one creates a fresh untitled document.
Save As requests a native destination. Undo history, processes and keystrokes after the most
recent confirmed copy can be lost. Anyone able to read the profile can read the plaintext.

Native/app close request all drafts with a one-use ticket, then Main presents Save/Discard/Cancel
for each dirty target. Cancel/failed Save keeps the app and drafts. Opening another file never
prompts to save the existing tab; picker cancellation changes nothing. After a conflict the
user can copy the draft and explicitly reload or close and reopen the file.

The [open-file rename transaction](explorer.md#creating-and-renaming-items) keeps the same
document ID, advances the native revision and leaves saved bytes and draft text distinct.
The previous revision can reconcile through explicit reload after a lost acknowledgment.
When the move itself is uncertain, Main reserves both paths, withholds the recovery path and
requires the original file identity under the original ancestor chain. A renderer that lost
a reply restricts its closing draft to explicit discard or cancellation.

References: [Electron security](https://www.electronjs.org/docs/latest/tutorial/security),
[Node 24 filesystem](https://nodejs.org/docs/latest-v24.x/api/fs.html),
[Windows MoveFileEx](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-movefileexw),
[ReplaceFile metadata semantics](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-replacefilew).
These platform references do not replace application tests or owner acceptance.

## Native host (GPUI)

The native host keeps one document session per window (`native/crates/geppio/src/document_view.rs`):
up to eight documents shared by GeppIO Code's editor card and the `host:file-editor` widget, which
render through the same function. Each group that shows a document has its own
`geppui::editor::CodeEditor` view; the views of one document share its LF model, undo history,
editing mode and highlighting, and keep their own selections, scroll and find widget.
`geppio-core::document` holds the pure parts (codec, EOL ledger, drafts, history budget, registry,
groups, recovery, dialog texts, status labels); the differential fixtures `documents.json`,
`groups.json` and `recovery.json` replay them against the TypeScript runtime. Paths stay in the
host's evidence map; the registry, the UI and the test trace see names and `parent/name` labels.

**Reads.** `native/crates/geppio/src/document_fs.rs` reads a file through its identity chain
(`inspectExplorerPath`), the size cap and a handle whose stamp equals the path's and whose identity
is the chain's leaf before a byte is read (the reference's `authorize`); the read is sized from that
handle and opened with an identification-only security quality of service. Afterwards the handle's
stamp, the size and decoding are checked, and the path's stamp is taken before and after the final
chain check. A read bound to a grant's frozen chain (the Explorer's open, project search and Quick
Open) requires that chain, and another leaf object makes it stale. A search result's read also
opens the object at the path as itself and refuses a file that is not local (a reparse point,
offline or recall-on-access content), as the scan that matched it did; an explicit open of a
listed file (the Explorer, Quick Open) opens such a file, as the reference does. Since alpha.118
every other read first opens the object at the path as itself (`platform::open_read_granted`): a
name surrogate swapped in at the leaf (a symbolic link or a junction, which could lead to a network
share or outside the grant) is refused (stale, or a conflict for a read that inspected its own
chain) before anything behind it is opened; any other reparse point (cloud files) is opened again
through its filter; then the handle's identity is checked as before. Refusal texts are
unchanged.

A model change may carry several edits (multiple cursors, Replace All, their undo and redo). They
never overlap, come in descending order and are read in the text before the change; the host
applies them together to the exact draft, as `applyDocumentChanges` does, so inserted breaks take
the draft's first ending and an undo or redo to a known version takes that version's endings.

**Groups.** `geppio-core::document::groups` ports `editor-groups.ts` and the session's group
decisions. "Dividir editor" shows the session's document in a second group; "Abrir no outro grupo"
and "Mover para o outro grupo" send it; "Unir grupos" merges. A focused group (a tab, a press or
the focus inside its editor) makes its tab the session's document: the toolbar acts on it and the
status bar shows it; an empty group leaves none. Closing one of two occurrences only removes that
view; closing the last one releases the document with the unsaved-changes dialog. "Organizar abas"
moves the tab, pins it (a pin belongs to the document) and closes others, the group or all
unpinned tabs; each dirty document asks in turn and Cancelar stops the batch, keeping the closures
already confirmed. Tabs also reorder by dragging within their group and with Alt+Shift+←/→. The
8 px divider ("Largura do grupo esquerdo") follows the pointer anywhere in the window and takes
←/→ (16 px), Home and End; each group keeps 230 px and the ratio stays within 0.15–0.85. A split
narrower than 468 px shows only the focused group and offers "Mostrar outro grupo". The project
memory keeps the arrangement with the documents ([workspace](workspace.md#native-host-gpui)); the
ratio lives in memory only. Only the focused group's view accepts edits (Monaco's `readOnly` of the
other pane): the other stays selectable, scrollable and copyable, typing there shows "Cannot edit
in read-only editor", and focusing it makes its group the active one first.

**Draft recovery.** `geppio-core::document::recovery` holds the file codec, the slot policy, the
coordinator, the editor side's debounce (500 ms after the last change, at most 2 s) and phase, and
the control's texts; `native/crates/geppio/src/recovery_view.rs` drives them through one serial
queue (a write holds it until it is confirmed) and `draft_fs.rs` does the I/O off the UI thread.
The file `draft-recovery.v1`, with its `.previous` backup and `.tmp` staging slots, lives in the
native profile folder next to `workspace-session.v1.json`, under the same identity-checked folder
lineage. A write creates the staging file exclusively, flushes and reads it back, backs the primary
file up, checks the caller's authority on the UI thread, renames the staging file over the
primary one and reads the result back. Snapshots are taken from the registry's drafts; a save,
reload, release or the window close retires the copies it resolved (the close waits up to three
seconds for that write and warns with "Sessão local" when the profile could not be confirmed).
The control shows the core label and `recovery.phase` in the test trace; its popover restores a
copy as an untitled document ("Feche uma aba para recuperar." at eight documents), and disabling
or clearing asks through a task dialog with the reference's texts. While copies wait and the
Workbench shows, the title bar offers "Ver rascunhos no Code ({n})" beside the app switcher. No path reaches the UI or
the trace.

Disk work runs off the UI thread, one operation at a time, in `document_fs.rs`:

- **Read.** The Explorer's identity chain (`store::inspect`), the 1 MiB cap, one bounded read on a
  handle whose stamp (identity, attributes, change time) equals the path's before and after,
  strict decoding, then the chain again. The evidence keeps the chain, stamp, size and bytes.
- **Save.** The target must still match its evidence byte for byte; equal bytes write nothing; a
  read-only target refuses. The folder is pinned as the identity its chain froze, then an exclusive
  temporary is created under the pin (`platform::create_in`: `CREATE_NEW`, read/write/delete
  access, read-only sharing, its handle name checked under the pin), flushed and verified. The
  target is checked again, and the temporary's own handle is renamed over it
  (`PinnedFile::rename_replace`, `ReplaceIfExists`). The result is read back. A save that does not
  commit deletes the temporary through its handle, never by path; a doubtful outcome is
  `unconfirmed`.
- **Save As.** A drive path outside the protected folders, with a valid basename and no `.git`
  component, in a plain folder. A new file is created exclusively under the pinned folder and
  deleted through its handle if anything fails before the flush. An existing supported text file
  is replaced like a save after the native confirmation; the document's own file must still match
  its evidence (a deleted or changed file is a conflict).
- **Reload.** Two complete reads must agree, in the folder the document was opened from.
- **Replacement write** (alpha.118, [filtered replacement](search.md)). `save_frozen` is the same
  save with every comparison of the target bound to the scan's frozen chain (local only, opened as
  itself, the handle the chain's leaf before a byte is read), the temporary's and the result's
  read-backs bound to the temporary's own identity, and the caller's authority checked with each
  comparison (stale before the rename) and after it (unconfirmed). Both saves report a temporary
  that could not be deleted through its handle as `unconfirmed`.

Dialogs are task dialogs (`platform::choose`) on a thread of their own, with the reference's texts,
buttons and default button. While an operation, a dialog or the window close runs, every control
is disabled and every editor is read-only. A window close asks about each dirty document in
opening order, and the drafts stay locked until the window goes; a running operation blocks the
close. The Explorer refuses to create over an open document's file or inside a path bound to one
("vínculo ativo"). Renaming an open document's file is the reference's rename binding: after a
confirmed rename the file is read again at the new name and, when it is the same file with the
same bytes, the document takes the new name, label, location and evidence and keeps its draft;
otherwise it stays on the old evidence with "Renomeação não confirmada…" and saving refuses.

**Uncertain outcomes** (alpha.118). Every `unconfirmed` outcome (a save, a rename binding or a
project replacement that could not be confirmed) marks the document uncertain in the registry.
The mark is sticky: later errors keep its error and code, and confirmed saves or renames do not
clear it; only a confirmed **Recarregar do disco** or closing the tab does. While it is set, Save,
Save As and the close's Save refuse with the reference's `unconfirmed` text (its `save` throws it),
and no project replacement binds any file. A temporary the writer created but could not delete
again is reported as `unconfirmed` too.

Not ported yet: the uncertain-destination state and the reconcile dialog. The inactive group's
view is read-only (Monaco's per-pane `readOnly`), and the project memory remembers the documents
and their arrangement across launches ([workspace](workspace.md#native-host-gpui)).

## Deferred

Alpha.39 adds the [bounded first-party Explorer](explorer.md) through this same store/session.
Its directory grant is independent from the open document and adds no Worker authority.

Two editing groups, [project search and reviewed replacement](search.md), explicit draft recovery
and bounded composition portability are implemented in their respective owners. They are not
features of the standalone basic Editor library.

Project-wide LSP/debug/build, OS associations/CLI routing, additional native editor windows,
automatic saving of recovered drafts and metadata-preserving native writes remain separate scopes.
API 3 [custom surfaces and grants](plugin-surfaces.md) are plugin-runtime capabilities; a public
marketplace and broader distribution policy remain future work.
