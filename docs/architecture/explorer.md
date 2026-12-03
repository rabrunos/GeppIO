# Files & Editor Explorer — Issue #46

The bundled first-party module in `shared/files-editor.ts` owns editor and Explorer.
`DirectoryStore` in Main owns one memory-only navigation grant. `ExplorerSession` owns shared
renderer navigation, metadata, expansion, focus, scroll and confirmed active-file state.
Both presentations render the same `Explorer`. No manifest, Worker, dependency or public SDK
change is involved. Packaging and future third-party activity contributions remain provisional.
Since alpha.47, [WorkspaceOwner](workspace.md) coordinates this same selected-folder grant
as the single real project root, with explicit clean-session restoration; no parallel FS owner.

Alpha.45 hides `.git` case-insensitively (directory, file or link) before stat and visible-entry,
byte and node budgets. This is only a navigation exclusion; metadata is never modified and
other dotfiles remain visible. Exact-root Git authorization still validates its own metadata.
The existing shared Git snapshot supplies badges and unique ancestor counts; see [Git](git.md).

## Presentation and storage

Alpha.41 places the direct activity panel in the host's measured usable Sidebar viewport,
sharing widget insets, native gutter budget, header separation, clipping and peek motion.
The hidden Widgets scroll owner retains its flex geometry with outer scrolling disabled;
the Explorer tree is the only active vertical content scroller. This presentation is never
a saved placement/bar member. Peek retains focus inside the direct panel as well as host chrome.

Widgets mode retains Home, custom bars and catalog. Explicit Main/Sidebar placement uses ordinary
host constraints (180 × 160 minimum, 300 × 400 default), Sidebar width adaptation and Edit-only
individual gestures. Nothing is inserted automatically. The Explorer has a single widget view,
independent of the Main-only editor widget.

Alpha.43 adds [Git Changes](git.md) as a second first-party Editor activity using this same
root grant and measured panel. The Explorer activity panel fills the existing Sidebar content area
and is not a saved placement. The active button toggles the Sidebar. Original rail, width constraints,
reveal/peek and collapse remain in use. Editor Sidebar size/visibility are session-only and separate
from confirmed Widgets chrome. Explicit Bottom changes retain existing host behavior. Mode changes
write no bar/layout bytes. Sidebar widget DOM/Workers remain mounted but hidden/inert in Editor.
Main's alpha.38 `regionViewport` stays authoritative.

The shared tree restores scroll/focus on presentation remount. Roving tree focus supports Up/Down,
Left/Right, Home/End and Enter/Space; accessible levels/positions and active-document selection are
explicit. Names truncate with native title inspection. Errors are visible/retryable. Refresh revisits
only expanded directories and prunes detached cached metadata. Unopened directories are never scanned.

## Native authorization

The four navigation calls are zero-argument `select`, opaque-root/node `list`,
opaque-root/node plus validated document draft `open`, and opaque-root `release`. The per-window
document broker validates exact WebContents/main-frame/app URL, argument count/shape/UUIDs, and
serializes directory operations with document operations and native close. Only Main receives the
picker path. Cancellation/failed selection preserves the previous grant. Replacement, release,
navigation, renderer loss and destruction revoke references and queued guards. Absolute native paths never appear
in metadata, failures, logs or Worker messages.

Every accessed target and lexical ancestor through the volume root is checked with `lstat`/`realpath`.
Device/inode/birthtime chains detect replaced roots, ancestors and targets. IDs belong to this
per-window store; unchanged refreshed identities retain IDs. Containment uses `relative` rather than
only a string prefix. Ordinary symlinks/junctions, hardlinked files, special files, UNC/device/ADS
paths, DOS reserved names, trailing dot/space and 8.3-style aliases are refused. Unsupported links
may appear as disabled metadata rows but cannot be traversed/opened. Noncanonical ancestors above
the root are also refused. An unsupported name refuses the whole listing rather than hiding entries.

Budgets: 512 immediate entries, 32 levels, 255 UTF-16 units per name, 256 KiB serialized children,
8,192 units per native path and 4,096 retained metadata nodes including root and blocked entries.
These conservative pilot limits bound UI/native work, not a performance SLA. `opendir` uses
32-entry buffers, stops at the first excess entry and closes on error. Failed listings never partially
commit grant metadata. IO is asynchronous. Tree enumeration visits the immediate children on demand.

