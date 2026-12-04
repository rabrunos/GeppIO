# GeppIO native host

The Rust + upstream GPUI host that replaces the Electron application screen by screen. The Electron application stays runnable as the behavioral reference. Decisions are in [Stage A](https://github.com/rabrunos/GeppIO/issues/73). Delivery is in [Stage B](https://github.com/rabrunos/GeppIO/issues/74) and, toward full parity, [Stage C](https://github.com/rabrunos/GeppIO/issues/75).

## Crates

| Crate | Responsibility | May depend on |
| --- | --- | --- |
| `crates/geppui/board` | GeppUI Board (crate `geppui-board`), pure Rust, testable headless. A consumer's board of areas, each with an arrangement (free, a vertical stack or a horizontal stack) and its own gap, inset, scroll axis, widget budget, acceptance rule and feature toggles (alignment guides, reflow, snapping, horizontal expansion). Computes clearance, validity, candidate rectangles, bounded reflow, alignment guides, settlement, viewport projection and transfers between areas with their refusal reasons. Keeps whole-intention history and edit transactions (committed, draft, checkpoint, gestures) over a consumer document. Knows no regions, bars or persistence; re-exported by `geppui` as `geppui::board`. | Nothing (`std` only) |
| `crates/geppui/components` | Independent component library (crate `geppui`): both theme token tables, device-pixel snapping, CSS→GPUI conversions, per-glyph letter spacing, icons, interruptible CSS-style motion, reduced motion, button and icon button with keyboard focus rings, a segmented control whose sliding indicator carries an accent copy of the labels (toggle buttons with pressed state, focus rings, Enter/Space, ←/→), text action and dialog buttons, text field (caret, selection, clipboard, IME), switch, checkbox, select, popover (below, rail and point placements, arrow-key menus), menu item, dialog, scroll area (with thin and two-axis variants), dashed outline and toast. The Board component (`board_view`) draws a `geppui-board` board's areas and runs their gestures (edit chrome, lift and picture, drop zones, guides, flights, FLIP, edge scroll, keyboard move) over a model the consumer supplies. Knows nothing about GeppIO. | `gpui`, `geppui-board` |
| `crates/geppio-core` | Pure Rust model, testable headless: shell geometry and region limits; the App registry and the app switcher's pin rules (`apps::pins`); the three regions configured as GeppUI Board areas (Main free and expandable, Sidebar a vertical stack, Bottom a horizontal stack, with their gap, inset, scroll axis, budget and acceptance) for layout reflow, alignment guides, settlement, freeform projection and transfers; the workbench model, commands, the undo history (the board's, 256 intentions) and `EditSession` (edit transactions, bar commits, previews, layout import, compositions and format slots); compositions and portable recipes; the `geppio:workbench:v1` codec; the session notification model; the Git pilot's parsers, labels and side-by-side comparison (`git`); `terminal` (the terminal's phases, labels, limits, shell, arguments, environment and key encoding); `digest` (SHA-256, for the draft recovery file's record hashes); `document::groups` (the two editor groups, the tab arrangement, the session's focus, close, send and merge decisions, the "Organizar abas" menu and the divider geometry); `document::recovery` (the `draft-recovery.v1` codec and slot policy, the recovery coordinator, the editor's debounce and phase machine, and the recovery control's texts); `search` (project search and Quick Open: budgets, literal matching with UTF-16 columns and snippets, the read-only traversal over an injected file system, the search and inventory jobs, pages, ranking and texts). No GPUI, no window, no I/O. | `geppui-board`, `similar` (the comparison's line and character diff), `regex` (the search's escaped literal matcher, the version GeppUI's find uses), `std` (`serde`, `serde_json` allowed) |
| `crates/geppio` | The desktop app: frameless window, main screen composition, region state, preferences, languages, the title bar (project chip and menu, app switcher and its "Aplicativos" list) and its panels (profile, Settings, notifications, plugins), rail bars and their library, edit mode with the widget catalog, the composition library and demo widgets, GeppIO Code (Explorer, documents, Git, project search and Quick Open over the Explorer's grant in `search_fs.rs`, and the shared floating windows in `floating.rs`) with the documents in two editor groups with draft recovery copies (`draft_fs.rs`), the terminal (a kernel32 ConPTY session in `platform.rs`, the only FFI file; `alacritty_terminal` for the grid and parser only), and two read-only OS queries (reduced motion, display language). Git runs only as the fixed, isolated `git.exe` on a private copy of `.git` ([Git](../docs/architecture/git.md#native-host--alpha116)). | `geppui`, `geppio-core`, `gpui`, `gpui_platform`, `serde`, `serde_json`, `alacritty_terminal` |
| `examples/geppui-consumer` | External consumer with its own lockfile, using only GeppUI's public API: controls (a segmented control included) and a Board demo with its own areas (a free area and a vertical stack). | `geppui` (path), `gpui`, `gpui_platform` |

`tools/check-modules.ts` enforces these directions, a single git source (`zed-industries/zed` at `610ea4b8de1c6e887f03563f067278002f41256e`, Zed v1.30.2), exact registry pins, no `[patch]` and committed lockfiles. `tools/check-repo.ts` checks that `[workspace.package].version` equals `package.json`.

## Toolchain and commands

Install Visual Studio Build Tools with the C++ workload and the Windows SDK (`rc.exe`; `fxc.exe` for release shaders) and rustup. `rust-toolchain.toml` selects Rust 1.98.1 MSVC. Set `CARGO_NET_GIT_FETCH_WITH_CLI=true` if the first GPUI fetch (about 1.2 GB of Zed history) fails through libgit2.

From `native/`:

```powershell
cargo test --locked --workspace
cargo deny --locked check -W unmaintained   # cargo-deny 0.20.2
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo build --locked --release -p geppio
cargo run --locked -p geppio
```

The external consumer builds from `examples/geppui-consumer` with `cargo build --locked --target-dir ../../target`.

## Differential tests

`geppio-core` and `geppui-board` are a port of the TypeScript reference model; the layout calculation of `geppio-core` runs on `geppui-board`. `crates/geppio-core/tests/differential.rs` replays fixtures that `tools/native-fixtures.ts` computes with the TypeScript modules (`node --experimental-strip-types tools/native-fixtures.ts` regenerates them; `tests/native-fixtures.test.ts` fails when the committed fixtures drift). The codec uses a project-owned JSON reader and writer so that numbers round-trip and print exactly as `JSON.parse`/`JSON.stringify`. Two native limits differ from JavaScript: unpaired UTF-16 surrogates are rejected and nesting stops at 128 levels.

## Data

The app keeps its own profile in `%APPDATA%\geppio-native`. It never reads or writes the Electron profile (`%APPDATA%\geppio`).

| File | Content | On a corrupt or unknown file |
| --- | --- | --- |
| `preferences.json` | Theme, language (`auto`, `pt-BR`, `en`), center guide, horizontal expansion, the layout name (at most 60 characters), the page zoom level (Ctrl+0, Ctrl+Plus (Ctrl+Shift+=) and Ctrl+-; factor 1.2^level within Chromium's 25%–500%) and `pinnedApps`, the apps pinned beside the Bancada in the app switcher (optional; at most 2 ids of the official registry; missing means `["geppio-code"]`, an empty list pins none; unknown, repeated and `workbench` ids are dropped on read; written only once the person pins or unpins). Region sizes and visibility written by 0.1.0-alpha.104 and earlier move once into a workbench document that still shows the default regions, and stay here until that document is saved with them (a document in recovery waits) | Defaults |
| `workbench.json` | The `geppio:workbench:v1` composition, including region sizes and visibility (`organization.chrome`): written by Save edition, Conclude, bar changes and region changes outside Edit (temporary file, flush, rename; 512 KiB cap). A save first re-reads the file and stops if it changed since it was opened | Recovery, also for an oversized, non-UTF-8 or unreadable file: the file is kept untouched and edit mode stays closed until Settings → "Desenvolvimento e recuperação" opens a preview and Save adopts it |
| `workspace-session.v1.json` | The remembered project ("Lembrar projeto e abas salvas"): the root, up to eight project files with the SHA-256 of their saved bytes (Windows CNG), the active file, dirty marks, languages, selection, scroll and the tab arrangement, with the reference's strict validator: a witness-checked exclusive staging file, sync, rename and read-back | Not restored; the file is kept, and "Esquecer recuperação local" removes it |
| `draft-recovery.v1` (+ `.previous`, `.tmp`) | Draft recovery copies: plain-text copies of unsaved documents (at most 8 records / 8 MiB, SHA-256 per record) written 500 ms after typing stops (2 s at most) through the reference's slot rotation | The previous slot is trusted when the primary is damaged; otherwise the control shows "Falha na cópia local" and "Conferir cópias" |
If `geppio-native` exists as a link or junction, or resolves inside the Electron folder, the app runs without persistence.

## Languages

pt-BR strings are the keys. `assets/i18n/en.json` holds the English catalogue that `tools/native-i18n.ts` generates from the Electron reference (`messages.ts`, `app-messages.ts`); `tests/native-i18n.test.ts` fails when it drifts. "Idioma do navegador" follows the Windows display language. Text without a reference translation stays in Portuguese, as in Electron.

## Title bar

The native host departs from the Electron reference here, on purpose ([Issue #79](https://github.com/rabrunos/GeppIO/issues/79)): a 34px title bar replaces the 46px header and the 50px context bar, so Main, Bottom and the catalog start right below it. The Sidebar keeps a 40px heading inside its own column (docked, peek and floating).

- Left: the product glyph and the project chip (the open folder's name, else the layout name; at most 340px, ending with "…"). Its menu holds the project folder (open or switch, "Ver arquivos", the loose file, close), "Lembrar projeto e abas salvas", the remembered project with its restoration and "Esquecer recuperação local", then the layout's options (rename, copy path, information, export and, while the Bancada shows, the Git, search and reports windows).
- Centre: the app switcher, a group named "Aplicativos": the Bancada (always first), up to two pinned apps (`pinnedApps`) and, while an unpinned app is active, its temporary italic segment. The pill slides in 420ms (`cubic-bezier(0.34, 1.22, 0.52, 1)`), retargets when interrupted, carries the accent labels with it and moves at once under reduced motion. The content switches 300 ms after the click (`SWITCH_DEFER_MS`; immediately under reduced motion): on the release build the slide runs at a median of about 10–12 ms per frame either way. The only slower frames (17–26 ms) fall 230–310 ms after the click, when the pill is already settling within 1px of its target, with or without the deferral. The deferral follows the approved prototype. A switch the guard refuses at the click leaves the pill on the current app; one refused when it runs slides the pill back. The chevron opens "Aplicativos" (every app with "Sempre", "Fixar" or "Fixado"; arrow keys, Enter, Escape back to the chevron). The draft-recovery notice sits beside it on the Bancada. Edit disables both.
- Right: Plugins, "Editar layout" (Bancada only), the bell, a separator and the window controls.
- The rail's foot holds the profile avatar (the account menu opens beside the rail: theme, language, "Sobre o GeppIO") and the Settings gear (pressed while Settings is open) in both experiences; the rail has no theme toggle. The status bar shows the project's Git branch and state at the left while a folder is open.

## Regions

Sidebar and Bottom sizes and visibility live in the workbench document, as in the reference. Outside Edit a splitter, the pin or the active rail bar saves them at once ("Preferência salva."), and recovery refuses the change. Inside Edit they belong to the draft: Edit keeps the Sidebar docked and the Bottom visible, the splitters still resize without collapsing, compositions resize the regions and Cancel restores them. The splitters take focus: ←/→ (Sidebar) or ↑/↓ (Bottom) move 10px, 40px with Shift, Home/End go to the limits, Enter/Space collapse or reopen, Esc reverts and leaving the splitter saves. Esc, losing the window focus and resizing the window cancel a drag. The theme, the center guide, the layout name and the demo properties changed inside Edit are part of the draft too.

## Bars

The rail lists the active custom bars under Home. Bar changes outside Edit are saved at once; inside Edit they are undoable intentions (`EditSession::commit_organization`). The bar form goes through `EditSession::save_bar`: saved at once outside Edit, one undoable intention on the draft inside it. The bar column scrolls, and scrolls by itself at its edges while a bar is dragged. Home has the bar menu with "Editar" only. The library ("Barras salvas") keeps its search, filter and order between openings, archives, restores (a hidden Sidebar opens as a peek) and deletes; in Edit, bars reorder by pointer or Alt+↑/↓ and archived bars can be dragged back to the rail. Limits are 14 active custom bars and 100 saved.

## Compositions

The catalog's Composições tab lists the presets and saved compositions (Favoritas, Salvas). "Formato" deals the current widgets into a composition's cells; "Widgets" restores its saved widgets. Applying the current format again empties its regions into reserved slots, which the catalog fills by click or drop. Library changes (favorites, default, order, delete) are undoable intentions; "Salvar atual" and an import save at once. Export writes a `.geppio-layout.json` only to a new file the user picks, then reads it back; import reads at most 64 KiB from the file the user picks and opens a preview before anything is saved.

## Edit mode

The edit button opens the session and the 480 px catalog. Widgets move by their heading or grip and resize from the edges and corners their constraints allow, with live reflow, spacing guides, drop zones, edge auto-scroll, the Sidebar insertion line and a flight back on cancel; a short click on the grip opens the catalog's move destination. Drops land at the pointer, and a gesture ends on release (also outside the window), on window blur or resize, and when the catalog or the expansion changes. The catalog search is a text field; the destination box names each area's reason; hovering another rail bar for 250 ms during a drag switches to it. Widget content is inert while editing. Undo/redo (buttons, `Ctrl+Z`, `Ctrl+Y`, `Ctrl+Shift+Z`; text fields keep their own) restores whole intentions and waits for a landing drop. Save edition confirms a checkpoint, Conclude saves and leaves, Cancel discards and `Esc` steps back one level (gesture, catalog search, plugin filter, slot choice, destination, session), which is an intentional difference: the reference cancels the whole edit from the search or the destination. Focus returns to the edit button on leave. The widgets are demo fixtures; plugins are out of scope.

## Panels, swap and pairs

Main widgets that allow it can be Docked or Floating from the "Normal ▾" control in Edit. Docked panels reserve their edge of Main; their divider resizes, collapses, opens and closes them, and outside Edit those changes are saved at once ("Apresentação salva."). Floating panels reveal on hover (100 ms in, 280 ms out). In Edit, Ctrl+click selects widgets, and "Trocar widget de {0}" swaps two of them by click or drag. The 10px gap between adjacent widgets is a pair divider, inside and outside Edit: it snaps to the centre with the centre guide on, takes ←/→ or ↑/↓ (2%, 10% with Shift), Home and End, and outside Edit saves on release ("Redimensionamento salvo."). Closed left and right bars stack their title letters (GPUI cannot rotate text).

## Keyboard and accessibility

The Sidebar, the bar form's widget list and Main (while expanded or infeasible) are keyboard-scrollable tab stops, as focusable scrollers are in the reference. Splitters, landmarks and groups carry the reference's names. Tab starts at the title bar and follows the reference's order; dialogs take focus when they open and keep Tab inside. The default menu accelerators of the reference work: Ctrl+0, Ctrl+Plus (Ctrl+Shift+=) and Ctrl+- (page zoom, kept across launches), F11 (full screen), Ctrl+M (minimize) and Ctrl+W (close the window); reload and the developer tools are left out. The GeppUI primitives and the catalog expose roles, names and states through GPUI's AccessKit support.

## Automated comparison hooks

`--geppio-demo-fixtures` turns on the demonstration widgets in their own document (`workbench-demo.json`, first copied from `workbench.json`); without it the first run is empty and stored demo widgets are retired at load, as in the reference. Normal use reads none of the variables below. `GEPPIO_NATIVE_TEST_PROFILE` is accepted only for a `geppio-native-test-*` directory directly under the system temp folder.

| Variable | Effect |
| --- | --- |
| `GEPPIO_NATIVE_TEST_THEME` | `light` or `dark` |
| `GEPPIO_NATIVE_TEST_ZOOM` | Emulated page zoom, e.g. `1.25` on a 100% display |
| `GEPPIO_NATIVE_TEST_SIZE` | Content size in CSS pixels, e.g. `1280x800` |
| `GEPPIO_NATIVE_TEST_REDUCED_MOTION` | `1` or `0`, overriding the Windows animation setting |
| `GEPPIO_NATIVE_TEST_START` | `collapsed` or `peek` |
| `GEPPIO_NATIVE_TEST_FREEZE` | `collapse@0.5`, `expand@…`, `peek@…`, `bottom@…`: frozen clock inside a motion |
| `GEPPIO_NATIVE_TEST_SCRIPT` | `collapse-interrupt`, `collapse-full`, `peek`, `peek-interrupt`, `bottom`, `theme`, `app-switch` (Bancada → GeppIO Code → Bancada through the app switcher, 1s apart) |
| `GEPPIO_NATIVE_TEST_TRACE` | File name of a JSON-lines trace inside the test profile: region motion per frame (with the app switcher's pill as `"pill":[x, width]` from the track's inner edge, and `switch:<id>` events), and the edit state (catalog filters, destination, gesture, focus, frames) whenever it changes, plus panels, pairs and the swap selection, Git (repository, branch name, staged/unstaged/untracked counts, mode, comparison and floating window), the project search (status, counts, results, feedback, window), Quick Open (visibility, status, names, focus) and the floating windows' stack; names only, never paths |
