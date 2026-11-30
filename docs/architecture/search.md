# Project text search

GeppIO Code searches saved UTF-8 files beneath the selected Workspace. Enter or
**Buscar** starts a scan. The Core session keeps the query, options, progress and
results across panel switches. A replacement search invalidates the previous
job. Cancel retains the matches already found. An OS read already in flight can
finish before the scanner starts new work.

Code and the Workbench project menu can open the same Search View in an
internal window. The shell allows one Git window and one Search window. Each
presentation subscribes to its existing Core session. Closing, raising and
moving a window leave queries, jobs, editor history and saved layouts intact.
The Move control accepts arrows in CSS pixels and Shift for ten-pixel steps.
Enter confirms, Escape restores the position and Tab leaves movement mode.

Main owns traversal, opaque job and match IDs, and file witnesses. Only the
owning main frame at its expected URL may start, read, cancel or open a match.
Changing or losing the root revokes the results. Scanning runs independently
of document transactions. Opening a match uses the document transaction,
rechecks its identity and content, and respects the session's eight-tab limit.
If the final document response detects a changed root after opening a file, the
independent file grant survives and the editor drops the old search range.
An existing tab keeps its model, edits and undo history. The editor selects a
range only when both its saved snapshot and displayed text match the search.

Matching uses literal single-line text, with optional case sensitivity.
The default uses Unicode simple case folding and preserves accents and source
normalization. Columns count UTF-16 units starting at one. CR, LF and CRLF each
end a line. A UTF-8 BOM precedes the searchable text.

| Budget | Maximum |
| --- | --- |
| Query | 256 UTF-16 units |
| Traversal | 32 levels, 512 non-excluded children per directory, 4,096 visited entries |
| Source reads | 1 MiB per file, 32 MiB per scan |
| Results | 1,000 matches, 1 MiB serialized match data |
| Snippet | 240 UTF-16 units |
| Response | 100 matches, 128 KiB |
| Work | One scanner per window, 30 seconds |