`open` delegates to `DocumentStore.select` with byte revalidation and a final grant-identity
callback. Alpha.46 adds or activates an independently held document grant without saving or
replacing another tab. Refusal/cancellation retains every draft. Active file changes only on
confirmed open/activation. Folder replacement/release leaves all file grants and drafts intact.
Main supplies validated root-relative associations; the active tab expands its lazy ancestors
and selects the matching file, clearing selection outside the current root. On Windows,
Main marks the display association case-insensitive: exact names win, then a unique folded
match is allowed; ambiguous matches clear selection. This never authorizes a native operation.
Stale root failures
clear navigation/Git state without discarding tabs. BOM/EOL, 1 MiB UTF-8, conflict, save and close controls retain the
[document contract](documents.md). Atomic Save changes file identity: refresh before opening an old
tree reference again. Refresh never silently reopens or discards a document.

## Creating and renaming items

Select a directory to create an empty file or folder, or select a file and choose Rename or F2
to rename it within the same parent. Each action takes one literal basename and two opaque IDs.
Since alpha.70, an open file additionally requires its current document grant, revision and bounded
view metadata. The broker verifies the saved bytes and ancestry before submission, then binds the
same document to the verified destination and advances its revision. The editor retains its
model, draft, undo, view and language. Recovery uses the new project-relative name.
An uncertain helper outcome reserves both names and blocks saves. Explicit reload can recover
the same witnessed file at either name after the user confirms discarding the draft. A missing
renderer acknowledgment also blocks saving from editor and close actions until reconciliation.
Main validates the sender, frame, app URL, root, existing node and parent identities. It also
checks listing budgets, the document and recovery bindings, and the private profile boundary.
The three operations share the document broker and exclude concurrent Git index writes.

