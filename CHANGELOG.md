# Changelog

Integrated source changes, not a publication ledger. Version comes from package.json.

## [0.1.0-alpha.129] — 2026-12-04

- **Native host: compact title bar and app switcher (#79).** This is an owner-approved redesign and an intentional difference from the Electron reference, which is unchanged. No new crate.
  - **Shell:**
    - The title bar is 34px and the 50px context row is gone, so the content gains 62px of height.
    - The Sidebar heading is 40px, inside the Sidebar column only.
  - **Title bar:**
    - **Left:** the product glyph and the project chip. The chip shows the folder name, or the layout name when no folder is open; it is at most 340px and ellipsizes. Its menu joins the project folder actions, "Lembrar projeto e abas salvas", restoration, "Esquecer recuperação local" and the former "⋯" options.
    - **Centre:** the app switcher. The Bancada is always first, followed by up to two pinned apps and a temporary italic segment for an unpinned active app. A chevron opens the "Aplicativos" list with "Sempre", "Fixar" and "Fixado".
    - **Right:** Plugins, the edit pencil (Bancada only), the bell and the window controls.
    - **Removed from the chrome:** "Bancada de Trabalho" and "GeppIO Code", "Projeto/arquivo avulso", "Mostrar Terminal", "Ver arquivos" and "⋯".
  - **Switcher motion:**
    - The pill slides in 420ms on `cubic-bezier(0.34, 1.22, 0.52, 1)`. It is interruptible, and the accent label colour travels with it.
    - The content switches 300ms after the click, as in the approved prototype.
    - Measured on the release build: the slide runs at a median of about 10–12ms per frame. The few slower frames (17–26ms) fall at 230–310ms, when the pill is already within 1px of its target, with or without the delay.
    - With reduced motion, the switch is instant with no delay.
  - **Rail and status bar:**
    - The rail footer has the profile avatar and the Settings gear, shared by the Bancada and GeppIO Code. The profile menu is account-only ("Sua conta no GeppIO") and the rail theme toggle is gone.
    - With a folder open, the status bar shows Git (branch and state) at the left.
  - **GeppUI:** `geppui::segmented` is a generic segmented control with a sliding indicator, a clipped accent copy of the labels and toggle-button accessibility. It is shown in `examples/geppui-consumer`.
  - **Data:** `preferences.json` gains the optional `pinnedApps` (at most two ids from the official registry, default `["geppio-code"]`). Unknown and repeated ids are dropped on read.
  - **Test hooks:** `GEPPIO_NATIVE_TEST_SCRIPT=app-switch` and the pill's per-frame `[x, width]` in the frame trace.

## [0.1.0-alpha.128] — 2026-12-04

- **Corrective delivery for the CI of 127.**
  - **Supply chain:** GHSA-hrxw-jjj6-2g2j (DOMPurify <3.5.0, another `SAFE_FOR_TEMPLATES` bypass, where nested tags reassemble a template expression on reparse) was published after 126. The `pnpm-workspace.yaml` override moves Monaco's declared dependency from 3.4.18 to 3.5.1, the current release of the same package, with the same license text. `pnpm audit` is clean. Monaco's ESM bundle keeps its vendored 3.4.17, which is not affected because Monaco never enables `SAFE_FOR_TEMPLATES`. No native change.

## [0.1.0-alpha.127] — 2026-12-04

- **Native host: differences from the final side-by-side sweep against the reference (#75).** No new crate.
  - **Widget card titles** wrap as the reference's do ("Explorador de / arquivos"), so the body starts where the reference's does. Only bar headings keep the one-line ellipsis.
  - **Explorer:**
    - In a folder without Git, "Atualizar" follows the notice's last line when it fits, 6px after it, as the reference's inline button does. The notice no longer adds a hidden fifth line.
    - While a file operation is pending, the whole Explorer is disabled: header icons, Renomear, tree rows and Atualizar.
    - "Criar arquivo" and "Renomear arquivo" have the reference's height and field-to-buttons gap, with regular-weight body text and field.
  - **Notification center:** with many entries the panel grows up to the window's top margin, as the reference's popover does, and scrolls inside with the 11px custom bar. Nothing is clipped. "Você está em dia" is bold.
  - **Search fields:** `geppui::TextField::search` adds Chromium's clear button for `type="search"`. It shows at the right end while there is text and the field is focused or hovered, and it clears the text, keeps focus and records undo. It is used by the widget catalog, the bar widget and library searches, the composition search and the plugin search.
  - **Overlay presentation:** the frame no longer has a shadow. The reference's shadow is clipped by the paint containment of its layer (`content-visibility: auto`), and the measured luminance next to the frame equals the plain background.
  - **Bar reorder:** the dragged rail icon follows the pointer from where it was pressed. Its new slot follows the reference's rule: before the first other bar whose midpoint is below the pointer. The bars it passes show no hover (`geppui::IconButton::hoverable`).
  - **Catalog:** the grid keeps the reference's stable 11px scrollbar gutter, so tiles have its column pitch and label wraps.
  - **Slot picker:** choosing a slot no longer moves focus to a hidden catalog search. Empty-slot outlines use Chromium's 3px dash and 2px gap (`geppui::css_dashed_border`). The catalog toggle shows its focus ring only for keyboard focus.
  - **Composition tile:** the "⋮" button hides with the tile's controls while its menu is open, as the reference's does.
  - **Plugins:** "Limpar filtros" lost an extra 4px vertical padding.
  - **Terminal:** `ESC [ 2 J` erases the screen in place, as xterm.js does by default, instead of scrolling it into the history. The blank line that ConPTY's startup clear pushed into the history is gone, and with it the scrollbar shown when there was nothing to scroll.
  - **Already matching:** the editor's current-line frame when unfocused (S65), the focus after sorting plugins (S134, a capture-method difference), the Settings plugin scroll (S139) and the search panel scroll after a replacement preview (S89/S90): the reference's captures scroll with `scrollIntoView`, which the product does not do.

## [0.1.0-alpha.126] — 2026-12-03

- **Corrective delivery for the CI of 125.**
  - **Native tests:** two `plugins_fs` tests built their scratch folder from the raw `TEMP`, which on the CI runner is an 8.3 short name (`RUNNER~1`) that the folder checks rightly refuse. They now use the long, plain form, as the other filesystem tests do. Reproduced locally with a short-name `TEMP`.
  - **Supply chain:** GHSA-qm7q-q8h9-jg8q (DOMPurify <3.4.18, a `SAFE_FOR_TEMPLATES` bypass) was published during the 125 run. A `pnpm-workspace.yaml` override moves Monaco's declared dependency to 3.4.18, and `pnpm audit` is clean. Monaco's ESM bundle keeps its vendored 3.4.17, which is not affected because Monaco never enables `SAFE_FOR_TEMPLATES`.

## [0.1.0-alpha.125] — 2026-12-03

- **Native host: plugin management with the reference's appearance, no plugin code (owner decision of 2026-12-03, #75).** No new crate. The host reads manifests and keeps an inventory. It never reads, imports, evaluates or runs plugin code, and it has no WebView, API 3 surface or signature check.
  - **Inventory (`geppio_core::plugins`):** the `shared/plugins.ts` manifest rules with the reference texts (16 KiB bound). `plugins.v1.json` in the native profile keeps developer mode and each plugin's source, enabled state, order and accepted `plugin.json`. It is written through an exclusive temp file, renamed and read back. External folders keep the Explorer's identity chain and are verified again at boot and at each activation. `plugin.json` is read through the authorized handle, with exactly its checked size, and the read is refused if the folder or file is a link, a junction, a hard link or a cloud/offline placeholder, or if either changes during the read. No Electron data is imported.
  - **Plugins popover, "Detalhes do plugin" and the Settings section:** search, sort, developer mode, filters with counts, the cards, error cards, the empty state, the footer with the 32-plugin limit, and the reference's actions.
  - **Without a runtime:** Ativando → Ativo shows "Execução de plugins indisponível nesta versão."; Desativando → Desativado. "Carregar pasta local" opens the folder dialog, validates `plugin.json` and adds the plugin disabled, as the reference does. "Instalar arquivo assinado" opens the `.gpp` dialog and refuses: "Pacotes assinados chegam com a nova linguagem de plugins. Nada foi instalado." Developer mode off pauses the folders with the reference text. Plugin events reach the notification center.
  - **Widgets and templates:** active plugins' widgets are in the catalog (plugin filter, paused notice) and can be placed and moved. Their body is a placeholder in the reference frame: "Conteúdo do plugin indisponível nesta versão." Templates of available plugins are listed under "Modelos de plugins".
  - **GeppUI:** `DialogButtonKind::SecondaryDestructive`; `DialogButton::shrink` wraps a long label in a full action row; a dialog taller than the window scrolls with the 11px custom bar while it overflows (`ScrollArea::max_height`); a disabled switch keeps its look, as `.workspace-switch` does.

## [0.1.0-alpha.124] — 2026-12-03

- **Native host: no square edge around a moving maximized widget (owner note on 112.9, #75).** While the frame moved, the backdrop tint covered Main's whole viewport, so its square corners showed just outside the frame's rounded ones. The tint is now drawn only over Main's other widget frames, rounded like them, which is where the reference's 2px blur is visible; the plain workspace is never tinted. A desktop flow samples both motions every ~20 ms and checks the four corners (57 checks over the Explorer, file editor and terminal widgets).

## [0.1.0-alpha.123] — 2026-12-03

- **Supply chain (CI of 122).**
  - **`pin-project-lite` 0.2.18 → 0.2.19,** a transitive dependency through GPUI, in both lockfiles. The maintainer yanked 0.2.15–0.2.18 and published 0.2.19 on 2026-12-02, and cargo-deny refuses yanked crates.
  - **`cross-spawn` overridden to 7.1.2** in `pnpm-workspace.yaml`. Versions below 7.1.0 have GHSA-ghv9-86vm-4v8m, command injection on Windows when spawning batch files. It reaches only the development toolchain, through eslint.
  - No application code changed, and no new dependency.

## [0.1.0-alpha.122] — 2026-12-03

- **Native host: the maximize fix rejected in owner acceptance 112.9 (#75).** No new crate.
  - **Corners:** a settled maximize backdrop is now clear, as the reference's is: the tint shows only while the frame moves.
  - **Explorer panel:** it no longer paints its own square fill, which showed outside the frame's rounded corners at every size and in the GeppIO Code sidebar.
  - **Restore:** the motion advances before Main's frames are built. The restored widget now lands in the same render instead of vanishing until the next repaint.
  - **Empty-area message:** Main no longer shows "Nenhum widget nesta área" behind a restoring widget that is alone there.
  - **Edit mode or GeppIO Code while maximized:** the widget still snaps back at once. The reference does the same (`WidgetFrame` cancels the animation when the maximize state clears), measured frame by frame.
  - **Tests:** two headless tests for the motion step, and a desktop flow (48 checks) over the Explorer, the file editor and the terminal. The restore is sampled every 100 ms.

## [0.1.0-alpha.121] — 2026-11-30

- **GeppUI Board component (Board-2b, #76 step 4).** No visible or behavioural change in GeppIO; no new crate.
  - **`geppui::board_view`:** the drawing and gestures of the widget engine, generic over the consumer's areas.
    - `geometry`: ports inset by each area's `Inset`, window↔content coordinates, drop-zone and release hit-testing, and the 7 px edge and 14 px corner resize zones.
    - `Drag`: the held widget, with the 5 px lift, the pickup picture and the pointer frame.
    - `ZoneHover`, `Flight`/`Landing`, `Flip` and `Entering`, timed by `BoardMotion` (default `geppui::motion`).
    - `render`: the frame, the edit chrome (move heading, eight resize zones, grip), the picture, the drag label, the origin placeholder, drop zones, guides, the stack insertion line and the edit outline.
    - `EdgeScroll` and the keyboard steps (1 px, Shift 10 px).
    - `BoardModel`, the seam, and `BoardView`, which runs the lifecycle and emits `Started`, `Preview`, `Committed`, `Transferred`, `Cancelled`, `Refused` and `Clicked`.
    - Labels, icons and accessible names come from the consumer.
  - **GeppIO uses it:**
    - `drag_layer.rs` is gone, and the lift, FLIP, flights, hit tests, chrome and edge-scroll logic left `edit.rs` and `edit_view.rs`;
    - `EditSession` is adapted through `BoardModel`;
    - the region ports now read the area insets, with the same pixels.
    - Keyboard move stays off in GeppIO, as in the reference's release build.
  - **Second consumer:** `examples/geppui-consumer` defines a free area and a vertical stack through the public API only.
    - Its own acceptance rule refuses a widget type with a visible reason.
    - It supports drag, resize, transfer between the areas, keyboard move, and undo and redo per gesture through `geppui_board::Transaction`.
  - **Proof:**
    - 19 new component tests, with the differential tests unchanged;
    - captures identical to 120 (246 of 252; the rest differ only in caret blink);
    - identical motion-trace tracks and landings;
    - the 117–119 Code flows all pass.
- **Docs:** an ambiguous rustdoc link in the GeppUI editor (`column` is both a module and a macro) now points at the module.

## [0.1.0-alpha.120] — 2026-11-30

- **GeppUI Board: the area API (Board-2a, #76 step 3).** No visible or behavioural change; no new crate.
  - **`geppui-board`** (still dependency-free, `forbid(unsafe_code)`, no GeppIO knowledge):
    - `Board`, a consumer's set of areas;
    - `Area`, a consumer id and an `Arrangement` (`Free`, `VerticalStack`, `HorizontalStack`). Its parameters are gap, inset, scroll axis, a widget budget (default 16) and feature toggles: alignment guides, reflow, snapping and horizontal expansion. Its acceptance rule gives the refusal reason;
    - `Widget`, with minimum and maximum size, the edges that may resize, and consumer data;
    - `transfer()` between areas, returning a `Refusal` (`Rejected(reason)`, `Full`, `TooSmall`, `Invalid`, `Blocked`, `UnknownArea`);
    - `project()`, the viewport projection;
    - `Pickup`/`solve_frame()`: each frame is solved from the gesture's starting scene, so a reversal restores it exactly;
    - `History<D>`/`Transaction<D>`: generic whole-intention undo and redo, and committed, draft and checkpoint states;
    - the defaults `DEFAULT_GAP`, `DEFAULT_WIDGET_BUDGET` and `DEFAULT_HISTORY_LIMIT`.
  - **GeppIO configures its regions on it** (`geppio_core::layout::regions`):
    - Main is `Free` (inset 11,9, both scroll axes, expansion available);
    - Sidebar is a `VerticalStack` (inset 15,9, vertical scroll);
    - Bottom is a `HorizontalStack` (inset 12,10);
    - all three have gap 10, budget 16, and acceptance from each widget's declared regions.
    - The projection, transfer, stack fitting, history mechanics and frame solving moved into the board.
    - Bars, compositions, presentations, slots, the catalog and `geppio:workbench:v1` stay in GeppIO, and `EditSession` keeps its persisted committed state.
  - **Proof:**
    - the differential tests are unchanged and identical;
    - eight new board tests;
    - native captures and motion traces identical to the previous build, except caret-blink transients.

## [0.1.0-alpha.119] — 2026-11-30

- **Native host: GeppIO Code finishing (D3, #75).** No new crate.
  - **Editor extras (GeppUI editor, Monaco defaults):**
    - bracket matching (`matchBrackets: 'always'`) with bracket pair colours;
    - folding from indentation (Monaco's provider) plus bracket and Markdown heading ranges: chevrons on gutter hover, the folded `⋯`, the Monaco keys, and unfolding when a caret or find result lands inside;
    - word and selection occurrence highlights;
    - the overview ruler inside the 14 px scrollbar;
    - box selection (Shift+Alt drag, Ctrl+Shift+Alt+arrows);
    - find and replace history for the session, and the "AB" preserve-case toggle (Alt+P); Ctrl+H seeds only from a one-line selection, as Monaco does;
    - indentation guides;
    - the inactive group is read-only with Monaco's "Cannot edit in read-only editor", as are the locked and limited states;
    - the group divider moved 1 px to match.
  - **Remembered documents in the project memory:**
    - up to eight project files by name, with the SHA-256 of their confirmed bytes (Windows CNG in `platform.rs`);
    - also remembered: the active file, dirty marks, language, primary selection, scroll and the two-group arrangement;
    - written coalesced after changes and on close; the close reports an unconfirmed save as "Sessão local".
  - **"Restaurar projeto anterior":**
    - consent with the unsaved count;
    - each file is resolved under the freshly authorized root with the Explorer's checks and read through the grant's identity-checked open;
    - a changed file asks "Abrir versão atual / Ignorar arquivo / Cancelar restauração" (Cancel by default), and Cancel revokes the new grant;
    - selection and language return only for unchanged clean files; missing files stay remembered within the budget;
    - the reference's messages; remembered files are bound against Explorer writes.
  - **Terminal:**
    - xterm 6's overlay scrollbar (hover, scroll, drag, fade);
    - mouse reporting for programs that enable it (X10, normal, button and any-event, SGR; Shift keeps selecting);
    - the reference's column count (unhinted Consolas advance at 13 px);
    - accelerators as measured in Electron: Ctrl+Shift+=, Ctrl+- and Ctrl+0 zoom even from the terminal, while F11 and Ctrl+M go to the shell;
    - a sideways-scrolling toolbar when narrow.
  - **Git comparison:** synchronized horizontal scrolling, and the inline view below 900 px with the dialog at `min(1100px, 92vw)`.
  - **Visual differences closed:**
    - the Explorer's Git line no longer wraps "Atualizar" at 125 % (the Sidebar gutter in whole device pixels);
    - a file created in the Explorer opens in the editor;
    - disabled buttons show no tooltip, as in the reference.
  - **Security reviews:** the implementing agents' reviews, then an independent one of the remembered documents. No High.
    - **M1, fixed:** a case-only rename no longer fails the whole restoration.
    - **M2, fixed:** the close deadline still shows the "Sessão local" warning.
    - **Lows, fixed:**
      - a coalesced remember cannot overwrite the close's record;
      - only still-missing files stay bound;
      - files over the registry limits count as missing;
      - xterm's mouse modes are tracked in one place;
      - the digest is kept out of evidence equality.
  - **Tests:**
    - brackets, folding, occurrences, column selection, preserve case, find history and read-only;
    - the workspace fixtures replayed against the reference;
    - restore with unchanged, changed (each answer), missing, dirty, case-renamed and junction-swapped files;
    - the CNG digest against the FIPS vectors;
    - mouse modes, scrollbar geometry, zoom keys and the inline diff.
- **Tooling:** `external-libraries-smoke` waits for the second Monaco view to render before reading it (a CI race).

## [0.1.0-alpha.118] — 2026-11-30

- **Native host: filtered replacement and project reports (D2c-2, #75).** No new crate.
  - **"Substituir ocorrências":**
    - "Substituir por" (1,024 UTF-16 units), "Selecionar todas as ocorrências" and one "Incluir na substituição" per result;
    - "Gerar prévia", then the "Prévia da substituição" rows with the reference's exclusion reasons;
    - "Confirmar substituição" and "Cancelar prévia", which becomes "Interromper após este arquivo" while applying;
    - the receipts: Não executado, Confirmado, Incerto, Recusado.
  - **The preview:**
    - binds the job, the root, the selected spans, the saved file witnesses (stamp, size, SHA-256), the replacement and the eligible clean tabs (id and revision);
    - limits: 100 files, 1,000 matches and 1 MiB per output including its BOM;
    - excluded: pending drafts, uncertain documents, the app profile and encrypted files;
    - nothing is written on scan, filter change or preview.
  - **Apply:**
    - one file at a time, stopping at the first refusal;
    - each file holds the document transaction until its tab adopts the result;
    - before writing, the root, the chain, a read bound to the frozen chain and the witness are checked again;
    - the text is rebuilt from the saved bytes, keeping the BOM and line ends, and written through the existing safe writer (pinned folder, exclusive sibling temp, flush, rename of the temp's own handle, read-back) with every comparison bound to the frozen chain;
    - a refusal before the rename deletes the temp; any doubt after it is "Incerto";
    - a changed clean tab receives the new text and its undo history resets; confirmed files survive an interruption.
  - **"Relatórios do projeto":**
    - `.geppio/tools.json` under the authorized root: 64 KiB, strict UTF-8 and the strict parser, where duplicate and unknown keys invalidate the read (`json::parse_unique`);
    - the reference's limits: 8 reports × 8 blocks, safe unique ids, text, list and table limits, and 1,000 items in all;
    - read once per selected or restored root, then on "Atualizar"; a missing file clears the list, and a read error keeps the last snapshot as "Desatualizado. …";
    - the 480×400 window, the third floating kind, with "Relatório", "Atualizar", "Última leitura: dd/mm/aaaa, hh:mm:ss" and the article (paragraph, list, horizontally scrolling "Tabela do relatório");
    - opened from the Code rail and the Workbench project menu.
  - **Tests:**
    - span math with UTF-16, CR/LF/CRLF and BOM, every limit and exclusion, stale previews, interruption;
    - every parser rule and limit, and the date format;
    - Windows tests: CRLF/BOM rewrites with no temp left, a file swapped for a junction, changed or replaced between preview and apply refused (nothing written outside), an injected failure after the rename reported as uncertain, and the reports file read, missing, invalid, through a junction or hard link, and with a replaced root.
  - **Security reviews:** the implementing agent's review, then an independent one. No High.
    - **M1, fixed:** an uncertain outcome was only the tab's displayed error, so a later error or save cleared it. It is now a sticky flag that only a confirmed reload or closing the tab clears. While it is set, Save refuses with the reference's text and no file enters a preview.
    - **Explicit opens:** the Explorer's and Quick Open's opens now open the file as itself and refuse a symbolic link or junction at the leaf before anything behind it is opened. Cloud files are still reopened through their filter.
    - **Lows, fixed:**
      - linear span arithmetic;
      - a temporary that could not be removed is reported as unconfirmed;
      - Edit or the window close is checked again after a wait;
      - escaped lone surrogates in `tools.json` decode to U+FFFD, as the reference's parser accepts them;
      - an explicit containment check before each write;
      - tests for a hard link added after the preview and for a read-only target.
    - **Recorded for later:** the target held without write sharing across the rename, and the rename made relative to the pinned folder handle (new FFI).
  - **Interrupting:** as in the reference, "Interromper após este arquivo" lets the file in flight finish.
  - **Visual:** the contents of "Substituir ocorrências", its buttons included, use the muted text colour, as in the reference.

## [0.1.0-alpha.117] — 2026-11-30

- **Native host: project search, Quick Open and the shared floating windows (D2c-1, #75).** No new crate: `regex` (already adopted for GeppUI's find) also serves `geppio-core`'s escaped literal matcher, as approved with the 117–121 plan.
  - **`geppio-core::search` (pure, no I/O):**
    - the reference's budgets, excluded folders, query and filter validation and texts;
    - literal matching with `(?i)` simple case folding, CR/LF/CRLF line ends, UTF-16 columns and 240-unit snippets that never split a surrogate pair;
    - the traversal over an injected file system, in the reference's order, with the depth, child and visited limits; links, junctions, reparse points and multiply linked files are skipped and counted;
    - result pages (100 matches, 128 KiB), the serialized match and inventory budgets, and the Quick Open ranking in UTF-16 order.
  - **Reads (`search_fs.rs`):**
    - every path goes through the Explorer's identity chain, and directory entries are classified without following them;
    - a read refuses reparse points and offline content, opens the object itself and requires the handle to match the frozen identity;
    - it reads exactly the inspected size within the 1 MiB file and 32 MiB scan budgets, decodes strict UTF-8 after a BOM and rechecks stamps, size and chain afterwards;
    - nothing is ever written.
  - **"Busca no projeto":**
    - the Code activity panel and its floating window share one session: query, "Diferenciar maiúsculas e minúsculas", "Filtrar arquivos", "Buscar"/"Cancelar busca", "Pastas excluídas", the status and the results;
    - a result opens through the document transaction and selects the match only when the tab still equals the scanned file; otherwise the reference's notice keeps the tab;
    - a changed root or an Explorer write revokes the results;
    - "Substituir ocorrências" stays unavailable until 118.
  - **Quick Open** ("Abrir arquivo do projeto…", Ctrl+P in the Code shell):
    - the reference's blockers, ranking, arrow keys, Enter and Escape;
    - an open checks the inventoried identity before and after the read.
  - **Floating windows (`floating.rs`):**
    - one manager for the shared views: Git and Search now, reports in 118;
    - one window per kind, a raise-on-focus stack and start offsets of −70·k, +54·k;
    - the title drag, "Mover janela", Escape and the focus return to the opener;
    - the Workbench project menu opens the search window.
  - **Tests:** validation, case folding, line ends, BOM, UTF-16 columns, snippets, every budget and reason, pages, cancel and revocation, ranking, plus Windows tests on temporary folders (junction and hard link skipped, stale match, root replacement, `.git` root refused, inventory open by identity).
  - **Independent security review:** no High.
    - **M1, fixed:** an open read the file before checking the handle. Document reads now authorize a handle first, as the reference's `authorize` does. Its stamp must equal the path's and its identity must be the chain's leaf before a byte is read. The path's stamp is taken before and after the final chain check.
    - **Grant-bound reads:** the Explorer's open, a search result and Quick Open read through the grant's frozen chain, so another object at the path is stale. A search result is also opened as itself and must be local, like the scan. An explicit open of a listed file still opens a cloud placeholder, as in the reference.
    - **Lows, fixed:** identification-only security quality of service on reads; jobs revoked when a close starts; one scanner per window; an open tab reused only when it is the scanned file; opens tied to their job and root; host tests that fail on setup errors.
    - **Recorded for later:** handle-based canonical spelling and folder listing need new FFI.
- **Test trace:** the project search is `projectSearch`, beside the catalog's `search` filter.
- **GeppUI:** `Disclosure` can be disabled, and the scroll area gains an `overflow: auto` gutter.

## [0.1.0-alpha.116] — 2026-11-29

- **Native host: Git (D2b, #75).** One new crate: `similar =3.2.1` in `geppio-core` (only its `std` feature, no I/O; adoption record on #75).
  - **Isolated `git.exe` (`git_process.rs`):**
    - only `%ProgramW6432%` (else `%ProgramFiles%`) `\Git\cmd\git.exe`, an ordinary file in a plain folder chain whose canonical spelling is that path; never `PATH`, the current folder or the repository;
    - a cleared environment that is exactly `gitEnvironment(home)`: a private temporary home, no system or global configuration, no system attributes, no optional locks, no replace objects, no prompt, no protocol, literal pathspecs, the C locale, and only `SystemRoot`, `WINDIR`, `TEMP` and `TMP` inherited;
    - no shell, a hidden window, `--no-optional-locks --no-pager`, a 512 KiB output cap, the 15-second deadline and cancellation; stderr is never shown;
    - the launcher starts suspended inside a kill-on-close job (`platform.rs`: `adopt_suspended`), so a stop ends the real Git it starts, and a result waits for both pipes to close.
  - **The reference's `GitStore` (`git_fs.rs`):**
    - an exact top-level `.git` only; linked worktrees, shallow clones, alternates, grafts, replace refs, links and special files refuse;
    - a private copy of `HEAD`, `index`, `packed-refs`, `refs/`, loose objects and pack/idx pairs under the host's temporary folder, with a configuration rebuilt from validated `core` values, so hooks, fsmonitor, filters, aliases and includes never run;
    - the working tree walked breadth-first with Git's own ignores, and witnesses checked around status and the write;
    - "Preparar" and "Despreparar" through one full-index binary patch and `apply --cached` on the real index, checked entry by entry afterwards; anything after the write started is "uncertain";
    - first-parent history (50 per page, 500 per snapshot) with checked `cat-file` frames, commit details and historical comparisons;
    - the root's identity chain is revalidated before, after every command and after cleanup.
  - **"Alterações Git":** GeppIO Code's Git activity, the `host:git-changes` widget (catalog, maximizable) and the floating window share one session:
    - the groups "Preparadas (índice)", "Não preparadas", "Não rastreados" and "Conflitos", with labels, actions and reasons;
    - "Histórico" with the expanded commit and its files, "HEAD destacado." and "O repositório ainda não tem commits.";
    - "Comparação Git · {arquivo}": a read-only side-by-side dialog with line and character highlights in Monaco's colours;
    - the window ("Abrir Git em janela", also in "Mais opções do projeto"): 460×390, kept only while open, moved with "Mover janela" (arrows, Shift, Enter, Escape) or its title.
  - **Around the app:** the Explorer's Git line with "Atualizar", file and folder badges with their descriptions, and the context bar's branch and state chips. Queries run when a project opens, on "Atualizar", after an index action and after an Explorer refresh or write or a document save; there is no polling.
  - **Tests:** status, history, index, labels, diff, environment and arguments, plus Windows tests that build a repository with `git.exe`, stage, unstage, compare and read history; prove that a hostile `core.fsmonitor`, hooks and `hooksPath` never run while plain Git does run them; refuse a held index lock, a shallow clone, alternates and a visible junction; and end a whole process tree through its job.
  - **Independent security review:** no High. Fixed: M1 (a device-form link target must name a drive path), M2 (the process tree job), L1 (cleanup retries, failure reported), L2 (index actions lock the Explorer and the documents), L3 (closing the window or releasing the folder cancels Git work), L4 (`write-tree` names and the private `HEAD` checked before use).
  - **Second independent security review:** no High; all fixed.
    - M1: a started `apply --cached` is never cut by cancel, the deadline or the window close. It needs 5 s of budget to start, has its own 30 s bound, and the close waits for it.
    - M2: listings are read lazily, with the deadline, cancel and entry budget checked per entry.
    - Lows: a failed job adoption refuses the run; the pipe wait is bounded; stale private copies are swept (marked folders only, links never followed); invisible and bidi characters show as boxed escapes in the comparison; `similar` keeps only its `std` feature; and the FFI size asserts and result checks are in place.
- **Terminal:** before any session, an unfocused terminal shows no cursor, as xterm does.

## [0.1.0-alpha.115] — 2026-11-29

- **Native host: the terminal (D2a, #75).** One new dependency, `alacritty_terminal` `=0.26.0` (default features off; adoption record on #75), used only for the grid and parser.
  - **Session:** one PowerShell per window over a project-owned ConPTY in `platform.rs` (kernel32 only, never `conpty.dll`).
    - pwsh 7, else Windows PowerShell, never `PATH`;
    - the reference's fixed arguments (no profile, PSReadLine history off);
    - an explicit environment without the test hooks, the hidden drive variables or the inherited `PSModulePath`;
    - the project folder as the working directory, else home.
  - **Controls:**
    - "Iniciar/Reiniciar terminal", "Copiar" (Ctrl+Shift+C), "Interromper" (Ctrl+C) and "Encerrar";
    - the reference phases and labels (e.g. "Terminal: encerrado pelo usuário (-1073741510)", "Terminal: falha (3)");
    - the status bar button with the failure colour;
    - "Mostrar Terminal" focuses the terminal.
  - **Emulation:** the 16, 256 and truecolor palettes, the reference xterm theme, a block or hollow cursor, scrollback (2,000 lines), selection, bracketed paste and the xterm key encoding.
  - **Placement:** GeppIO Code's Bottom card is live, and the "Terminal" widget (`host:terminal`, category "Terminal & Tarefas") is in the catalog. Both share one session and can be maximized.
  - **Limits:** the input budget (64K/s) also covers emulator replies, the output ring is bounded, and the writer queue is bounded and never blocks.
  - **Independent security review:** no High.
    - Fixed: the Medium (a wheel delta in alternate-screen mode could abort the host) and every Low:
      - reply budget and bounded queue;
      - explicit dispose on quit and window close;
      - pseudoconsole close off the UI thread;
      - `=X:` variables;
      - the `PSModulePath` collision;
      - re-normalized start folders;
      - pointer provenance;
      - the error code read order;
      - a `check-modules` rule against alacritty's tty.

## [0.1.0-alpha.114] — 2026-11-29

- **Native host: editor v2 (D1b-2, #75).** One new direct dependency, `regex` (adoption record on #75; already in the graph through GPUI).
  - **Editing (`geppui::editor`):**
    - **Syntax highlighting** with project-owned tokenizers: TS/JS (with JSX), JSON, CSS, HTML (with script and style), Markdown (with fences), Rust, PowerShell, YAML and TOML. Monaco-like colours in both themes. Only visible lines are tokenized, and line states are cached.
    - **Find/replace:** Monaco's find widget (geometry measured on the reference) with Match Case, Whole Word and Regular Expression, "{n} of {m}", F3 and Enter navigation, `$1` captures, Replace All as one undo step, and match highlights.
    - **Editing commands:** delete, move or copy lines, insert line above or below, select line, indent/outdent, line and block comments.
    - **Multi-cursor:** Ctrl+D, Ctrl+Shift+L, Ctrl+U, Alt+Click and Ctrl+Alt+Up/Down. Typing, deleting, clipboard and moves apply to every cursor.
    - **Shared views:** one document shows in several views with a shared text and history, and each view keeps its own selections and scroll.
    - **Gutter:** Monaco's metrics and the current-line frame.
  - **Two editor groups:**
    - "Dividir editor" / "Unir grupos", "Abrir no outro grupo", "Mover para o outro grupo" and "Mostrar outro grupo" (narrow);
    - the 8 px divider (pointer and keyboard), and tab strips per group with pin and dirty marks;
    - tab keys (arrows, Delete, Alt+Shift+arrows) and drag-and-drop reordering;
    - the focused group drives the toolbar and status bar.
  - **"Organizar abas":** move left/right, pin/unpin, close others, close group and close all, with the reference's disabled reasons. Batch closes ask for each dirty document and stop on Cancelar, and pinned tabs stay.
  - **Draft recovery copies:**
    - `draft-recovery.v1` in the native profile, with the reference's codec (SHA-256 per record), slot rotation (`.previous`, `.tmp`) and debounce (500 ms, 2 s at most);
    - the "Recuperação ativa · texto simples" control and its popover (recover, leave for later, disable/enable, clear with a native confirmation, check);
    - "Ver rascunhos no Code (n)" in the context bar.
  - **`geppio-core`:**
    - `document::groups` (editor groups, session decisions, tab menu, split geometry; differential `groups.json`);
    - `document::recovery` (codec, slot policy, coordinator, debounce, controls; differential `recovery.json`);
    - `digest`, a project-owned SHA-256.
  - **Fixes:** a multi-edit change applies its edits together, as the reference does, and the selected tab's accent underline is drawn.

## [0.1.0-alpha.113] — 2026-11-29

- **Native host: the native editor in the app (D1b-1, #75).** No new crate.
  - **Document session.** One per window, shared by GeppIO Code's editor card and the "Editor de arquivo" widget (`host:file-editor`, in the catalog and maximizable):
    - up to 8 documents and 8 MiB, in tabs with close buttons; each tab has its own editor (`geppui::editor`), undo history, selection and scroll;
    - "Novo documento" ("Sem título N"), "Abrir arquivo" (system dialog), a click or Enter on an Explorer file, and "Abrir arquivo avulso" in the project popover;
    - "Salvar arquivo" and Ctrl+S, "Salvar como", "Salvar todos" in opening order, "Recarregar do disco", "Fechar arquivo" and "Copiar rascunho";
    - "No projeto · …" / "Arquivo avulso" in the title, and the reference's feedback lines.
  - **Status bar:** the document state, "Ln, Col" (UTF-16 columns), UTF-8/BOM, the actual line endings, and the session-only language select.
  - **Native dialogs** (task dialogs with the reference's texts and default buttons): unsaved changes on closing a tab and on closing the window (each dirty document in opening order), overwrite on Save As, and discard on reload.
  - **Disk side (`document_fs.rs`):**
    - reads check the Explorer's identity chain, the 1 MiB cap and the handle stamp before and after, then decode strictly;
    - a save compares the evidence byte for byte, writes nothing when the bytes are equal, refuses a read-only target, and creates an exclusive temporary under the pinned folder;
    - the temporary is flushed and verified, then renamed over the target through its own handle, and the result is read back;
    - a save that does not commit deletes the temporary through its handle, never by path;
    - Save As refuses protected folders, `.git` and the paths of other open documents, and creates the new file exclusively under the pinned folder;
    - BOM and every line-ending pattern are preserved exactly.
  - **`platform.rs`:** `create_in`/`PinnedFile`, an exclusive creation inside a pinned folder that is renamed or deleted through its own handle, and `choose`, an N-button task dialog.
  - **Locks.** While an operation, a dialog or the window close runs, every control is disabled and every editor is read-only. A running operation blocks the window close.
  - **Rename binding.** Renaming an open document's file in the Explorer moves the document along, keeping its draft. The file is read again at the new name and must be the same file with the same bytes; otherwise saving stays refused with the reference's "Renomeação não confirmada…". Writes over an open document's file refuse ("vínculo ativo").
  - **Independent security review:** no High. Fixed:
    - M1: Save As onto the document's own file keeps the conflict guard;
    - M2: drafts stay locked through the window close;
    - L1/L2: pinned creation, and handle rename and delete;
    - L4: one busy flag for the Explorer, plus open-file binding checks;
    - L6, L7, L8, and the re-review's N1–N4;
    - a third look at the rename binding: documents are now locked while an Explorer write runs.

## [0.1.0-alpha.112] — 2026-11-29

- **Native host: project memory, Explorer writes and maximize (D1a-2, #75).**
  - **Project memory.**
    - `workspace-session.v1.json` lives in the native profile (root only). It has a strict validator, held to the TypeScript `parseWorkspaceRecord` by a new differential fixture (`workspace.json`, 84 cases).
    - Saving follows the reference sequence: witness check, exclusive staging file, sync, rename and read-back.
    - **Popover and trigger:**
      - "Retomar · {nome}" on the trigger;
      - "Último projeto: {nome} · {n} aba(s)", "Restaurar projeto anterior" and "Esquecer recuperação local";
      - "Lembrar projeto e abas salvas" is now live;
      - the popover status line shows "Projeto fechado…" and "Recuperação local removida…".
    - **Restore.** The identity chain is checked before and after a Windows consent dialog ("Restaurar projeto", Cancel by default). A moved folder is refused with the reference message.
    - Startup only reads the memory, and closing the window saves it first.
  - **Explorer writes.**
    - "Novo arquivo" uses an exclusive create; "Nova pasta" is not recursive.
    - Renaming works through F2, the write row and a per-row pencil, using a non-replacing handle rename (`SetFileInformationByHandle` in `platform.rs`). The PowerShell helper is not ported.
    - The name form follows the reference rules and messages.
    - Every write re-validates the parent's identity chain, and none deletes anything.
  - **Maximize/restore** for the Explorer widget: "Maximizar/Restaurar {0}", the reference's 340 ms motion, and the tint backdrop (no blur in GPUI). It clears on an experience change and on entering Edit.
  - **GeppUI:** `TextField::weight`.
  - **Foundations of the native editor (D1b-1, not wired into the app yet).** No new crate.
    - **`geppio-core::document`:**
      - strict UTF-8 with BOM, a 1 MiB limit, EOL patterns kept exactly, edits, history budget, languages and status labels;
      - held to the TypeScript runtime by a new differential fixture (`documents.json`, about 1,300 cases).
    - **`geppui::editor`:** a project-owned editing component.
      - LF buffer indexed in UTF-8/UTF-16;
      - motions, selection, typing-run undo, IME composition, clipboard;
      - only visible lines rendered.

## [0.1.0-alpha.111] — 2026-11-28

- **Native host: GeppIO Code shell, project folder and read-only Explorer (D1a-1, #75).**
  - **GeppIO Code as an app on the App Host (#59).** `geppio-core` gains an `apps` module: the registry, experience transitions, Code activities and status labels.
    - **Experience switch** "Experiência de trabalho":
      - session-only; disabled in Edit with the reference tooltip;
      - refused during gestures and open dialogs with "Conclua ou cancele a operação atual antes de trocar de experiência.".
    - **Code view.** The workbench content is hidden, out of the focus order and out of the accessibility tree.
      - Activity rail "Atividades do Editor": Explorador, Busca no projeto and Alterações Git, with the reference's pressed state and no selected look.
      - The Code sidebar is session-only and never written to the layout; the Bottom is saved.
      - Empty panels for Explorer, Search (with collapsible sections) and Git.
      - Empty editor and terminal cards.
    - **Real status bar** "Barra de estado". Its terminal item is a button.
    - **Navigation.**
      - "Ver arquivos" opens Code with the Explorer.
      - "Mostrar Terminal" and the status-bar terminal button open Code with the Bottom expanded and saved.
      - Entering Edit returns to the Workbench first.
    - **"Projeto local e recuperação" popover** on the "Projeto / arquivo avulso" button (accessible name "Projeto local").
    - **Disabled by owner decision** until their engines exist, and shown in place: the controls that need the editor, the terminal, Git or floating windows.
  - **Project folder and read-only Explorer:**
    - **Opening a folder.** It goes through the OS folder dialog ("Abrir pasta"). A folder that contains the app profile is refused with the reference's generic message.
    - **Header and menus with a folder open.**
      - Breadcrumb and title show the folder name, with the subtitle "Projeto local · arquivos e abas".
      - The button reads "Projeto · {nome}"; the popover offers "Trocar projeto"/"Fechar projeto".
      - The project menu uses the layout labels.
      - "Fechar projeto" shows "Projeto fechado. As abas abertas e o Terminal continuam nesta sessão.".
    - **`geppio-core` gains an `explorer` module**, held to the TypeScript reference by a new differential fixture (`explorer.json`). It covers:
      - name and path rules, UTF-16 ordering;
      - limits (512 entries, depth 32, 4096 nodes, 256 KiB);
      - the node store, the session, tree rows and the keyboard.
    - **Explorer as the Code activity and as the `host:file-explorer` widget.** One shared session serves both.
      - The tree "Arquivos da pasta" is lazy and keyboard-driven (arrows, Home/End, Left/Right, Enter/Space), with blocked links and junctions.
      - It shows "Pasta vazia", "Carregando…" and errors with "Tentar novamente", plus the Git line for a folder without `.git`.
      - Write actions are shown disabled; files do not open yet.
    - **I/O.** All Explorer I/O runs off the UI thread, and results are applied by generation. Nothing is written to disk.
    - **File identity.** It comes from a read-only `GetFileInformationByHandle` query in `platform.rs` (owner decision; no new dependency).
  - **Parity fixes from the Board-1 captures:**
    - the import preview and "Escolher apresentações" dialogs: no bullets, reference spacing, no stale edit message, 13 px select;
    - the edit-mode message is cleared when they open;
    - toasts draw under dialogs and popovers;
    - after a keyboard collapse, focus leaves the hidden Sidebar splitter;
    - the import name field has its accessible name.
  - **GeppUI:**
    - `disclosure` (collapsible section);
    - `IconButton::pressed`;
    - `Button::accessible_name`, `expanded`, `plain` and `foreground`;
    - an opt-in hover probe for the test trace.

## [0.1.0-alpha.110] — 2026-11-28

- **GeppUI Board, first delivery (Board-1, #76 steps 1–2).** No visible or behavioural change in the native host. The captures and motion traces of every state match the previous build.
  - **Step 1.** The GeppUI crate moved to `native/crates/geppui/components/`. The crate is still `geppui`, with the same API.
  - **Step 2. New crate `geppui-board`** in `native/crates/geppui/board/`:
    - holds the pure widget-layout calculation: reflow, alignment guides, clearance, candidates and settlement, plus the JavaScript-compatible number and ordering helpers it needs;
    - has no dependencies and knows nothing about GeppIO;
    - its types carry no region. An `Arrangement` (free, vertical stack, horizontal stack) replaces the twelve region-specific decisions;
    - GeppUI re-exports it as `geppui::board`.
  - **`geppio-core` configures its three regions on top of the board.** Main is free, the Sidebar a vertical stack and the Bottom a horizontal stack. `geppio_core::layout` keeps every name and signature, and the differential tests against the TypeScript reference are unchanged and pass.
  - **Module directions:**
    - `tools/check-modules.ts` enforces that `geppui-board` depends on nothing, that `geppui` may depend on `gpui` and `geppui-board`, and that `geppio-core` may depend on `geppui-board`;
    - CI runs the board tests in their own step.
  - **Test trace (`GEPPIO_NATIVE_TEST_TRACE` only):**
    - frame lines carry the drag picture and drop flight rectangles;
    - the state carries the theme;
    - the focus names include the region splitters.
    - The new product-host traces T2k, T3f, T4, T4c and T5 use these fields.
  - **Capture baseline completed (left from C2c):** Electron and native S43 (import preview), S44 ("Escolher apresentações"), S47 (1400 px in Edit) and S48/S48b (1350 px). The parity differences these captures show are recorded for a later batch.

## [0.1.0-alpha.109] — 2026-11-28

- **Native host (Rust + GPUI): shell closure (Stage C2c, #75).**
  - **First run as in the reference:**
    - Without `--geppio-demo-fixtures` the workbench starts empty, and stored demo widgets are retired into the document's archive at load, as in Electron. The next save writes the archive.
    - `--geppio-demo-fixtures` turns the demo widgets on; the automated flows and captures use it.
    - **Native round trip (owner decision).** Electron enables its demos only in test profiles; the native host also accepts the flag on the owner's profile, so switching it is safe:
      - sessions with the flag keep their own document, `workbench-demo.json`;
      - that document starts as a copy of the owner's `workbench.json`, with the archived demos restored and projected into the current region sizes when the layout allows;
      - the owner's document is never written by a flag session.
      - Switching never loses data or meets a conflict, and the codec still matches the reference.
  - **Accessibility and keyboard:**
    - The Sidebar and Bottom splitters expose their role, name ("Largura da Sidebar", "Altura da Bottom"), orientation and value range.
    - Landmarks and groups carry the reference's names:
      - "Caminho do projeto", "Controles da janela", "Barras do usuário", "Barra lateral";
      - "Área de widgets: {region}", "Editor de layout", "Categorias de widgets";
      - "Presenças de {0}", "Área de destino", "Filtrar notificações".
    - "Ler todas" is announced as "Marcar todas como lidas".
    - These controls take focus, with names, states and the reference's tooltips:
      - on composition cards: Formato, Widgets, the default pin, the favourite star and the options;
      - "Substituir {0}" in the favourites-full grid;
      - in the bar library: the filters, Editar/Restaurar, the drag grip and the options;
      - the notification and plugin filters, "Limpar filtros" and "Escolher widgets".
    - The Sidebar, the widget list of the bar form and Main take focus and scroll by keyboard: 40px arrows, 87.5% pages, Home/End and Space. Main does so while it is expanded or does not fit.
  - **Notification times** use the local wall-clock time: "14:05" in Portuguese, "02:05 PM" in English. They come from a read-only time-zone query in `platform.rs`.
  - **Defect parity:** an empty "Nome do projeto" or composition name is not submitted. The browser's "Preencha este campo." bubble shows instead, following the system language; it hides on typing or after five seconds.
  - **Found by the new captures:**
    - "Desenvolvimento e recuperação" matches the reference page: flat 17px lines in the text colour, no extra gaps, "Importar layout" in the text colour, and the Plugins section. That section has the description, "Instalar arquivo assinado", "Modo desenvolvedor", the API note and "Nenhum plugin instalado.". The install button stays disabled until the plugin runtime, as in the Plugins popover.
    - Collapsing the Sidebar from its header pin no longer blocks the next rail hover. In the reference the hidden content's `pointerleave` clears the block.
    - Widget fixtures follow the reference's container queries (`max-width: 220px` and `209px`). Narrow frames and the floating Sidebar use the denser notes, library, properties, summary and chart variants.
    - In a narrow window the project title ends with "…", and "Projeto / arquivo avulso" keeps its label centred and clipped at both edges, as the reference's flex button does.
  - **GeppUI:**
    - `ScrollArea::keyboard`;
    - `TextAction::aria`;
    - `Checkbox::label`;
    - the validation bubble (`validation_bubble`, `value_missing`, `validation_duration_ms`).
  - **Hardened after an independent review:**
    - "Prévia da composição inicial" follows the demo setting, so it keeps the bars, compositions and archive the reference keeps;
    - a field inside a keyboard scroller keeps Space and the arrows;
    - the flag is read from the raw OS arguments;
    - a reopened form starts without the previous bubble.
  - **Comparison baseline:** every Electron state S01–S35 was captured again on this build, Electron captures were added for surfaces never captured before (S36–S46), and all were compared side by side.

## [0.1.0-alpha.108] — 2026-11-27

- **Native host (Rust + GPUI): panel presentations, widget swap and pair dividers (Stage C2b, #75).**
  - **Presentations:**
    - In Edit, the Main widgets that allow it (Panorama, Fila de trabalho, Propriedades and Atividade) show "Normal ▾" beside the remove control.
    - The menu offers Normal, Encaixado and Flutuante, then the edges: Topo, Embaixo, Esquerda and Direita, plus "Sem âncora" for Flutuante.
    - An edge another panel uses shows "· Ocupado" and is disabled.
    - Each change is one undoable intention, with the reference's refusal messages. Escape closes the menu and returns focus to its control.
  - **Panels:**
    - Docked panels reserve their edge of Main, and the arrangement follows the reference: 31px closed bars, 10px gaps, and panels that do not fit close.
    - While a panel is adapted, the toast says "Painéis com tamanho ou abertura temporários…".
    - A docked panel's divider ("Altura/Largura de {0}"):
      - resizes the panel, and collapses it 48px below its minimum;
      - opens or closes it with a click, Enter or Space;
      - cancels the drag on Escape, window blur or resize.
    - A closed docked bar opens with a click.
    - Outside Edit these changes are saved at once ("Apresentação salva.").
    - Floating panels reveal 100 ms after the pointer arrives and hide 280 ms after it leaves; they stay revealed while their menu is open.
    - A free floating panel moves by its heading in Edit.
    - Panels animate when they reveal (340/120 ms) and when a change is committed (240 ms).
    - Closed bars on the left and right edges stack their title letters, because GPUI cannot rotate text. This differs from the reference's vertical writing.
  - **Swap:**
    - In Edit, Ctrl+click selects widgets. With two or more selected, "Trocar widget de {0}" (34px, centred) swaps two of them in either of two ways:
      - click it on one widget, then on another;
      - drag it onto another selected widget (5px threshold, with the widget's name at the pointer).
    - When the swap is not possible, the toast says "Troca incompatível ou sem espaço.".
    - Escape and undo clear the selection. Window blur and resize cancel a drag.
  - **Pair dividers:**
    - The 10px gap between two adjacent widgets resizes both ("Redimensionar widgets em conjunto"), inside and outside Edit.
    - With the centre guide on, a drag snaps to the centre within 7px, releases at 14px, and shows the "Centro" guide.
    - Keys: ←/→ or ↑/↓ move 2% (10% with Shift), Home and End go to the minimums, and Escape cancels.
    - Outside Edit, the release saves the preview ("Redimensionamento salvo."). This is refused while the composition awaits confirmation.
    - Inside Edit, each drag or key is one undoable step.
    - Main pairs pause while panels are shown, and the window shows the resize cursor during a drag.
  - **Core:**
    - `presentations.rs` gains `default_presentation`, `change_presentation`, `arrange_presentations` and `return_to_normal`, with 87 differential cases.
    - `EditSession` gains `present`, the pair methods (`begin_pair`, `pair_preview`, `end_pair`, `step_pair`, `commit_pair`) and `swap`.
  - **GeppUI:** small menu rows with check marks (`MenuItem::small`, `MenuItem::mark`) and `Popover::radius`.
  - **Hardened after an independent review:**
    - a pair drag that outlives a switch into or out of Edit neither previews nor saves, and its preview never reaches the edit draft;
    - outside Edit, a panel's edge and free position cannot change;
    - keyboard steps and swaps wait for a running drag;
    - a swap applies only to the draft it was started on.

## [0.1.0-alpha.107] — 2026-11-27

- **Native host (Rust + GPUI): shell keyboard, focus and accessibility (Stage P3, #75).**
  - **Keyboard and focus:**
    - Tab starts at the header and follows the reference's order (header, context bar, rail, Sidebar, then the other regions);
    - the window buttons run Minimizar / Maximizar / Fechar with Enter or Space (the pointer still uses the system caption buttons, Snap Layouts included);
    - the project name in the header, the Settings theme options, "Voltar ao trabalho", the notifications and "Importar layout" take focus;
    - dialogs move focus inside when they open (Settings on the selected theme; a form keeps the field it focused) and Tab cycles inside them;
    - focus returns to the trigger after a demo item of the project menu and after a rename; the plugins search takes focus when the popover opens;
    - selects work by keyboard: arrows change the value while closed; with the list open, arrows, Home and End move, Enter picks and Escape closes only the list.
  - **Default menu accelerators the reference keeps:** Ctrl+0, Ctrl+= and Ctrl+- zoom the page, and the level is kept in `preferences.json` across launches, as Chromium keeps it; F11 toggles full screen; Ctrl+M minimizes; Ctrl+W closes the window. Reload and the developer tools are left out on purpose.
  - **Messages:**
    - in recovery the toast stays up with the recovery message, and Editar no longer shows a native-only text;
    - "Laboratório" follows the language;
    - "Informações do projeto" counts the widgets of the edit draft;
    - a failed write of the horizontal expansion or the zoom says the preference holds for this session only.
  - **Window:** it opens centred on the work area (a window larger than the work area starts at its top-left, keeping the header on screen).
  - **Accessibility:** the GeppUI primitives expose roles, names and states to assistive technology through GPUI's AccessKit support (buttons, menu items, switches, checkboxes, selects, text fields, dialogs and the toast as a status), and the catalog's tiles, tabs, filters, presences and destinations do too; the profile button and "Configurações" use the reference's names ("Abrir menu do perfil", "Abrir configurações").
  - **GeppUI:** `Dialog::initial_focus`, `TextField::label`, `MenuItem::aria`, `registered_focus` and `focused_control`.

## [0.1.0-alpha.106] — 2026-11-27

- **Native host (Rust + GPUI): edit mode and the widget catalog behave like the reference (Stage P2, #75).**
  - **Fixes:**
    - Esc in "Remover widget?" closes only the dialog (it used to cancel the whole edit), and Ctrl+Z no longer undoes under it;
    - "Todas as áreas" clears the area filters again;
    - the catalog search is a real text field (caret, selection, paste), so typing elsewhere after one click no longer lands in it; Ctrl+Z inside any text field undoes the text, not the layout;
    - a widget gesture ends when the button is released outside the window (it is released there, as with pointer capture), when the release never reached the window, when the window loses focus or is resized, and when the catalog or the horizontal expansion changes; it used to stay stuck;
    - saved Docked or Floating presentations are no longer drawn as normal frames (their panels arrive with Stage C2b).
  - **Move through the catalog:** a short click on a frame's grip opens the catalog with "Onde colocar {0}?" for that view; the move is one undoable intention ("Widget transferido para … na prévia. Salve ou cancele."), a refusal keeps the box open with the reason and the frame outlined, and the Sidebar scrolls to the moved frame. The heading only drags, as in the reference.
  - **Catalog:**
    - the area filters follow the regions a type allows, in the reference order (Principal, Lateral, Inferior); an emptied category or plugin filter falls back to all, and the grid returns to the top when the filters change;
    - the category list and the grid scroll;
    - the destination box shows each area's reason ("Este widget já está nesta barra.", "Widget incompatível com esta área.", "Não há espaço disponível…"), focuses the first enabled area, closes on a click elsewhere in the catalog and stays open when placing fails; placing is silent;
    - presences under each tile ("Remover {0} da área {1}"), the Sidebar only for the active bar;
    - choosing a format slot focuses the search, the banner and grid enter (280/260 ms) and the slot pulses (520 ms); cancelling returns focus to the slot;
    - tabs move with ←/→, Home and End; tiles, filters, destinations and presences take focus and click with Enter or Space;
    - tooltips as the reference's `title`: tiles, area filters, "Cancelar seleção de widget", "Recolher editor" / "Mostrar editor", presences and destinations; disabled controls show none;
    - an unavailable tile names why ("Limite de views atingido…", "Este widget já está em todas as áreas permitidas…").
  - **Drag and drop:**
    - catalog and cross-region drops land at the pointer; a slot is highlighted, and counted as a drop zone, only when it accepts the widget;
    - a catalog lift with no area shakes the tile (280 ms) and opens nothing; a refused drop shrinks back into its tile (220 ms); the picture starts at the tile, and a placed single-view widget is dragged as its own frame ("Movendo da …");
    - a frame dropped on a region that refuses it keeps its place with the reason and the outline;
    - the Sidebar scrolls by itself near its edges (28px, 7px per frame) and shows the insertion line; the expanded Main scrolls near its edges (30px, up to 20px per frame); hovering another rail bar for 250 ms switches to it, and a cancelled drag restores the bar.
  - **Remove, undo and redo:** "Remover widget?" confirms with a destructive "Confirmar" and returns focus to the widget's tile; undo and redo show no toast, wait for a landing drop, and are refused during a gesture or a splitter drag. The toast stays hidden during a gesture and shows the latest message for 3.2 s when it ends; the same message twice does not restart it.
  - **Frames:** the resize zones follow each widget's constraints in its region, with "Redimensionar pela {0}" tooltips; the content is inert while editing (its scroll keeps its place and the wheel scrolls the region); the remove control has no tooltip.
  - **Propriedades:** "Nome de exemplo" is editable and "Visualização" is a select.
  - **Compositions:** applying one moves the frames over 380 ms and fades the new ones in; a card drag scrolls the library near its edges, counts only inside the visible library and ends on window blur or resize.
  - **GeppUI:** `titled` gives any element the button tooltip rules; `TextField` keeps its own undo and redo; `ScrollArea::locked` keeps an offset without taking the wheel; `Select::boxed` draws an author-styled box.

## [0.1.0-alpha.105] — 2026-11-27

- **Native host (Rust + GPUI): regions, rail and bars behave like the reference (Stage P1, #75).**
  - **Fix — regions in the workbench document:** Sidebar and Bottom sizes and visibility move from `preferences.json` to `organization.chrome`, as in the reference.
    - Outside Edit a change is saved at once ("Preferência salva."), skipped when nothing changed and refused in recovery.
    - Inside Edit it is an undoable part of the draft, so applying a composition now resizes the regions (for example "Equilibrado": 238/200) and Cancel restores them.
    - Region values written by alpha.104 and earlier move into the document once, at the first launch that can save it, when it still shows the default regions. They stay in `preferences.json` until then (a document in recovery waits), and are dropped when the document already has its own regions.
  - **Edit forces the regions:** the Sidebar stays docked and the Bottom visible while editing, the pin is disabled, the splitters still resize without collapsing, and leaving Edit restores the previous state.
  - **Splitters:**
    - focus, ←/→ or ↑/↓ by 10px (40px with Shift), Home/End, Enter/Space, Esc reverts and leaving saves; a pending keyboard resize is saved before a widget gesture starts, so the gesture's Esc or undo never takes it along;
    - Esc, window blur and window resize cancel a drag; the resize cursor covers the whole window while dragging; the accent line marks keyboard focus only, as `:focus-visible` does;
    - the Sidebar re-expands only at its 180px minimum after a drag collapsed it;
    - the Bottom is revealed from 0, settles at 125px or more, reopens at 125px on click or Enter, and its maximum follows the work area.
  - **Peek:**
    - picking another bar with the Sidebar hidden opens the peek after 100 ms and respects the collapse block;
    - restoring an archived bar opens the peek instead of docking the Sidebar;
    - the peek stays open while focus is inside it;
    - clicks on the context and status bars no longer close it.
  - **Rail:** the bar column scrolls (up to 14 active bars) with the reference's 5px scrollbar and end arrows, and scrolls by itself near its edges while a bar is dragged; window blur or resize cancels a bar drag; Home has the bar menu ("Editar") by right-click and Shift+F10; "Barras salvas" keeps its search, filter and order between openings.
  - **Empty regions:** "Escolher widgets" opens Edit with the catalog (disabled in recovery). When Bottom cannot fit its widgets, "Ampliar Bottom" expands it to the maximum.
  - **Local state in Edit:** the theme, center guide, layout name and demo properties changed inside Edit belong to the draft; undo, redo and Cancel restore them.
  - **Context bar:** the project title and subtitle shrink with an ellipsis and "Projeto / arquivo avulso" is capped at 230px, so narrow work areas no longer overlap the experience switch.
  - **GeppUI:**
    - a button's tooltip stays hidden after a press, or while a drag passes over it, until the pointer leaves, like a native `title`;
    - `SpacedText::truncate` and `Button::max_width` cut labels with an ellipsis.

## [0.1.0-alpha.104] — 2026-11-27

- **Native host (Rust + GPUI): compositions, format slots, import/export and catalog extras (Stage C2a, #75).**
  - **Fix — bars inside Edit:** the "Nova barra" / "Editar barra" form now applies the bar to the edit draft as one undoable intention, as the reference's `App.saveBar` does; Save or Conclude keeps it and Cancel discards it. It used to be refused with the session's last message.
  - **Catalog:**
    - the Widgets / Composições tabs;
    - the "Filtrar por plugin" funnel with the active-filter dot;
    - the "Explore plugins" card (opens the Plugins popover);
    - the footer "{n} widgets · {plugin} · {áreas}" with its hint;
    - the destination box only after a choice, with the presence policy;
    - "Limpar filtros".
  - **Composições tab:**
    - search, Favoritas and Salvas, the 3-column grid with drawn thumbnails;
    - "Formato" / "Widgets" on hover, the default pin and the favorite star, the options menu (Exportar, padrão, favoritos, Excluir);
    - reorder by pointer (the card follows the pointer, 150 ms FLIP) or Alt+arrows;
    - "Restaurar layout padrão" and "Salvar atual" with its dialog (name, included areas, live thumbnail);
    - "Favoritos cheios", the remove/unmark/delete confirmations and "Salvar a edição primeiro?".
  - **Format slots:**
    - applying the current format again empties its regions into dashed "Adicionar widget · Espaço N" slots and holds the widgets aside;
    - a slot opens the catalog filtered by its region with the "Escolher widget" banner and per-widget reasons;
    - a click or a drop (catalog widget or moved frame) fills it, and `Esc` clears the choice.
    - The edit banner reads "Editando: {composição}" with the format hint.
  - **Import/export of `.geppio-layout.json`:**
    - export through the OS save dialog: create-only, flushed and read back;
    - import through the OS open dialog: bounded background read, unique-key check, a preview with dependencies, and a " (2)" name when taken;
    - portable records restore their widgets through dependency resolution, with "Escolher apresentações" when a widget has several local presentations.
  - **Core:** `geppio-core` ports the composition model (`compositions.rs`), the portable library operations (`portable_compositions.rs`), `parse_portable_text` and the library's `applyLocal`. `EditSession` gains apply, fill slot, save current, save imported, the import checkpoint, the format mode and held widgets in the history, and adopts displayed geometry only in the applied format's regions on save.
  - **Differential fixtures:** `compositions.json` adds 121 cases and 4 library scripts that the Rust port reproduces.
  - **GeppUI:**
    - the composition thumbnail colours;
    - the toast wraps at half the window, like the reference's fixed `left: 50%` box;
    - while the geometry warning shows, the toast keeps the latest message.

## [0.1.0-alpha.103] — 2026-11-27

- **Native host (Rust + GPUI): header panels, Settings, languages and custom bars (Stage C1, #75).** This is the first step toward full parity with the Electron reference.
  - **Profile menu:** Configurações, theme, the Idioma group (browser language, Português (Brasil), English) and Sobre.
  - **Settings dialog:**
    - Aparência, the "Guia e encaixe no centro" switch, and Idioma;
    - the "Desenvolvimento e recuperação" page: horizontal expansion, "Prévia da composição inicial" (the explicit recovery exit) and "Importar layout" (OS file dialog, then a preview that Save adopts).
  - **Languages:** pt-BR keys with an English dictionary generated from the reference catalogues (`tools/native-i18n.ts`, with a drift test). "Idioma do navegador" follows the Windows display language.
  - **Notification center:** filters, read, dismiss and clear. Entries arrive with plugins in a later stage.
  - **Project menu** (also from the project name):
    - rename with validation, and the information dialog;
    - "Copiar caminho" and "Exportar configuração…" are demonstration actions, as in the reference.
  - **Plugins popover:** search, sort, Developer Mode and filters. The inventory is empty until the plugin runtime.
  - **Rail and custom bars:**
    - select, or peek when the Sidebar is hidden;
    - the "Opções da barra" menu;
    - the "Nova barra" / "Editar barra" form (name, 13 icons, Sidebar widgets);
    - the "Barras salvas" library with search, sort, filters, card menu, archive, restore and delete with confirmation;
    - reorder in Edit by pointer (150 ms FLIP) or Alt+↑/↓, and restore by dragging from the library;
    - the 14/100 limits.
    - The Sidebar heading shows the active bar.
  - **Core:** `geppio-core` gains `commit_organization`, `save_bar`, the initial-composition preview, layout import, `reset_workbench` and the notification model, each with tests.
  - **GeppUI** gains:
    - a text field (caret, selection, clipboard, IME);
    - switch, checkbox and select;
    - text actions and dialog buttons;
    - popover placements (below, rail, at a point) with arrow-key menus;
    - a fixed popover height.
  - **Edit button:** disabled during recovery, as in the reference.
  - **Hardening after an independent review:**
    - text-field offsets are clamped to character boundaries, and IME ranges are normalized;
    - layout import reads off the UI thread after checking the file size;
    - layout and bar names refuse hidden characters (controls, bidi overrides, zero-width);
    - an unrecognized `preferences.json` is moved aside instead of copied.

## [0.1.0-alpha.102] — 2026-11-26

- **Native host (Rust + GPUI): widget engine, edit mode and catalog (Stage B2, #74).**
  - Port the workbench model to the pure `geppio-core` crate: layout reflow, alignment guides and settlement, freeform projection, the model and commands, whole-intention undo/redo (256), `EditSession`, and the `geppio:workbench:v1` codec. The codec uses a project-owned JSON reader and writer that reproduce `JSON.parse`/`JSON.stringify` numbers; unpaired surrogates are rejected. No new dependency.
  - Add differential tests: `tools/native-fixtures.ts` computes fixtures with the TypeScript reference, the Rust port must reproduce them, and a Node test fails when the committed fixtures drift.
  - Edit mode: the edit button, the 480 px catalog (search, areas, categories, destination choice), adding by click or drag, moving, reordering and resizing with live reflow, spacing guides, drop zones, the cancel flight, remove with confirmation, Save edition, Conclude, Cancel, undo/redo buttons and shortcuts, `Esc` steps, Tab navigation with focus rings, and focus return to the edit button.
  - Seven demonstration widgets without plugins, with the Bottom compact variants.
  - The composition persists in the native profile (`workbench.json`, atomic replace, re-read before save). Electron data is never read or written.
  - Persistence hardening from the independent review: the reader keeps object keys indexed (a crafted file can no longer stall startup), nesting stops at 128 levels (`JSON.parse` accepts more; this keeps the UI-thread stack safe), oversized, non-UTF-8 or unreadable files open in recovery and are kept, saving without a profile is refused, and a `geppio-native` folder that is a link or resolves into Electron's folder disables persistence.
  - An infeasible Main scrolls on both axes with thin scrollbars, shown only for real overflow.
  - GeppUI gains keyboard focus for buttons and menu items, thin and two-axis scroll areas, the dashed outline and the toast.

## [0.1.0-alpha.101] — 2026-11-26

- **CI (native host):** install the checksum-verified cargo-deny release with relative paths. GNU `tar` on the hosted Windows runner read the absolute `D:\` archive path as a remote host, which failed the new `Windows native` job of alpha.100. No application change.

## [0.1.0-alpha.100] — 2026-11-26

- **Native host (new, Rust + GPUI):** add the `native/` Cargo workspace approved in #73. It contains:
  - GeppUI, an independent component library: both theme token tables, device-pixel snapping, per-glyph letter spacing, Heroicons, interruptible CSS-style motion with the measured reversal rule, reduced motion, and a button, icon button, popover, menu item, dialog and scroll area.
  - The pure `geppio-core` shell geometry.
  - The first native screen: a frameless window with native Snap, the global and context headers, the concave header/Sidebar corner, the rail, a Sidebar with collapse, interrupted reversal and an animated floating peek (tint-only backdrop), Bottom, splitters, the status bar, the Main area, the theme switch, and the profile menu with the About dialog.
  - Its own preferences profile (`%APPDATA%\geppio-native`); Electron data is never touched.
  - An external GeppUI consumer.
- **Repository and CI (both hosts):**
  - Pin GPUI and `gpui_platform` at Zed v1.30.2 by full SHA, with `Cargo.lock` and `--locked`.
  - Enforce the approved transitive policy with cargo-deny 0.20.2, and check crate directions, sources and pins in `check-modules`.
  - Mirror the version in the Cargo workspace.
  - Add a separate `Windows native` CI job required by the aggregate check, using `actions/cache` pinned by SHA.
  - Add the Heroicons notice in `docs/legal`.
- **Claude Code workflow:** adapt the project skills and the security reviewer to the native host, and add a read-only visual reviewer for side-by-side captures.

## [0.1.0-alpha.99] — 2026-11-26

- Update existing pins: Electron 44.11.6 and Vite 7.3.8 (patch releases), ESLint 10.15.0, typescript-eslint 8.73.0 and Monaco 0.58.0 (minor; bundles DOMPurify 3.4.17 and Microsoft's MIT `@vscode/diff` backend, whose notice is retained). Refresh transitive undici 7.30.2 and minimatch 11.0.9, which adds `@isaacs/nonrecursive-glob-match` to the lint chain. The complete locked graph audits clean, retiring the Monaco 0.57.0 advisory exception.
- Pack the web libraries with the Windows system tar so the packaging smoke also runs from Git Bash.
- Keep `.local/` development diagnostics readable for Claude Code and its reviewer; only `.local/private/` is denied.

## [0.1.0-alpha.98] — 2026-11-26

- Separate widget catalog and composition views, plugin presentation and activation, Sidebar bar controls and host Git responsibilities while preserving the Electron reference.
- Replace client-specific workflow policy and its fixtures with shared project guidance, repository integrity checks and project-local Claude Code discovery. Retire the Codex and `.agents` adapters.
- Document observable behavior and unresolved trust boundaries for the future Rust/GPUI host and independent GeppUI library.

## [0.1.0-alpha.97] — 2026-11-25

- Adopt Apache License 2.0 for GeppIO-owned repository material, with the canonical license at the root, consistent first-party package metadata and concise licensing guidance.
- Include the license in generated GeppUI and Editor archives and as LICENSE-GeppIO in Standalone distributions, preserving the existing Electron and other third-party notices.

## [0.1.0-alpha.96] — 2026-11-25

- Translate the public root README into English and align its durable language rule, retaining pt-BR owner communication and application UI.
- Replace the previous SVG header with a cover combining the owner's mascot artwork and the requested moving-widget illustration. Preserve the concise navigation and documented capability boundaries.

## [0.1.0-alpha.95] — 2026-11-25

- Replace the long public README with an original illustrated header, concise pt-BR product introduction, supported quick start and links to the six modules and canonical guides.
- Correct obsolete presentation claims, preserve the local-widget walkthrough in a focused usage guide, and make alpha/Windows and pending-license scope visible. No application behavior or dependency changes.

## [0.1.0-alpha.94] — 2026-11-25

- Make direct Codex investigation, planning, implementation and validation the normal workflow, with optional ChatGPT support and requested handoffs. Keep automatic commit/push for validated in-scope work unless the owner explicitly opts out.
- Align the v5 project profile, schema, checks, skills, guidance and Issue forms. Preserve repository identity, protected settings, version discipline and negative policy tests. Retire the mandatory prompt templates and one-time foundation bootstrap helper and its obsolete tests.
- Correct stale architecture summaries and reconcile active planning records after the modular Electron delivery. The interrupted alpha.79–93 targets remain historical and undelivered; this independent workflow delivery uses alpha.94 without changing product functionality.

## [0.1.0-alpha.78] — 2026-11-25

- Exercise Sidebar collapse resistance in a window inside the Windows work area. Verify the Chromium pointer event, target, capture and release coordinates before checking the resulting layout and saved state.

## [0.1.0-alpha.77] — 2026-11-25

- Pass the disposable identity-migration fixture its profile and origin independently of the Electron launcher arguments. Attest short-lived Windows recovery windows at creation and check each process's receipts at shutdown.
- Restore the signed package preview's access disclosure for API 1/2 plugins. The API 3 preview describes its explicit communication grants.

## [0.1.0-alpha.76] — 2026-11-25

- Organize the Electron application, Runtime, GeppUI, Monaco Editor, plugin SDK and Standalone into six workspaces. Extract continuous geometry, document contracts, capability lifecycles, web presentation and editor APIs. Replace the Tailwind reset and Motion effects with project-owned CSS and interactions.
- Add API 3 opaque-origin HTML/CSS/JavaScript surfaces, optional TypeScript/JSX preparation, versioned peer endpoints and explicit session grants. Keep API 1/2 Workers, development-folder snapshots and signed publisher pins. Permit compatible disabled API 3 signed updates.
- Generate independent portable Windows applications from selected definitions. Add packed-library consumer and product/surface isolation checks. Route the work through the unified contract, project skills and scoped roles.

## [0.1.0-alpha.75] — 2026-11-24

- Offer explicit recovery of unsaved UTF-8 text from a bounded plaintext profile store. Recovered documents use fresh untitled identities and Save As to choose a destination.

## [0.1.0-alpha.74.1] — 2026-11-24

- Keep a reviewed replacement pending while earlier cursor and tab metadata finishes saving. Revalidate the pending file before writing and preserve per-file outcomes if the batch stops.

## [0.1.0-alpha.74] — 2026-11-24

- Filter project text search by literal relative path and extension. Review selected matches before replacing them, see exclusions for changed documents, and track each file's outcome.

## [0.1.0-alpha.73.1] — 2026-11-23

- Derive the editor tabs' accessible reorder shortcuts from the supported arrow keys. Record the verified historical false positive for the literal shortcut in Alpha.73.

## [0.1.0-alpha.73] — 2026-11-23

- Reorder and pin document tabs, close unpinned tabs by group or across both groups, and restore their arrangement through explicit project recovery.

## [0.1.0-alpha.72.1] — 2026-11-23

- Synchronize the Workspace Tools desktop journey with the completed project close and the visible project menu before reopening it.

## [0.1.0-alpha.72] — 2026-11-23

- Open or move tabs between two editor groups. Both groups can edit one shared model with independent reading positions, an adjustable divider and a recoverable narrow layout.

## [0.1.0-alpha.71] — 2026-11-23

- Create untitled documents, choose a native Save As destination and save all open documents in order. A canceled or failed save reports the completed prefix and preserves the remaining drafts.

## [0.1.0-alpha.70] — 2026-11-23

- Rename an open file from the Explorer or with F2. The editor keeps its draft, undo history, language and view. Save uses the confirmed new name. An uncertain move requires reconciliation.

## [0.1.0-alpha.69.1] — 2026-11-23

- Preserve the Windows temporary directory spelling when launching the Workspace Tools smoke with a disposable profile.

## [0.1.0-alpha.69] — 2026-11-23

- Read passive text, list and table reports from the selected workspace. Open the shared Tools window from Code or Workbench and refresh explicitly after external changes.

## [0.1.0-alpha.68] — 2026-11-23

- Preview composition templates from installed plugins and save a personal copy, including while the provider is disabled.

## [0.1.0-alpha.67] — 2026-11-23

- Browse the first-parent history of the selected Git root and compare committed file contents in the shared read-only diff editor.

## [0.1.0-alpha.66] — 2026-11-23

- Reload the active text file from disk. An explicit discard decision protects dirty or unresolved drafts, and other tabs retain their models and undo histories.

## [0.1.0-alpha.65] — 2026-11-23

- Create an empty file or folder in the project Explorer and rename a closed file in the same directory on Windows. Existing destinations keep their contents.

## [0.1.0-alpha.64] — 2026-11-22

- Find and open files by name within the selected project. Quick Open reuses the editor's existing tabs and preserves drafts and undo history.

## [0.1.0-alpha.63.1] — 2026-11-22

- Verify the portable composition bridge and its two picker methods in the desktop smoke.

## [0.1.0-alpha.63] — 2026-11-22

- Export one saved composition to a new file and preview portable layouts before importing a separate library item. Apply geometry or resolve existing destination widgets explicitly.

## [0.1.0-alpha.62.1] — 2026-11-22

- Make the keyboard cancellation check hold the Search directory handle even when background Git status visits the same folder first.

## [0.1.0-alpha.62] — 2026-11-22

- Open Git and Search together in internal windows. Each reuses its Core session, supports keyboard movement and restores focus on close.

## [0.1.0-alpha.61] — 2026-11-22

- Search saved workspace text from GeppIO Code. Explicit search, cancellation, bounded results and checked navigation preserve open file drafts.

## [0.1.0-alpha.60] — 2026-11-22

- Stop periodic Terminal reads after empty synchronization and final output drain. Resume reads on explicit session actions and reconnection.

## [0.1.0-alpha.59] — 2026-11-22

- Include widget group frames and ordered tab membership in the pending layout check. Selecting a tab continues to use the existing navigation flow.

## [0.1.0-alpha.58] — 2026-11-22

- Revalidate the window owner before publishing plugin management changes, restore managed packages after a refused removal and reconcile an uncertain preferences write before reporting its outcome.

## [0.1.0-alpha.57] — 2026-11-22

- Protect plugin management using reported local drafts and host-owned write attempts. Reconcile a rejected write against its stored content and retain buffered edits until recovery or explicit discard.

## [0.1.0-alpha.56] — 2026-11-22

- Distinguish refused document saves from unconfirmed replacements. Preserve the affected draft, undo history and earlier confirmed saves when a multi-document close stops.

## [0.1.0-alpha.55] — 2026-11-22

- Workspace Essentials 1.0.1 reconciles ambiguous writes against the last confirmed and attempted documents, keeping later edits and refusing to overwrite divergent storage.

## [0.1.0-alpha.54] — 2026-11-18

- Register Git Changes as a shared host View and open it directly in one movable, non-blocking internal window from GeppIO Code or the Workbench project menu.
- Share the Core Git session with the existing sidebar and widget while keeping window geometry in memory and the blocking Git comparison above the floating presentation.

## [0.1.0-alpha.53] — 2026-11-18

- Synchronize the native PTY with xterm when a Terminal session starts or restarts, preserving keyboard focus and the shared Terminal across GeppIO Code and the Workbench.

## [0.1.0-alpha.52] — 2026-11-18

- Add the official App Host and GeppIO Code with Explorer, Git activity, tabbed Monaco, Terminal and contextual status alongside the independent Workbench.
- Keep native sessions, Monaco history, plugin Workers and saved Workbench layouts across guarded, window-local experience changes.

## [0.1.0-alpha.51] — 2026-11-18

- Preserve the exact fractional rectangle when a widget resize returns to its pointer origin, restoring neighboring geometry and releasing the previous alignment guide.
- Add focused geometry and snap-lock regressions and verify neighboring geometry in the existing eight-handle Electron journey.

## [0.1.0-alpha.50] — 2026-11-16

- Added an opt-in local isolated Electron smoke runner using an inactive Windows desktop and a disposable first-party Win32 bridge, with owned process jobs and fail-closed launch/cleanup.
- Routed test launches through one shared guard; local visible debugging requires explicit opt-in, while the existing hosted Windows CI groups and assertions remain intact.
- Refused shared-clipboard/paste suites in desktop-only isolation and added a distinct real application ConPTY probe without claiming replacement coverage for the complete Terminal gate.
- Corrected the desktop resize test's integer-only measurement oracle to preserve the existing fractional CSS-pixel surface contract and tolerance at DPR 1.25.

## [0.1.0-alpha.49] — 2026-11-16

- Split required Windows CI into three independent runners, preserving the aggregate windows status and unchanged Secrets gate.
- Run all Node suites once and reuse each runner's own validated builds; preserve every existing Electron production/development/DPR journey and public focused command.
- Add exact CI coverage/failure-propagation regressions, per-suite timings and a three-level local validation guide without changing application behavior or dependencies.

## [0.1.0-alpha.48] — 2026-11-16

- Replaced eager whole-worktree Git validation with bounded Git-native ignore queries, pruning ignored untracked dependency trees while retaining tracked paths and ancestors.
- Separated read-only status compatibility from existing single-file compare/index-action gates; retained strict metadata/configuration isolation, racy-index timestamp checks and native write integrity.
- Added path-free refusal categories for unsupported layouts, metadata, configuration and visible redirects. No new engine, dependency, Worker grant or automatic repository repair was introduced.

## [0.1.0-alpha.47] — 2026-11-16

- Added a single-root local Workspace with explicit open/close and bounded restoration of project file tabs and clean view state after native reauthorization.
- Preserved the private Git index timestamp conservatively so fast same-size edits cannot be hidden by copying metadata; added a deterministic actual-Git nonmutation regression.
- Kept standalone drafts and running terminals independent from project transitions; unsaved source, undo history and processes are not persisted.
- Started new terminals in the revalidated project root, with home fallback and explicit startup-directory information. No renderer-supplied cwd, automatic project command or new dependency was added.

## [0.1.0-alpha.46] — 2026-11-16

- Added bounded native document ownership and internal Editor tabs, with independent drafts, save targets, revisions, Monaco models, undo, language and view state.
- Protected inactive dirty documents during tab/window close; canceled or failed saves retain drafts. Existing file grants survive Explorer root changes.
- Kept one shared Editor presentation across modes, with active-document Status Bar/Explorer association and saved-disk Git refresh. No dependency or public plugin capability was added.

## [0.1.0-alpha.45] — 2026-11-15

- Added compact Explorer Git letters and unique ancestor counts from the existing bounded snapshot, preserving index/working-tree layers, untracked and conflict semantics with Portuguese descriptions.
- Excluded only `.git` metadata from native Explorer navigation before visible listing budgets; retained unrelated dotfiles and unchanged native authority checks.
- Exposed Git recognition, clean state and path-free failure diagnostics in Explorer. Distinguished missing root metadata, unsupported linked metadata and unsupported installed Git versions without parent discovery or relaxed configuration rules.
- Connected saved-document and Explorer refresh invalidations to one coalesced, generation-aware Git query; uncertainty from index writes still requires an explicit Git refresh. No watcher, dependency or plugin capability was added.

## [0.1.0-alpha.44] — 2026-11-15

- Added explicit per-file Stage/Unstage in the existing Git Changes activity and Main/Sidebar widget, using saved disk content and preserving dirty Monaco sessions.
- Kept read-only status/diff on disposable metadata. The separate real-index write uses an isolated-config, one-file binary patch and Git's native cached-apply lock/preimage checks; no shell, provider service, remote authentication or plugin grant is added.
- Added stale-snapshot/index/HEAD/file checks, strict ordinary-index/object-storage validation and conservative uncertain-outcome handling for native interruption. Renames, conflicts, special indices, unsupported accelerators and mode-only changes remain outside the write pilot.
- Extended disposable real-Git and Windows Electron coverage for index transitions, saved-versus-draft bytes, non-target preservation, executable-config rejection and concurrency/interruption. Existing Monaco/DOMPurify advisory exception remains; no dependency changed.

## [0.1.0-alpha.43] — 2026-11-15

- Added first-party read-only Git Changes in the ordinary Main/Sidebar catalog and the existing Editor activity rail, sharing one ephemeral state owner and the exact Explorer folder grant.
- Inspections use a bounded disposable metadata copy and fixed installed Git builtins with isolated configuration/environment. No Git operation writes selected repository data; unsupported roots, filters, extensions, links and budgets fail explicitly.
- Added independent disposable Monaco Diff Editor models for bounded HEAD-to-saved-disk UTF-8 comparisons, preserving the active document draft, undo history and native authority. Global Git settings are deliberately ignored; this is not staged/unstaged layer comparison.
- Added disposable-repository and real Windows Electron security, nonmutation and presentation coverage. Existing Monaco/DOMPurify advisory acceptance remains in force; no dependency or public plugin capability was added.

## [0.1.0-alpha.42] — 2026-11-14

- Replaced the official file textarea with stock Monaco 0.57.0: local syntax/language modes, find/replace, multiple cursors, folding, indentation and ordinary editor shortcuts in both presentations.
- One session-owned Monaco model/editor retains undo/redo, selections and viewport across Editor/Widgets switches. EditorSession remains the exact draft owner; DocumentStore retains native authority, explicit saves and conflict/close protection. Simultaneous model edits preserve untouched mixed EOL tokens and BOM.
- Connected actual Monaco cursor/language state to the existing Status Bar, retaining Explorer, Terminal and host geometry. Added local ESM language Workers and bundled font MIME support without weakening CSP.
- Added pure and actual Electron Monaco tests for production/development, themes, resizing and simulated DPR 1.25, plus existing document/workbench regressions. Physical owner acceptance remains separate.
- Pinned the individually approved Monaco package with its upstream notices. The owner explicitly accepted the documented bundled DOMPurify 3.4.15 advisory risk for this local, non-distributed prototype; this is not a clean dependency audit or an automatic future upgrade.

## [0.1.0-alpha.41] — 2026-11-14

- Editor Explorer and Terminal now fill the same measured usable Sidebar/Bottom rectangles as host widget presentations, including regional insets, scrollbar reservation, clipping and resizing. Removed the separate Explorer flow and guessed Terminal insets.
- Preserved Sidebar reveal/peek keyboard interaction, the Explorer's inner tree scroll, Terminal internal scrollback and the existing shared document/native-terminal sessions. Main geometry, saved placements, bars and Worker lifecycle remain unchanged.
- Extended built Windows Electron coverage for measured regional parity across themes, sizes, dock/collapse/peek, resizing and DPR 1/1.25; physical owner acceptance remains separate.

## [0.1.0-alpha.40] — 2026-11-14

- Added a genuine persistent PowerShell/ConPTY Terminal using approved xterm 6.0.0 and node-pty 1.1.0, with input, ANSI/Unicode, interrupt, bounded history, resize, actual exit/restart, explicit termination and native-owner cleanup.
- One Core session and one session-owned emulator serve the official Main/Bottom widget and Editor's existing Bottom presentation; mode switches retain shell state, output, document drafts and unrelated Workers without automatically placing widgets.
- Connected the fixed 25px Status Bar to actual document dirty/busy/error/saved, UTF-8/BOM, EOL, cursor and session-only language state, plus real terminal phase/exit failure and reveal/focus routing. Removed unsupported decorative indicators.
- Added focused pure and Windows built-Electron native Terminal/Status Bar coverage, Windows CI and scoped lifecycle/build/security documentation. Windows Node-API prebuilds work with Electron 44.6.0 without another rebuild package. Physical owner acceptance remains separate.

## [0.1.0-alpha.39] — 2026-11-14

- Added the official Files & Editor Explorer: native-selected navigation root, bounded lazy tree, keyboard navigation, refresh/retry, and shared state between the Editor activity panel and explicitly placed Main/Sidebar widget.
- Editor mode uses Explorer instead of user bars; collapse/peek/resize reuses host chrome with session-only Sidebar preferences. Widgets bars, layout bytes and plugin lifecycles remain independent.
- Main holds revocable opaque directory/node grants, validates full ancestor identities and canonical targets, refuses links/special paths and oversized listings, and opens files through the existing document/draft/close service. No Worker or public SDK authority was added.
- Added pure/native Electron Explorer regressions and Windows CI. Path-based TOCTOU, special Windows storage/reparse tags and existing atomic-save metadata limitations remain disclosed; owner Windows acceptance is separate.

## [0.1.0-alpha.38] — 2026-11-14

- Match direct Editor mode to the host-measured usable Main rectangle used by maximized widgets, including expansion, viewport/region resizing and fractional DPR.
- Share the ordinary card border, radius and clipping without invoking widget maximize or persisting an editor placement; retain the official editor and shared document session.
- Add measured Electron comparisons against real maximized Notes in both themes, narrow/wide windows, Sidebar/Bottom states and Main expansion, with dirty-buffer, exact save/layout bytes and maximize/restore regressions.

## [0.1.0-alpha.37] — 2026-11-13

- Introduce essential first-party Files & Editor with one selected UTF-8 file, shared editable session, direct Editor mode and explicitly placed Main editor widget; no public SDK or dependency changes.
- Add fixed window/main-frame-bound native selection, save and release with revocable opaque handles, 1 MiB bounds, exact content/identity checks and BOM/newline preservation.
- Retain drafts on conflicts and failures; coordinate replacement/native close with Save/Discard/Cancel. Document sibling-replacement Windows ACL/metadata limits and deferred unsaved crash recovery.
- Preserve workbench/plugin lifetimes and layout bytes across modes; add pure/native-boundary and Electron document smoke to Windows CI.

## [0.1.0-alpha.36] — 2026-11-13

- Enable the host-assigned experimental Main presentation pilot for real Workspace Essentials Notes, reusing four-edge Docked/Overlay, free floating, compact strips, sizing and constrained-window adaptation.
- Restore Notes' saved Normal geometry independently of panel preferences and plugin data. Refuse grouped presentation changes and require explicit Normal before regional transfer, retaining atomic transactions and existing persistence formats.
- Keep presentation-only Edit confirmations from adopting viewport/catalog projection; support Enter/Space on existing compact panel and splitter controls.
- Add installed-package presentation smoke in both themes at DPR 1 and simulated 1.25 to the presentation/desktop CI chain; retain Essentials and timestamp-based Time Tracker continuity controls.

## [0.1.0-alpha.35] — 2026-11-13

- Add per-profile Developer Mode, disabled by default, with native-folder loading from the original built source and explicit reload through bounded in-memory snapshots.
- Keep installation/data UUIDs distinct from accepted code generations; atomically accept reloads, revoke stale channels, replace Workers once, and preserve confirmed data and workbench/recovery identities.
- Pause external sources when Developer Mode is off, verify accepted content on resume/restart without recovery-copy fallback, and retain source files on unregister.
- Link byte-identical alpha.34 managed copies to their original folders while retaining their recovery copy; preserve scoped signed-file verification/adoption and legacy compatibility.
- Flush host input drafts before lifecycle changes, defer unsaved pilot edits, and offer deliberate recovery after activation failure. Add focused unit, interruption and Windows Electron scenarios.

## [0.1.0-alpha.34] — 2026-11-13

- Add a bounded, domain-separated Ed25519 file envelope and offline signing tools for the first-party Workspace Essentials pilot, without dependencies or manifest/API changes.
- Verify a native-selected immutable snapshot before confirmation; install disabled or adopt a byte-identical legacy installation with its UUID, enabled preference, ordinary data and workbench references preserved.
- Atomically commit a managed signed-snapshot reference, reverify trust/content on startup, retain recoverable failures without legacy fallback, and preserve installation-bound data revocation.
- Pin the independently verified owner-authorized Ed25519 public key only for Workspace Essentials. Keep disposable roots in injected test instances/a separate test build, and support an owner-signed package smoke against the normal production build.

## [0.1.0-alpha.33] — 2026-11-10

- Synchronize the native group smoke with actual selected-tab state before reading inert content or comparing persisted groups after restart.
- Exercise pending preference writes under a controlled Web Lock; preserve exact active-tab, identity, order and restart assertions without changing runtime behavior.

## [0.1.0-alpha.32] — 2026-11-10

- Keep every widget body visible and mounted but inert to mouse/keyboard input throughout Edit layout, including full/compact plugin surfaces, host fixtures and grouped members in all regions.
- Route body focus to a usable layout control while keeping headers, tabs, grouping, navigation and transaction controls available even when the options panel is closed.
- Preserve accepted normal drafts/saves, local identities, Workers and background timing; restore content interaction after Conclude or Cancel without remounting.

## [0.1.0-alpha.31] — 2026-11-10

- Animate the existing compatible widget/group frame between its projected normal rectangle and usable Main using shared frame motion and theme timing.
- Keep Main peers visible behind a sharp raised frame with a subtle Main-only transition blur and input guard. Preserve mounted content, tabs and Workers.
- Reverse interrupted transitions from their actual on-screen rectangle, follow viewport changes, clear on Edit/unavailability and respect reduced motion without persisting presentation geometry.
- Add bounded native window/viewport conversion diagnostics and an isolated resize probe while retaining the complete desktop path and original tolerance.

## [0.1.0-alpha.30] — 2026-11-10

- Extend compatible Normal tab groups to Sidebar Home/custom bars and Bottom with regional aggregate minima, stable content identities and ordinary placement.
- Partition group transfers by destination eligibility in one atomic layout intention. Preview moving/staying counts, retain relative order and active tabs, select compatible frame hosts, and refuse illegal partitions or insufficient room.
- Preserve regional groups through history, restart and included Bottom compositions. Keep Sidebar composition scope width-only and older Main group snapshots readable without startup writes.
- Synchronize native drop/composition probes with settled host tracks and the observed flight/reveal lifecycle, retaining strict capture, duration and geometry assertions; retain bounded activation and presentation diagnostics.

## [0.1.0-alpha.29] — 2026-11-10

- Extend shared alignment to active individual resize edges and corners, holding opposite edges fixed. Add policy-clearance spacing candidates on both axes, including diagonally separated widgets, with distinguishable measured gap guides.
- Retain deterministic 7px/14px hysteresis, regional axes and the existing bounded reflow/settlement fallback. Pair dividers and region splitters retain their independent behavior.

## [0.1.0-alpha.28] — 2026-11-09

- Group the three compatible Workspace Essentials Main widgets into a single bounded frame with independent host/member eligibility. Dedicated header targets support drag or click/focus selection; Edit supports reorder, atomic detach, history and checkpoints.
- Persist nested versioned membership, order and active tab through the existing layout/composition codec. Preserve each actual view, content DOM and plugin Worker across tab switching; maximize the shared frame transiently with its tabs intact.
- Keep aggregate member minima in the existing freeform solver. Too-small targets and detach without room refuse atomically; convert grouped frames to empty format reservations only after explicit separation. Older layouts remain readable without startup writes.
- Establish the compact-panel precondition before the presentation smoke samples Sidebar transitions. Native pointer evidence shows the preceding overlap probe can enter the Floating strip; preserve geometry assertions and hover behavior rather than treating an intended reveal as a sizing failure. Synchronize splitter probes with the preceding storage command and native target actionability, retaining capture assertions and bounded evidence.

## [0.1.0-alpha.27] — 2026-11-09

- Show edge/center alignment guides during Normal Main drag in Edit, with 7 CSS-pixel entry, 14px release and deterministic ties. Resolve candidates and snap validation together in the shared freeform engine, retaining the ordinary solver result and operation budget when snapping fails.
- Keep guide paint/pointer integration in the renderer and clear feedback at invalidation/cancel/drop. Preserve resize, Sidebar insertion, Bottom, settlement, history and saved-layout paths.
- Wait for initial workbench readiness before the maximize smoke's first resize/settlement, correcting the alpha.26 Windows CI driver precondition without changing maximize behavior or assertions.

## [0.1.0-alpha.26] — 2026-11-09

- Add optional host-owned Main maximize/restore to Workspace Essentials Normal surfaces. One transient surface fills usable Main through the shared viewport frame projection; peer content/Workers stay mounted, Sidebar/Bottom/window chrome stay accessible.
- Preserve saved geometry bytes, normal viewport projection and Docked/Floating behavior. Restore on entering Edit or target unavailability; controls support ordinary focus and keyboard activation.

## [0.1.0-alpha.25] — 2026-11-09

- Add an independently installable trusted-local Time Tracker with one timestamp-based timer and a shared local report of daily totals and paginated sessions. Explicit placement supports Main, Sidebar and Bottom; compact summaries retain start/pause controls.
- Persist running start and stable completed interval identities through existing revisioned API 2 data. Reconcile lost acknowledgements on retry without duplicating intervals or replacing divergent/corrupt data; retain activation-local pending changes on failure.

## [0.1.0-alpha.24] — 2026-11-09

- Enable existing Workspace Essentials notes, checklist and saved prompts in Bottom through host placement policy, with compact selection/read-only text previews and checklist toggles at the useful 105px minimum. Keep full editors in Main/Sidebar and scratch Main-only.
- Reuse the installation, view/model identity, existing API 2 publications and revisioned data; no reinstall, manifest migration or additional plugin authority.
- Adapt compact Bottom heights to the Sidebar minimum on ordinary transfers while retaining exact-slot validation. Require the focused Sidebar smoke to observe the exact confirmed note on disk before reloading, rather than a preceding New acknowledgement plus a pending local draft.

## [0.1.0-alpha.23] — 2026-11-09

- Synchronize the archived-bar desktop smoke with the stable popup grip before measuring pointer coordinates. Assert actual hit target, pointer capture and rail drop admission while preserving same-ID and ordering checks; no product behavior changes.

## [0.1.0-alpha.22] — 2026-11-09

- Stack Sidebar widgets from the existing top inset in Home and custom bars, preserving individual heights, usable width, normal gaps and vertical scrolling.
- Preview drag insertion and commit stable per-bar ordering on release; keep additions, removals, resizing and eligible moves packed within the existing Edit/checkpoint/history transactions.
- Derive older Sidebar ordering from saved vertical positions without startup writes, retaining the existing guarded layout save and recovery format.
- Enable host-owned Main/Sidebar eligibility for installed Workspace Essentials notes, checklist and prompts, with responsive text controls; scratch remains Main-only. No plugin API, installation identity or clipboard changes.

## [0.1.0-alpha.21] — 2026-11-09

- Add the independently built first-party Workspace Essentials trusted-local package: titled notes, scratchpad, ordered checklist and saved prompts, explicitly placed in Main through the existing plugin flow.
- Opt in to API 2 literal text fields/lists/actions, validated owning-widget events and user-initiated host clipboard writes. Keep the exact API 1 facade and Counter/Pulse behavior.
- Persist bounded, versioned ordinary plugin data separately from layout/preferences using installation-bound, revocable activation channels, serialized revision-checked writes and atomic replacement. Preserve malformed bytes, confirmed data and pending text on failure.
- Retain recoverable data on view removal, disable and uninstall; fresh installations cannot inherit it by claiming a manifest ID. Add focused boundary/failure tests and an independent disposable-profile pilot smoke before the existing desktop chain.

## [0.1.0-alpha.20] — 2026-11-09

- Retire the seven synthetic host widgets from normal startup, widget selection and built-in composition restoration. Keep empty regions and installed-plugin placement available.
- Validate older layouts before retiring demo references into a bounded, typed recovery archive; preserve plugins, custom bars, saved compositions and original bytes until explicit confirmation. Saved widget associations cannot reactivate demos.
- Isolate synthetic geometry fixtures in disposable test profiles, retaining four-edge Docked and Floating coverage. Add fresh/alpha.19 upgrade, restart, composition and reset regressions.

## [0.1.0-alpha.19] — 2026-11-09

- Extend host Main presentation capabilities to Panorama, Fila de trabalho, Propriedades and Atividade. Select mode and edge as one Edit intention, with anchored edge occupancy guarded at selection, restoration and persistence boundaries (Issue #11).
- Arrange four simultaneous anchored edges with full-width horizontal corner ownership and immediate side-span updates. Both compact strip types reserve fixed thickness plus clearance; only expanded Docked replaces its reservation and offers resizing. Fit reservations together, clamp preferred extents and temporarily collapse in reverse top/bottom/left/right priority without saving adaptation.
- Add four-edge Floating hover reveal and a movable free trigger with bounded panel geometry, focus/menu retention and transient pointer previews. Keep compact edge strips fixed and preserve mounted view/model identity and independent Sidebar/Bottom behavior.
- Route every widget through shared regional measurement, frame projection, clipping and motion. Follow native Sidebar CSS-track frames before paint without competing panel position transitions, and keep Main frames/strips below the floating Sidebar for paint and pointer hit testing.
- Return to Normal at the exact current expanded rectangle, freezing legal visible Normal peers before releasing space; refuse conflicts atomically. Keep mode, geometry, checkpoints and undo/redo together.
- Read legacy bottom-only and absent presentation data, write nested presentation v2 in the existing guarded envelope v2, and cover migration, geometry, rejection and disposable-profile desktop interaction. Physical Windows and owner visual acceptance remain pending.
- Restore the decorative Sidebar rail divider's 12px top inset from the approved V1.141 reference; preserve its bottom inset, theme opacity/fade, clipping, visibility and pointer behavior in docked/collapsed/hover states.

## [0.1.0-alpha.18] — 2026-11-08

- Move the Properties presentation selector into the widget's Edit controls beside remove, showing the selected name in a compact dropdown with localized Normal/Encaixado/Flutuante options and host region capabilities (Issue #11).
- Give Docked an independent Bottom-style click/drag edge, guarded height confirmation and reversible constrained-window adaptation; keep preferred height and explicit collapse durable, leaving a visible collapsed bar above the independent Bottom.
- Reveal full-Main-width Floating through a persistent full-width 31px collapsed bar in lower Main with Sidebar timing and popup retention. Keep hover transient, legacy Normal visible and all content mounted through presentation changes.
- Update disposable-profile presentation smoke for local controls, gestures, restart, compatibility, English labels and both themes. Synchronize pointer tests with completed drag pictures and preserve bounded diagnostics across reloads without masking original failures. Physical mouse/DPI and owner visual acceptance remain pending.

## [0.1.0-alpha.17] — 2026-11-04

- Give the host Properties view visible mouse controls for Normal, bottom Docked and bottom Overlay, explicit collapse/reopen and preferred panel height. Keep its content mounted and its Normal slot recoverable; no terminal process or plugin capability is added (Issue #11).
- Persist identity-bound presentation preferences in the existing guarded workbench key using envelope v2; read alpha.16 v1 documents with Normal/open defaults. Preserve expected-byte/lock, quota and recovery safeguards and integrate intentions with Edit checkpoints/history without extending composition records.
- Temporarily reduce Docked height, then collapse when panel and Main minima cannot fit; restore the explicit open preference and preferred size when space returns. Keep Overlay layout-neutral and Bottom/Sidebar independent. Main geometry editing resumes in Normal, preserving the reserved Normal scene during panel previews.
- Add codec, failure, composition and geometry tests plus disposable-profile Electron restart/mouse coverage for presentations, both themes and simulated DPR 1.25. Physical owner assessment remains separate.

## [0.1.0-alpha.16] — 2026-11-02

- Compare the native About-dialog version with canonical package.json in the existing correction smoke instead of the hardcoded alpha.14 expectation exposed by alpha.15 CI (Issue #36). Retain strict equality and the complete smoke; no runtime behavior or dependencies change.

## [0.1.0-alpha.15] — 2026-11-02

- Reconcile current product, architecture, development and validation documentation with the integrated workbench, continuous geometry, current chrome, scoped composition restoration and normal-mode paired resize; retain historical migration contracts and acceptance boundaries (Issue #36).
- Distinguish host metadata from the restricted local plugin SDK, layout persistence from plugin-owned data, and synthetic UI from functional IDE/account/native tools.
- Carry the selected shadcn/ui source and individual external-code adoption gate into minimal stable guidance, and separate the recorded Windows/Linux direction from current Windows validation and absent distribution.
- This is an independent documentation/version-metadata increment. No application runtime, dependency graph, permission boundary, CI configuration or product feature changes.

## [0.1.0-alpha.14] — 2026-11-01

- Save new compositions as format plus widget associations, with explicit Main/Bottom scope and optional Sidebar width only. Allow opting into logically collapsed panels using their remembered or checkpointed dimensions; retain legacy format-only records and checkpoint/storage safeguards.
- Restrict restoration and preset chrome patches to included components, preserve omitted regions and Sidebar visibility/navigation, and restore included Bottom height and visibility atomically.
- Report accepted reserved-slot moves as successful instead of retaining the internal gesture rollback message. Extend shared Bottom reservation and native pointer regressions while preserving the approved landing motion and regional highlight.
- Advance the app version for each newly delivered application-source batch, including corrections pending acceptance, while keeping local iterations within one target and historical versions unchanged.

## [0.1.0-alpha.13] — 2026-10-30

- Replace the old shell with React workbench presentation sourced from the approved V1.141 design packet, retaining the continuous placement engine and App-owned plugin runtime. Add the context bar, user rail, editor dock, real plugin inventory manager and host composition/catalog surfaces.
- Introduce a separate bounded host workbench envelope with qualified type/model/view identities, independent bar memberships/positions, saved compositions and explicit legacy adoption. Keep historical layout bytes read-only and retain Web Locks, byte CAS and epoch cancellation.
- Add editing checkpoints, Conclude, whole-intention session history and a distinct bilateral resizePair command. Keep transient format slots outside persisted executable identities.
- Fit released viewport space continuously without changing saved preferences; preserve fixed clearance and expose real geometric feasibility consistently in catalog destinations and drag targets.
- Add only the owner-authorized fixed minimize/maximize/close bridge, guarded by the exact main-frame origin and argument validation, with no plugin SDK expansion.
- Apply the owner-approved correction packet: responsive native content at 180px Sidebar/125px Bottom, fourteen custom active bars with preserved legacy twenty-bar documents, short-click rail selection, scoped icons, divider, shared scroll state, nested menus, dialogs and composition thumbnails/markers.
- Fill reserved slots with exact validated geometry, distinguish catalog moves from new presences, preserve swap selection and include reversible host metadata/models in session history. Keep library-only actions outside format pending state and retain transaction/CAS failure recovery.
- Correct drag landing by giving the top-layer picture sole motion ownership of its active view through the 240ms position/size flight. Resolve visible composition reservations before ordinary region drops, sharing exact-slot validation with click-to-fill, preserving source associations/history and reusing normal slot hover alongside the existing region highlight.
- Supply bounded in-memory notifications from native plugin lifecycle events, with read/filter/dismiss/clear states, and extend disposable Windows Electron coverage. Project location stays explicitly unavailable until an authorized native project state exists.

## [0.1.0-alpha.12] — 2026-10-16

- Settle actual widget geometry and size preferences after each completed pointer gesture and discrete development keyboard action. Keep held-pointer reversal, per-gesture cancellation, global Cancel and explicit-only persistence; accept existing freeform v1 files without reviving stale compression preferences.
- Preserve exact active resize anchors through direct-preview projection, native scrollbar entry/removal and scroll clamping. Measure native scrollbar reservation, share the existing solver budget across transition passes, and add per-frame logical/DOM traces at DPR 1/1.25.
- Restrict experimental widget-layout Tab stops, arrow shortcuts and focus outlines to the actual Vite development renderer. Preserve production pointer editing and native form/control/splitter navigation with mode-specific desktop regressions.
- Correct live multi-widget reflow with contact pruning, deterministic constrained-first fallback, reduced finite search budgets and frame-coalesced pointer updates. Allow minimum-size narrow widgets to reach adjacent free space without distant-hole search.
- Make horizontal expansion Main-only and content-dependent. Use one vertical Sidebar scroll owner; enforce finite, non-scrolling Bottom with explicit infeasibility recovery and compact eligible fixtures retaining all text.
- Set provisional requested/minimum Sidebar width to 230px and Bottom height to 120px, preserving maximum caps, safe viewport clamps and collapse restoration. Distinguish the existing 15px status strip with a subtle border and tone.

- Replace active cell-grid placement with one CSS-pixel freeform engine in Main, Sidebar and Bottom (Issue #29). Preserve continuous pointer input, local pushing, boundary compression, preferred-size recovery and bounded contact rearrangement; retain grid codecs/tests as historical recovery.
- Add typed pixel minima/defaults/maxima, region eligibility and axis constraints. Main edits both axes, Sidebar follows inner width and Bottom follows inner height. Eligible fixture transfers retain mounted content; insufficient minima reject safely.
- Default to bounded, reversible source-derived viewport projection. Persist optional horizontal expansion independently; occupied content owns its finite extent with no right-world padding. Use one 15px inset and 10px inter-widget clearance, ordinary accessible region scrolling and no stationary frame/overlay scrollbar.
- Add complete Sidebar/Bottom collapse with accessible reopening, requested-size restoration and keyboard/capture cancellation; retain sizing caps and reserve an independent empty 15px status strip.
- Introduce independently validated freeform v1 persistence, historical preview choices, explicit Save/Cancel, byte-conflict detection and same-origin Save serialization. Never rewrite historical keys or layout positions on viewport/region/configuration changes. Keep App-owned trusted Workers and stateful offscreen fixtures mounted.
- Add continuous geometry/projection/negative-storage tests and disposable Windows interaction/region/migration/plugin smoke with DPR 1/1.25 coverage. Physical DPI and final owner visual acceptance remain separate.

## [0.1.0-alpha.11] — 2026-10-09

- Add the default experimental Horizontal — 10 linhas engine beside the independently selectable alpha.10 responsive engine (Issue #28). Size square cells from complete Main height, with a single fixed 15px viewport frame and a non-reserving 4px scrollbar inside its bottom edge.
- Bound horizontal extent by occupied widgets, support finite coordinates beyond column 24, contract unused space and add scroll-aware pointer/keyboard edits with bounded edge extension. Reuse collision push/compression/ranking through an isolated domain adapter; preserve responsive projection and validation.
- Isolate versioned horizontal persistence and explicit Save/Cancel/recovery/concurrent-write checks from old v1/v2 bytes. Keep mode selection session-only, reject switches during editing and retain shared theme preferences independently.
- Keep fixture components mounted across scroll/mode changes, skip offscreen painting with content-visibility and preserve the separate Counter/Pulse runtime. Add independent geometry, scrolling, persistence, interaction and synthetic paint evidence in disposable profiles; both engines remain pending owner visual comparison.

## [0.1.0-alpha.10] — 2026-10-09

- Correct avoidable Main bands in this unaccepted target (Issue #24): jointly resolve feasible square-cell pitch and both topology axes, with continuous coverage recovery for constrained and recently edited sources. Add independent 1480×740 coverage witnesses, unchanged one-pixel budgets and repeated disposable maximize/Edit/Save/region/edge-placement journeys; retain warned mathematically constrained margins and pending owner evaluation.
- Preserve spatial composition during native window and region resizing (Issue #24): fit source-derived intervals with mandatory separation, intentional gaps and edge affinity; compress eligible spans before moving neighbours, without viewport-only free-slot packing.
- Replace aspect-ranked density jumps and history-dependent caching with continuous pixel pitch and deterministic exact-measurement projection. Preserve square cells, permanent centering, declared minima, preferred-size metadata and unchanged explicit Save/Cancel/storage semantics; constrained compositions may retain larger warned margins.
- Add sanitized left/mirrored/dense/gap/recent-edit reproductions, independent one-pixel continuity/order oracles, before/after geometry evidence tooling and disposable saved/draft desktop resize coverage. Keep the approved direct collision solver, region caps, plugin authority and Electron boundaries unchanged. Owner visual acceptance remains separate.

## [0.1.0-alpha.9] — 2026-10-09

- Require current template loading, completeness review and automatic delivery of a full copy-ready Codex contract when no direct executor call is available (Issue #27). Identify one root contract per Target Version, respect discussion/record-only requests and inherit canonical policies with proportional task detail.
- Route approved implementation from PROJECT_GUIDE and add a fresh-conversation acceptance specification, explicitly distinct from an executed model-behavior test or changes to ChatGPT website Project Instructions.
- Reconcile agent, profile and product guidance with the responsive integer square-cell Main grid, permanent centering and existing trusted experimental local plugin runtime; retain historical context, future untrusted-plugin gates and standing Git/security boundaries. No application behavior changes.

## [0.1.0-alpha.8] — 2026-10-09

- Bound session-only Sidebar/Bottom resizing by live Work Area measurements: trial caps of min(300px, 20% width) and min(180px, 25% height), further reserving existing Main space (Issue #26). Keep requested initial sizes 215px/43px and normal minima 160px/43px; relax minima safely when necessary.
- Centralize sizing and keyboard steps, expose effective ARIA bounds, retain requests across temporary viewport reductions and restore the original request/capture state on cancelled gestures or Work Area resize. Preserve independent splitters, Sidebar overflow, centered square-cell Main projection, persistence and Electron/plugin boundaries.
- Add policy and disposable desktop regression coverage for bounds, keyboard/Shift, pointer cancellation/capture, narrow windows and reversible viewport/region changes in both themes and DPR 1.25. Trial dimensions remain pending owner visual evaluation.

## [0.1.0-alpha.7] — 2026-10-08

- Replace the continuous Main editor with an original GeppIO-owned, bounded integer grid: 12×8 reference composition, responsive columns AND rows, square cells, symmetric provisional gutters and no Main scroll (Issue #24 corrective contract).
- Redistribute widgets from stable saved/edit sources using relative anchors and feasible bounded packing; preserve preferred sizes before temporary compression. Aspect bands and projection caching stabilize free window/splitter resizing. Viewport changes preserve v1/v2 bytes; explicit Save commits the visible arrangement and bounds, while Cancel restores the saved source.
- Always center the Main grid; remove the user-facing alignment debug switch and its state (Issue #24 corrective continuation). Keep laboratory/import/presentation controls in Settings/Development and independently resize Sidebar/Bottom in CSS pixels.
- Add deterministic push, boundary compression, preferred-size relocation and bounded multi-widget search with no gravity, eight resize directions, stable gesture reversal and Save/Cancel.
- Introduce validated grid schema v2 in a separate key. Convert v1 read-only, preserve its original bytes, block failed conversion recoverably and require explicit recovery preview/Save; retain profile migration, plugins and native protections.
- Separate workbench, grid rendering/gestures/transactions, pure geometry/occupancy/reflow/schema/storage, Settings and styles by responsibility. Add integer geometry, persistence and disposable Windows interaction coverage.

## [0.1.0-alpha.6] — 2026-10-08

- Add GeppIO-owned bounded continuous Main reflow: live collision chains, displacement before constrained adaptive shrinking, deterministic bounded search and non-destructive rejection (Issue #16; investigation #10).
- Replace the bottom-right resize icon with eight transparent directional edge/corner zones, anchored opposite edges and keyboard resizing; roll back the entire gesture on Escape, cancellation or lost capture.
- Preserve schema v1, Smart Guides, Save/Cancel, trusted fixtures/plugins and Electron boundaries; add geometry and disposable Windows desktop interaction coverage. Cross-region movement remains separate.
- Correct the unaccepted alpha.6 Windows layout UX under Issue #16: provisional 10 CSS-pixel geometry gaps, gesture-aware local reflow with same-axis neighbour compression before lateral resize escape, and resize alignment/size/clearance guides. Normalize touching legacy v1 only in a reversible edit preview, block insufficient-gap Save, and retain the target/security/plugin boundaries; Motion polish remains deferred.

## [0.1.0-alpha.5] — 2026-10-08

- Align active repository references and standing Git synchronization policies with the owner-renamed rabrunos/GeppIO repository (stable GitHub ID 1409287329), retaining the original Issue #22 authorization scope and safeguards.
- Update documentation and future metadata command examples; preserve accepted alpha.4 history, runtime identity, profile recovery and existing security protections.
- Add a focused repository-reference gate and negative regression cases without new dependencies or application behavior changes.

## [0.1.0-alpha.4] — 2026-10-08

- Adopt GeppIO display identity and geppio package, protocol, bridge, environment and developer automation namespaces (Issue #6); retain rabrunos/Geptor as the GitHub repository.
- Copy bounded legacy profile storage and installed plugin packages/preferences only into an absent destination, retaining the original and a local-storage backup.
- Transfer validated layouts/themes between Chromium origins in hidden sandboxed recovery windows; preserve existing destination and corrupt bytes, without expanding the renderer bridge.
- Add disposable profile, origin-transfer, repeat-launch, corruption and security tests in production and development desktop smoke.

## [0.1.0-alpha.3] — 2026-10-07

- Apply the owner's standing commit/push authorization to completed, validated Geptor Issues, with explicit task overrides and reviewed origin/main synchronization.
- Keep workspace-write/on-request, select automatic approval review and enable sandbox network access under the owner's updated project preference; preserve technical boundary approvals.
- Strengthen repository checks and negative tests for active sandbox, approval, reviewer and network defaults; no runtime or global settings changes.

## [0.1.0-alpha.2] — 2026-10-07

- Add workspace VS Code launch/validation tasks and recommended Task Buttons shortcuts, with watched development and build-before-preview behavior.
- Load independently built trusted local plugin packages through a bounded managed directory and versioned manifests.
- Add Settings > Plugins with directory installation, persistent enable/disable, removal and explicit runtime failures.
- Run plugin logic in disposable Web Workers with activate/dispose, declarative widget messages and lifecycle timeouts.
- Add independent counter-widget and background-pulse examples and plugin boundary/lifecycle/desktop tests.
- Preserve bundled fixtures and the Electron security baseline; no untrusted-plugin isolation or advanced UI/permission broker is claimed.

## [0.1.0-alpha.1] — 2026-10-07

- Start a new Windows-first Electron/TypeScript/React workbench from scratch.
- Add fixed header, peer regions, ten synthetic widget fixtures and a continuous Main layout laboratory.
- Add explicit edit/apply/cancel, optional alignment guides, provisional collision rejection and local layout persistence.
- Demonstrate docked/overlay presentation and visual theme tokens without loading plugins.
- Materialize the selected BootCrate method for ChatGPT, GitHub Issues and local Codex.
- Add bounded native surface, pure negative tests, local validation commands and Windows CI configuration.
- Migrate strict dependency and version-scoped build-script policies to pnpm 11 settings and include the initial registry-resolved lockfile.
- Fix desktop-smoke environment types and browser-global shadowing; clarify direct Node setup commands and project doctor invocation.

This is a source foundation, not a public release or a declaration of Windows smoke acceptance.