Search refuses roots at or beneath `.git`. Traversal excludes `.git` in
any letter case and skips directories named
`node_modules`, `vendor`, `.venv`, `venv`, `dist`, `build`, `out` or
`coverage` case-insensitively. Other dotfiles remain eligible. Ignore files
do not change traversal. Links, multiply linked files, unsupported text and
unavailable entries produce skipped or incomplete coverage. The panel reports
partial, canceled and failed searches. Identity checks bracket asynchronous
reads. The [Explorer's filesystem race limitations](explorer.md) also apply.

The native and session tests exercise controlled reads, revocation, stale
content and budget limits. The `search` Electron journey covers an explicit
scan in Code, Save and Cancel during directory I/O, match selection and draft
retention. In the disposable fixture, background Git status enumerates the
same directory first. The test holds only the Search request's directory
handle, sends Enter after switching back to Code, and verifies the canceled
handle closes before iteration. Run it with `pnpm.cmd test:isolated search`, also with
`--scale125` or `--dev`.

## Filtered replacement

A path filter is a literal, case-sensitive relative file name, or a directory prefix ending in
`/`. Empty filters include all eligible paths. A path has at most 512 UTF-16 units and 32 segments.
Empty internal segments, traversal components, backslashes, controls and Windows-reserved punctuation
are rejected. The separate extension field accepts up to 12 comma-separated ASCII suffixes, without
dots, matched case-insensitively. Filtering precedes source reads and keeps the traversal exclusions.

After a scan, the user selects occurrences and enters a literal single-line replacement (empty text
deletes a match). The preview binds the job and its root, the selected spans, saved file witnesses,
the replacement and the IDs/revisions of eligible open tabs. Limits are 100 files, 1,000 matches,
1,024 replacement UTF-16 units and 1 MiB per output including its BOM. Partial scans remain labeled.
Main checks ancestors, file identity and bytes again when applying each reviewed file. It uses the
document writer's flushed sibling replacement and its documented same-user race limitations.
Each file holds the editor transaction through adoption. Other open drafts can still change between
writes. If a cursor or tab metadata update is already in flight, the confirmed file waits in its
transaction and revalidates the preview, caller, root and disk evidence before writing. A changed
clean tab resets its Monaco undo history. Pending drafts, uncertain bindings and
the app profile are ineligible. Confirmed changes to earlier files survive interruption. An uncertain
receipt requires disk inspection and a fresh review before another batch. No batch writes run on scan,
filter changes or preview alone.

## Quick Open

In Code, **Abrir arquivo do projeto...** opens a filename dialog. Ctrl+P opens
it from the Code shell. Terminal, Monaco, editable controls and modal surfaces
keep their own keyboard input. Typing the first valid term starts one inventory
after a short debounce. Further terms filter the same inventory. The ordering
is basename prefix, basename substring, then relative-path substring, with
lexical ties resolved by folded and original spelling. Matching preserves
accents and treats punctuation literally.

Each window can run one filename inventory alongside one content search. Each
uses the traversal limits and exclusions above. The inventory records names
and identity metadata, with a 1 MiB serialized budget including the private
witnesses. Each reply contains up to 200 relative names and opaque IDs. The
dialog labels incomplete coverage. Closing the dialog revokes the inventory,
and replacing the root revokes both jobs. Nothing is indexed on disk.

Selecting a result revalidates its identity and opens it through the regular
document transaction. An existing document keeps its model and undo history.
Enumeration and filtering never read source bytes. The disposable
`quick-open` journey covers focus, keyboard activation, an edited tab,
Terminal, a plugin Worker and existing Git/Search windows at DPR 1 and 1.25.

## Native host — alpha.117

The Rust/GPUI host (#75, D2c-1) ports project search, Quick Open and the shared floating windows
with the same boundary. `geppio-core::search` holds the pure parts: the budgets above, the excluded
folders, query and filter validation, the literal matcher (`regex::escape`, with `(?i)` for Unicode
simple case folding), CR/LF/CRLF line ends, UTF-16 columns, 240-unit snippets that never split a
surrogate pair, the result pages (100 matches, 128 KiB), the serialized match and inventory budgets
(the opaque IDs are charged as 36-character UUIDs), the Quick Open ranking in UTF-16 order, and the
reference's labels, reasons and notices.

- **Traversal.** `geppio-core::search::scan` walks an injected file system in the reference's order:
  the depth limit when a folder is entered, the folder's chain before its listing, after it and
  after its children, `.git` in any case never counted, excluded names only for directories, 512
  children per folder and 4,096 visited entries per scan. Unsafe names, links, junctions, other
  reparse points and multiply linked files are skipped and counted, never followed; so are entries
  whose inspection, chain or read fails. A skipped entry makes the result partial.
- **Reads.** `native/crates/geppio/src/search_fs.rs` implements the file system with the Explorer's
  `inspectExplorerPath` chains (no link or junction ancestor, single-link files, canonical
  spelling) and directory entries read without following them. A read checks the chain, the 1 MiB
  cap and the 32 MiB scan budget, refuses a file with a reparse point or offline content (no
  filter driver recalls it), opens the object at the path itself (never following a reparse point,
  identification-only security quality of service) as a handle whose stamp equals the path's and
  whose identity is the one the chain froze, reads exactly the inspected size in 64 KiB steps
  charged to the scan,
  decodes strict UTF-8 after a BOM, then compares the handle's stamp and the size, and takes the
  path's stamp before and after the final chain check. The witness keeps the stamp, the size and the SHA-256 of the bytes.
- **Jobs.** Each window has one search scanner and one Quick Open scanner (`scan::Slot`): a job runs
  off the UI thread with a copy of the Explorer's grant, and the next one starts only after the
  previous task returned, even when it was revoked. The window reads pages from memory (every 80 ms
  while a search runs, 100 ms for the inventory). A new search revokes the previous job and lets go
  of its matches; Cancel keeps the matches found; a changed or lost root, or an Explorer write,
  revokes the results and closes Quick Open; the window close revokes both jobs as it begins. A
  start that meets an Explorer operation or a returning scan waits for it.
- **Opening.** Both opens refuse a grant whose root is not the session's and the job's, then read
  through the document read bound to the frozen chain ([Documents](documents.md)): the handle must
  be the scanned or inventoried object before a byte is read. A match's read is also local only
  and opens the object as itself, like the scan; Quick Open, an explicit open of a listed file,
  opens a cloud placeholder as the reference does. A match also compares the read with
  its witness, then goes through the document transaction: the eight-tab limit applies, and an open
  tab at the path is reused only when its saved evidence is the scanned file (otherwise the result
  is stale), keeping its model, draft and undo history. The range is selected only when the tab is
  clean and shows that text; otherwise the reference's notice says the tab was kept. An open
  belongs to its job, so a Cancel meanwhile still selects the match. Quick Open reuses an open tab
  only for the same object through the same chain. A root at or beneath `.git` is refused by both
  jobs and both opens. The editor takes the focus after a successful open.
- **Quick Open.** The rail's **Abrir arquivo do projeto...** and Ctrl+P in the Code shell open it,
  with the reference's blockers: a repeated key, Shift, Alt or Meta, an open menu, popover or
  dialog, and focus in the terminal, the editor, a text field, a checkbox or a floating window.
- **Floating windows.** `floating.rs` is one manager for the shared views: one window per kind (Git,
  Search and, since alpha.118, the [project reports](workspace-tools.md)), a raise-on-focus stack,
  start offsets −70·k, +54·k from the first placement, the title drag, **Mover janela**, Escape and
  the focus return to the opener. The Workbench project menu opens all three.
- **Trace.** The test trace carries (as `projectSearch`, beside the catalog's `search` filter) the search status, counts, result count, feedback and whether
  the window is open; Quick Open's visibility, status line, names and focus; and the window stack.
  Names only, never paths.

Known differences: page reads do not revalidate the root on disk (scans and opens do); as in the
reference, a folder is listed by path between two chain checks (a link swapped in and out between
them can only change the counts, never the names or content read) and the canonical-spelling check
reads the path, not the handle; the scan skips (and counts) cloud placeholders and offline files
instead of recalling them, where the reference reads them; and a few wrap positions differ
where GPUI and Chromium break lines differently.

## Native host — alpha.118

The filtered replacement (#75, D2c-2) keeps the reference's review and write model.
`geppio-core::search::replace` holds the pure parts: the limits (100 files, 1,000 matches, 1,024
replacement UTF-16 units, 1 MiB per output including its BOM, 128 KiB of preview metadata), the
replacement rule, `replacePositions` (UTF-16 columns, CR, LF and CRLF as line ends, linear in the
text, a span that splits a character, crosses its line's end or comes before or overlaps the
previous one refused), the grouping of the selected matches by
the file object each was scanned in (sorted in UTF-16 order), the preview and its serialized
budget, the receipts, `previewUnavailable` and the review state (a review edit drops the preview
and its plan; nothing changes while a batch writes), with the reference's texts.

- **Preview.** "Gerar prévia" groups the selection on the UI thread and binds each file's open
  tab there: a tab on the file must be clean (no pending draft) and its saved evidence must be the
  scanned witness, and the preview binds its id and revision. While any document is uncertain (an
  unconfirmed save, rename or replacement, whose file may now hold other bytes or lie at another
  path; the mark is sticky until a confirmed reload or the tab's close, see
  [Documents](documents.md)) every file is excluded, as the reference refuses unresolved
  bindings. Off the UI thread, `replace_fs::review` leaves out a file in the app profile, a file
  outside the root and an EFS-encrypted file (the new file would not be encrypted), revalidates
  the root through the grant, compares the file's
  chain with the scanned one, reads it through `document_fs::read_frozen` (local only, opened as
  itself, the handle the chain's leaf before a byte is read), compares stamp, size and SHA-256
  with the witness and checks the new content against 1 MiB. Nothing is written on scan, filter
  changes or preview.
- **Apply.** One file at a time in preview order, until the first refusal; "Interromper após este
  arquivo" stops after the current file and earlier confirmations survive. Each file first passes
  the editor's checks (no document operation, the bound tab still clean at its revision) and the
  bridge's (no Explorer or index write), then holds the document transaction (`documents.busy`:
  every editor read-only, the Explorer disabled) until its tab adopted the result. While an
  Explorer operation holds the grant (the remembered project's write travels with it) the file
  waits, up to 10 seconds; Edit or the window close during the test hold or a wait stops the
  file before its write ("Interromper após este arquivo" lets a file in flight finish, as in the
  reference), and otherwise the preview, the search job,
  the root and the tab binding are checked again. Off the UI thread, `replace_fs::apply` repeats the root, chain, bound read and
  witness checks, computes the new text from the saved text (line ends outside the spans keep their
  bytes) and encodes it with the file's mark, then writes through `document_fs::save_frozen`: the
  document writer's pinned folder, exclusive sibling temporary, flush and read-back, with every
  comparison of the target bound to the frozen chain and the batch's authority (cleared when the
  search, the root or the window goes) checked with each comparison and after the rename. A
  refusal before the rename deletes the temporary through its handle and leaves the file as it
  was (a temporary that cannot be deleted makes the outcome uncertain); any doubt after it is
  uncertain. A bound clean tab adopts the new text, a new revision and
  evidence; when its text changed its model is replaced and its undo history resets.
- **Receipts.** "Não executado", "Confirmado", "Recusado. …" and "Incerto. …". An uncertain file
  marks its bound tab uncertain with the reference's error, which keeps every file out of later
  previews and refuses saving that tab until it is reloaded or closed; after a
  batch the plan is released, the receipts stay, "Confirmar substituição" stays hidden and another
  batch needs a fresh preview, which reads the disk again. A write revokes Quick Open, refreshes
  the Git status and, after the batch, the Explorer tree.
- **Trace.** `projectSearch.replace` carries the disclosure state per presentation, the selection
  count, the replacement, the unavailable reason, `previewFiles`, `openTabs`, `excluded`,
  `outcomes` and the row texts (relative names only). Test profiles may set
  `GEPPIO_NATIVE_TEST_REPLACE_HOLD` (milliseconds, at most 5,000) so each file holds its
  transaction before its checks; normal use reads no such hook.

The Windows tests rewrite CRLF, BOM and mixed-break files, refuse a file swapped for a junction,
given a second hard link or changed (also by an identical copy) between preview and apply, a
read-only file (no temporary is created), an oversized output, a lost root and a caller that went
during the write, and report an injected failure after the rename as uncertain; a core test runs
1,000 spans on one 1 MiB line. Like the document save, a replaced file is a new object: its custom ACL, alternate
streams (including a Mark-of-the-Web) and special attributes are not preserved, and the rename's
destination is the pinned folder's path, which Windows keeps from being renamed while it is held
(a test asserts this). Known differences: the field and the checkboxes look disabled while a batch
writes (GPUI text fields have no disabled state, so a cover takes their input); encrypted files and,
during an uncertain outcome, every file are excluded where the reference would review them; and
the status line still wraps where GPUI breaks lines differently.