File creation uses exclusive open and produces zero bytes. Folder creation uses nonrecursive
mkdir. On Windows the rename helper calls the two-argument File.Move using the installed
Windows PowerShell with a fixed command, a system working directory and a restricted module
environment. Paths travel as bounded JSON on stdin. The move itself refuses an existing
destination, including one created after validation. The command does not accept a case-only
rename. [Microsoft File.Move documentation](https://learn.microsoft.com/en-us/dotnet/api/system.io.file.move?view=netframework-4.8.1)

The desktop process trusts the Windows installation directory supplied by its launcher.
Rename requires matching absolute SystemRoot and WINDIR values, then verifies the canonical
system directory and executable. A missing helper, mismatched roots or blocked execution
refuses the operation. Project and user PATH, module directories and PowerShell profiles do
not select the helper or its modules. A compromised same-user launcher is outside this boundary.

Main returns a refusal, confirmation or uncertain outcome. A lost reply or a possible mutation
followed by a failed check requires inspecting the folder before another explicit action.
Confirmed and uncertain writes expire Search, Quick Open and Git results. A confirmed file
creation opens through the normal editor only when the refreshed listing identifies the
file witnessed at creation. Refresh, open and tab-limit failures leave the new file on disk
and preserve existing drafts. Explorer never rolls back a native write to repair presentation.

## Native host (GPUI)

The native host ports the grant and session to `geppio-core` (`explorer/`) and supplies the
host calls (`native/crates/geppio/src/explorer_fs.rs`). Every host call
(`symlink_metadata`, `canonicalize`, `read_dir` and the identity query in `platform.rs`)
receives the same verbatim spelling, `\\?\` plus the drive path the core validated. Standard
library and identity queries therefore name the same object, and Win32 normalization never
rewrites a component: a trailing dot or space stays part of the name and `COM1 .txt` is
never a DOS device. Canonical results drop the prefix; UNC and device results are refused.

A project may not be, contain or lie inside a protected folder: the profile in use,
`%APPDATA%\geppio-native` and the Electron profile `%APPDATA%\geppio`. The reference allows
descendants of its own profile; the native host refuses them because the Explorer writes.
Each one is compared as given and as the canonical spelling of its deepest existing ancestor
plus the missing tail, case-insensitively, so a profile that does not exist yet behind a
junction is still covered. Without any protected folder the Explorer refuses every project.
Refusals show the generic "Não foi possível ler a pasta ou o item…" message, as the
reference does.

The time between the final target revalidation and the path-based listing is the same
residual TOCTOU as the reference; handle-relative listing remains deferred.

Writes follow `mutateExplorer`. The write target, its authorization and the new file's
registration are core store calls (`mutation_target`, `authorize`, `verify_parent`,
`register_file`), replayed against the reference in `fixtures/explorer.json`. File creation
uses exclusive `create_new`, folder creation a non-recursive `create_dir`. During every
write the receiving folder is held open as itself (no link followed, not a reparse point),
with the identity the grant froze for it and without sharing delete access, so it cannot be
renamed or replaced meanwhile. Creation still names the destination by path, because Win32
has no handle-relative create without the native API. A rename is a non-replacing handle
rename in `platform.rs`. The source must be a direct child of the held folder, by path and
by its handle's name, and match the grant's frozen identity (single link, not a directory
or reparse point). The new name is one bare component, renamed by
`SetFileInformationByHandle(FileRenameInfo)` with `ReplaceIfExists = FALSE`. Win32 refuses
a `RootDirectory` there (`ERROR_INVALID_PARAMETER`), so the destination is the held folder's
path plus the bare name, and afterwards the renamed handle must sit under the held folder's
current name, or the outcome is unconfirmed. The PowerShell helper is not ported (an intentional internal
difference); its "denied" message is kept verbatim. A confirmed new file takes the tree focus
and opens in the editor through the grant, as the reference's `mutate` does; when the editor is
busy or the read is refused, the notice adds "O arquivo não foi aberto." and why. A write whose
destination or parent is an open document's file, or touches a remembered project file, refuses
with the reference's "vínculo ativo" message. Renaming an open document's file is the rename
binding: the document follows its file to the new name ([Documents](documents.md)). A file
row's click or Enter opens the file in the native editor through the grant: the read is bound to
the node's frozen chain, so its handle must be the listed object before a byte is read. As in the
reference, a listed file that is not local (a cloud placeholder, for example) still opens.

The Explorer widget can be maximized over Main (as can the file editor, terminal and Git
changes widgets). The reference blurs the backdrop by 2px only while the frame moves; GPUI has
no backdrop blur, so the motion tints Main's other frames (rounded like them) with the floating
Sidebar's tint instead and a settled backdrop is clear, like the reference's. The bare
workspace is never tinted, since a blur leaves it unchanged: a tint over the whole Main
viewport showed its square corners behind the moving frame's rounded ones, whose box meets the
viewport's corners. The motion advances before Main's frames are laid out,
so a restore that lands hands the frame back to its region in the same render, with no blank
frame; a maximized surface still counts as Main's, so Main's empty-area message never shows
behind a moving frame. Entering Edit or changing the experience ends a maximize at once,
without a motion, as the reference does. The Explorer panel paints no fill of its own: GPUI
clips children to a square, so its fill showed square corners behind the frame's rounded ones.

## Limits and remaining risks

Path-based Node IO is not handle-relative Windows traversal. Hostile same-user native processes
can race validation; a submitted syscall cannot be recalled. Pre/post checks reduce replacement
errors without eliminating TOCTOU. `lstat` and canonical equality reject ordinary redirecting
links/junctions; this is not a native allowlist for every Windows reparse tag. Only ordinary local
files/private folders are supported. Cloud placeholders, custom reparse storage, network, device
and special storage are unsupported/unverified. Existing Windows save ACL/ADS/metadata and crash
limitations remain. This is not an untrusted-plugin isolation platform.

Explorer supports one root. Cross-directory moves, folder renames, copying, deletion,
filesystem drag/drop and watchers remain outside its write contract. Workspace, tabs, Git and
Terminal are separate first-party owners coordinated through their existing grants.
The shared Editor supplies alpha.42 Monaco highlighting independently; project-wide LSP remains deferred.

`tests/explorer.test.ts`, `tests/explorer-write.test.ts` and the isolated
`explorer` and `explorer-write` journeys use disposable directories and the actual registered
Electron bridge. Native dialog responses are controlled by tests, not mocked React actions. This
proves handler integration, not physical picker/mouse acceptance. Platform references:
[Node filesystem](https://nodejs.org/docs/latest-v24.x/api/fs.html),
[Electron IPC](https://www.electronjs.org/docs/latest/api/ipc-main),
[sender validation](https://www.electronjs.org/docs/latest/tutorial/security#17-validate-the-sender-of-all-ipc-messages).
