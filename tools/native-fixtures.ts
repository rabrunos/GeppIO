/** Differential fixtures for native/crates/geppio-core. Every expected value is computed by
 * the TypeScript reference modules imported directly; the Rust integration test
 * (native/crates/geppio-core/tests/differential.rs) must reproduce them exactly. Run with
 * `node --experimental-strip-types tools/native-fixtures.ts` to regenerate. */
import { mkdirSync, writeFileSync } from 'node:fs'
import fsPromises from 'node:fs/promises'
import nodeCrypto from 'node:crypto'
import { syncBuiltinESMExports } from 'node:module'
import nodePath, { join, resolve, win32 } from 'node:path'
import { pathToFileURL } from 'node:url'
import { alignedGesture } from '@geppio/runtime/layout/alignment'
import type { AlignmentLocks } from '@geppio/runtime/layout/alignment'
import { candidate } from '@geppio/runtime/layout/geometry'
import { settleSnapshot } from '@geppio/runtime/layout/settlement'
import { reflow } from '@geppio/runtime/layout/reflow'
import type { Constraints, Direction, Placement, Region, Size, Surface } from '@geppio/runtime/layout/types'
import { CONSTRAINTS, DEFAULT_FREEFORM, constraintsFor } from '../src/geppio/src/shared/freeform/policy.ts'
import { projectRegion } from '../src/geppio/src/shared/freeform/projection.ts'
import { REGION_LABELS } from '../src/geppio/src/shared/freeform/transfer.ts'
import { activePlacements, adoptLayout, constraintsForViews, initialWorkbench, widgetRegistry, WORKBENCH_KEY } from '../src/geppio/src/shared/workbench/model.ts'
import type { Composition, Registry, SessionDraft, SessionSlot, UserBar, WorkbenchSnapshot } from '../src/geppio/src/shared/workbench/model.ts'
import type { InstalledPlugin } from '../src/geppio/src/shared/plugins.ts'
import { parseWorkbench, serializeWorkbench } from '../src/geppio/src/shared/workbench/codec.ts'
import { addWidget, configureBar, deleteBar, fitTargets, moveView, reconcileBarHeights, removePresence, reorderBar, resizePair, swapViews, updateBar } from '../src/geppio/src/shared/workbench/commands.ts'
import { groupTransferPlan, groupWidgets } from '../src/geppio/src/shared/workbench/groups.ts'
import { EditHistory, formatSignature } from '../src/geppio/src/shared/workbench/history.ts'
import { arrangePresentations, changePresentation, panelIds, returnToNormal, validatePresentationEdges } from '../src/geppio/src/shared/workbench/presentations.ts'
import type { PresentationPatch } from '../src/geppio/src/shared/workbench/presentations.ts'
import { writeWorkbench } from '../src/geppio/src/shared/workbench/storage.ts'
import { exportPortableComposition, importPortableComposition, parsePortableLayout, parsePortableText, portableDependencies, resolvePortableWidgets, serializePortableLayout,
  storedPortableComposition } from '../src/geppio/src/shared/workbench/portable.ts'
import { captureComposition, systemCompositions } from '../tests/fixtures/compositions.ts'
import { applyComposition, captureCurrentComposition, compositionChrome, compositionOrder, compositionScene, compositionSlots, favoriteComposition, projectSessionSlot, reorderComposition,
  systemCompositions as presets } from '../src/geppio/src/shared/workbench/compositions.ts'
import { fillReservation } from '../src/geppio/src/shared/workbench/slots.ts'
import type { SlotIntention } from '../src/geppio/src/shared/workbench/slots.ts'
import type { ChromePatch } from '../src/geppio/src/shared/workbench/chrome.ts'
import { COMPOSITIONS } from '../tests/fixtures/grid-compositions.ts'
import { DirectoryStore, ExplorerDestinationExists, ExplorerFailure, explorerFailure, inspectExplorerPath, orderExplorerNodes } from '../src/geppio/src/main/explorer.ts'
import { EXPLORER_LIMITS, safeExplorerName, validExplorerBasename } from '../src/geppio/src/shared/explorer.ts'
import type { ExplorerBridge, ExplorerError, ExplorerNode, ExplorerResult } from '../src/geppio/src/shared/explorer.ts'
import { ExplorerSession, findExplorerChild } from '../src/geppio/src/renderer/src/files-editor/explorer-session.ts'
import type { ExplorerState } from '../src/geppio/src/renderer/src/files-editor/explorer-session.ts'
import type { EditorSession } from '../src/geppio/src/renderer/src/files-editor/session.ts'
import { parseWorkspaceRecord, WORKSPACE_RECOVERY_LIMIT, workspaceMetadataError } from '../src/geppio/src/main/workspace-recovery.ts'
import type { WorkspaceRecord } from '../src/geppio/src/main/workspace-recovery.ts'
import { mapTabArrangement } from '../src/geppio/src/shared/workspace.ts'
import type { TabArrangement } from '../src/geppio/src/shared/workspace.ts'

export const FIXTURE_DIR = 'native/crates/geppio-core/tests/fixtures'
type Kind = 'move' | Direction
const DIRECTIONS: Direction[] = ['n', 'e', 's', 'w', 'ne', 'nw', 'se', 'sw']

/** One JSON document per area: a top-level object whose array members put one entry per line. */
function document(value: Record<string, unknown>): string {
  const lines = Object.entries(value).map(([key, member]) => Array.isArray(member)
    ? `${JSON.stringify(key)}:[\n${member.map(item => JSON.stringify(item)).join(',\n')}\n]`
    : `${JSON.stringify(key)}:${JSON.stringify(member)}`)
  return `{\n${lines.join(',\n')}\n}\n`
}

const demoRegistry = () => widgetRegistry([], true)
const main = (snapshot: WorkbenchSnapshot, expanded = false): Surface => ({ ...snapshot.reference.main, region: 'main', expanded })
const regionSurface = (snapshot: WorkbenchSnapshot, region: Region): Surface => ({ ...snapshot.reference[region], region, expanded: false })
const box = (id: string, x: number, y: number, width = 100, height = 100): Placement => ({ id, x, y, width, height, region: 'main', preferred: { width, height } })

interface Scene { name: string; source: Placement[]; surface: Surface; constraints: Constraints }
function workbenchScene(name: string, snapshot: WorkbenchSnapshot, region: Region, surface = regionSurface(snapshot, region)): Scene {
  return { name, source: snapshot.placements.filter(p => p.region === region), surface, constraints: constraintsFor(surface, constraintsForViews(snapshot, demoRegistry())) }
}
function scenes() {
  const initial = initialWorkbench(true)
  const freeformSurface: Surface = { ...DEFAULT_FREEFORM.reference.main, region: 'main', expanded: false }
  const bottom = structuredClone(initial)
  bottom.placements = bottom.placements.filter(p => p.region !== 'bottom')
  bottom.placements.push({ id: 'chart', region: 'bottom', x: 0, y: 0, width: 700, height: 147, preferred: { width: 700, height: 147 } },
    { id: 'summary', region: 'bottom', x: 710, y: 0, width: 600, height: 147, preferred: { width: 600, height: 147 } })
  bottom.placements = bottom.placements.filter(p => !(p.id === 'summary' && p.region === 'main'))
  const constrained = structuredClone(initial), at = { width: 1000, height: 720 }
  const projected = projectRegion(constrained, 'main', at, false, constraintsForViews(constrained, demoRegistry()))
  constrained.reference.main = at
  constrained.placements = constrained.placements.map(p => projected.placements.find(q => q.id === p.id) ?? p)
  const synthetic: Constraints = Object.fromEntries(['moving', 'a', 'b'].map(id => [id, { min: { width: 100, height: 100 }, default: { width: 100, height: 100 }, max: { width: 800, height: 600 }, resizeX: true, resizeY: true, regions: ['main'], overflow: 'auto', responsive: 'region' }]))
  return {
    initial: workbenchScene('initial-main', initial, 'main'),
    expanded: workbenchScene('initial-main-expanded', initial, 'main', main(initial, true)),
    freeform: { name: 'freeform-main', source: structuredClone(DEFAULT_FREEFORM.placements), surface: freeformSurface, constraints: constraintsFor(freeformSurface, CONSTRAINTS) },
    sidebar: workbenchScene('initial-sidebar', initial, 'sidebar'),
    bottom: workbenchScene('bottom-pair', bottom, 'bottom'),
    constrained: workbenchScene('constrained-1000x720', constrained, 'main'),
    synthetic: { name: 'synthetic-pair', source: [box('a', 200, 0, 200, 180), box('moving', 440, 250, 200, 180)], surface: { region: 'main', width: 800, height: 600, expanded: false } as Surface, constraints: synthetic },
    triple: { name: 'synthetic-triple', source: [box('a', 0, 0, 200, 200), box('b', 400, 0, 200, 200), box('moving', 210, 300, 150, 150)], surface: { region: 'main', width: 800, height: 600, expanded: false } as Surface, constraints: synthetic }
  }
}

interface Script { scene: Scene; id: string; kind: Kind; frames: [number, number][] }
/** Mirrors useInteraction's solve(): every frame starts from the gesture source, carries the
 * previous frame's locks only after a valid result, and never accumulates drift. */
function runScript({ scene, id, kind, frames }: Script) {
  const original = scene.source.find(p => p.id === id)!
  let locks: AlignmentLocks | undefined
  const results = frames.map(([dx, dy]) => {
    const requested = candidate(original, dx, dy, kind, scene.surface, scene.constraints[id]!)
    const aligned = alignedGesture(scene.source, id, requested, scene.surface, scene.constraints, kind, locks)
    locks = aligned.result.status === 'valid' ? aligned.locks : undefined
    return { dx, dy, requested: { x: requested.x, y: requested.y, width: requested.width, height: requested.height }, result: aligned.result, locks: aligned.locks, guides: aligned.guides }
  })
  return { scene: scene.name, id, kind, frames: results }
}

function layoutFixtures() {
  const s = scenes(), scripts: Script[] = []
  const out = [[40, 30], [160, 120], [-60, -40], [0, 0]] as [number, number][]
  const inward = [[-40, -30], [-160, -120], [60, 40], [0, 0]] as [number, number][]
  for (const kind of DIRECTIONS) {
    scripts.push({ scene: s.initial, id: 'summary', kind, frames: out }, { scene: s.initial, id: 'activity', kind, frames: inward })
    scripts.push({ scene: s.freeform, id: 'properties', kind, frames: [[25, 25], [120, 90], [-80, -60], [-300, -300], [0, 0]] })
    scripts.push({ scene: s.constrained, id: 'queue', kind, frames: [[30, 20], [-90, 70], [0, 0]] })
  }
  scripts.push(
    { scene: s.initial, id: 'summary', kind: 'move', frames: [[50, 0], [300, 0], [300, 200], [800, 0], [5, 3], [0, 0]] },
    { scene: s.initial, id: 'activity', kind: 'move', frames: [[-400, 0], [-788.5, -392], [-3, 2], [0, 0]] },
    { scene: s.expanded, id: 'queue', kind: 'move', frames: [[400, 0], [900, 30], [0, 0]] },
    { scene: s.expanded, id: 'summary', kind: 'e', frames: [[500, 0], [2000, 0], [0, 0]] },
    { scene: s.freeform, id: 'summary', kind: 'move', frames: [[100, 0], [250, 0], [250, 40], [0, 0]] },
    { scene: s.freeform, id: 'queue', kind: 'se', frames: [[100, 100], [300, 200], [0, 0]] },
    { scene: s.freeform, id: 'properties', kind: 'move', frames: [[0, -100], [0, -200], [300, 0], [0, 0]] },
    { scene: s.freeform, id: 'notes', kind: 'e', frames: [[50, 0], [200, 0], [400, 0]] },
    { scene: s.freeform, id: 'chart', kind: 'move', frames: [[3, 4], [6, -5], [9, 0], [20, 0], [12, 0], [0, 0]] },
    { scene: s.freeform, id: 'activity', kind: 'w', frames: [[-30, 0], [-200, 0], [0, 0]] },
    { scene: s.freeform, id: 'library', kind: 'move', frames: [[-650, 300], [-300, 150], [0, 0]] },
    { scene: s.sidebar, id: 'notes', kind: 's', frames: [[0, 50], [0, 200], [0, -100], [0, 0]] },
    { scene: s.sidebar, id: 'notes', kind: 'move', frames: [[0, 320], [0, 600], [0, 0]] },
    { scene: s.sidebar, id: 'library', kind: 'n', frames: [[0, -100], [0, -310]] },
    { scene: s.bottom, id: 'summary', kind: 'move', frames: [[-300, 0], [-710, 0], [200, 0], [0, 0]] },
    { scene: s.bottom, id: 'chart', kind: 'e', frames: [[300, 0], [900, 0], [0, 0]] },
    { scene: s.bottom, id: 'summary', kind: 'w', frames: [[-200, 0], [-500, 0]] },
    { scene: s.constrained, id: 'summary', kind: 'move', frames: [[200, 100], [400, 300], [0, 0]] },
    { scene: s.synthetic, id: 'moving', kind: 'w', frames: [[26, 0], [30, 0], [0, 0]] },
    { scene: s.synthetic, id: 'moving', kind: 'move', frames: [[-26, -250], [-30, -245], [-40, -100], [0, 0]] },
    { scene: s.synthetic, id: 'moving', kind: 'nw', frames: [[-46, -64], [-50, -70], [-36, -60]] },
    { scene: s.triple, id: 'moving', kind: 'move', frames: [[-5, -95], [2, -90], [90, -100], [180, -300], [0, 0]] },
    { scene: s.triple, id: 'moving', kind: 'ne', frames: [[45, -95], [50, -92], [0, 0]] }
  )
  const initial = s.initial, summary = initial.source.find(p => p.id === 'summary')!
  const direct = (name: string, scene: Scene, id: string, rect: { x: number; y: number; width: number; height: number }, gesture: 'move' | 'insert' | Direction,
    budget?: { probes: number; states: number }, source = scene.source) => ({ name, scene: scene.name, source, id, rect, gesture, budget: budget ?? null,
    expected: reflow(source, id, rect, scene.surface, scene.constraints, gesture, budget) })
  const inserted: Placement = { id: 'chart', region: 'main', x: 0, y: 0, width: 230, height: 160, preferred: { width: 230, height: 160 } }
  const freeformSource = s.freeform.source
  const cases = [
    direct('push-budget-probes', initial, 'summary', { ...summary, x: 300 }, 'move', { probes: 3, states: 2048 }),
    direct('push-budget-states', initial, 'summary', { ...summary, x: 300 }, 'move', { probes: 8192, states: 1 }),
    direct('push-default', initial, 'summary', { ...summary, x: 300 }, 'move'),
    direct('space-fill', initial, 'summary', { x: 0, y: 0, width: 1567, height: 774 }, 'se'),
    direct('invalid-size-move', initial, 'summary', { ...summary, width: 700 }, 'move'),
    direct('invalid-out-of-bounds', initial, 'summary', { ...summary, x: 1000 }, 'move'),
    direct('invalid-unknown', initial, 'missing', { ...summary }, 'move'),
    direct('unchanged', initial, 'summary', { ...summary }, 'move'),
    direct('insert-initial', { ...initial, constraints: { ...initial.constraints } }, 'chart', inserted, 'insert', undefined, [...initial.source, inserted]),
    direct('insert-freeform', s.freeform, 'chart', { ...freeformSource.find(p => p.id === 'chart')!, x: 300, y: 100 }, 'insert', undefined,
      freeformSource.map(p => p.id === 'chart' ? { ...p, x: 300, y: 100 } : p)),
    direct('freeform-compress', s.freeform, 'queue', { x: 240, y: 0, width: 400, height: 560 }, 's'),
    direct('freeform-budget-small', s.freeform, 'queue', { x: 240, y: 0, width: 700, height: 560 }, 'se', { probes: 40, states: 12 }),
    direct('sidebar-push', s.sidebar, 'notes', { x: 0, y: 0, width: 253, height: 600 }, 's'),
    direct('bottom-push', s.bottom, 'chart', { x: 0, y: 0, width: 1200, height: 147 }, 'e')
  ]
  const ids = ['summary', 'Summary', 'host:notes', 'host:notes:view:main', 'host:notes-view', 'host:notes_view', 'host:notes.view', 'host:file-editor', 'host:file-explorer',
    'plugin:geppio.workspace-essentials:notes', 'plugin:geppio.workspace-essentials:checklist', 'plugin:local.counter:counter', 'a', 'A', 'a-', 'a_', 'a.', 'a:', 'a0', 'a9', 'aB', 'Ab',
    'group:0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0', 'group:0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f1', 'group:a0000000-0000-4000-8000-000000000000', 'zz', 'Z', '9', '0']
  return document({
    collation: [...ids].sort((a, b) => a.localeCompare(b)),
    scripts: scripts.map(runScript),
    reflow: cases,
    scenes: Object.values(s).map(scene => ({ name: scene.name, source: scene.source, surface: scene.surface, constraints: scene.constraints }))
  })
}

function projectionFixtures() {
  const viewports = [{ name: '1280x800', width: 1280, height: 800 }, { name: '1000x720', width: 1000, height: 720 }, { name: 'constrained-760x560', width: 760, height: 560 }, { name: 'tiny-500x400', width: 500, height: 400 }]
  // Region inner sizes follow the shell with default tracks: Sidebar 283 (+48 rail), Bottom 167.
  const available = (v: { width: number; height: number }): Record<Region, Size> => ({
    main: { width: v.width - 353, height: v.height - 306 }, sidebar: { width: 253, height: v.height - 121 }, bottom: { width: v.width - 353, height: 147 } })
  const initial = initialWorkbench(true), cases: unknown[] = []
  const sources: { name: string; snapshot: WorkbenchSnapshot | typeof DEFAULT_FREEFORM; constraints: Constraints }[] = [
    { name: 'initial', snapshot: initial, constraints: constraintsForViews(initial, demoRegistry()) },
    { name: 'default-freeform', snapshot: DEFAULT_FREEFORM, constraints: CONSTRAINTS }
  ]
  for (const source of sources) for (const viewport of viewports) for (const region of ['main', 'sidebar', 'bottom'] as const) for (const expanded of [false, true]) {
    if (expanded && region !== 'main') continue
    const size = available(viewport)[region]
    const projection = projectRegion(source.snapshot, region, size, expanded, source.constraints)
    // A→B→A: projecting the projection back to the reference yields a stable result.
    const back = projection.feasible ? projectRegion({ ...source.snapshot, reference: { ...source.snapshot.reference, [region]: size }, placements: projection.placements }, region, source.snapshot.reference[region], expanded, source.constraints) : null
    cases.push({ name: `${source.name}/${viewport.name}/${region}${expanded ? '/expanded' : ''}`, source: source.name, region, available: size, expanded, expected: projection, back })
  }
  const direct = projectRegion(initial, 'main', initial.reference.main, false, constraintsForViews(initial, demoRegistry()))
  cases.push({ name: 'initial/reference/main', source: 'initial', region: 'main', available: initial.reference.main, expanded: false, expected: direct, back: null })
  return document({
    sources: sources.map(source => ({ name: source.name, reference: source.snapshot.reference, placements: source.snapshot.placements, constraints: source.constraints })),
    cases
  })
}

const plugin = (id: string, name: string, apiVersion: 1 | 2 | 3, widgets: string[], recoveryWidgets?: string[]): InstalledPlugin => ({ enabled: true, revision: 'fixture',
  manifest: { schemaVersion: 1, apiVersion, id, name, version: '1.0.0', entry: 'entry.js', widgets: widgets.map(widget => ({ id: widget, title: widget, surface: 'declarative' as const })) },
  ...(recoveryWidgets ? { recoveryWidgets: recoveryWidgets.map(widget => ({ id: widget, title: widget, surface: 'declarative' as const })) } : {}) })
const PLUGINS: InstalledPlugin[] = [
  plugin('local.counter', 'Counter', 1, ['counter']),
  plugin('geppio.workspace-essentials', 'Workspace Essentials', 2, ['notes', 'checklist', 'prompts', 'scratch']),
  plugin('geppio.time-tracker', 'Time Tracker', 2, ['timer', 'reports'], ['legacy'])
]
const REGISTRIES = {
  demo: () => widgetRegistry([], true), production: () => widgetRegistry([], false),
  plugins: () => widgetRegistry(PLUGINS, true), 'plugins-production': () => widgetRegistry(PLUGINS, false)
} satisfies Record<string, () => Registry>
type RegistryName = keyof typeof REGISTRIES
const registryOf = (name: RegistryName) => REGISTRIES[name]()

function registryFixtures() {
  return document({
    plugins: PLUGINS.map(p => ({ id: p.manifest.id, name: p.manifest.name, apiVersion: p.manifest.apiVersion, widgets: p.manifest.widgets.map(w => ({ id: w.id, title: w.title })),
      recoveryWidgets: (p.recoveryWidgets ?? []).map(w => ({ id: w.id, title: w.title })) })),
    registries: (Object.keys(REGISTRIES) as RegistryName[]).map(name => ({ name, demo: !name.endsWith('production'), plugins: name.startsWith('plugins'), types: [...registryOf(name).values()] })),
    initial: [
      { name: 'demo', snapshot: JSON.stringify(initialWorkbench(true)) },
      { name: 'production', snapshot: JSON.stringify(initialWorkbench(false)) },
      { name: 'adopted-default', snapshot: JSON.stringify(adoptLayout(DEFAULT_FREEFORM)) }
    ]
  })
}

function attempt<T>(run: () => T): { ok: true; value: T } | { ok: false; error: string; errorName: string } {
  try { return { ok: true, value: run() } } catch (e) { return { ok: false, error: (e as Error).message, errorName: (e as Error).name } }
}
const GROUP_ID = 'group:0f1e2d3c-4b5a-4978-8796-a5b4c3d2e1f0'
const essentials = (name: string) => `plugin:geppio.workspace-essentials:${name}`
/** Plugin scene with a two-member Workspace Essentials tab group in Main (deterministic id). */
function groupScene() {
  const registry = registryOf('plugins')
  let next = initialWorkbench(true)
  const main: Surface = { ...next.reference.main, region: 'main', expanded: false }
  for (const name of ['notes', 'checklist', 'prompts']) next = addWidget(next, registry, essentials(name), main)!
  const id = (name: string) => next.organization.views.find(view => view.typeId === essentials(name))!.id
  const grouped = groupWidgets(next, registry, id('notes'), id('checklist'))!
  grouped.organization.groups!.entries[0]!.id = GROUP_ID
  return grouped
}
/** Grid fixtures in CSS pixels at a 100px pitch (cell minus the 10px gutter), never rounded. */
function gridLayouts() {
  return Object.entries(COMPOSITIONS).map(([name, grid]) => {
    const pitch = 100, layout = structuredClone(DEFAULT_FREEFORM)
    layout.reference.main = { width: grid.columns * pitch - 10, height: grid.rows * pitch - 10 }
    layout.placements = grid.placements.map(p => ({ id: p.id, region: 'main' as const, x: p.x * pitch, y: p.y * pitch, width: p.w * pitch - 10, height: p.h * pitch - 10,
      preferred: { width: p.preferred.w * pitch - 10, height: p.preferred.h * pitch - 10 } }))
    return { name: `grid-${name}`, layout }
  })
}
function documents() {
  const demo = registryOf('demo'), production = registryOf('production'), plugins = registryOf('plugins')
  const initialRaw = serializeWorkbench(initialWorkbench(true), demo)
  const archived = serializeWorkbench(parseWorkbench(initialRaw, production), production)
  const presented = changePresentation(changePresentation(initialWorkbench(true), { presentation: 'docked', anchor: 'bottom' }, demo, 'properties'),
    { presentation: 'overlay', anchor: null, preferred: { width: 300, height: 260 }, position: { x: 40, y: 80 } }, demo, 'summary')
  const withLibrary = initialWorkbench(true)
  withLibrary.organization.compositions = systemCompositions().map((preset, i) => ({ ...structuredClone(preset), id: `composition:preset-${i}`, system: false }))
  withLibrary.organization.compositions.push({ ...structuredClone(systemCompositions()[1]!), id: 'composition:format-only', name: 'Só formato', mode: 'format', views: [], placements: [], system: false })
  withLibrary.organization.favorites = ['system:default', 'composition:preset-1']
  withLibrary.organization.defaultComposition = 'composition:preset-1'
  withLibrary.organization.compositionOrder = ['composition:preset-2', 'system:focus']
  withLibrary.organization.chrome = { sidebar: { visible: false, size: 300.25 }, bottom: { visible: true, size: 125 } }
  const recipe = parsePortableLayout({ kind: 'geppio-layout', version: 1, name: 'Receita portátil', mode: 'format-widgets', scopes: ['main', 'bottom'],
    reference: { main: { width: 1200, height: 700 }, bottom: { width: 1200, height: 160 } }, chrome: { sidebar: { size: 250 }, bottom: { size: 180 } },
    format: [{ key: 's1', region: 'main', x: 0, y: 0, width: 590, height: 700 }, { key: 's2', region: 'bottom', x: 0, y: 0, width: 1200, height: 160 }],
    views: [{ key: 'v1', ref: { host: 'host:file-editor' } }, { key: 'v2', ref: { host: 'host:terminal' } }, { key: 'v3', ref: { pluginId: 'geppio.workspace-essentials', widgetId: 'notes' } }],
    placements: [{ view: 'v1', region: 'main', x: 0, y: 0, width: 590, height: 700, preferred: { width: 590, height: 700 } },
      { view: 'v3', region: 'main', x: 600, y: 0, width: 400, height: 300, preferred: { width: 400, height: 300 } },
      { view: 'v2', region: 'bottom', x: 0, y: 0, width: 800, height: 160, preferred: { width: 800, height: 160 } }], groups: [] })
  const portable = initialWorkbench(true)
  portable.organization.compositions = [storedPortableComposition('composition:portable-1', 'Receita portátil', recipe), ...withLibrary.organization.compositions.slice(0, 1)]
  const grouped = groupScene(), sidebarGroup = moveView(grouped, plugins, grouped.organization.groups!.entries[0]!.frameId, { region: 'sidebar', width: 253, height: 950, expanded: false })!
  const barScene = initialWorkbench(true)
  barScene.organization.bars.push(...['work', 'old', 'b2', 'b3'].map(id => ({ id, name: `Barra ${id}`, userNamed: true, icon: 'star', archived: id === 'old', members: [], positions: {} })))
  const docs: { name: string; registry: RegistryName; raw: string }[] = [
    { name: 'bars', registry: 'demo', raw: serializeWorkbench(barScene, demo) },
    { name: 'initial-demo', registry: 'demo', raw: initialRaw },
    { name: 'initial-production', registry: 'production', raw: serializeWorkbench(initialWorkbench(false), production) },
    { name: 'demo-retired-on-load', registry: 'production', raw: initialRaw },
    { name: 'archive-round-trip', registry: 'production', raw: archived },
    { name: 'adopted-default', registry: 'demo', raw: serializeWorkbench(adoptLayout(DEFAULT_FREEFORM), demo) },
    { name: 'presentations', registry: 'demo', raw: serializeWorkbench(presented, demo) },
    { name: 'library', registry: 'demo', raw: serializeWorkbench(withLibrary, demo) },
    { name: 'portable-v3', registry: 'plugins', raw: serializeWorkbench(portable, plugins) },
    { name: 'group-main', registry: 'plugins', raw: serializeWorkbench(grouped, plugins) },
    { name: 'group-sidebar', registry: 'plugins', raw: serializeWorkbench(sidebarGroup, plugins) },
    { name: 'group-composition', registry: 'plugins', raw: serializeWorkbench({ ...grouped, organization: { ...grouped.organization,
      compositions: [{ ...captureComposition(grouped, 'Com grupo', 'format-widgets', ['main'], { bottom: { size: 180 } }), id: 'composition:grouped' }] } }, plugins) },
    { name: 'plugins-production', registry: 'plugins-production', raw: serializeWorkbench(grouped, plugins) },
    ...gridLayouts().map(({ name, layout }) => ({ name, registry: 'demo' as const, raw: serializeWorkbench(adoptLayout(layout), demo) }))
  ]
  return { docs, initialRaw, archived }
}

/** Number spellings JSON.stringify never produces, injected into raw documents. */
const RAW_NUMBERS = { __INF__: '1e400', __E1__: '7.785e2', __E2__: '1.567E3', __E3__: '788.50000000000001', __NEGZERO__: '-0' }
type Doc = Record<string, any> // eslint-disable-line @typescript-eslint/no-explicit-any
function mutate(raw: string, change: (doc: Doc) => void) { const doc = JSON.parse(raw) as Doc; change(doc); return JSON.stringify(doc) }
function codecFixtures() {
  const { docs, initialRaw, archived } = documents()
  const presentations = docs.find(doc => doc.name === 'presentations')!.raw, library = docs.find(doc => doc.name === 'library')!.raw
  const grouped = docs.find(doc => doc.name === 'group-main')!.raw, portable = docs.find(doc => doc.name === 'portable-v3')!.raw
  const m = (name: string, change: (doc: Doc) => void, source = initialRaw, registry: RegistryName = 'demo') => ({ name, registry, raw: mutate(source, change) })
  const placement = (doc: Doc, id: string) => doc.layout.placements.find((p: Doc) => p.id === id)
  const cases = [
    ...docs,
    m('legacy-schema-1', doc => { doc.schemaVersion = 1 }),
    m('chrome-absent', doc => { delete doc.organization.chrome }),
    m('presentation-extra-keys', doc => { const entry = doc.organization.presentations.entries[0]; entry.preferred = { height: 260, width: 300, note: 'kept', 7: true }; entry.position = { y: 5, x: 6.5 } }, presentations),
    m('positions-reordered', doc => { doc.organization.bars[0].positions = { 'host:library': 310, 'host:notes': 0 } }),
    m('numbers-exotic', doc => { placement(doc, 'summary').width = '__E1__'; doc.layout.reference.main.width = '__E2__'; placement(doc, 'queue').x = '__E3__'; placement(doc, 'summary').y = '__NEGZERO__' }),
    m('fractional-geometry', doc => { const p = placement(doc, 'summary'); p.width = 700.123456789; p.preferred.width = 700.123456789; doc.layout.reference.bottom.width = 1543.0000001 }),
    { name: 'corrupt-json', registry: 'demo' as const, raw: initialRaw.slice(0, 200) },
    { name: 'empty', registry: 'demo' as const, raw: '' },
    { name: 'not-object', registry: 'demo' as const, raw: '[]' },
    m('future-version', doc => { doc.schemaVersion = 4 }),
    m('string-version', doc => { doc.schemaVersion = '2' }),
    m('wrong-kind', doc => { doc.kind = 'geppio-layout' }),
    { name: 'oversized', registry: 'demo' as const, raw: initialRaw + ' '.repeat(64 * 1024) },
    m('oversized-utf8', doc => { doc.organization.bars[0].name = 'é'.repeat(40000) }),
    m('name-too-long', doc => { doc.organization.bars[0].name = 'x'.repeat(101) }),
    m('name-blank', doc => { doc.organization.bars[0].name = '  ﻿ ' }),
    m('duplicate-view-ids', doc => { doc.organization.views.push(doc.organization.views[0]) }),
    m('duplicate-placement', doc => { doc.layout.placements.push(doc.layout.placements[0]) }),
    m('duplicate-bar', doc => { doc.organization.bars.push({ ...doc.organization.bars[0], name: 'Outra' }) }),
    m('negative-x', doc => { placement(doc, 'summary').x = -1 }),
    m('width-below-min', doc => { placement(doc, 'summary').width = 100 }),
    m('width-above-max', doc => { placement(doc, 'summary').width = 5000 }),
    m('preferred-below-min', doc => { placement(doc, 'queue').preferred.height = 10 }),
    m('beyond-reference-height', doc => { placement(doc, 'activity').y = 400 }),
    m('reference-zero', doc => { doc.layout.reference.bottom.height = 0 }),
    m('reference-too-large', doc => { doc.layout.reference.main.width = 100001 }),
    m('infinite-number', doc => { placement(doc, 'summary').x = '__INF__' }),
    m('sidebar-x-nonzero', doc => { placement(doc, 'notes').x = 3 }),
    m('sidebar-width-mismatch', doc => { placement(doc, 'notes').width = 250 }),
    m('bottom-height-mismatch', doc => { placement(doc, 'chart').height = 140 }),
    m('clearance-overlap', doc => { placement(doc, 'queue').x = 780 }),
    m('ineligible-region', doc => { placement(doc, 'queue').region = 'sidebar' }),
    m('unknown-type', doc => { doc.organization.views[0].typeId = 'host:unknown'; doc.organization.views[0].modelId = 'model:host:unknown' }),
    m('wrong-model', doc => { doc.organization.views[0].modelId = 'model:host:queue' }),
    m('wrong-host-view', doc => { doc.organization.views[0].id = 'summary-2'; placement(doc, 'summary').id = 'summary-2' }),
    m('qualified-host-view', doc => { doc.organization.views[0].id = 'host:summary:view:main'; placement(doc, 'summary').id = 'host:summary:view:main' }),
    m('unqualified-plugin-view', doc => { doc.organization.views.find((v: Doc) => v.typeId === essentials('prompts')).id = 'prompts-view' }, grouped, 'plugins'),
    m('bad-identifier', doc => { doc.organization.views[0].id = '-summary' }),
    m('bar-bad-icon', doc => { doc.organization.bars[0].icon = 'rocket' }),
    m('home-not-first', doc => { doc.organization.bars.unshift({ id: 'work', name: 'Trabalho', userNamed: true, icon: 'code', archived: false, members: [] }) }),
    m('home-archived', doc => { doc.organization.bars[0].archived = true }),
    m('bar-member-not-sidebar', doc => { doc.organization.bars[0].members.push('host:queue') }),
    m('bar-positions-not-member', doc => { doc.organization.bars[0].positions['host:chart'] = 10 }),
    m('bar-position-negative', doc => { doc.organization.bars[0].positions['host:notes'] = -5 }),
    m('too-many-active-bars', doc => { for (let i = 0; i < 21; i++) doc.organization.bars.push({ id: `bar-${i}`, name: `Barra ${i}`, userNamed: true, icon: 'star', archived: false, members: [] }) }),
    m('legacy-active-bars', doc => { for (let i = 0; i < 20; i++) doc.organization.bars.push({ id: `bar-${i}`, name: `Barra ${i}`, userNamed: true, icon: 'star', archived: i % 3 === 0, members: [] }) }),
    m('missing-sidebar-view', doc => { doc.organization.bars.push({ id: 'other', name: 'Outra', userNamed: true, icon: 'star', archived: false, members: ['host:summary'] }) }),
    m('bar-clearance', doc => { doc.organization.bars[0].positions['host:library'] = 100 }),
    m('active-bar-unknown', doc => { doc.organization.activeBar = 'nowhere' }),
    m('active-bar-archived', doc => { doc.organization.bars.push({ id: 'old', name: 'Antiga', userNamed: true, icon: 'star', archived: true, members: [] }); doc.organization.activeBar = 'old' }),
    m('favorite-unknown', doc => { doc.organization.favorites.push('composition:nope') }),
    m('default-missing', doc => { delete doc.organization.defaultComposition }),
    m('default-not-favorite', doc => { doc.organization.defaultComposition = 'system:focus'; doc.organization.favorites = ['system:default'] }),
    m('default-null', doc => { doc.organization.defaultComposition = null }),
    m('chrome-unknown-region', doc => { doc.organization.chrome.top = { visible: true, size: 200 } }),
    m('chrome-size-out-of-range', doc => { doc.organization.chrome.sidebar.size = 500 }),
    m('chrome-partial', doc => { delete doc.organization.chrome.bottom.visible }),
    m('presentation-edge-conflict', doc => { doc.organization.presentations.entries[1].anchor = 'bottom'; doc.organization.presentations.entries[1].presentation = 'docked' }, presentations),
    m('presentation-bad-anchor', doc => { doc.organization.presentations.entries[0].anchor = 'middle' }, presentations),
    m('presentation-normal-anchor', doc => { doc.organization.presentations.entries[0].presentation = 'normal' }, presentations),
    m('presentations-future', doc => { doc.organization.presentations.version = 3 }, presentations),
    m('presentations-v1', doc => { doc.organization.presentations = { version: 1, entries: [{ ...doc.organization.presentations.entries[0], anchor: 'bottom' }] } }, presentations),
    m('presentation-unsupported-type', doc => { doc.organization.presentations.entries[0].viewId = 'chart'; doc.organization.presentations.entries[0].typeId = 'host:chart'; doc.organization.presentations.entries[0].modelId = 'model:host:chart' }, presentations),
    m('composition-group-format', doc => { doc.organization.compositions[0].mode = 'format' }, docs.find(doc => doc.name === 'group-composition')!.raw, 'plugins'),
    m('composition-group-unscoped', doc => { doc.organization.compositions[0].scopes = ['bottom']; doc.organization.compositions[0].placements = []; doc.organization.compositions[0].format = [] }, docs.find(doc => doc.name === 'group-composition')!.raw, 'plugins'),
    m('group-bad-id', doc => { doc.organization.groups.entries[0].id = 'group:1' }, grouped, 'plugins'),
    m('group-extra-key', doc => { doc.organization.groups.entries[0].label = 'x' }, grouped, 'plugins'),
    m('group-non-tab-member', doc => { doc.organization.groups.entries[0].members.push('summary') }, grouped, 'plugins'),
    m('group-missing-frame', doc => { const g = doc.organization.groups.entries[0]; g.frameId = g.members[1] }, grouped, 'plugins'),
    m('composition-system', doc => { doc.organization.compositions[0].system = true }, library),
    m('composition-bad-id', doc => { doc.organization.compositions[0].id = 'composition:' }, library),
    m('composition-bad-scope', doc => { doc.organization.compositions[0].scopes = ['sidebar'] }, library),
    m('composition-overlap-format', doc => { const c = doc.organization.compositions[1]; c.format[1] = { ...c.format[0], id: 'format:x' } }, library),
    m('composition-format-with-views', doc => { doc.organization.compositions[0].mode = 'format' }, library),
    m('composition-order-unknown', doc => { doc.organization.compositionOrder.push('composition:missing') }, library),
    m('composition-name-last', doc => { const c = doc.organization.compositions[0]; c.name = ''; c.format[0].x = -1 }, library),
    m('portable-in-v2', doc => { doc.schemaVersion = 2 }, portable, 'plugins'),
    m('portable-extra-key', doc => { doc.organization.compositions[0].system = false }, portable, 'plugins'),
    m('portable-bad-recipe', doc => { doc.organization.compositions[0].portable.version = 2 }, portable, 'plugins'),
    m('portable-control-name', doc => { doc.organization.compositions[0].portable.name = 'a\u0007b' }, portable, 'plugins'),
    m('archive-conflict', doc => { doc.organization.views.push({ id: 'summary', typeId: 'host:summary', modelId: 'model:host:summary' }); doc.layout.placements.push({ id: 'summary', region: 'main', x: 0, y: 0, width: 400, height: 300, preferred: { width: 400, height: 300 } }) }, archived, 'production'),
    m('archive-not-object', doc => { doc.retiredDemos = [] }, archived, 'production'),
    m('archive-bad-owner', doc => { doc.retiredDemos.views.push({ id: 'host:file-editor:view:main', typeId: 'host:file-editor', modelId: 'model:host:file-editor' }) }, archived, 'production'),
    m('occupied-presence', doc => { doc.organization.views.push({ id: 'host:summary:view:bottom', typeId: 'host:summary', modelId: 'model:host:summary' }); doc.layout.placements.push({ id: 'host:summary:view:bottom', region: 'bottom', x: 0, y: 0, width: 200, height: 147, preferred: { width: 200, height: 147 } }); placement(doc, 'chart').x = 210; placement(doc, 'chart').width = 1333 })
  ].map(item => ({ ...item, raw: Object.entries(RAW_NUMBERS).reduce((raw, [token, text]) => raw.replace(`"${token}"`, text), item.raw) }))
  return document({
    cases: cases.map(({ name, registry: registryName, raw }) => {
      const registry = registryOf(registryName), parsed = attempt(() => parseWorkbench(raw, registry))
      if (!parsed.ok) return { name, registry: registryName, raw, expected: { ok: false, error: parsed.error, errorName: parsed.errorName } }
      const serialized = attempt(() => serializeWorkbench(parsed.value, registry))
      return { name, registry: registryName, raw, expected: { ok: true, snapshot: JSON.stringify(parsed.value),
        serialized: serialized.ok ? serialized.value : null, serializeError: serialized.ok ? null : serialized.error,
        reparsed: serialized.ok ? JSON.stringify(parseWorkbench(serialized.value, registry)) : null } }
    })
  })
}

interface CommandCase { name: string; document: string; command: Record<string, unknown>; run(source: WorkbenchSnapshot, registry: Registry): WorkbenchSnapshot | null }
function commandFixtures() {
  const { docs } = documents()
  const doc = (name: string) => docs.find(item => item.name === name)!
  const s = (region: Region, width: number, height: number, expanded = false): Surface => ({ region, width, height, expanded })
  const mainOf = (source: WorkbenchSnapshot) => ({ ...source.reference.main, region: 'main' as const, expanded: false })
  const add = (name: string, document: string, typeId: string, surface: Surface, at?: { x: number; y: number }, slot?: Size, disabled?: string[]): CommandCase => ({ name, document,
    command: { kind: 'add', typeId, surface, at: at ?? null, slot: slot ?? null, disabled: disabled ?? [] }, run: (source, registry) => addWidget(source, registry, typeId, surface, at, disabled && new Set(disabled), slot) })
  const move = (name: string, document: string, id: string, surface: Surface, at?: { x: number; y: number }, sourceBar?: string, slot?: Size): CommandCase => ({ name, document,
    command: { kind: 'move', id, surface, at: at ?? null, sourceBar: sourceBar ?? null, slot: slot ?? null }, run: (source, registry) => moveView(source, registry, id, surface, at, sourceBar, slot) })
  const swap = (name: string, document: string, a: string, b: string): CommandCase => ({ name, document, command: { kind: 'swap', a, b }, run: (source, registry) => swapViews(source, registry, a, b) })
  const remove = (name: string, document: string, id: string): CommandCase => ({ name, document, command: { kind: 'remove', id }, run: (source, registry) => removePresence(source, id, registry) })
  const pair = (name: string, document: string, first: string, second: string, axis: 'x' | 'y', delta: number): CommandCase => ({ name, document,
    command: { kind: 'resizePair', first, second, axis, delta }, run: (source, registry) => resizePair(source, registry, { kind: 'resizePair', first, second, axis, delta }) })
  const initial = parseWorkbench(doc('initial-demo').raw, registryOf('demo'))
  const fit = (name: string, document: string, targets: Placement[], reference: WorkbenchSnapshot['reference'], scopes: Region[]): CommandCase => ({ name, document,
    command: { kind: 'fit', targets, reference, scopes }, run: (source, registry) => fitTargets(source, registry, targets, reference, scopes) })
  const bar = (id: string, members: string[], extra: Partial<UserBar> = {}): UserBar => ({ id, name: `Barra ${id}`, userNamed: true, icon: 'code', archived: false, members, positions: {}, ...extra })
  const barCases = (sidebar: Surface): CommandCase[] => [
    { name: 'update-new', document: 'initial-demo', command: { kind: 'updateBar', bar: bar('fresh', []) }, run: source => updateBar(source, bar('fresh', [])) },
    { name: 'update-blank', document: 'initial-demo', command: { kind: 'updateBar', bar: bar('fresh', [], { name: '   ' }) }, run: source => updateBar(source, bar('fresh', [], { name: '   ' })) },
    { name: 'update-home-archived', document: 'bars', command: { kind: 'updateBar', bar: bar('home', [], { archived: true }) }, run: source => updateBar(source, bar('home', [], { archived: true })) },
    { name: 'update-rename', document: 'bars', command: { kind: 'updateBar', bar: bar('work', [], { name: 'Renomeada', icon: 'git' }) }, run: source => updateBar(source, bar('work', [], { name: 'Renomeada', icon: 'git' })) },
    { name: 'configure-existing', document: 'bars', command: { kind: 'configureBar', bar: bar('work', ['host:file-explorer']), surface: sidebar, disabled: [] },
      run: (source, registry) => configureBar(source, registry, bar('work', ['host:file-explorer']), sidebar) },
    { name: 'configure-new', document: 'initial-demo', command: { kind: 'configureBar', bar: bar('tools', ['host:file-explorer', 'host:git-changes']), surface: sidebar, disabled: [] },
      run: (source, registry) => configureBar(source, registry, bar('tools', ['host:file-explorer', 'host:git-changes']), sidebar) },
    { name: 'configure-home', document: 'initial-demo', command: { kind: 'configureBar', bar: bar('home', ['host:library', 'host:notes'], { name: 'Ferramentas', icon: 'home', userNamed: false, positions: { 'host:notes': 0 } }), surface: sidebar, disabled: [] },
      run: (source, registry) => configureBar(source, registry, bar('home', ['host:library', 'host:notes'], { name: 'Ferramentas', icon: 'home', userNamed: false, positions: { 'host:notes': 0 } }), sidebar) },
    { name: 'configure-narrow', document: 'initial-demo', command: { kind: 'configureBar', bar: bar('tools', ['host:file-explorer']), surface: { ...sidebar, width: 120 }, disabled: [] },
      run: (source, registry) => configureBar(source, registry, bar('tools', ['host:file-explorer']), { ...sidebar, width: 120 }) },
    { name: 'configure-partial-group', document: 'group-sidebar', command: { kind: 'configureBar', bar: bar('home', ['host:notes', essentials('checklist')], { name: 'Ferramentas', icon: 'home' }), surface: sidebar, disabled: [] },
      run: (source, registry) => configureBar(source, registry, bar('home', ['host:notes', essentials('checklist')], { name: 'Ferramentas', icon: 'home' }), sidebar) },
    { name: 'delete-archived', document: 'bars', command: { kind: 'deleteBar', id: 'old' }, run: source => deleteBar(source, 'old') },
    { name: 'delete-active', document: 'bars', command: { kind: 'deleteBar', id: 'work' }, run: source => deleteBar(source, 'work') },
    { name: 'delete-home', document: 'bars', command: { kind: 'deleteBar', id: 'home' }, run: source => deleteBar(source, 'home') },
    { name: 'reorder-up', document: 'bars', command: { kind: 'reorderBar', id: 'b3', offset: -2 }, run: source => reorderBar(source, 'b3', -2) },
    { name: 'reorder-home', document: 'bars', command: { kind: 'reorderBar', id: 'home', offset: 1 }, run: source => reorderBar(source, 'home', 1) },
    { name: 'reorder-out', document: 'bars', command: { kind: 'reorderBar', id: 'work', offset: -1 }, run: source => reorderBar(source, 'work', -1) }
  ]
  const groupFrame = parseWorkbench(doc('group-main').raw, registryOf('plugins')).organization.groups!.entries[0]!
  const sidebar = s('sidebar', 253, 950), bottom = s('bottom', 1543, 147), main = mainOf(initial)
  const cases: CommandCase[] = [
    add('add-editor-main', 'initial-demo', 'host:file-editor', main),
    add('add-editor-at', 'initial-demo', 'host:file-editor', main, { x: 900, y: 500 }),
    add('add-terminal-bottom', 'initial-demo', 'host:terminal', bottom),
    add('add-explorer-sidebar', 'initial-demo', 'host:file-explorer', sidebar),
    add('add-git-sidebar-at', 'initial-demo', 'host:git-changes', sidebar, { x: 0, y: 100 }),
    add('add-notes-main', 'initial-demo', 'host:notes', main),
    add('add-chart-main-moves', 'initial-demo', 'host:chart', main, { x: 10, y: 10 }),
    add('add-slot', 'adopted-default', 'host:file-editor', s('main', 960, 620), { x: 0, y: 0 }, { width: 330, height: 250 }),
    add('add-freeform-space', 'adopted-default', 'host:terminal', s('main', 960, 620), { x: 400, y: 500 }),
    add('add-expanded', 'adopted-default', 'host:file-editor', s('main', 960, 620, true), { x: 900, y: 0 }),
    add('add-retired', 'initial-production', 'host:summary', s('main', 1567, 774)),
    add('add-production-empty', 'initial-production', 'host:file-editor', s('main', 1567, 774)),
    add('add-production-sidebar', 'initial-production', 'host:file-explorer', sidebar),
    add('add-paused', 'group-main', 'plugin:local.counter:counter', main, undefined, undefined, ['plugin:local.counter']),
    add('add-plugin', 'group-main', 'plugin:local.counter:counter', main),
    add('add-grouped-occupied', 'group-main', essentials('checklist'), main),
    move('move-summary-bottom', 'initial-demo', 'summary', bottom, { x: 0, y: 0 }),
    move('move-notes-main', 'initial-demo', 'notes', main, { x: 100, y: 100 }),
    move('move-chart-main', 'initial-demo', 'chart', main, { x: 400, y: 200 }),
    move('move-queue-sidebar', 'initial-demo', 'queue', sidebar),
    move('move-library-top', 'initial-demo', 'library', sidebar, { x: 0, y: 0 }),
    move('move-properties-sidebar', 'initial-demo', 'properties', sidebar, { x: 0, y: 320 }),
    move('move-slot', 'adopted-default', 'chart', s('bottom', 960, 128), { x: 10, y: 0 }, undefined, { width: 300, height: 128 }),
    move('move-freeform-main', 'adopted-default', 'queue', s('main', 960, 620), { x: 600, y: 400 }),
    move('move-group-sidebar', 'group-main', groupFrame.frameId, sidebar),
    move('move-group-bottom', 'group-main', groupFrame.frameId, bottom, { x: 0, y: 0 }),
    move('move-group-member-frame', 'group-sidebar', groupFrame.frameId, main, { x: 50, y: 50 }),
    swap('swap-main', 'initial-demo', 'summary', 'activity'),
    swap('swap-cross', 'initial-demo', 'summary', 'chart'),
    swap('swap-sidebar', 'initial-demo', 'notes', 'library'),
    swap('swap-sidebar-main', 'initial-demo', 'notes', 'properties'),
    swap('swap-incompatible', 'initial-demo', 'queue', 'notes'),
    swap('swap-same', 'initial-demo', 'queue', 'queue'),
    remove('remove-summary', 'initial-demo', 'summary'),
    remove('remove-notes', 'initial-demo', 'notes'),
    remove('remove-missing', 'initial-demo', 'nowhere'),
    remove('remove-group-frame', 'group-main', groupFrame.frameId),
    remove('remove-group-member', 'group-main', groupFrame.members[1]!),
    pair('pair-x', 'initial-demo', 'summary', 'queue', 'x', 50),
    pair('pair-x-negative', 'initial-demo', 'properties', 'activity', 'x', -120.25),
    pair('pair-y', 'initial-demo', 'summary', 'properties', 'y', -30),
    pair('pair-sidebar', 'initial-demo', 'notes', 'library', 'y', 20),
    pair('pair-too-far', 'initial-demo', 'summary', 'queue', 'x', 700),
    pair('pair-not-adjacent', 'initial-demo', 'summary', 'activity', 'x', 10),
    pair('pair-sidebar-x', 'initial-demo', 'notes', 'library', 'x', 10),
    fit('fit-main', 'initial-demo', initial.placements.map(p => p.region === 'main' ? { ...p, x: p.x / 2, width: p.width / 2 } : p), { ...initial.reference, main: { width: 783.5, height: 774 } }, ['main']),
    fit('fit-main-bottom', 'initial-demo', initial.placements, initial.reference, ['main', 'bottom']),
    ...barCases(sidebar),
    fit('fit-infeasible', 'initial-demo', initial.placements.map(p => ({ ...p, width: p.width * 3 })), initial.reference, ['main'])
  ]
  return document({
    cases: cases.map(item => {
      const registry = registryOf(doc(item.document).registry), source = parseWorkbench(doc(item.document).raw, registry)
      const result = item.run(source, registry)
      return { name: item.name, document: item.document, command: item.command, expected: result ? JSON.stringify(result) : null }
    }),
    documents: docs
  })
}

/** FNV-1a (32-bit) over UTF-16 code units: a compact digest of each observed signature. */
function fnv1a(text: string) {
  let hash = 0x811c9dc5
  for (let i = 0; i < text.length; i++) { hash ^= text.charCodeAt(i); hash = Math.imul(hash, 0x01000193) >>> 0 }
  return hash.toString(16).padStart(8, '0')
}
function historyFixtures() {
  const source = initialWorkbench(true)
  type Step = { op: 'record' | 'gesture-set'; id: string; x: number } | { op: 'record-same' | 'undo' | 'redo' | 'begin' | 'finish' | 'abort' | 'clear' }
  const steps: Step[] = []
  for (let i = 0; i < 300; i++) {
    steps.push({ op: 'record', id: ['summary', 'queue', 'notes', 'chart'][i % 4]!, x: (i * 7.25) % 500 })
    if (i % 50 === 49) steps.push({ op: 'record-same' })
  }
  for (let i = 0; i < 10; i++) steps.push({ op: 'undo' })
  for (let i = 0; i < 4; i++) steps.push({ op: 'redo' })
  steps.push({ op: 'begin' }, { op: 'undo' }, { op: 'gesture-set', id: 'summary', x: 12.5 }, { op: 'gesture-set', id: 'summary', x: 25 }, { op: 'finish' })
  steps.push({ op: 'redo' }, { op: 'undo' }, { op: 'begin' }, { op: 'gesture-set', id: 'queue', x: 1 }, { op: 'abort' }, { op: 'begin' }, { op: 'finish' })
  for (let i = 0; i < 260; i++) steps.push({ op: 'undo' })
  steps.push({ op: 'redo' }, { op: 'record', id: 'library', x: 3 }, { op: 'redo' }, { op: 'clear' }, { op: 'undo' })
  const history = new EditHistory()
  let current: SessionDraft = { snapshot: structuredClone(source), slots: [], formatId: null }
  const set = (draft: SessionDraft, id: string, x: number): SessionDraft => {
    const next = structuredClone(draft); next.snapshot.placements.find(p => p.id === id)!.x = x; return next
  }
  const observations = steps.map((step, index) => {
    let returned: boolean | null = null
    switch (step.op) {
      case 'record': { const after = set(current, step.id, step.x); history.record(current, after); current = after; break }
      case 'record-same': history.record(current, structuredClone(current)); break
      case 'gesture-set': current = set(current, step.id, step.x); break
      case 'undo': { const r = history.undo(current); returned = !!r; if (r) current = r; break }
      case 'redo': { const r = history.redo(current); returned = !!r; if (r) current = r; break }
      case 'begin': history.begin(current); break
      case 'finish': history.finish(current); break
      case 'abort': { const r = history.abort(); returned = !!r; if (r) current = r; break }
      case 'clear': history.clear(); break
    }
    const observe = index % 97 === 0 || step.op === 'finish' || step.op === 'abort'
    return { step, returned, canUndo: history.canUndo, canRedo: history.canRedo, active: history.active,
      xs: current.snapshot.placements.map(p => p.x), digest: fnv1a(formatSignature(current.snapshot, current.slots)), signature: observe ? formatSignature(current.snapshot, current.slots) : null }
  })
  const groupRaw = serializeWorkbench(groupScene(), registryOf('plugins'))
  return document({
    start: JSON.stringify(source),
    observations,
    signatures: [
      { name: 'initial', snapshot: JSON.stringify(source), signature: formatSignature(source) },
      { name: 'group', registry: 'plugins', document: groupRaw, signature: formatSignature(parseWorkbench(groupRaw, registryOf('plugins'))) }
    ]
  })
}

interface SessionSurfaces { sizes: Record<Region, Size>; expanded: boolean }
interface ReferenceGesture { id: string; kind: Kind; original: Placement; sourceBar: string; snapshot: WorkbenchSnapshot; source: WorkbenchSnapshot; alignment?: AlignmentLocks; constraints: Constraints; zones: Region[] }
const memoryStorage = (raw: string | null) => {
  const items = new Map<string, string>(raw === null ? [] : [[WORKBENCH_KEY, raw]])
  return { getItem: (key: string) => items.get(key) ?? null, setItem: (key: string, value: string) => { items.set(key, value) }, items }
}
/** The pure rules of useTransaction.ts and useInteraction.ts, transcribed without React or
 * DOM: the same composition of reference functions the renderer performs per intention. */
class ReferenceSession {
  committed: WorkbenchSnapshot; observed: string | null; live: WorkbenchSnapshot; checkpoint: SessionDraft
  history = new EditHistory(); editing = false; baseline: string; gesture: ReferenceGesture | null = null; message: string
  readonly initialRaw: string | null; readonly initialRecovery: boolean; recovery: boolean
  readonly registry: Registry; readonly storage: ReturnType<typeof memoryStorage>
  constructor(registry: Registry, storage: ReturnType<typeof memoryStorage>, demo: boolean) {
    this.registry = registry; this.storage = storage
    const raw = storage.getItem(WORKBENCH_KEY)
    let snapshot: WorkbenchSnapshot, recovery = false
    if (raw === null) { snapshot = initialWorkbench(demo); this.message = 'Modo de uso · layout livre protegido.' }
    else try { snapshot = parseWorkbench(raw, registry); this.message = 'Composição protegida.' }
    catch { snapshot = initialWorkbench(); recovery = true; this.message = 'Composição incompatível, plugin ausente ou armazenamento indisponível. Dados preservados; escolha uma prévia explícita em Configurações.' }
    snapshot = settleSnapshot(snapshot)
    this.committed = snapshot; this.observed = raw; this.initialRaw = raw; this.initialRecovery = recovery; this.recovery = recovery
    this.live = snapshot; this.checkpoint = { snapshot, slots: [], formatId: null }; this.baseline = formatSignature(snapshot)
  }
  current(): SessionDraft { return { snapshot: this.live, slots: [], formatId: null } }
  surface(s: SessionSurfaces, region: Region): Surface { return { ...s.sizes[region], region, expanded: s.expanded && region === 'main' } }
  view(s: SessionSurfaces) {
    const constraints = constraintsForViews(this.live, this.registry), panels = panelIds(this.live)
    const visible = { ...this.live, placements: activePlacements(this.live).filter(p => constraints[p.id] && !panels.has(p.id)) }
    const projected = Object.fromEntries((['main', 'sidebar', 'bottom'] as const).map(r => [r, projectRegion(visible, r, s.sizes[r], s.expanded && r === 'main', constraints)])) as Record<Region, ReturnType<typeof projectRegion>>
    const feasible = Object.fromEntries((['main', 'sidebar', 'bottom'] as const).map(r => [r, projected[r].feasible])) as Record<Region, boolean>
    const view: WorkbenchSnapshot = { ...this.live, reference: { ...this.live.reference }, placements: this.live.placements.map(p => projected[p.region].placements.find(q => q.id === p.id) ?? p) }
    for (const r of ['main', 'sidebar', 'bottom'] as const) {
      const m = s.sizes[r]
      if (feasible[r] && m.width > 0 && m.height > 0) view.reference[r] = { width: m.width, height: r === 'sidebar' ? Math.max(m.height, projected.sidebar.world.height) : m.height }
    }
    return { view, feasible }
  }
  put(next: WorkbenchSnapshot) {
    try { validatePresentationEdges(next) } catch { this.message = 'Borda de apresentação ocupada. Mova o outro painel antes de restaurar esta presença.'; return }
    this.live = next
  }
  action(next: WorkbenchSnapshot) {
    try { validatePresentationEdges(next) } catch { this.message = 'Borda de apresentação ocupada. Mova o outro painel antes de restaurar esta presença.'; return false }
    const before = this.current(), after = { ...before, snapshot: next }
    if (this.editing && !this.history.active) this.history.record(before, after)
    this.put(after.snapshot); return true
  }
  begin(s: SessionSurfaces) {
    if (this.recovery && !this.editing) return false
    const next = panelIds(this.live).size ? this.live : this.view(s).view
    if (!this.editing) {
      this.history.clear(); this.checkpoint = { ...this.current(), snapshot: structuredClone(this.committed), slots: [], formatId: null }
      this.baseline = formatSignature(settleSnapshot(next)); this.editing = true
    }
    this.put(settleSnapshot(structuredClone(next))); this.message = 'Edite a composição. Salvar edição confirma um checkpoint; Concluir encerra a sessão.'
    return true
  }
  pickup(id: string, kind: Kind, s: SessionSurfaces) {
    if (!this.editing || this.gesture) return null
    const { view, feasible } = this.view(s), p = view.placements.find(q => q.id === id)
    if (!p || !feasible[p.region]) return null
    this.history.begin(this.current())
    const gesture: ReferenceGesture = { id, kind, original: structuredClone(p), sourceBar: this.live.organization.activeBar, snapshot: settleSnapshot(structuredClone(view)),
      source: structuredClone(this.live), constraints: constraintsForViews(this.live, this.registry), zones: [] }
    if (kind === 'move') {
      const source = { ...gesture.snapshot, organization: { ...gesture.snapshot.organization, activeBar: this.live.organization.activeBar } }
      gesture.zones = (['main', 'sidebar', 'bottom'] as const).filter(region => feasible[region] && (region === p.region && (region !== 'sidebar' || gesture.sourceBar === source.organization.activeBar)
        || !!moveView(source, this.registry, id, this.surface(s, region), undefined, gesture.sourceBar)))
    }
    this.gesture = gesture
    return gesture.zones
  }
  frame(dx: number, dy: number, over: boolean, s: SessionSurfaces) {
    const g = this.gesture
    if (!g) return null
    const p = g.original, { feasible } = this.view(s)
    const preview = (status: 'valid' | 'blocked', reason: string | null, guides: unknown[] = [], locks: AlignmentLocks = {}, states = 0, probes = 0) =>
      ({ status, reason, placements: this.live.placements.filter(q => q.region === p.region), guides, locks, zones: g.zones, states, probes })
    if (!feasible[p.region]) return null
    if (p.region === 'sidebar' && g.sourceBar !== this.live.organization.activeBar) return preview('valid', null)
    if (p.region === 'sidebar') {
      if (g.kind === 'move') return preview('valid', null)
      const c = constraintsFor(this.surface(s, 'sidebar'), g.constraints)[p.id]!
      const height = Math.max(c.min.height, Math.min(c.max.height, p.height + (g.kind.includes('n') ? -dy : dy)))
      const next = reconcileBarHeights({ ...g.snapshot, placements: g.snapshot.placements.map(q => q.id === p.id ? { ...q, height, preferred: { width: q.width, height } } : q) })
      if (!next) return preview('blocked', 'space')
      this.put(next); return preview('valid', null)
    }
    const at = this.surface(s, p.region), snapshot = g.snapshot, panels = panelIds(snapshot)
    const peers = snapshot.placements.filter(q => q.region === p.region && !panels.has(q.id)), cs = constraintsFor(at, g.constraints)
    const adapted = p.region === 'main' && snapshot.reference.main.height !== at.height ? projectRegion({ ...snapshot, placements: peers }, 'main', at, at.expanded, g.constraints) : null
    if (adapted && !adapted.feasible) { g.alignment = undefined; this.message = 'Sem espaço para os mínimos deste widget. A última prévia válida foi mantida.'; return preview('blocked', 'space') }
    const source = adapted?.placements ?? peers, original = g.kind === 'move' ? source.find(q => q.id === p.id)! : p
    const requested = candidate(original, dx, dy, g.kind, at, cs[p.id]!)
    const alignment = over ? alignedGesture(source, p.id, requested, at, cs, g.kind, g.alignment) : null
    const result = alignment?.result ?? reflow(source, p.id, requested, at, cs, g.kind)
    g.alignment = result.status === 'valid' ? alignment?.locks : undefined
    if (result.status === 'blocked') { this.message = 'Sem espaço para os mínimos deste widget. A última prévia válida foi mantida.'; return preview('blocked', result.reason ?? null, [], {}, result.states, result.probes) }
    const live = this.live.organization
    this.put({ ...snapshot, organization: { ...live, bars: live.bars.map(bar => bar.id === live.activeBar ? { ...bar, members: [...bar.members], positions: { ...bar.positions } } : bar) },
      reference: { ...snapshot.reference, [p.region]: { width: at.width, height: at.height } }, placements: snapshot.placements.map(q => result.placements.find(next => next.id === q.id) ?? q) })
    this.message = 'Prévia válida. Ao soltar, posições e tamanhos serão mantidos para o próximo gesto. Salve ou cancele.'
    return preview('valid', null, alignment?.guides ?? [], alignment?.locks ?? {}, result.states, result.probes)
  }
  commit() {
    if (!this.gesture) return false
    this.gesture = null
    const settled = settleSnapshot(this.live)
    if (settled !== this.live) this.put(settled)
    this.history.finish(this.current()); return true
  }
  cancelGesture() {
    const g = this.gesture
    if (!g) return false
    this.gesture = null
    const before = this.history.abort(); if (before) this.put(before.snapshot)
    this.put(g.source); this.message = 'Gesto cancelado. A prévia anterior foi restaurada.'; return true
  }
  drop(region: Region, at: { x: number; y: number }, s: SessionSurfaces) {
    const g = this.gesture
    if (!g) return false
    if (g.kind !== 'move' || (region === g.original.region && region !== 'sidebar')) return this.commit()
    const { feasible } = this.view(s), bar = this.live.organization.activeBar
    this.cancelGesture()
    if (region === g.original.region) {
      const source = { ...g.snapshot, organization: { ...g.snapshot.organization, activeBar: bar } }
      const result = moveView(source, this.registry, g.id, this.surface(s, 'sidebar'), { x: 0, y: at.y }, g.sourceBar)
      if (result) { this.action(settleSnapshot(result)); this.message = 'Widget inserido na barra lateral. Salve ou cancele.'; return true }
      this.put({ ...g.source, organization: { ...g.source.organization, activeBar: bar } }); this.message = 'Destino incompatível. A composição anterior foi preservada.'; return false
    }
    const result = feasible[region] ? moveView(g.snapshot, this.registry, g.id, this.surface(s, region), at, g.sourceBar) : null
    if (result) { this.action(settleSnapshot(result)); this.message = `Widget transferido para ${REGION_LABELS[region]}. Salve ou cancele.`; return true }
    this.message = 'Transferência incompatível ou sem espaço. A composição anterior foi restaurada.'
    const plan = groupTransferPlan(g.source, this.registry, g.id, region)
    if (plan) this.message = plan.reason ?? 'Sem espaço para todas as abas elegíveis. Composição preservada.'
    return false
  }
  undo() { const next = this.history.undo(this.current()); if (next) this.put(next.snapshot); return !!next }
  redo() { const next = this.history.redo(this.current()); if (next) this.put(next.snapshot); return !!next }
  add(typeId: string, region: Region, at: { x: number; y: number } | undefined, s: SessionSurfaces) {
    if (!this.editing) return false
    if (panelIds(this.live).size && region === 'main') return false
    const next = addWidget(this.view(s).view, this.registry, typeId, this.surface(s, region), at, new Set())
    if (!next) { this.message = 'Widget incompatível ou sem espaço nesta área.'; return false }
    return this.action(next)
  }
  save(conclude: boolean, s: SessionSurfaces) {
    if (!this.editing) return false
    const { view, feasible } = this.view(s), constraints = constraintsForViews(this.live, this.registry), panels = panelIds(this.live)
    const visible = activePlacements(this.live).filter(p => constraints[p.id] && !panels.has(p.id))
    if ((['main', 'sidebar', 'bottom'] as const).some(r => !feasible[r] && visible.some(p => p.region === r))) { this.message = 'Espaço insuficiente. Amplie a região antes de salvar.'; return false }
    const next = panels.size ? this.live : { ...view, organization: this.live.organization }
    if (this.history.active) return false
    let validated: WorkbenchSnapshot
    try { validated = parseWorkbench(serializeWorkbench({ ...next, ...settleSnapshot(next) }, this.registry), this.registry) }
    catch { this.message = 'Composição inválida ou sem espaço. A prévia e os dados salvos foram preservados.'; return false }
    const result = writeWorkbench(this.storage, validated, this.registry, this.observed, this.observed === null ? null : undefined)
    if (result.error) { this.message = result.error; return false }
    this.observed = result.raw; this.committed = structuredClone(validated)
    this.checkpoint = { ...this.current(), snapshot: structuredClone(validated), slots: [], formatId: null }
    this.baseline = formatSignature(validated, [])
    this.put(validated); this.recovery = false
    if (conclude) { this.editing = false; this.history.clear() }
    this.message = conclude ? 'Composição salva. Edição concluída.' : 'Edição salva. O checkpoint de Cancelar foi atualizado.'
    return true
  }
  cancel() {
    this.gesture = null; this.history.clear(); this.put(structuredClone(this.checkpoint.snapshot))
    this.editing = false; this.recovery = this.initialRecovery && this.observed === this.initialRaw
    this.message = 'Edição cancelada. Último checkpoint confirmado restaurado.'
  }
}

type SessionStep = { op: 'begin' | 'commit' | 'cancelGesture' | 'undo' | 'redo' | 'save' | 'conclude' | 'cancel' | 'external' }
  | { op: 'pickup'; id: string; kind: Kind } | { op: 'frame'; dx: number; dy: number; over: boolean }
  | { op: 'drop'; region: Region; x: number; y: number } | { op: 'add'; typeId: string; region: Region; x?: number; y?: number }
  | { op: 'surfaces'; main: Size; sidebar: Size; bottom: Size; expanded: boolean }
interface SessionScript { name: string; registry: RegistryName; stored: string | null; demo: boolean; surfaces: SessionSurfaces; steps: SessionStep[] }
function sessionFixtures() {
  const demoRaw = serializeWorkbench(initialWorkbench(true), registryOf('demo'))
  const wide: SessionSurfaces = { sizes: { main: { width: 1567, height: 774 }, sidebar: { width: 253, height: 950 }, bottom: { width: 1543, height: 147 } }, expanded: false }
  const compact: SessionSurfaces = { sizes: { main: { width: 647, height: 414 }, sidebar: { width: 253, height: 599 }, bottom: { width: 647, height: 147 } }, expanded: false }
  const frames = (...values: [number, number, boolean?][]): SessionStep[] => values.map(([dx, dy, over]) => ({ op: 'frame', dx, dy, over: over ?? true }))
  const scripts: SessionScript[] = [
    { name: 'demo-wide', registry: 'demo', stored: demoRaw, demo: true, surfaces: wide, steps: [
      { op: 'pickup', id: 'summary', kind: 'se' }, { op: 'undo' }, { op: 'begin' },
      { op: 'pickup', id: 'summary', kind: 'se' }, ...frames([40, 30], [160, 120], [-60, -40], [0, 0], [100, 50]), { op: 'commit' },
      { op: 'undo' }, { op: 'redo' },
      { op: 'pickup', id: 'queue', kind: 'move' }, ...frames([-300, 200], [-300, 200, false], [-5, 3]), { op: 'cancelGesture' },
      { op: 'add', typeId: 'host:file-editor', region: 'main', x: 300, y: 300 }, { op: 'save' },
      { op: 'pickup', id: 'activity', kind: 'nw' }, ...frames([-50, -40], [-400, -300]), { op: 'commit' }, { op: 'undo' }, { op: 'undo' }, { op: 'redo' },
      { op: 'cancel' }, { op: 'begin' },
      { op: 'pickup', id: 'summary', kind: 'move' }, ...frames([0, 400, false]), { op: 'drop', region: 'bottom', x: 100, y: 0 }, { op: 'undo' }, { op: 'redo' },
      { op: 'pickup', id: 'notes', kind: 's' }, ...frames([0, 80], [0, 2000]), { op: 'commit' },
      { op: 'pickup', id: 'library', kind: 'move' }, ...frames([0, -300]), { op: 'drop', region: 'sidebar', x: 0, y: 0 },
      { op: 'pickup', id: 'chart', kind: 'move' }, ...frames([-50, 0]), { op: 'drop', region: 'main', x: 200, y: 100 },
      { op: 'pickup', id: 'queue', kind: 'move' }, { op: 'drop', region: 'sidebar', x: 0, y: 10 },
      { op: 'conclude' }, { op: 'undo' }, { op: 'begin' }, { op: 'external' }, { op: 'save' }, { op: 'cancel' }
    ] },
    { name: 'demo-compact', registry: 'demo', stored: demoRaw, demo: true, surfaces: compact, steps: [
      { op: 'begin' }, { op: 'pickup', id: 'queue', kind: 'w' }, ...frames([30, 0], [-120, 0], [-200, 10]), { op: 'commit' },
      { op: 'pickup', id: 'properties', kind: 'move' }, ...frames([200, -50], [400, -200]), { op: 'commit' }, { op: 'save' },
      { op: 'surfaces', ...wide.sizes, expanded: false }, { op: 'pickup', id: 'summary', kind: 'e' }, ...frames([100, 0]), { op: 'commit' },
      { op: 'surfaces', main: { width: 300, height: 200 }, sidebar: { width: 253, height: 599 }, bottom: { width: 300, height: 147 }, expanded: false },
      { op: 'pickup', id: 'summary', kind: 'move' }, { op: 'save' }, { op: 'cancel' }
    ] },
    { name: 'production-empty', registry: 'production', stored: null, demo: false, surfaces: wide, steps: [
      { op: 'begin' }, { op: 'add', typeId: 'host:summary', region: 'main' }, { op: 'add', typeId: 'host:file-explorer', region: 'sidebar' },
      { op: 'add', typeId: 'host:file-editor', region: 'main', x: 0, y: 0 }, { op: 'add', typeId: 'host:terminal', region: 'bottom', x: 0, y: 0 },
      { op: 'add', typeId: 'host:git-changes', region: 'sidebar', x: 0, y: 0 }, { op: 'undo' }, { op: 'redo' }, { op: 'save' },
      { op: 'pickup', id: 'host:file-editor:view:main', kind: 'e' }, ...frames([200, 0], [-100, 0]), { op: 'commit' }, { op: 'conclude' }
    ] },
    { name: 'recovery', registry: 'demo', stored: '{"schemaVersion":9}', demo: true, surfaces: wide, steps: [
      { op: 'begin' }, { op: 'add', typeId: 'host:file-editor', region: 'main' }, { op: 'save' }, { op: 'cancel' }
    ] }
  ]
  return document({
    scripts: scripts.map(script => {
      const storage = memoryStorage(script.stored), session = new ReferenceSession(registryOf(script.registry), storage, script.demo)
      let surfaces = script.surfaces
      const observe = (index: number, step: SessionStep, result: unknown) => {
        const draft = JSON.stringify(session.live)
        return { index, step, result: result ?? null, editing: session.editing, recovery: session.recovery, canUndo: session.history.canUndo, canRedo: session.history.canRedo,
          gesture: !!session.gesture, pending: formatSignature(session.live) !== session.baseline, message: session.message, draftDigest: fnv1a(draft),
          draft: ['commit', 'save', 'conclude', 'cancel', 'drop'].includes(step.op) ? draft : null, stored: ['save', 'conclude'].includes(step.op) ? storage.getItem(WORKBENCH_KEY) : null, storedDigest: fnv1a(storage.getItem(WORKBENCH_KEY) ?? ''),
          committed: fnv1a(JSON.stringify(session.committed)), checkpoint: fnv1a(JSON.stringify(session.checkpoint.snapshot)) }
      }
      const start = { message: session.message, draft: JSON.stringify(session.live), recovery: session.recovery }
      const observations = script.steps.map((step, index) => {
        let result: unknown
        switch (step.op) {
          case 'begin': result = session.begin(surfaces); break
          case 'pickup': result = session.pickup(step.id, step.kind, surfaces); break
          case 'frame': result = session.frame(step.dx, step.dy, step.over, surfaces); break
          case 'commit': result = session.commit(); break
          case 'cancelGesture': result = session.cancelGesture(); break
          case 'drop': result = session.drop(step.region, { x: step.x, y: step.y }, surfaces); break
          case 'undo': result = session.undo(); break
          case 'redo': result = session.redo(); break
          case 'add': result = session.add(step.typeId, step.region, step.x === undefined ? undefined : { x: step.x, y: step.y! }, surfaces); break
          case 'save': result = session.save(false, surfaces); break
          case 'conclude': result = session.save(true, surfaces); break
          case 'cancel': session.cancel(); break
          case 'external': storage.setItem(WORKBENCH_KEY, (storage.getItem(WORKBENCH_KEY) ?? '') + ' '); break
          case 'surfaces': surfaces = { sizes: { main: step.main, sidebar: step.sidebar, bottom: step.bottom }, expanded: step.expanded }; break
        }
        return observe(index, step, result)
      })
      return { name: script.name, registry: script.registry, stored: script.stored, demo: script.demo, surfaces: script.surfaces, start, observations }
    })
  })
}

/** Session slots as plain records (`sidebarBar` explicit) for the Rust reader. */
const slotRecords = (slots: readonly SessionSlot[]) => slots.map(slot => ({ id: slot.id, region: slot.region, x: slot.x, y: slot.y, width: slot.width, height: slot.height,
  sidebarBar: slot.sidebarBar ?? null, reference: slot.reference }))
/** Composition library, apply (format and widgets), capture and format-slot reservations. */
function compositionFixtures() {
  const { docs } = documents(), demo = registryOf('demo')
  const parsed = (name: string) => { const item = docs.find(doc => doc.name === name)!; return parseWorkbench(item.raw, registryOf(item.registry)) }
  const library = parsed('library'), full = structuredClone(library)
  for (let i = 3; i < 9; i++) full.organization.compositions.push({ ...structuredClone(library.organization.compositions[0]!), id: `composition:preset-${i}`, name: `Preset ${i}` })
  full.organization.favorites = ['system:default', 'system:focus', 'system:balanced', ...[0, 1, 2, 3, 4, 5].map(i => `composition:preset-${i}`)]
  let emptied = parsed('initial-demo'), sidebarEmpty = parsed('initial-demo')
  for (const p of emptied.placements.filter(p => p.region === 'main')) emptied = removePresence(emptied, p.id, demo)
  for (const p of sidebarEmpty.placements.filter(p => p.region === 'sidebar')) sidebarEmpty = removePresence(sidebarEmpty, p.id, demo)
  const all = [...docs.filter(doc => ['library', 'initial-demo', 'initial-production', 'adopted-default', 'group-composition', 'group-main', 'portable-v3'].includes(doc.name)),
    { name: 'library-full', registry: 'demo' as const, raw: serializeWorkbench(full, demo) },
    { name: 'main-empty', registry: 'demo' as const, raw: serializeWorkbench(emptied, demo) },
    { name: 'sidebar-empty', registry: 'demo' as const, raw: serializeWorkbench(sidebarEmpty, demo) }]
  const load = (name: string) => { const item = all.find(doc => doc.name === name)!, registry = registryOf(item.registry); return { registry, source: parseWorkbench(item.raw, registry) } }
  const lookup = (source: WorkbenchSnapshot, id: string, demoFixtures: boolean) => [...presets(demoFixtures), ...source.organization.compositions].find(item => item.id === id)!
  const json = (value: unknown) => value ? JSON.stringify(value) : null
  const cases: Record<string, unknown>[] = [true, false].map(demoFixtures => ({ kind: 'system', name: `system-${demoFixtures ? 'demo' : 'production'}`, demo: demoFixtures, expected: JSON.stringify(presets(demoFixtures)) }))
  const apply = (name: string, document: string, composition: string, mode: 'format' | 'widgets', demoFixtures = true) => {
    const { registry, source } = load(document)
    cases.push({ kind: 'apply', name, document, composition, mode, demo: demoFixtures, expected: json(applyComposition(source, registry, lookup(source, composition, demoFixtures), mode)) })
  }
  apply('library-default-format', 'library', 'system:default', 'format')
  apply('library-focus-format', 'library', 'system:focus', 'format')
  apply('library-balanced-widgets', 'library', 'system:balanced', 'widgets')
  apply('library-preset-widgets', 'library', 'composition:preset-1', 'widgets')
  apply('library-format-only', 'library', 'composition:format-only', 'format')
  apply('library-format-only-widgets', 'library', 'composition:format-only', 'widgets')
  apply('initial-default-widgets', 'initial-demo', 'system:default', 'widgets')
  apply('initial-focus-format', 'initial-demo', 'system:focus', 'format')
  apply('adopted-focus-format', 'adopted-default', 'system:focus', 'format')
  apply('adopted-balanced-widgets', 'adopted-default', 'system:balanced', 'widgets')
  apply('production-default-format', 'initial-production', 'system:default', 'format', false)
  apply('production-balanced-widgets', 'initial-production', 'system:balanced', 'widgets', false)
  apply('production-demo-widgets', 'initial-production', 'system:balanced', 'widgets', true)
  apply('group-widgets', 'group-composition', 'composition:grouped', 'widgets')
  apply('group-format', 'group-composition', 'composition:grouped', 'format')
  apply('portable-widgets', 'portable-v3', 'composition:portable-1', 'widgets')
  apply('portable-format', 'portable-v3', 'composition:portable-1', 'format')
  apply('empty-focus-format', 'main-empty', 'system:focus', 'format')
  const scene = (name: string, document: string, composition: string, mode: 'format' | 'widgets', scopes: Region[]) => {
    const { registry, source } = load(document), displayed = applyComposition(source, registry, lookup(source, composition, true), mode)!
    cases.push({ kind: 'scene', name, document, composition, mode, scopes, expected: JSON.stringify(compositionScene(source, displayed, scopes)) })
  }
  scene('scene-main', 'library', 'system:default', 'format', ['main'])
  scene('scene-both', 'library', 'system:balanced', 'widgets', ['main', 'bottom'])
  const favorite = (name: string, document: string, id: string, value: boolean, makeDefault = false, replace?: string) => {
    const { source } = load(document)
    cases.push({ kind: 'favorite', name, document, id, favorite: value, makeDefault, replace: replace ?? null, expected: json(favoriteComposition(source, id, value, makeDefault, replace)) })
  }
  favorite('favorite-add', 'library', 'system:focus', true)
  favorite('favorite-again', 'library', 'system:default', true)
  favorite('favorite-remove-default', 'library', 'composition:preset-1', false)
  favorite('favorite-make-default', 'library', 'composition:preset-2', true, true)
  favorite('favorite-default-unfavored', 'library', 'composition:preset-2', false, true)
  favorite('favorite-unknown', 'library', 'composition:nowhere', true)
  favorite('favorite-full', 'library-full', 'composition:format-only', true)
  favorite('favorite-full-replace-default', 'library-full', 'composition:format-only', true, false, 'composition:preset-1')
  favorite('favorite-full-replace-missing', 'library-full', 'composition:format-only', true, false, 'composition:nowhere')
  favorite('favorite-full-default', 'library-full', 'composition:format-only', true, true, 'system:focus')
  for (const document of ['library', 'library-full', 'initial-demo']) for (const favorites of [false, true]) {
    cases.push({ kind: 'order', name: `order-${document}-${favorites ? 'favorites' : 'saved'}`, document, favorites, expected: compositionOrder(load(document).source, favorites) })
  }
  const reorder = (name: string, document: string, id: string, before: string | null, favorites = false) => {
    cases.push({ kind: 'reorder', name, document, id, before, favorites, expected: json(reorderComposition(load(document).source, id, before, favorites)) })
  }
  reorder('reorder-before', 'library', 'system:default', 'composition:preset-2')
  reorder('reorder-end', 'library', 'composition:preset-2', null)
  reorder('reorder-same', 'library', 'composition:preset-2', 'system:focus')
  reorder('reorder-self', 'library', 'system:focus', 'system:focus')
  reorder('reorder-unknown', 'library', 'composition:nowhere', null)
  reorder('reorder-unknown-before', 'library', 'system:focus', 'composition:nowhere')
  reorder('reorder-favorites', 'library', 'composition:preset-1', 'system:default', true)
  reorder('reorder-favorites-missing', 'library', 'system:focus', null, true)
  reorder('reorder-initial', 'initial-demo', 'system:balanced', 'system:default')
  const slotsOf = (document: string, composition: string) => { const { source } = load(document); return compositionSlots(lookup(source, composition, true), source) }
  for (const [document, composition] of [['main-empty', 'system:focus'], ['main-empty', 'system:default'], ['initial-demo', 'system:focus'], ['library', 'composition:format-only']] as const) {
    cases.push({ kind: 'slots', name: `slots-${document}-${composition}`, document, composition, expected: slotRecords(slotsOf(document, composition)) })
  }
  const capture = (name: string, document: string, mode: Composition['mode'], scopes: Region[], chrome: ChromePatch | null, slots: SessionSlot[] = [], current?: boolean) => {
    const { source } = load(document)
    const made = current === undefined ? captureComposition(source, 'Capturada', mode, scopes, chrome ?? undefined, slots) : captureCurrentComposition(source, 'Capturada', scopes, current, slots)
    cases.push({ kind: 'capture', name, document, mode, scopes, chrome, slots: slotRecords(slots), current: current ?? null, expected: JSON.stringify({ ...made, id: 'composition:captured' }) })
  }
  // Saved compositions never scope the Sidebar; its slots are built directly to cover the bar guard.
  const focusSlots = slotsOf('main-empty', 'system:focus'), sidebarSlots: SessionSlot[] = [0, 1].map(i => ({ id: `session:manual:${i}`, region: 'sidebar', x: 0, y: i * 310,
    width: 253, height: 300, sidebarBar: 'home', reference: { width: 253, height: 950 } }))
  capture('capture-main-chrome', 'library', 'format-widgets', ['main'], { bottom: { size: 180 } })
  capture('capture-format-both', 'library', 'format', ['main', 'bottom'], null)
  capture('capture-current-both', 'library', 'format-widgets', ['main', 'bottom'], null, [], true)
  capture('capture-current-main', 'library', 'format-widgets', ['main'], null, [], false)
  capture('capture-group', 'group-composition', 'format-widgets', ['main'], { sidebar: { size: 250, visible: false } })
  capture('capture-with-slots', 'main-empty', 'format-widgets', ['main', 'bottom'], null, focusSlots)
  capture('capture-projected-slots', 'main-empty', 'format', ['main'], null, focusSlots.map(slot => projectSessionSlot(slot, { width: 1000, height: 700 })))
  capture('capture-sidebar-slots', 'sidebar-empty', 'format', ['sidebar'], null, [...sidebarSlots, ...sidebarSlots.map(slot => ({ ...slot, id: `${slot.id}:other`, sidebarBar: 'other' }))])
  const fill = (name: string, document: string, slots: SessionSlot[], id: string, surface: Surface, intention: SlotIntention, disabled: string[] = []) => {
    const { registry, source } = load(document), result = fillReservation(source, registry, slots, id, surface, intention, new Set(disabled))
    cases.push({ kind: 'fill', name, document, slots: slotRecords(slots), id, surface, intention, disabled,
      expected: result ? { snapshot: JSON.stringify(result.snapshot), slots: result.slots.map(slot => slot.id) } : null })
  }
  const emptyMain = load('main-empty').source, sidebarSurface: Surface = { region: 'sidebar', width: 253, height: 950, expanded: false }
  fill('fill-catalog', 'main-empty', focusSlots, focusSlots[0]!.id, main(emptyMain), { kind: 'catalog', typeId: 'host:file-editor' })
  fill('fill-catalog-projected', 'main-empty', focusSlots, focusSlots[1]!.id, { region: 'main', width: 1000, height: 700, expanded: false }, { kind: 'catalog', typeId: 'host:notes' })
  fill('fill-move-bottom', 'main-empty', focusSlots, focusSlots[1]!.id, main(emptyMain), { kind: 'move', viewId: 'chart', sourceBar: 'home' })
  fill('fill-move-sidebar', 'main-empty', focusSlots, focusSlots[0]!.id, main(emptyMain), { kind: 'move', viewId: 'notes', sourceBar: 'home' })
  fill('fill-move-wrong-bar', 'main-empty', focusSlots, focusSlots[0]!.id, main(emptyMain), { kind: 'move', viewId: 'notes', sourceBar: 'other' })
  fill('fill-move-missing', 'main-empty', focusSlots, focusSlots[0]!.id, main(emptyMain), { kind: 'move', viewId: 'nowhere', sourceBar: 'home' })
  fill('fill-wrong-region', 'main-empty', focusSlots, focusSlots[0]!.id, { region: 'bottom', width: 1543, height: 147, expanded: false }, { kind: 'catalog', typeId: 'host:terminal' })
  fill('fill-unknown-slot', 'main-empty', focusSlots, 'session:nowhere', main(emptyMain), { kind: 'catalog', typeId: 'host:file-editor' })
  fill('fill-sidebar', 'sidebar-empty', sidebarSlots, sidebarSlots[0]!.id, sidebarSurface, { kind: 'catalog', typeId: 'host:file-explorer' })
  fill('fill-sidebar-other-bar', 'sidebar-empty', sidebarSlots.map(slot => ({ ...slot, sidebarBar: 'other' })), sidebarSlots[0]!.id, sidebarSurface, { kind: 'catalog', typeId: 'host:file-explorer' })
  portableCases(all, load, cases)
  cases.push(...libraryScripts(load))
  return document({ cases, documents: all })
}

type LibraryDraft = Pick<SessionDraft, 'snapshot' | 'slots' | 'formatId' | 'formatMode' | 'formatSource'>
/** The displayed scene of `useTransaction`/`App.tsx` (projected regions, measured references). */
function displayedView(live: WorkbenchSnapshot, registry: Registry, s: SessionSurfaces) {
  const constraints = constraintsForViews(live, registry), panels = panelIds(live)
  const visible = { ...live, placements: activePlacements(live).filter(p => constraints[p.id] && !panels.has(p.id)) }
  const projected = Object.fromEntries((['main', 'sidebar', 'bottom'] as const).map(r => [r, projectRegion(visible, r, s.sizes[r], s.expanded && r === 'main', constraints)])) as Record<Region, ReturnType<typeof projectRegion>>
  const view: WorkbenchSnapshot = { ...live, reference: { ...live.reference }, placements: live.placements.map(p => projected[p.region].placements.find(q => q.id === p.id) ?? p) }
  for (const r of ['main', 'sidebar', 'bottom'] as const) {
    const m = s.sizes[r]
    if (projected[r].feasible && m.width > 0 && m.height > 0) view.reference[r] = { width: m.width, height: r === 'sidebar' ? Math.max(m.height, projected.sidebar.world.height) : m.height }
  }
  return view
}
/** `applyLocal` of CompositionLibrary.tsx over a draft, transcribed without React. */
function applyLocalReference(draft: LibraryDraft, view: WorkbenchSnapshot, registry: Registry, item: Composition, requested: 'format' | 'widgets'): LibraryDraft | string {
  const scene = compositionScene(draft.snapshot, view, item.scopes)
  const remainingSource = draft.formatSource?.placements.filter(p => !item.scopes.includes(p.region)) ?? []
  const retainedSource = remainingSource.length ? { placements: remainingSource, reference: structuredClone(draft.formatSource!.reference) } : null
  const slots = (next: WorkbenchSnapshot) => [...draft.slots.filter(slot => !item.scopes.includes(slot.region)), ...compositionSlots(item, next)]
  if (requested === 'format' && draft.formatMode === 'format' && draft.formatId === item.id && view.placements.some(p => item.scopes.includes(p.region))) {
    if (view.organization.groups?.entries.some(group => view.placements.some(p => p.id === group.frameId && item.scopes.includes(p.region)))) return 'Separe as abas antes de converter grupos em espaços reservados.'
    const next = { ...compositionChrome(scene, item), placements: scene.placements.filter(p => !item.scopes.includes(p.region)) }
    return { snapshot: next, slots: slots(next), formatId: item.id, formatMode: 'format', formatSource: {
      placements: [...remainingSource, ...view.placements.filter(p => item.scopes.includes(p.region))],
      reference: { ...(retainedSource?.reference ?? view.reference), ...Object.fromEntries(item.scopes.map(region => [region, structuredClone(view.reference[region])])) } } }
  }
  const base = requested === 'format' && draft.formatSource ? { ...scene, placements: [...scene.placements, ...draft.formatSource.placements.filter(p => item.scopes.includes(p.region)
    && !view.placements.some(q => q.id === p.id || q.region === p.region))] } : scene
  const next = applyComposition(base, registry, item, requested)
  if (!next) return 'Composição incompatível ou sem espaço. Amplie a região e tente novamente.'
  return { snapshot: next, slots: slots(next), formatId: item.id, formatMode: requested, formatSource: retainedSource }
}
type LibraryStep = { op: 'apply'; composition: string; mode: 'format' | 'widgets' } | { op: 'fill'; slot: number; typeId: string }
/** Library scripts: each step applies to the previous draft, as successive clicks do. */
function libraryScripts(load: (name: string) => { registry: Registry; source: WorkbenchSnapshot }) {
  const wide: SessionSurfaces = { sizes: { main: { width: 1567, height: 774 }, sidebar: { width: 253, height: 950 }, bottom: { width: 1543, height: 147 } }, expanded: false }
  const narrow: SessionSurfaces = { sizes: { main: { width: 1100, height: 600 }, sidebar: { width: 253, height: 700 }, bottom: { width: 1100, height: 147 } }, expanded: false }
  const a = (composition: string, mode: 'format' | 'widgets' = 'format'): LibraryStep => ({ op: 'apply', composition, mode })
  const scripts: { name: string; document: string; demo: boolean; surfaces: SessionSurfaces; steps: LibraryStep[] }[] = [
    { name: 'library-toggle', document: 'library', demo: true, surfaces: wide, steps: [a('system:focus'), a('system:focus'), a('system:default'), a('system:default'), a('system:default'),
      a('system:balanced', 'widgets'), a('composition:format-only'), a('composition:format-only'), { op: 'fill', slot: 0, typeId: 'host:file-editor' }, { op: 'fill', slot: 0, typeId: 'host:queue' },
      a('composition:format-only'), a('composition:preset-1', 'widgets')] },
    { name: 'library-narrow', document: 'library', demo: true, surfaces: narrow, steps: [a('system:default'), a('system:default'), a('system:focus'), a('system:balanced'), a('system:balanced')] },
    { name: 'production-empty', document: 'initial-production', demo: false, surfaces: wide, steps: [a('system:default'), { op: 'fill', slot: 0, typeId: 'host:file-editor' },
      { op: 'fill', slot: 0, typeId: 'host:terminal' }, a('system:default'), a('system:default'), a('system:focus', 'widgets')] },
    { name: 'group-tabs', document: 'group-main', demo: true, surfaces: wide, steps: [a('system:default'), a('system:default'), a('system:focus'), a('system:focus')] }
  ]
  return scripts.map(script => {
    const { registry, source } = load(script.document)
    let draft: LibraryDraft = { snapshot: source, slots: [], formatId: null, formatMode: null, formatSource: null }
    const record = (value: LibraryDraft | string) => typeof value === 'string' ? { error: value } : { snapshot: JSON.stringify(value.snapshot), slots: slotRecords(value.slots),
      formatId: value.formatId, formatMode: value.formatMode ?? null, formatSource: value.formatSource ? JSON.stringify(value.formatSource) : null }
    const observations = script.steps.map(step => {
      const view = displayedView(draft.snapshot, registry, script.surfaces)
      let result: LibraryDraft | string
      if (step.op === 'apply') {
        const item = [...presets(script.demo), ...draft.snapshot.organization.compositions].find(entry => entry.id === step.composition)!
        result = applyLocalReference(draft, view, registry, item, step.mode)
      } else {
        const slot = draft.slots[step.slot]
        const filled = slot && fillReservation(view, registry, draft.slots, slot.id, { ...script.surfaces.sizes[slot.region], region: slot.region, expanded: script.surfaces.expanded && slot.region === 'main' },
          { kind: 'catalog', typeId: step.typeId }, new Set())
        result = filled ? { ...draft, snapshot: filled.snapshot, slots: filled.slots } : 'Espaço indisponível.'
      }
      if (typeof result !== 'string') draft = result
      return { step, expected: record(result) }
    })
    return { kind: 'library', name: script.name, document: script.document, demo: script.demo, surfaces: script.surfaces, observations }
  })
}

type FixtureDoc = { name: string; registry: RegistryName; raw: string }
/** Portable recipes: file text, export, import naming, dependencies and widget resolution. */
function portableCases(all: FixtureDoc[], load: (name: string) => { registry: Registry; source: WorkbenchSnapshot }, cases: Record<string, unknown>[]) {
  const outcome = <T>(run: () => T, value: (result: T) => unknown) => { const result = attempt(run); return result.ok ? { ok: true, value: value(result.value) } : { ok: false, error: result.error } }
  const plugins = registryOf('plugins-production'), recipeOf = (document: string, id: string) => load(document).source.organization.compositions.find(item => item.id === id)!.portable!
  const recipe = recipeOf('portable-v3', 'composition:portable-1'), text = serializePortableLayout(recipe)
  const fileText = (name: string, value: string) => cases.push({ kind: 'text', name, text: value, expected: outcome(() => parsePortableText(value), serializePortableLayout) })
  fileText('text-canonical', text)
  fileText('text-pretty', JSON.stringify(JSON.parse(text), null, 2))
  fileText('text-duplicate-top', text.replace('"name":', '"name":"Outro","name":'))
  fileText('text-duplicate-nested', text.replace('"key":"s1",', '"key":"s1","key":"s1",'))
  fileText('text-sibling-keys', text)
  fileText('text-key-in-string', text.replace('"name":"Receita portátil"', '"name":"{\\"a\\":1,\\"a\\":2}"'))
  fileText('text-escaped-key', text.replace('"name":', '"na\\u006de":'))
  fileText('text-escaped-duplicate', text.replace('"name":', '"name":"x","na\\u006de":'))
  fileText('text-invalid-json', text.slice(0, -1))
  fileText('text-oversized', text + ' '.repeat(64 * 1024))
  fileText('text-bom', '﻿' + text)
  fileText('text-not-object', '[]')
  // A Main-only plugin scene without demo fixtures: host and plugin widgets can be exported.
  let bound = parseWorkbench(serializeWorkbench(initialWorkbench(false), plugins), plugins)
  const add = (typeId: string, region: Region) => { bound = addWidget(bound, plugins, typeId, { ...bound.reference[region], region, expanded: false }) ?? bound }
  add('host:file-editor', 'main'); add('host:terminal', 'bottom'); add(essentials('notes'), 'main'); add(essentials('checklist'), 'main')
  const viewOf = (name: string) => bound.organization.views.find(view => view.typeId === essentials(name))!.id
  const grouped = groupWidgets(bound, plugins, viewOf('notes'), viewOf('checklist'))!
  grouped.organization.groups!.entries[0]!.id = GROUP_ID
  grouped.organization.compositions.push({ ...captureComposition(grouped, 'Com grupo', 'format-widgets', ['main'], { bottom: { size: 180 } }), id: 'composition:grouped' })
  bound.organization.compositions.push({ ...captureComposition(bound, 'Com editor', 'format-widgets', ['main', 'bottom'], { sidebar: { size: 260 }, bottom: { size: 180 } }), id: 'composition:bound' })
  let twice = bound
  twice = addWidget(twice, plugins, essentials('notes'), { ...twice.reference.bottom, region: 'bottom', expanded: false })!
  const names = structuredClone(load('library').source)
  const long = 'A'.repeat(100), astral = 'A'.repeat(95) + '\u{1F600}' + 'BBB'
  for (const [i, name] of [long, astral, 'Equilibrado (2)'].entries()) names.organization.compositions.push({ ...structuredClone(names.organization.compositions[3]!), id: `composition:named-${i}`, name })
  const capacity = structuredClone(load('library').source)
  while (capacity.organization.compositions.length < 100) capacity.organization.compositions.push({ ...structuredClone(capacity.organization.compositions[3]!), id: `composition:fill-${capacity.organization.compositions.length}` })
  all.push({ name: 'portable-bound', registry: 'plugins-production', raw: serializeWorkbench(bound, plugins) },
    { name: 'portable-grouped', registry: 'plugins-production', raw: serializeWorkbench(grouped, plugins) },
    { name: 'portable-twice', registry: 'plugins-production', raw: serializeWorkbench(twice, plugins) },
    { name: 'library-names', registry: 'demo', raw: serializeWorkbench(names, registryOf('demo')) },
    { name: 'library-capacity', registry: 'demo', raw: serializeWorkbench(capacity, registryOf('demo')) })
  const exported = (name: string, document: string, id: string) => {
    const { registry, source } = load(document), saved = [...presets(true), ...source.organization.compositions].find(item => item.id === id)!
    cases.push({ kind: 'export', name, document, composition: id, expected: outcome(() => exportPortableComposition(saved, registry), serializePortableLayout) })
  }
  exported('export-format-only', 'library', 'composition:format-only')
  exported('export-fixture-views', 'library', 'composition:preset-1')
  exported('export-system', 'library', 'system:default')
  exported('export-portable', 'portable-v3', 'composition:portable-1')
  exported('export-group', 'group-composition', 'composition:grouped')
  exported('export-bound', 'portable-bound', 'composition:bound')
  exported('export-grouped', 'portable-grouped', 'composition:grouped')
  const boundText = serializePortableLayout(exportPortableComposition(load('portable-bound').source.organization.compositions.find(item => item.id === 'composition:bound')!, plugins))
  const groupText = serializePortableLayout(exportPortableComposition(load('portable-grouped').source.organization.compositions.find(item => item.id === 'composition:grouped')!, plugins))
  const formatText = serializePortableLayout(exportPortableComposition(load('library').source.organization.compositions.find(item => item.id === 'composition:format-only')!, registryOf('demo')))
  const imported = (name: string, document: string, value: string, requested: string) => {
    const { source } = load(document)
    cases.push({ kind: 'import', name, document, text: value, requested, expected: outcome(() => importPortableComposition(source, parsePortableText(value), requested), item => JSON.stringify({ ...item, id: 'composition:imported' })) })
  }
  imported('import-plain', 'library', text, 'Receita portátil')
  imported('import-system-name', 'library', text, 'Padrão')
  imported('import-case-insensitive', 'library', text, '  padrão  ')
  imported('import-saved-name', 'library', formatText, 'Só formato')
  imported('import-third', 'library-names', formatText, 'Equilibrado')
  imported('import-long', 'library-names', formatText, long)
  imported('import-astral-cut', 'library-names', formatText, astral)
  imported('import-blank', 'library', text, '   ')
  imported('import-control', 'library', text, 'Nome\u0007')
  imported('import-too-long', 'library', text, 'B'.repeat(101))
  imported('import-capacity', 'library-capacity', text, 'Receita portátil')
  imported('import-group', 'portable-grouped', groupText, 'Grupo importado')
  const record = (document: string, value: string) => ({ ...importPortableComposition(load(document).source, parsePortableText(value), 'Importada'), id: 'composition:imported' })
  const dependencies = (name: string, document: string, value: string, disabled: string[] = []) => {
    const { registry, source } = load(document)
    cases.push({ kind: 'dependencies', name, document, text: value, disabled, expected: portableDependencies(source, registry, record(document, value), new Set(disabled)) })
  }
  dependencies('deps-none-local', 'portable-v3', text)
  dependencies('deps-bound', 'portable-bound', boundText)
  dependencies('deps-disabled', 'portable-bound', boundText, ['plugin:geppio.workspace-essentials'])
  dependencies('deps-twice', 'portable-twice', boundText)
  dependencies('deps-group', 'portable-grouped', groupText)
  dependencies('deps-group-ungrouped', 'portable-bound', groupText)
  dependencies('deps-group-demo', 'group-main', groupText)
  dependencies('deps-format', 'library', formatText)
  dependencies('deps-foreign', 'portable-bound', text)
  const uuid = crypto.randomUUID.bind(crypto)
  let counter = 0
  Object.defineProperty(crypto, 'randomUUID', { configurable: true, value: () => `00000000-0000-4000-8000-${String(++counter).padStart(12, '0')}` })
  try {
    const resolve = (name: string, document: string, value: string, choices: Record<string, string> = {}, disabled: string[] = []) => {
      const { registry, source } = load(document)
      const item = record(document, value)
      counter = 0
      const resolved = resolvePortableWidgets(source, registry, item, new Set(disabled), choices)
      cases.push({ kind: 'resolve', name, document, text: value, choices, disabled, expected: resolved ? JSON.stringify(resolved) : null })
    }
    resolve('resolve-bound', 'portable-bound', boundText)
    resolve('resolve-disabled', 'portable-bound', boundText, {}, ['plugin:geppio.workspace-essentials'])
    resolve('resolve-moved', 'portable-twice', boundText)
    resolve('resolve-explicit-choice', 'portable-bound', boundText, { v1: 'host:file-editor:view:main' })
    resolve('resolve-wrong-choice', 'portable-bound', boundText, { v1: 'host:terminal:view:bottom' })
    resolve('resolve-empty-choice', 'portable-bound', boundText, { v1: '' })
    resolve('resolve-unknown-key', 'portable-bound', boundText, { v9: 'nowhere' })
    resolve('resolve-group', 'portable-grouped', groupText)
    resolve('resolve-group-new', 'portable-bound', groupText)
    resolve('resolve-group-demo', 'group-main', groupText)
    resolve('resolve-format', 'library', formatText)
    resolve('resolve-foreign', 'portable-bound', text)
  } finally { Object.defineProperty(crypto, 'randomUUID', { configurable: true, value: uuid }) }
}

/** Presentation changes, the Main panel arrangement and the return to Normal (stage C2b). */
function presentationFixtures() {
  const registry = demoRegistry(), cases: Record<string, unknown>[] = []
  const doc = (snapshot: WorkbenchSnapshot) => serializeWorkbench(snapshot, registry)
  // Every source goes through the codec, as the Rust port reads it.
  const read = (snapshot: WorkbenchSnapshot) => parseWorkbench(doc(snapshot), registry)
  const change = (name: string, input: WorkbenchSnapshot, patch: PresentationPatch, id: string) => {
    const source = read(input)
    const result = attempt(() => changePresentation(source, patch, registry, id))
    cases.push({ kind: 'change', name, document: doc(source), patch, id, expected: result.ok ? doc(result.value) : null, error: result.ok ? null : result.error })
    return result.ok ? result.value : source
  }
  const base = initialWorkbench(true)
  const bottom = change('docked-bottom', base, { presentation: 'docked', anchor: 'bottom' }, 'properties')
  const left = change('docked-left-closed', bottom, { anchor: 'left', open: false }, 'properties')
  const top = change('overlay-top', bottom, { presentation: 'overlay', anchor: 'top' }, 'summary')
  const free = change('overlay-free', top, { presentation: 'overlay', anchor: null }, 'queue')
  const two = change('overlay-free-second', free, { presentation: 'overlay', anchor: null, position: { x: 30, y: 40 } }, 'activity')
  const wide = change('preferred-large', bottom, { preferred: { width: 900, height: 700 } }, 'properties')
  const right = change('docked-right', base, { presentation: 'docked', anchor: 'right', preferred: { width: 380, height: 260 } }, 'activity')
  change('occupied-edge', bottom, { presentation: 'docked', anchor: 'bottom' }, 'summary')
  change('anchor-required', base, { presentation: 'docked' }, 'properties')
  change('not-in-main', base, { presentation: 'docked', anchor: 'top' }, 'notes')
  change('back-to-normal', bottom, { presentation: 'normal' }, 'properties')
  change('open-toggle', bottom, { open: false }, 'properties')
  const sizes: Size[] = [{ width: 927, height: 494 }, { width: 600, height: 400 }, { width: 400, height: 300 }, { width: 1200, height: 700 }, { width: 200, height: 120 }]
  const scenes: [string, WorkbenchSnapshot][] = [['bottom', bottom], ['left', left], ['top', top], ['free', free], ['two', two], ['wide', wide], ['right', right]]
  for (const [name, input] of scenes) for (const size of sizes) {
    const source = read(input), constraints = constraintsForViews(source, registry)
    for (const [expanded, scrollbar] of [[false, 0], [true, 10]] as const) {
      const layout = arrangePresentations(source, size, constraints, expanded, scrollbar)
      cases.push({ kind: 'arrange', name: `${name}-${size.width}x${size.height}-${expanded ? 'expanded' : 'fit'}`, document: doc(source), size, expanded, scrollbar,
        expected: { normal: layout.normal, reservations: layout.reservations, adapted: layout.adapted, feasible: layout.feasible,
          panels: Object.values(layout.panels).map(p => ({ id: p.state.viewId, expanded: p.expanded, collapsed: p.collapsed, shown: p.shown, adapted: p.adapted })) } })
    }
  }
  const back = (name: string, input: WorkbenchSnapshot, id: string, size: Size) => {
    const source = read(input), result = attempt(() => returnToNormal(source, id, size, registry))
    cases.push({ kind: 'normal', name, document: doc(source), id, size, expected: result.ok && result.value ? doc(result.value) : null, error: result.ok ? null : result.error })
  }
  back('normal-from-bottom', bottom, 'properties', { width: 927, height: 494 })
  back('normal-from-top', top, 'summary', { width: 927, height: 494 })
  back('normal-from-free', two, 'activity', { width: 1200, height: 700 })
  back('normal-small', bottom, 'properties', { width: 400, height: 300 })
  back('normal-right', right, 'activity', { width: 1200, height: 700 })
  return document({ cases })
}

/* ---------------------------------------------------------------------------------------
 * Explorer (native D1a-1). The grant (main/explorer.ts DirectoryStore, inspectExplorerPath,
 * orderExplorerNodes), the shared rules (shared/explorer.ts) and the navigation session
 * (explorer-session.ts ExplorerSession) run unchanged against an in-memory Windows volume:
 * for the duration of each scenario node:fs/promises lstat/opendir/realpath read FakeFs,
 * node:crypto randomUUID issues `explorerId(1)`, `explorerId(2)`... and node:path and
 * process.platform behave as on Windows (syncBuiltinESMExports), then everything is restored.
 * The rows and keyboard of Explorer.tsx are transcribed (TSX does not load under
 * --experimental-strip-types). The Rust test replays the same FakeFs operations.
 * ------------------------------------------------------------------------------------- */
const explorerId = (n: number) => `00000000-0000-4000-8000-${String(n).padStart(12, '0')}`
const idOf = (id: string) => Number(id.slice(24))
const nodeOut = (node: ExplorerNode) => [idOf(node.id), node.name, node.kind]
/** JSON-safe text: a string with an unpaired surrogate travels as its UTF-16 code units. */
const spelled = (text: string): string | number[] => !/[\ud800-\udfff]/u.test(text) ? text : Array.from({ length: text.length }, (_, i) => text.charCodeAt(i))
/** The value of a grant call that resolved (the reference throws every refusal). */
function granted(result: ExplorerResult) {
  if (!result.ok) throw new Error(`fixture: unexpected ${result.code}`)
  return result
}
type FakePath = string | number[]
const fakeText = (path: FakePath) => typeof path === 'string' ? path : String.fromCharCode(...path)
type FakeKind = 'directory' | 'file' | 'symlink' | 'other'
type FsOp =
  | { op: 'dir' | 'file' | 'symlink' | 'other'; path: FakePath; links?: number }
  | { op: 'many'; dir: string; prefix: string; suffix?: string; count: number; kind: FakeKind; links?: number }
  | { op: 'remove' | 'replace' | 'unreadable' | 'readable'; path: string }
  | { op: 'canonical'; path: string; value: string }
interface FakeEntry { kind: FakeKind; links: number; ino: number; children: string[] }
const fakeError = (code: string) => Object.assign(new Error(`fixture filesystem: ${code}`), { code })
const fakeSplit = (path: string) => { const at = path.lastIndexOf('\\'); return { parent: at === 2 ? path.slice(0, 3) : path.slice(0, at), name: path.slice(at + 1) } }
const fakeStat = (entry: Pick<FakeEntry, 'kind' | 'links' | 'ino'>) => {
  const ino = BigInt(entry.ino)
  return { isSymbolicLink: () => entry.kind === 'symlink', isDirectory: () => entry.kind === 'directory', isFile: () => entry.kind === 'file',
    nlink: BigInt(entry.links), dev: 7n, ino, birthtimeNs: ino * 1000n }
}
/** One volume `C:\` (ino 1); every created entry takes the next ino; a directory enumerates in
 * creation order; a link may hold children (a junction's target), but is never enumerated. */
class FakeFs {
  readonly entries = new Map<string, FakeEntry>([['C:\\', { kind: 'directory', links: 1, ino: 1, children: [] }]])
  readonly canonical = new Map<string, string>()
  readonly unreadable = new Set<string>()
  private ino = 1
  apply(op: FsOp) {
    switch (op.op) {
      case 'dir': case 'file': case 'symlink': case 'other': this.create(fakeText(op.path), op.op === 'dir' ? 'directory' : op.op, op.links ?? 1); break
      case 'many': for (let i = 0; i < op.count; i++) this.create(`${op.dir}\\${op.prefix}${i}${op.suffix ?? ''}`, op.kind, op.links ?? 1); break
      case 'remove': { const { parent, name } = fakeSplit(op.path), holder = this.entries.get(parent)!; holder.children = holder.children.filter(child => child !== name); this.drop(op.path, true); break }
      case 'replace': { const entry = this.entries.get(op.path)!; this.drop(op.path, false); entry.ino = ++this.ino; entry.children = []; break }
      case 'unreadable': this.unreadable.add(op.path); break
      case 'readable': this.unreadable.delete(op.path); break
      case 'canonical': this.canonical.set(op.path, op.value); break
    }
  }
  private create(path: string, kind: FakeKind, links: number) {
    const { parent, name } = fakeSplit(path), holder = this.entries.get(parent)
    if (!holder || holder.kind === 'file' || holder.kind === 'other' || this.entries.has(path)) throw new Error(`fixture filesystem cannot create ${path}`)
    holder.children.push(name)
    this.entries.set(path, { kind, links, ino: ++this.ino, children: [] })
  }
  private drop(path: string, self: boolean) {
    for (const key of [...this.entries.keys()]) if (key.startsWith(path + '\\') || self && key === path) this.entries.delete(key)
  }
  lstat(path: string) { const entry = this.entries.get(path); if (!entry) throw fakeError('ENOENT'); return fakeStat(entry) }
  opendir(path: string) {
    const entry = this.entries.get(path)
    if (!entry || entry.kind !== 'directory' || this.unreadable.has(path)) throw fakeError('EACCES')
    const names = [...entry.children]
    return { async *[Symbol.asyncIterator]() { for (const name of names) yield { name } } }
  }
  realpath(path: string) { if (!this.entries.has(path)) throw fakeError('ENOENT'); return this.canonical.get(path) ?? path }
}
/** Every path exists as a directory (ino 1); records the reference's calls (a path longer
 * than 256 units by its length). */
class OpenFs {
  readonly calls: [string, string | number | number[]][] = []
  readonly canonical: string | null
  constructor(canonical: string | null) { this.canonical = canonical }
  private call(op: string, path: string) { this.calls.push([op, path.length > 256 ? path.length : spelled(path)]) }
  lstat(path: string) { this.call('lstat', path); return fakeStat({ kind: 'directory', links: 1, ino: 1 }) }
  opendir(): never { throw fakeError('EACCES') }
  realpath(path: string) { this.call('realpath', path); return this.canonical ?? path }
}
const PATH_KEYS = ['basename', 'dirname', 'isAbsolute', 'join', 'parse', 'relative', 'resolve', 'sep'] as const
async function onFakeWindows<T>(host: { lstat(path: string): unknown; opendir(path: string): unknown; realpath(path: string): string }, run: () => Promise<T>): Promise<T> {
  const fs = fsPromises as unknown as Record<string, unknown>, crypto = nodeCrypto as unknown as Record<string, unknown>
  const path = nodePath as unknown as Record<string, unknown>, windows = win32 as unknown as Record<string, unknown>
  const saved = { lstat: fs.lstat, opendir: fs.opendir, realpath: fs.realpath, randomUUID: crypto.randomUUID, path: PATH_KEYS.map(key => path[key]) }
  const platform = Object.getOwnPropertyDescriptor(process, 'platform')!
  let issued = 0
  fs.lstat = async (p: string) => host.lstat(p)
  fs.opendir = async (p: string) => host.opendir(p)
  fs.realpath = async (p: string) => host.realpath(p)
  crypto.randomUUID = () => explorerId(++issued)
  for (const key of PATH_KEYS) path[key] = windows[key]
  Object.defineProperty(process, 'platform', { ...platform, value: 'win32' })
  syncBuiltinESMExports()
  try { return await run() } finally {
    Object.assign(fs, { lstat: saved.lstat, opendir: saved.opendir, realpath: saved.realpath })
    crypto.randomUUID = saved.randomUUID
    PATH_KEYS.forEach((key, i) => { path[key] = saved.path[i] })
    Object.defineProperty(process, 'platform', platform)
    syncBuiltinESMExports()
  }
}
const failureCode = (error: unknown) => (explorerFailure(error) as { code: ExplorerError }).code
async function explorerAttempt<T>(run: () => Promise<T>) {
  try { return { ok: true as const, value: await run() } } catch (error) { return { ok: false as const, code: failureCode(error) } }
}
/** Listings up to 48 children are spelled out; larger ones keep a digest of the reference's
 * JSON.stringify (FNV-1a over UTF-16), the first three and the last child. */
function listedOut(children: ExplorerNode[]) {
  const json = JSON.stringify(children), bytes = Buffer.byteLength(json)
  return children.length <= 48 ? { children: children.map(nodeOut), bytes }
    : { count: children.length, head: children.slice(0, 3).map(nodeOut), last: nodeOut(children.at(-1)!), digest: fnv1a(json), bytes }
}
const retainedNodes = (store: DirectoryStore) => (store as unknown as { nodes: Map<string, unknown> }).nodes.size

function explorerNames(): string[] {
  const long = (n: number, unit = 'x') => unit.repeat(n)
  return ['', 'a', 'A', 'readme.md', '.', '..', '...', '..a', '.a', '.git', '.GIT', '.Git', '.gitignore', '.env.example', 'a.', 'a ', ' a', 'a b', 'a..b', 'a.b.',
    'con', 'CON', 'Con.txt', 'con.', 'con .txt', 'con  .txt', 'cona', 'con-1', 'icon', 'conin', 'conin$', 'CONOUT$', 'conin$.txt', 'conin$ .txt', 'conout$ ', 'conın$', 'prn', 'PRN.log', 'aux', 'Aux.c', 'auxiliary', 'nul', 'nul.tar.gz', 'NUL.txt',
    'com0', 'com1', 'COM9', 'com1.txt', 'com1 .txt', 'com10', 'com¹', 'COM²', 'com³', 'com⁴', 'com¹.txt', 'lpt1', 'LPT¹', 'lpt10', 'lpt0', 'lpt', 'ＣＯＮ', 'ſon',
    'FILE~1', 'file~a', '~1', 'a~', '~', 'a~1b', 'a~~1', '~١', 'PROGRA~1.TXT',
    'a/b', 'a\\b', 'a:b', 'a<b', 'a>b', 'a"b', 'a|b', 'a?b', 'a*b', '\u0000', 'a\n', 'a\t', '\u001f', '\u007f', 'a\u007fb', '\u0080', '\u009f', '\u00a0', '\u2028', '\ufeff', '\u200b',
    long(255), long(256), long(254) + '.', '😀'.repeat(127), '😀'.repeat(128), 'a' + '😀'.repeat(127), 'é'.repeat(255), 'é'.repeat(256), '中'.repeat(255),
    '\ud800', '\udc00', 'a\ud800b', '\udc00\ud800', '😀\ud800', 'a\ud83d',
    'café 😀.ts', 'Ünïcødé', '中文', 'ﬁle', 'İstanbul', 'ΣΑΣ', 'straße', 'Ǆ', 'x.GIT', 'git', '.git ', '.git.', '.git~1', '.g\u0130t', '\u212a', '\u212b', 'i\u0307', '\u017fon.txt']
}

function explorerPaths(): { path: string; canonical?: string }[] {
  const exact = (length: number) => { let path = 'C:\\'; while (path.length < length) path += (path.endsWith('\\') ? '' : '\\') + 'x'.repeat(Math.min(200, length - path.length - (path.endsWith('\\') ? 0 : 1))); return path }
  const paths = ['C:\\', 'c:\\', 'Z:\\', 'C:\\a', 'C:\\a\\b', 'c:\\Users\\Café\\😀 proj', 'C:\\a\\', 'C:\\\\', 'C:/a', 'C:\\a/b', 'C:/', 'C:a', 'C:', 'C', '', 'a\\b', '\\a', '/a',
    '\\\\server\\share\\a', '\\\\?\\C:\\a', '\\\\.\\C:\\a', '\\\\.\\pipe\\x', '1:\\a', 'é:\\a', 'C:\\a\\.\\b', 'C:\\a\\..\\b', 'C:\\a\\.', 'C:\\a\\..', 'C:\\.', 'C:\\..', 'C:\\a\\\\b',
    'C:\\a.', 'C:\\a ', 'C:\\ a', 'C:\\con', 'C:\\CON\\x', 'C:\\x\\nul.txt', 'C:\\a:b', 'C:\\a:b\\c', 'C:\\a\\FILE~1', 'C:\\.git', 'C:\\x\\.GIT\\y', 'C:\\...', 'C:\\..a', 'C:\\a\\b.', ' C:\\a',
    'C:\\a\\\u0001', 'C:\\a<b', 'C:\\a"b', 'C:\\a|b', 'C:\\a\ud800', 'C:\\\udc00\\x',
    'C:\\' + 'x'.repeat(255), 'C:\\' + 'x'.repeat(256), 'C:\\a\\' + 'é'.repeat(256), exact(8192), exact(8193), exact(8191) + '\\']
  return [...paths.map(path => ({ path })),
    { path: 'C:\\Proj', canonical: 'c:\\proj' }, { path: 'C:\\proj', canonical: 'C:\\PROJ' }, { path: 'C:\\a', canonical: 'C:\\b' }, { path: 'C:\\a', canonical: 'C:\\a\\' },
    { path: 'C:\\\u0130', canonical: 'C:\\i\u0307' }, { path: 'C:\\ΣΑΣ', canonical: 'C:\\σας' }, { path: 'C:\\straße', canonical: 'C:\\STRASSE' }, { path: 'C:\\\u212a', canonical: 'C:\\k' },
    { path: 'C:\\a', canonical: '\\\\?\\C:\\a' }]
}

function explorerSorts() {
  const lists: [string, ExplorerNode['kind']][][] = [
    [['z-folder', 'directory'], ['a-folder', 'directory'], ['b.txt', 'file'], ['A.ts', 'file']],
    [['b', 'file'], ['B', 'file'], ['a', 'file'], ['A', 'file'], ['á', 'file'], ['Á', 'file'], ['ä', 'directory'], ['z', 'blocked'], ['Z', 'directory']],
    [['😀', 'file'], ['\uff5a', 'file'], ['\ue000', 'file'], ['中', 'file'], ['ÿ', 'file'], ['Ÿ', 'file'], ['~', 'file'], ['_', 'file'], ['-', 'file'], ['.', 'file'], [' ', 'file']],
    [['1', 'file'], ['10', 'file'], ['2', 'file'], ['a10', 'file'], ['a2', 'file'], ['A1', 'file'], ['a1', 'blocked']],
    [['ΑΣ', 'file'], ['ας', 'file'], ['ασ', 'file'], ['ΑΣ.txt', 'file'], ['ας.txt', 'file'], ['ασ.txt', 'file'], ['Σ', 'file'], ['σ', 'file']],
    [['\u0130', 'file'], ['i', 'file'], ['I', 'file'], ['\u0131', 'file'], ['i\u0307', 'file'], ['\u00df', 'file'], ['ss', 'file'], ['SS', 'file'], ['\u1e9e', 'file']],
    [['\u01c4', 'file'], ['\u01c5', 'file'], ['\u01c6', 'file'], ['\u212a', 'file'], ['k', 'file'], ['K', 'file'], ['\u212b', 'file'], ['\u00e5', 'file'], ['\u00c5', 'file']],
    [['same', 'file'], ['same', 'blocked'], ['same', 'directory'], ['Same', 'file'], ['SAME', 'directory']]
  ]
  const alphabet = ['a', 'A', 'b', 'B', 'á', 'Á', 'z', 'Z', '_', '-', '.', '~', '1', '2', '10', 'é', 'E', 'ß', 'SS', 'İ', 'i', 'ı', 'Σ', 'σ', 'ς', '😀', 'ｚ', '中', 'ÿ', 'Ÿ', ' ', 'ǅ']
  const kinds: ExplorerNode['kind'][] = ['directory', 'file', 'blocked', 'file']
  let seed = 0x2f6b
  const next = (n: number) => { seed = (Math.imul(seed, 1103515245) + 12345) >>> 0; return (seed >>> 8) % n }
  for (let list = 0; list < 40; list++) {
    const size = 2 + next(24), items: [string, ExplorerNode['kind']][] = []
    for (let i = 0; i < size; i++) {
      let name = ''
      for (let parts = 1 + next(3); parts > 0; parts--) name += alphabet[next(alphabet.length)]
      items.push([name, kinds[next(kinds.length)]!])
    }
    lists.push(items)
  }
  return lists.map(nodes => {
    const indexed = nodes.map(([name, kind], index) => ({ id: explorerId(index), name, kind, index }))
    return { nodes, order: [...indexed].sort(orderExplorerNodes).map(node => node.index) }
  })
}

function explorerChildren() {
  const nodes = (...names: string[]) => names.map((name, i): ExplorerNode => ({ id: explorerId(i + 1), name, kind: 'file' }))
  const cases: [ExplorerNode[], string, boolean][] = [
    [nodes('file.ts'), 'FILE.TS', false], [nodes('file.ts'), 'FILE.TS', true], [nodes('file.ts', 'FILE.TS'), 'FILE.TS', true], [nodes('file.ts', 'FILE.TS'), 'File.ts', true],
    [nodes('a', 'b'), 'b', false], [nodes('a', 'b'), 'c', true], [nodes(), 'a', true], [nodes('ΑΣ'), 'ας', true], [nodes('\u0130'), 'i\u0307', true], [nodes('\u212a'), 'k', true], [nodes('straße'), 'STRASSE', true],
    [nodes('a', 'A', 'b'), 'B', true], [nodes('x', 'X'), 'x', true]]
  return cases.map(([list, name, caseInsensitive]) => {
    const found = findExplorerChild(list, name, caseInsensitive)
    return { nodes: list.map(node => node.name), name, caseInsensitive, found: found ? list.indexOf(found) : null }
  })
}

/** A folder whose listing serializes to exactly `target` bytes: 400 long single-link files
 * and the filler names that complete the count (an added name of b bytes adds 70 + b). */
function bytesTo(target: number): FsOp[] {
  const suffix = '中'.repeat(193), names = Array.from({ length: 400 }, (_, i) => `b${i}${suffix}`), fillers: string[] = []
  const size = () => Buffer.byteLength(JSON.stringify([...names, ...fillers].map(name => ({ id: explorerId(1), name, kind: 'file' }))))
  for (let missing = target - size(); missing > 0; missing = target - size()) {
    const prefix = `z${fillers.length}`, bytes = missing - 70 <= 740 ? missing - 70 : Math.min(740, missing - 70 - 72)
    const wide = Math.floor((bytes - prefix.length) / 3)
    fillers.push(prefix + '中'.repeat(wide) + 'x'.repeat(bytes - prefix.length - wide * 3))
  }
  if (size() !== target) throw new Error(`byte fixture: ${size()} != ${target}`)
  return [{ op: 'many', dir: 'C:\\l', prefix: 'b', suffix, count: names.length, kind: 'file' }, ...fillers.map((name): FsOp => ({ op: 'file', path: `C:\\l\\${name}` }))]
}

async function explorerListings() {
  const files = (names: string[]): FsOp[] => names.map(name => ({ op: 'file', path: `C:\\l\\${name}` }))
  const cases: { name: string; ops: FsOp[] }[] = [
    { name: 'empty', ops: [] },
    { name: 'kinds-and-order', ops: [{ op: 'dir', path: 'C:\\l\\z-folder' }, { op: 'dir', path: 'C:\\l\\a-folder' }, { op: 'file', path: 'C:\\l\\b.txt' }, { op: 'file', path: 'C:\\l\\A.ts' },
      { op: 'dir', path: 'C:\\l\\.GiT' }, { op: 'file', path: 'C:\\l\\.gitignore' }, { op: 'file', path: 'C:\\l\\.env.example' }, { op: 'symlink', path: 'C:\\l\\redirect' },
      { op: 'file', path: 'C:\\l\\linked.txt', links: 2 }, { op: 'other', path: 'C:\\l\\device' }, { op: 'dir', path: 'C:\\l\\Empty' }, { op: 'file', path: 'C:\\l\\.git' }] },
    { name: 'entries-512', ops: [{ op: 'many', dir: 'C:\\l', prefix: 'f', suffix: '.txt', count: 512, kind: 'file' }] },
    { name: 'entries-513', ops: [{ op: 'many', dir: 'C:\\l', prefix: 'f', suffix: '.txt', count: 513, kind: 'file' }] },
    { name: 'git-and-512', ops: [{ op: 'dir', path: 'C:\\l\\.git' }, { op: 'many', dir: 'C:\\l', prefix: 'f', suffix: '.txt', count: 511, kind: 'file' }, { op: 'file', path: 'C:\\l\\.GIT' }, { op: 'dir', path: 'C:\\l\\last' }] },
    { name: 'blocked-count', ops: [{ op: 'many', dir: 'C:\\l', prefix: 'b', count: 300, kind: 'symlink' }, { op: 'many', dir: 'C:\\l', prefix: 'h', count: 213, kind: 'file', links: 3 }] },
    { name: 'refused-name', ops: files(['a.txt', 'CON', 'b.txt']) },
    { name: 'refused-tilde', ops: files(['PROGRA~1']) },
    { name: 'refused-trailing-dot', ops: files(['ok', 'a.']) },
    { name: 'refused-unpaired-surrogate', ops: [{ op: 'file', path: [...'C:\\l\\a'].map(c => c.charCodeAt(0)).concat(0xd800) }] },
    { name: 'refused-at-512', ops: [{ op: 'many', dir: 'C:\\l', prefix: 'f', count: 511, kind: 'file' }, { op: 'file', path: 'C:\\l\\nul' }] },
    { name: 'refused-after-512', ops: [{ op: 'many', dir: 'C:\\l', prefix: 'f', count: 512, kind: 'file' }, { op: 'file', path: 'C:\\l\\nul' }] },
    { name: 'mixed-order', ops: files(['b', 'B', 'a', 'A', 'á', 'Á', 'ä', '😀', '\uff5a', '中', '10', '2', '_x', '-x', 'ΑΣ', 'ας.txt', 'İ', 'i']).concat([{ op: 'dir', path: 'C:\\l\\Z' }, { op: 'dir', path: 'C:\\l\\y' }]) },
    { name: 'bytes-at-limit', ops: bytesTo(EXPLORER_LIMITS.bytes) },
    { name: 'bytes-over-limit', ops: bytesTo(EXPLORER_LIMITS.bytes + 1) }
  ]
  const out: unknown[] = []
  for (const { name, ops } of cases) {
    const fs = new FakeFs(), store = new DirectoryStore()
    fs.apply({ op: 'dir', path: 'C:\\l' }); ops.forEach(op => fs.apply(op))
    const result = await onFakeWindows(fs, async () => {
      const root = await store.select('C:\\l', () => true)
      const id = granted(root).root!.id
      return explorerAttempt(async () => granted(await store.list(id, id, () => true)).children!)
    })
    out.push({ name, ops, expected: result.ok ? { ok: true, ...listedOut(result.value) } : { ok: false, code: result.code } })
  }
  return out
}

interface ExplorerStoreDriver {
  fs(...ops: FsOp[]): void
  select(path: string): Promise<ExplorerNode | null>
  list(root: string, node: string): Promise<ExplorerNode[] | null>
  file(root: string, node: string): Promise<string | null>
  release(root: string): Promise<unknown>
  /** mutationTarget + authorize (native D1a-2). */
  target(root: string, node: string, operation: 'create-file' | 'create-directory' | 'rename-file', name: string): Promise<unknown>
  /** A confirmed exclusive creation: target + authorize, the file appears, registerFile. */
  create(root: string, node: string, name: string): Promise<unknown>
}
async function storeScenario(name: string, script: (s: ExplorerStoreDriver) => Promise<void>) {
  const fs = new FakeFs(), store = new DirectoryStore(), steps: unknown[] = [], current = () => true
  async function record<T>(step: Record<string, unknown>, run: () => Promise<T>, out: (value: T) => Record<string, unknown>) {
    const result = await explorerAttempt(run)
    steps.push({ ...step, expected: result.ok ? { ok: true, ...out(result.value) } : { ok: false, code: result.code }, nodes: retainedNodes(store) })
    return result.ok ? result.value : null
  }
  const driver: ExplorerStoreDriver = {
    fs: (...ops) => { for (const op of ops) { fs.apply(op); steps.push({ op: 'fs', change: op }) } },
    select: path => record({ op: 'select', path: spelled(path) }, async () => granted(await store.select(path, current)).root!, root => ({ root: nodeOut(root) })),
    list: (root, node) => record({ op: 'list', root: idOf(root), node: idOf(node) }, async () => granted(await store.list(root, node, current)).children!, listedOut),
    file: (root, node) => record({ op: 'file', root: idOf(root), node: idOf(node) }, () => store.file(root, node, current), path => ({ path })),
    release: root => record({ op: 'release', root: idOf(root) }, async () => store.release(root), () => ({})),
    target: (root, node, operation, name) => writeRecord({ op: 'target', root: idOf(root), node: idOf(node), operation, name }, async () => {
      const target = store.mutationTarget(root, node, operation, name, current)
      await target.authorize()
      return { parent: target.parent, parentChain: target.parentChain, destination: target.destination, source: target.source?.path ?? null, sourceChain: target.source?.chain ?? null }
    }),
    create: (root, node, name) => writeRecord({ op: 'create', root: idOf(root), node: idOf(node), name }, async () => {
      const target = store.mutationTarget(root, node, 'create-file', name, current)
      await target.authorize()
      // The replay creates the same file itself between authorize and registerFile.
      fs.apply({ op: 'file', path: target.destination })
      const stat = fs.lstat(target.destination), created = target.registerFile(`${stat.dev}:${stat.ino}:${stat.birthtimeNs}/${target.parentChain}`)
      return { created: created ? idOf(created) : null }
    })
  }
  /** Like `record`, with `exists` for a destination that is already listed. */
  async function writeRecord(step: Record<string, unknown>, run: () => Promise<Record<string, unknown>>) {
    let expected: Record<string, unknown>
    try { expected = { ok: true, ...await run() } } catch (error) { expected = { ok: false, code: error instanceof ExplorerDestinationExists ? 'exists' : failureCode(error) } }
    steps.push({ ...step, expected, nodes: retainedNodes(store) })
  }
  await onFakeWindows(fs, () => script(driver))
  return { name, steps }
}
const named = (nodes: ExplorerNode[] | null, name: string) => nodes?.find(node => node.name === name)?.id ?? explorerId(999999)

async function explorerStores() {
  const tree: FsOp[] = [{ op: 'dir', path: 'C:\\proj' }, { op: 'dir', path: 'C:\\proj\\src' }, { op: 'file', path: 'C:\\proj\\src\\a.ts' }, { op: 'dir', path: 'C:\\proj\\src\\lib' },
    { op: 'file', path: 'C:\\proj\\src\\lib\\x.ts' }, { op: 'dir', path: 'C:\\proj\\docs' }, { op: 'file', path: 'C:\\proj\\README.md' }, { op: 'symlink', path: 'C:\\proj\\link' },
    { op: 'file', path: 'C:\\proj\\hard.txt', links: 2 }, { op: 'dir', path: 'C:\\other' }, { op: 'file', path: 'C:\\other\\o.txt' }]
  const forged = explorerId(999999)
  return [
    await storeScenario('identity-replacement-and-revocation', async s => {
      s.fs(...tree)
      const root = (await s.select('C:\\proj'))!.id
      const top = await s.list(root, root), src = named(top, 'src')
      const inner = await s.list(root, src), lib = named(inner, 'lib')
      const deep = await s.list(root, lib), x = named(deep, 'x.ts')
      await s.file(root, x); await s.file(root, src); await s.file(root, named(top, 'link')); await s.file(root, named(top, 'hard.txt')); await s.list(root, named(top, 'README.md'))
      await s.list(root, named(top, 'link')); await s.list(root, root)
      await s.list(forged, root); await s.list(root, forged); await s.file(root, root)
      s.fs({ op: 'file', path: 'C:\\proj\\new.txt' }); await s.list(root, root)
      s.fs({ op: 'replace', path: 'C:\\proj\\src\\lib' }, { op: 'file', path: 'C:\\proj\\src\\lib\\x.ts' })
      await s.file(root, x); await s.list(root, lib); await s.list(root, root); await s.list(root, src); await s.list(root, lib)
      s.fs({ op: 'replace', path: 'C:\\proj\\src' })
      await s.list(root, src); await s.list(root, root)
      s.fs({ op: 'remove', path: 'C:\\proj\\docs' }); await s.list(root, named(top, 'docs'))
      s.fs({ op: 'unreadable', path: 'C:\\other' })
      const other = (await s.select('C:\\other'))!.id
      await s.list(root, root); await s.list(other, other)
      s.fs({ op: 'readable', path: 'C:\\other' }); await s.list(other, other)
      await s.select('C:\\missing'); await s.list(other, other)
      await s.release(root); await s.release(other); await s.release(other); await s.list(other, other)
    }),
    await storeScenario('selection-rules', async s => {
      s.fs(...tree, { op: 'dir', path: 'C:\\x' }, { op: 'dir', path: 'C:\\x\\bad~1' }, { op: 'dir', path: 'C:\\x\\bad~1\\proj' }, { op: 'dir', path: 'C:\\proj\\link\\inside' },
        { op: 'dir', path: 'C:\\Case' }, { op: 'canonical', path: 'C:\\Case', value: 'c:\\CASE' }, { op: 'dir', path: 'C:\\moved' }, { op: 'canonical', path: 'C:\\moved', value: 'D:\\moved' })
      await s.select('C:\\proj\\README.md'); await s.select('C:\\proj\\link'); await s.select('C:\\proj\\link\\inside'); await s.select('C:\\proj\\hard.txt')
      await s.select('C:\\x\\bad~1\\proj'); await s.select('C:\\proj\\'); await s.select('C:/proj'); await s.select('\\\\?\\C:\\proj'); await s.select('C:\\moved')
      const cased = (await s.select('C:\\Case'))!.id
      await s.list(cased, cased)
      const volume = (await s.select('C:\\'))!.id
      const top = await s.list(volume, volume), proj = named(top, 'proj')
      await s.list(volume, proj); await s.list(volume, named(top, 'moved'))
      s.fs({ op: 'canonical', path: 'C:\\proj', value: 'C:\\elsewhere' }); await s.list(volume, proj)
    }),
    await storeScenario('write-targets', async s => {
      s.fs(...tree, { op: 'dir', path: 'C:\\proj\\con .x' }, { op: 'file', path: 'C:\\proj\\con .x\\f.txt' }, { op: 'dir', path: 'C:\\proj\\full' },
        { op: 'many', dir: 'C:\\proj\\full', prefix: 'f', count: 512, kind: 'file' })
      const root = (await s.select('C:\\proj'))!.id
      const top = await s.list(root, root), src = named(top, 'src'), readme = named(top, 'README.md'), odd = named(top, 'con .x'), full = named(top, 'full')
      await s.target(root, root, 'create-file', 'novo.txt'); await s.target(root, root, 'create-file', 'readme.MD'); await s.target(root, root, 'create-directory', 'Docs')
      await s.target(root, root, 'create-file', 'con .txt'); await s.target(root, root, 'create-file', '.git'); await s.target(root, readme, 'create-file', 'x')
      await s.target(root, src, 'rename-file', 'y'); await s.target(root, readme, 'rename-file', 'LEIA-ME.md'); await s.target(root, readme, 'rename-file', 'README.MD')
      await s.target(root, named(top, 'link'), 'create-file', 'x'); await s.target(root, named(top, 'hard.txt'), 'rename-file', 'h2')
      await s.target(forged, root, 'create-file', 'x'); await s.target(root, forged, 'create-file', 'x')
      const inner = await s.list(root, src), a = named(inner, 'a.ts')
      await s.target(root, a, 'rename-file', 'b.ts'); await s.target(root, src, 'create-directory', 'lib2')
      await s.list(root, odd); await s.target(root, odd, 'create-file', 'g.txt')
      await s.list(root, full); await s.target(root, full, 'create-file', 'one-more'); await s.target(root, named(await s.list(root, full), 'f0'), 'rename-file', 'g0')
      await s.create(root, root, 'novo.txt'); await s.create(root, root, 'novo.txt'); await s.create(root, src, 'z.ts')
      s.fs({ op: 'replace', path: 'C:\\proj\\src' })
      await s.target(root, a, 'rename-file', 'c.ts'); await s.create(root, src, 'w.ts')
      s.fs({ op: 'remove', path: 'C:\\proj\\README.md' })
      await s.target(root, readme, 'rename-file', 'gone.md'); await s.list(root, root)
      await s.release(root); await s.target(root, root, 'create-file', 'x')
    }),
    await storeScenario('depth', async s => {
      s.fs({ op: 'dir', path: 'C:\\deep' })
      let path = 'C:\\deep'
      for (let i = 0; i <= EXPLORER_LIMITS.depth; i++) { path += `\\d${i}`; s.fs({ op: 'dir', path }) }
      const root = (await s.select('C:\\deep'))!.id
      let node = root
      for (let i = 0; i <= EXPLORER_LIMITS.depth; i++) node = (await s.list(root, node))?.[0]?.id ?? node
    }),
    await storeScenario('node-budget', async s => {
      s.fs({ op: 'dir', path: 'C:\\budget' })
      for (let i = 0; i < 8; i++) s.fs({ op: 'dir', path: `C:\\budget\\d${i}` }, { op: 'many', dir: `C:\\budget\\d${i}`, prefix: 'b', count: 512, kind: 'file', links: 2 })
      const root = (await s.select('C:\\budget'))!.id, dirs = (await s.list(root, root))!
      for (const dir of dirs.slice(0, 7)) await s.list(root, dir.id)
      await s.list(root, dirs[7]!.id)
      s.fs({ op: 'remove', path: 'C:\\budget\\d0' }); await s.list(root, root)
      await s.list(root, dirs[7]!.id); await s.list(root, dirs[7]!.id); await s.list(root, dirs[6]!.id)
      s.fs({ op: 'file', path: 'C:\\budget\\d6\\extra' }); await s.list(root, dirs[6]!.id)
      s.fs({ op: 'many', dir: 'C:\\budget', prefix: 'n', count: 4, kind: 'file' }); await s.list(root, root)
      s.fs({ op: 'remove', path: 'C:\\budget\\n3' }); await s.list(root, root)
    })
  ]
}

type TreeRow = { node: ExplorerNode; path: string; level: number; parent: string | null; position: number; count: number }
/** Explorer.tsx `rows`/`append`, transcribed. */
function explorerRows(state: ExplorerState) {
  const rows: TreeRow[] = []
  function append(nodes: ExplorerNode[], level: number, parent: string | null, prefix = '') {
    nodes.forEach((node, i) => {
      const path = level === 1 ? '' : prefix ? prefix + '/' + node.name : node.name
      rows.push({ node, path, level, parent, position: i + 1, count: nodes.length })
      if (state.expanded.has(node.id)) append(state.children.get(node.id) ?? [], level + 1, node.id, path)
    })
  }
  if (state.root) append([state.root], 1, null)
  return rows
}
type TreeEffect = { kind: 'none' } | { kind: 'focus' | 'toggle' | 'open'; id: string }
/** Explorer.tsx `key` (and the row click as `activate`), transcribed. A blocked entry's
 * Enter/Space/click reaches `session.open`, which ignores non-files: recorded as none. */
function explorerKey(state: ExplorerState, rows: TreeRow[], index: number, key: string): TreeEffect {
  const row = rows[index]!, node = row.node
  const focus = (id: string | undefined): TreeEffect => id ? { kind: 'focus', id } : { kind: 'none' }
  if (key === 'ArrowDown') return focus(rows[Math.min(index + 1, rows.length - 1)]?.node.id)
  if (key === 'ArrowUp') return focus(rows[Math.max(0, index - 1)]?.node.id)
  if (key === 'Home') return focus(rows[0]?.node.id)
  if (key === 'End') return focus(rows.at(-1)?.node.id)
  if (key === 'ArrowLeft') return node.kind === 'directory' && state.expanded.has(node.id) ? { kind: 'toggle', id: node.id } : focus(row.parent ?? undefined)
  if (key === 'ArrowRight') return node.kind !== 'directory' ? { kind: 'none' } : !state.expanded.has(node.id) ? { kind: 'toggle', id: node.id } : focus(state.children.get(node.id)?.[0]?.id)
  if (key === 'Enter' || key === ' ') return explorerActivate(node)
  throw new Error(`session fixture: unhandled key ${key}`)
}
const explorerActivate = (node: ExplorerNode): TreeEffect => node.kind === 'directory' ? { kind: 'toggle', id: node.id } : node.kind === 'file' ? { kind: 'open', id: node.id } : { kind: 'none' }

interface ExplorerSessionDriver {
  fs(...ops: FsOp[]): void
  select(path: string | null): Promise<void>
  key(...keys: string[]): Promise<void>
  click(name: string): Promise<void>
  toggle(name: string): Promise<void>
  open(name: string): Promise<void>
  refresh(): Promise<void>
  release(): Promise<void>
}
async function sessionScenario(name: string, script: (s: ExplorerSessionDriver) => Promise<void>) {
  const fs = new FakeFs(), store = new DirectoryStore(), current = () => true, steps: unknown[] = []
  let pick: string | null = null, editorError: string | null = null
  const settle = async (run: () => Promise<ExplorerResult>): Promise<ExplorerResult> => { try { return await run() } catch (error) { return explorerFailure(error) } }
  const unexpected = () => { throw new Error('unexpected Explorer mutation') }
  const bridge = {
    createFile: unexpected, createDirectory: unexpected, renameFile: unexpected,
    select: () => settle(async () => pick === null ? { ok: true, root: store.snapshot, canceled: true } : store.select(pick, current)),
    list: (root: string, node: string) => settle(() => store.list(root, node, current)),
    release: (root: string) => settle(async () => store.release(root)),
    open: async (root: string, node: string) => {
      try { await store.file(root, node, current); return { ok: true, document: null } } catch (error) { return { ok: false, code: 'unavailable', error: (explorerFailure(error) as { error: string }).error } }
    }
  } as unknown as ExplorerBridge
  const editor = {
    snapshot: () => ({ busy: false, document: null, error: editorError, tabs: [] }), subscribe: () => () => {}, setNavigationBusy: () => {}, setProjectRoot: () => {}, activate: async () => {},
    openAuthorized: async (run: (draft: null) => Promise<{ ok: boolean; error?: string }>) => { const result = await run(null); editorError = result.ok ? null : result.error ?? null; return result.ok }
  } as unknown as EditorSession
  const session = new ExplorerSession(bridge, editor)
  const rows = () => explorerRows(session.snapshot())
  const focusedIndex = (list: TreeRow[]) => { const id = list.some(row => row.node.id === session.focus) ? session.focus : list[0]?.node.id; return list.findIndex(row => row.node.id === id) }
  const byName = (target: string) => { const row = rows().find(row => (row.path || row.node.name) === target); if (!row) throw new Error(`session fixture: no row ${target}`); return row.node }
  const observe = (step: Record<string, unknown>) => {
    const state = session.snapshot(), list = rows(), index = focusedIndex(list), sorted = <T extends [number, ...unknown[]]>(items: T[]) => items.sort((a, b) => a[0] - b[0])
    steps.push({ ...step, state: { root: state.root && nodeOut(state.root), children: sorted([...state.children].map(([id, nodes]) => [idOf(id), nodes.map(nodeOut)] as [number, unknown])),
      expanded: [...state.expanded].map(idOf).sort((a, b) => a - b), errors: sorted([...state.errors].map(([id, message]) => [idOf(id), message] as [number, string])),
      error: state.error, active: state.active && idOf(state.active), diskVersion: state.diskVersion, focus: session.focus && idOf(session.focus), nodes: retainedNodes(store),
      rows: list.map(row => [idOf(row.node.id), row.path, row.level, row.parent && idOf(row.parent), row.position, row.count]), focused: index < 0 ? null : idOf(list[index]!.node.id) } })
  }
  const apply = async (effect: TreeEffect) => {
    if (effect.kind === 'focus') session.focus = effect.id
    const node = effect.kind === 'none' ? null : rows().find(row => row.node.id === effect.id)!.node
    if (effect.kind === 'toggle') await session.toggle(node!)
    if (effect.kind === 'open') await session.open(node!)
  }
  const effectOut = (effect: TreeEffect) => effect.kind === 'none' ? { kind: 'none' } : { kind: effect.kind, id: idOf(effect.id) }
  const driver: ExplorerSessionDriver = {
    fs: (...ops) => { for (const op of ops) { fs.apply(op); steps.push({ op: 'fs', change: op }) } },
    select: async path => { pick = path; await session.select(); observe({ op: 'select', path }) },
    key: async (...keys) => {
      for (const key of keys) {
        const list = rows(), index = focusedIndex(list), effect = explorerKey(session.snapshot(), list, index, key)
        await apply(effect); observe({ op: 'key', key, effect: effectOut(effect) })
      }
    },
    click: async target => { const node = byName(target), effect = explorerActivate(node); session.focus = node.id; await apply(effect); observe({ op: 'click', id: idOf(node.id), effect: effectOut(effect) }) },
    toggle: async target => { const node = byName(target); await session.toggle(node); observe({ op: 'toggle', id: idOf(node.id), kind: node.kind }) },
    open: async target => { const node = byName(target); await session.open(node); observe({ op: 'open', id: idOf(node.id), kind: node.kind }) },
    refresh: async () => { await session.refresh(); observe({ op: 'refresh' }) },
    release: async () => { await session.release(); observe({ op: 'release' }) }
  }
  await onFakeWindows(fs, () => script(driver))
  return { name, steps }
}

async function explorerSessions() {
  const project: FsOp[] = [{ op: 'dir', path: 'C:\\proj' }, { op: 'dir', path: 'C:\\proj\\src' }, { op: 'file', path: 'C:\\proj\\src\\util.ts' }, { op: 'file', path: 'C:\\proj\\src\\main.ts' },
    { op: 'dir', path: 'C:\\proj\\src\\lib' }, { op: 'file', path: 'C:\\proj\\src\\lib\\x.ts' }, { op: 'dir', path: 'C:\\proj\\docs' }, { op: 'dir', path: 'C:\\proj\\Assets' },
    { op: 'file', path: 'C:\\proj\\Assets\\logo.png' }, { op: 'file', path: 'C:\\proj\\README.md' }, { op: 'file', path: 'C:\\proj\\b.txt' }, { op: 'dir', path: 'C:\\proj\\.git' },
    { op: 'file', path: 'C:\\proj\\.git\\HEAD' }, { op: 'symlink', path: 'C:\\proj\\link' }, { op: 'file', path: 'C:\\proj\\hard.txt', links: 2 }]
  return [
    await sessionScenario('keyboard-and-refresh', async s => {
      s.fs(...project)
      await s.select('C:\\proj')
      await s.key('ArrowDown', 'ArrowRight', 'ArrowRight', 'Enter', 'ArrowLeft', 'ArrowLeft', 'ArrowDown', ' ', 'ArrowRight', 'ArrowDown', 'Enter', 'End', 'ArrowUp', 'Home', 'ArrowUp', 'ArrowLeft', 'ArrowLeft', 'ArrowRight', 'ArrowRight', 'ArrowDown', 'ArrowDown', 'ArrowDown', 'ArrowRight', 'ArrowRight', 'Enter', 'ArrowLeft', 'ArrowLeft', 'ArrowLeft')
      await s.click('link'); await s.click('hard.txt'); await s.click('b.txt'); await s.key('Enter', ' ', 'ArrowRight', 'End', 'ArrowDown')
      await s.refresh()
      await s.click('src/lib'); await s.click('src/lib/x.ts')
      s.fs({ op: 'file', path: 'C:\\proj\\src\\new.ts' }, { op: 'remove', path: 'C:\\proj\\b.txt' })
      await s.refresh()
      await s.open('src/lib/x.ts'); await s.key('ArrowUp')
      s.fs({ op: 'replace', path: 'C:\\proj\\src' }, { op: 'file', path: 'C:\\proj\\src\\main.ts' })
      await s.refresh()
      await s.key('ArrowDown', 'ArrowDown', 'ArrowDown', 'ArrowRight', 'ArrowRight', 'End')
      await s.release(); await s.release()
    }),
    await sessionScenario('refusals-and-recovery', async s => {
      s.fs(...project, { op: 'dir', path: 'C:\\proj\\big' }, { op: 'many', dir: 'C:\\proj\\big', prefix: 'f', count: 513, kind: 'file' }, { op: 'dir', path: 'C:\\second' })
      await s.select('C:\\missing'); await s.select('C:\\proj\\link'); await s.select(null); await s.select('C:\\proj'); await s.select(null)
      s.fs({ op: 'unreadable', path: 'C:\\proj\\docs' })
      await s.click('docs')
      s.fs({ op: 'readable', path: 'C:\\proj\\docs' })
      await s.toggle('docs'); await s.toggle('docs'); await s.click('big'); await s.key('ArrowRight', 'ArrowDown')
      await s.click('src'); await s.click('src/lib')
      s.fs({ op: 'unreadable', path: 'C:\\proj\\src\\lib' })
      await s.refresh()
      s.fs({ op: 'readable', path: 'C:\\proj\\src\\lib' })
      await s.toggle('src'); await s.refresh(); await s.toggle('src'); await s.toggle('src/lib'); await s.toggle('src/lib')
      s.fs({ op: 'unreadable', path: 'C:\\proj\\src' })
      await s.refresh(); await s.toggle('src')
      s.fs({ op: 'readable', path: 'C:\\proj\\src' }, { op: 'replace', path: 'C:\\proj\\src\\lib' })
      await s.toggle('src'); await s.refresh()
      await s.click('README.md')
      s.fs({ op: 'remove', path: 'C:\\proj\\README.md' })
      await s.click('README.md'); await s.open('src'); await s.open('link')
      await s.select('C:\\second'); await s.select('C:\\proj\\README.md')
      await s.release(); await s.select('C:\\proj')
    })
  ]
}

async function explorerFixtures() {
  const paths: unknown[] = []
  for (const { path, canonical } of explorerPaths()) {
    const host = new OpenFs(canonical ?? null), result = await onFakeWindows(host, () => explorerAttempt(() => inspectExplorerPath(path, 'directory')))
    paths.push({ path: spelled(path), canonical: canonical ?? null, calls: host.calls, expected: result.ok ? { ok: true, chain: result.value.chain } : { ok: false, code: result.code } })
  }
  const codes: ExplorerError[] = ['invalid', 'stale', 'busy', 'unsupported', 'limit', 'unavailable']
  return document({
    limits: { ...EXPLORER_LIMITS, path: 8192, idLength: explorerId(1).length,
      messages: Object.fromEntries(codes.map(code => [code, (explorerFailure(new ExplorerFailure(code)) as { error: string }).error])) },
    names: explorerNames().map(name => ({ name: spelled(name), safe: safeExplorerName(name), basename: validExplorerBasename(name) })),
    paths,
    sorts: explorerSorts(),
    findChild: explorerChildren(),
    listings: await explorerListings(),
    stores: await explorerStores(),
    sessions: await explorerSessions()
  })
}

/** The Explorer reference is asynchronous; it runs once while this module loads. */
const EXPLORER_FIXTURE = await explorerFixtures()

/* ---------------------------------------------------------------------------------------
 * Remembered project (native D1a-2). main/workspace-recovery.ts parseWorkspaceRecord reads
 * each case's bytes exactly as WorkspaceRecovery.load does (fatal UTF-8 TextDecoder, which
 * drops a byte-order mark, then JSON.parse), with node:path and process.platform as on
 * Windows. An accepted record is written back in the reference's field order, as
 * WorkspaceOwner.record builds it, and named like WorkspaceOwner.status.
 * ------------------------------------------------------------------------------------- */
async function workspaceFixtures() {
  const hash = '0123456789abcdef'.repeat(4)
  const file = (names: string[], extra: Record<string, unknown> = {}) => ({ names, hash, dirty: false, language: null, selection: { start: 0, end: 3, top: 1.5, left: 0 }, ...extra })
  const base = (patch: Record<string, unknown> = {}) => ({ schemaVersion: 1, remember: true, project: { path: 'C:\\Projetos\\app', chain: '7:2:2000/7:1:1000' }, files: [] as unknown[], active: -1, ...patch })
  const two = [file(['a']), file(['b'])]
  const values: unknown[] = [
    base(), base({ remember: false, project: null }), base({ project: null }), base({ schemaVersion: 2 }), base({ schemaVersion: '1' }), base({ extra: 1 }),
    base({ remember: 'yes' }), base({ active: 0 }), base({ active: -2 }), base({ active: 0.5 }), base({ active: '-1' }),
    base({ project: { path: 'C:\\p\\', chain: '1' } }), base({ project: { path: '\\\\server\\share\\x', chain: '1' } }), base({ project: { path: 'C:/p', chain: '1' } }),
    base({ project: { path: 'C:\\a\\..\\b', chain: '1' } }), base({ project: { path: 'C:\\p\u0001', chain: '1' } }), base({ project: { path: 'C:\\p\u007f', chain: '1' } }),
    base({ project: { path: 'C:\\p', chain: 'x' } }), base({ project: { path: 'C:\\p', chain: '' } }), base({ project: { path: 'C:\\p', chain: '1', x: 1 } }),
    base({ project: { path: 'C:\\p' } }), base({ project: { path: 'C:\\', chain: '1' } }), base({ project: { path: 'c:\\Café 😀\\x.', chain: '1:2-3/4' } }),
    base({ project: { path: 'C:' + '\\x'.repeat(4095), chain: '1' } }), base({ project: { path: 'C:' + '\\x'.repeat(4096), chain: '1' } }),
    base({ project: { path: 'C:\\p', chain: '1'.repeat(65536) } }), base({ project: { path: 'C:\\p', chain: '1'.repeat(65537) } }),
    base({ remember: false, project: { path: 'C:\\p', chain: '1' } }),
    base({ files: [file(['a.ts'])], active: 0 }), base({ files: [file(['src', 'a.ts'], { dirty: true, language: 'TypeScript' }), file(['b.md'], { language: 'Markdown' })], active: 1 }),
    base({ files: [file(['a.ts'])], active: 1 }), base({ files: [file(['a.ts'])], active: -1 }), base({ files: [file(['.git', 'x'])], active: 0 }), base({ files: [file(['.GIT'])], active: 0 }),
    base({ files: [file([])], active: 0 }), base({ files: [file(['a\\b'])], active: 0 }), base({ files: [file(['A.md']), file(['a.MD'])], active: 0 }),
    base({ files: [file(['d', 'x']), file(['D', 'X'])], active: 0 }), base({ files: [file(Array.from({ length: 33 }, () => 'd'))], active: 0 }),
    base({ files: Array.from({ length: 8 }, (_, i) => file([`f${i}`])), active: 7 }), base({ files: Array.from({ length: 9 }, (_, i) => file([`f${i}`])), active: 0 }),
    base({ files: [file(['a'], { hash: 'A'.repeat(64) })], active: 0 }), base({ files: [file(['a'], { hash: 'a'.repeat(63) })], active: 0 }),
    base({ files: [file(['a'], { language: 'Rust' })], active: 0 }), base({ files: [file(['a'], { dirty: 1 })], active: 0 }),
    base({ files: [file(['a'], { selection: { start: -1, end: 0, top: 0, left: 0 } })], active: 0 }), base({ files: [file(['a'], { selection: { start: 0, end: 1048576, top: 0, left: 0 } })], active: 0 }),
    base({ files: [file(['a'], { selection: { start: 0, end: 1048577, top: 0, left: 0 } })], active: 0 }), base({ files: [file(['a'], { selection: { start: 1.5, end: 2, top: 0, left: 0 } })], active: 0 }),
    base({ files: [file(['a'], { selection: { start: 0, end: 0, top: 10000000, left: 0.25 } })], active: 0 }), base({ files: [file(['a'], { selection: { start: 0, end: 0, top: 10000001, left: 0 } })], active: 0 }),
    base({ files: [file(['a'], { selection: { start: 0, end: 0, top: 0 } })], active: 0 }), base({ files: [file(['a'], { extra: true })], active: 0 }),
    base({ remember: false, project: null, files: [file(['a'])], active: 0 }), base({ project: null, files: [file(['a'])], active: 0 }),
    base({ files: two, active: 0, arrangement: { split: true, active: 1, sides: [[0], [1]], selected: [0, 1], pinned: [1] } }),
    base({ files: two, active: 0, arrangement: { split: false, active: 0, sides: [[1, 0], []], selected: [1, null], pinned: [] } }),
    base({ files: two, active: 0, arrangement: { split: false, active: 1, sides: [[0], [1]], selected: [0, 1], pinned: [] } }),
    base({ files: two, active: 0, arrangement: { split: true, active: 0, sides: [[0], []], selected: [0, null], pinned: [] } }),
    base({ files: two, active: 0, arrangement: { split: true, active: 0, sides: [[0, 1], [1]], selected: [0, 1], pinned: [0, 1] } }),
    base({ files: two, active: 0, arrangement: { split: true, active: 0, sides: [[0], [1]], selected: [1, 1], pinned: [] } }),
    base({ files: two, active: 0, arrangement: { split: true, active: 0, sides: [[0], [1]], selected: [0, 1], pinned: [2] } }),
    base({ files: two, active: 0, arrangement: { split: true, active: 0, sides: [[0], [1]], selected: [0, 1], pinned: [], extra: 1 } }),
    base({ files: two, active: 0, arrangement: { split: 1, active: 0, sides: [[0], [1]], selected: [0, 1], pinned: [] } }),
    base({ files: [file(['a'])], active: 0, arrangement: { split: false, active: 0, sides: [[0, 0], []], selected: [0, null], pinned: [] } }),
    base({ files: [file(['a'])], active: 0, arrangement: { split: false, active: 0, sides: [[0], []], selected: [null, null], pinned: [] } }),
    base({ files: [file(['a'])], active: 0, arrangement: { split: false, active: 0, sides: [[0]], selected: [0, null], pinned: [] } }),
    base({ project: null, arrangement: { split: false, active: 0, sides: [[], []], selected: [null, null], pinned: [] } }),
    base({ arrangement: { split: false, active: 0, sides: [[], []], selected: [null, null], pinned: [] } }), base({ arrangement: null }),
    [], null, 'text', 1, {}
  ]
  const encoder = new TextEncoder()
  const texts = [...values.map(value => JSON.stringify(value)), '', '{', ' \n{"schemaVersion":1.0,"remember":true,"project":null,"files":[],"active":-1e0} ',
    '{"schemaVersion":1,"remember":true,"project":null,"files":[],"active":-1,"remember":false}', '{"schemaVersion":1,"remember":true,"project":null,"files":[],"active":-0}',
    '{"schemaVersion":1,"remember":true,"project":null,"files":[],"active":-1,"__proto__":{}}']
  const inputs: { text?: string; bytes?: number[] }[] = [...texts.map(text => ({ text })),
    { bytes: [0xef, 0xbb, 0xbf, ...encoder.encode(JSON.stringify(base()))] }, { bytes: [0xff, 0xfe, ...encoder.encode('{}')] },
    { bytes: [...encoder.encode('{"schemaVersion":1,"remember":true,"project":{"path":"C:\\\\'), 0xc3, 0x28, ...encoder.encode('","chain":"1"},"files":[],"active":-1}')] }]
  const cases: unknown[] = []
  await onFakeWindows(new FakeFs(), async () => {
    for (const input of inputs) {
      const bytes = input.bytes ? Uint8Array.from(input.bytes) : encoder.encode(input.text!)
      let expected: Record<string, unknown>
      try {
        const value = parseWorkspaceRecord(JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(bytes)))
        expected = { ok: true, json: workspaceJson(value), name: value.project ? win32.basename(value.project.path).slice(0, 255) || 'Projeto' : null,
          tabs: value.files.length, unsaved: value.files.filter(f => f.dirty).length }
      } catch { expected = { ok: false } }
      cases.push({ ...input, expected })
    }
  })
  return document({ limit: WORKSPACE_RECOVERY_LIMIT, metadataError: workspaceMetadataError, cases, records: await workspaceRecordFixtures(), restorations: workspaceRestorations() })
}

/** A record in one fixed field order (the native serializer's), whatever order built it. */
function workspaceJson(value: WorkspaceRecord) {
  return JSON.stringify({ schemaVersion: 1, remember: value.remember, project: value.project && { path: value.project.path, chain: value.project.chain },
    files: value.files.map(f => ({ names: f.names, hash: f.hash, dirty: f.dirty, language: f.language, selection: { start: f.selection.start, end: f.selection.end, top: f.selection.top, left: f.selection.left } })),
    active: value.active, ...(value.arrangement ? { arrangement: { split: value.arrangement.split, active: value.arrangement.active, sides: value.arrangement.sides, selected: value.arrangement.selected, pinned: value.arrangement.pinned } } : {}) })
}

/* ---------------------------------------------------------------------------------------
 * Remembered documents (native 119). main/workspace.ts WorkspaceOwner.record (with its
 * private retainMissing) runs over stand-ins for the window's DirectoryStore, DocumentStore
 * and WorkspaceRecovery that answer descriptor, snapshots, filePath, fingerprint and the
 * remember preference; the views, the arrangement and missingFiles are the owner's own
 * fields, set as remember() and restore() set them. node:path and process.platform behave as
 * on Windows. Each case gives the documents in opening order (an untitled one has no path),
 * the active id, the views, the arrangement over ids, the pending missing files and `clean`;
 * the outcome is the record (or the refusal's message) and the indices still missing.
 * ------------------------------------------------------------------------------------- */
async function workspaceRecordFixtures() {
  const { WorkspaceOwner } = await import('../src/geppio/src/main/workspace.ts')
  const hash = (n: number) => n.toString(16).padStart(2, '0').repeat(32)
  const project = { path: 'C:\\Projetos\\app', chain: '7:2:2000/7:1:1000' }
  type Doc = { id: string; path: string | null; hash: string | null }
  type View = { id: string; dirty: boolean; language: string | null; selection: { start: number; end: number; top: number; left: number } }
  type Case = { documents: Doc[]; active: string | null; views: View[]; arrangement?: TabArrangement<string>; missing?: { source: WorkspaceRecord; indices: number[] }; clean?: boolean; project?: { path: string; chain: string } | null }
  const doc = (id: string, path: string | null, n: number | null = 1): Doc => ({ id, path, hash: n === null ? null : hash(n) })
  const view = (id: string, dirty = false, language: string | null = null, start = 0, end = 0, top = 0, left = 0): View => ({ id, dirty, language, selection: { start, end, top, left } })
  const inside = (names: string) => project.path + '\\' + names
  const file = (names: string[], n = 9, dirty = false) => ({ names, hash: hash(n), dirty, language: null, selection: { start: 1, end: 2, top: 30, left: 0 } })
  const source = (files: ReturnType<typeof file>[], arrangement?: TabArrangement<number>): WorkspaceRecord => ({ schemaVersion: 1, remember: true, project, files, active: 0, ...(arrangement ? { arrangement } : {}) })
  const abc = [file(['a.ts']), file(['src', 'b.md'], 10, true), file(['c.css'], 11)]
  const saved = { split: true, active: 0 as const, sides: [[0, 1], [2]] as [number[], number[]], selected: [1, 2] as [number, number], pinned: [1] }
  const many = Array.from({ length: 7 }, (_, i) => doc('m' + i, inside('m' + i + '.txt'), i + 20))
  const cases: Case[] = [
    { documents: [doc('a', inside('src\\a.ts')), doc('u', null, null), doc('o', 'C:\\Outro\\x.md'), doc('b', 'C:\\PROJETOS\\APP\\b.md', 2), doc('g', inside('.git\\c'), 3), doc('h', inside('sem-hash.txt'), null)],
      active: 'b', views: [view('a', true, 'TypeScript', 4, 2, 120, 8), view('b', false, 'Markdown', 0, 5)],
      arrangement: { split: true, active: 1, sides: [['a', 'u', 'o'], ['b', 'g', 'h']], selected: ['o', 'b'], pinned: ['b', 'a'] } },
    { documents: [doc('a', inside('a.ts')), doc('b', inside('b.md'), 2)], active: 'a', views: [view('a', true), view('b', true, 'JSON')], clean: true },
    { documents: [doc('a', inside('a.ts'))], active: null, views: [] },
    { documents: [doc('d', inside(Array.from({ length: 32 }, () => 'd').join('\\') + '\\x')), doc('e', inside(Array.from({ length: 31 }, () => 'd').join('\\') + '\\x'), 4)], active: 'e', views: [],
      arrangement: { split: false, active: 0, sides: [['d', 'e'], []], selected: ['d', null], pinned: ['d'] } },
    { documents: [], active: null, views: [], arrangement: { split: true, active: 1, sides: [[], []], selected: [null, null], pinned: [] } },
    { documents: [doc('a', inside('a.ts'), 9)], active: 'a', views: [view('a')], arrangement: { split: true, active: 0, sides: [['a'], []], selected: ['a', null], pinned: [] },
      missing: { source: source(abc, saved), indices: [1, 2] } },
    { documents: [doc('a', inside('a.ts'), 9), doc('c', inside('C.CSS'), 11)], active: 'c', views: [], arrangement: { split: false, active: 0, sides: [['c', 'a'], []], selected: ['c', null], pinned: [] },
      missing: { source: source(abc, saved), indices: [1, 2] } },
    { documents: [doc('a', inside('a.ts'), 9)], active: 'a', views: [], arrangement: { split: false, active: 0, sides: [['a'], []], selected: ['a', null], pinned: [] },
      missing: { source: source(abc), indices: [1, 2] } },
    { documents: [doc('a', inside('a.ts'), 9)], active: 'a', views: [], missing: { source: source(abc), indices: [2] } },
    { documents: [doc('a', inside('a.ts'), 9)], active: 'a', views: [], arrangement: { split: false, active: 0, sides: [['a'], []], selected: ['a', null], pinned: [] },
      missing: { source: { ...source(abc), project: { path: project.path, chain: '1:1:1' } }, indices: [1, 2] } },
    { documents: many, active: 'm0', views: [], arrangement: { split: false, active: 0, sides: [many.map(d => d.id), []], selected: ['m0', null], pinned: [] },
      missing: { source: source(abc, saved), indices: [1, 2] } },
    { documents: many.slice(0, 6), active: 'm5', views: [], arrangement: { split: true, active: 1, sides: [['m0', 'm1', 'm2'], ['m3', 'm4', 'm5']], selected: ['m0', 'm5'], pinned: ['m4'] },
      missing: { source: source(abc, saved), indices: [1, 2] } },
    { documents: [doc('a', inside('a.ts'))], active: 'a', views: [view('a', true)], project: null }
  ]
  const out: unknown[] = []
  await onFakeWindows(new FakeFs(), async () => {
    for (const c of cases) {
      const descriptor = c.project === undefined ? project : c.project
      const directories = { descriptor, snapshot: descriptor ? { id: 'root' } : null }
      const documents = { snapshots: c.documents.map(d => ({ id: d.id })), snapshot: c.active ? { id: c.active } : null,
        filePath: (id: string) => c.documents.find(d => d.id === id)!.path, fingerprint: (id: string) => c.documents.find(d => d.id === id)!.hash }
      const recovery = { snapshot: { record: { remember: true }, error: null } }
      const owner = new WorkspaceOwner(directories as never, documents as never, recovery as never, () => undefined) as unknown as Record<string, unknown>
      owner.views = new Map(c.views.map(v => [v.id, { ...v, revision: 'r' }]))
      owner.arrangement = c.arrangement && structuredClone(c.arrangement)
      const pending = c.missing && { source: structuredClone(c.missing.source), indices: new Set(c.missing.indices) }
      owner.missingFiles = pending
      let expected: Record<string, unknown>
      try {
        const record = (owner.record as (clean: boolean, remember: boolean) => WorkspaceRecord).call(owner, c.clean ?? false, true)
        expected = { ok: true, json: workspaceJson(parseWorkspaceRecord(JSON.parse(JSON.stringify(record)))) }
      } catch (error) { expected = { ok: false, error: (error as Error).message } }
      out.push({ ...c, project: descriptor, expected: { ...expected, missing: pending ? [...pending.indices].sort((a, b) => a - b) : null } })
    }
  })
  return out
}

/** The tail of WorkspaceOwner.restore, quoted (it runs inline after the reads): the
 * remembered arrangement mapped to the restored files, the focus moving off an empty focused
 * group, and the file to activate. `restored` is the restored file indices in order. */
function workspaceRestorations() {
  type Arrangement = TabArrangement<number>
  const cases: [Arrangement | undefined, number, number[]][] = [
    [{ split: true, active: 1, sides: [[0, 1], [2]], selected: [1, 2], pinned: [2, 0] }, 0, [0, 1, 2]],
    [{ split: true, active: 1, sides: [[0, 1], [2]], selected: [1, 2], pinned: [2] }, 2, [0, 1]],
    [{ split: true, active: 0, sides: [[0], [1, 2]], selected: [0, 2], pinned: [] }, 0, [1, 2]],
    [{ split: false, active: 0, sides: [[2, 1, 0], []], selected: [1, null], pinned: [1] }, 0, [0, 2]],
    [{ split: true, active: 0, sides: [[0], [1]], selected: [0, 1], pinned: [] }, 1, []],
    [undefined, 1, [0, 1, 2]], [undefined, 2, [0, 1]], [undefined, -1, [1, 2]], [undefined, 0, []]
  ]
  return cases.map(([saved, active, indices]) => {
    const restored = new Map(indices.map(index => [index, 'f' + index]))
    let arrangement = saved && mapTabArrangement(saved, restored, [...restored.values()])
    if (arrangement && arrangement.selected[arrangement.active] === null) {
      const other = arrangement.active === 0 ? 1 : 0
      if (arrangement.selected[other] !== null) arrangement.active = other
    }
    const chosen = (arrangement && arrangement.selected[arrangement.active]) ?? restored.get(active) ?? restored.values().next().value
    const index = (id: string | null | undefined) => id == null ? null : Number(id.slice(1))
    arrangement = arrangement && structuredClone(arrangement)
    return { arrangement: saved ?? null, active, restored: indices,
      output: { arrangement: arrangement ? { split: arrangement.split, active: arrangement.active, sides: arrangement.sides.map(side => side.map(index)), selected: arrangement.selected.map(index), pinned: arrangement.pinned.map(index) } : null, active: index(chosen) } }
  })
}
const WORKSPACE_FIXTURE = await workspaceFixtures()

/* ---------------------------------------------------------------------------------------
 * Documents (native D2). The real reference functions over many inputs: runtime documents.ts
 * (editorText, applyEditorText, the limits), document-edits.ts (applyDocumentChanges and the
 * DocumentHistoryBudget), files-editor/model-eols.ts, shared/document-status.ts, the Main
 * document store (decoding through inspectSearchDocument and saving through
 * DocumentStore.save on real disposable files, untitled creation and the refusal messages)
 * and EditorSession.editExact. `drafts` replays model edits, undos and redos through the
 * steps of the presentation's onDidChangeContent (files-editor/monaco.ts, without the
 * history budget, which `budgets` covers) on a minimal model whose alternative version ids
 * behave like Monaco's; a refused edit or redo is undone like the presentation does, and an
 * undo or redo carries the inverse or the original of the change that made its state.
 * Offsets are UTF-16 units of the LF model, on code point boundaries. Large inputs travel as
 * generator specs and large texts come back as UTF-16 length, UTF-8 size and FNV-1a digest.
 * ------------------------------------------------------------------------------------- */
const DOC = {
  runtime: await import('@geppio/runtime/documents'),
  edits: await import('@geppio/runtime/document-edits'),
  main: await import('../src/geppio/src/main/documents.ts'),
  status: await import('../src/geppio/src/shared/document-status.ts'),
  eols: await import('../src/geppio/src/renderer/src/files-editor/model-eols.ts'),
  session: await import('../src/geppio/src/renderer/src/files-editor/session.ts'),
  authoring: await import('../tests/document-authoring-fixture.ts')
}
type DocText = string | { repeat: string; count: number; prefix?: string; suffix?: string }
type DocBytes = { text: string } | { bytes: number[] } | { fill: number; count: number; prefix?: number[]; suffix?: number[] } | { repeat: string; count: number; prefix?: number[] }
type DocSnapshot = import('@geppio/runtime/documents').DocumentSnapshot
type DocChange = { rangeOffset: number; rangeLength: number; text: string }
const DOC_LIMIT = DOC.runtime.DOCUMENT_LIMIT
const DOC_BOM = [0xef, 0xbb, 0xbf]
const docText = (spec: DocText) => typeof spec === 'string' ? spec : (spec.prefix ?? '') + spec.repeat.repeat(spec.count) + (spec.suffix ?? '')
function docBytes(spec: DocBytes): Buffer {
  if ('text' in spec) return Buffer.from(spec.text, 'utf8')
  if ('bytes' in spec) return Buffer.from(spec.bytes)
  if ('fill' in spec) return Buffer.concat([Buffer.from(spec.prefix ?? []), Buffer.alloc(spec.count, spec.fill), Buffer.from(spec.suffix ?? [])])
  return Buffer.concat([Buffer.from(spec.prefix ?? []), Buffer.from(spec.repeat.repeat(spec.count), 'utf8')])
}
/** Short texts as themselves; long ones as UTF-16 length, UTF-8 size and FNV-1a digest. */
const docOut = (text: string) => text.length <= 160 ? { text } : { length: text.length, size: Buffer.byteLength(text), digest: fnv1a(text) }
/** Deterministic choices (mulberry32): `random(n)` is in [0, n). */
function docRandom(seed: number) {
  let state = seed >>> 0
  return (n: number) => {
    state = (state + 0x6d2b79f5) >>> 0
    let t = Math.imul(state ^ (state >>> 15), state | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) % n
  }
}
/** UTF-16 offsets of the code point boundaries of `text`. */
function docBoundaries(text: string) {
  const out = [0]
  for (let i = 0; i < text.length;) { i += text.codePointAt(i)! > 0xffff ? 2 : 1; out.push(i) }
  return out
}
const docChangeOut = (change: DocChange) => [change.rangeOffset, change.rangeLength, change.text]
const DOC_BASES = ['', 'a', 'abc', 'a\r\nb\nc\rd😀', 'x\r\ny\r\nz\r\n', 'l1\rl2\rl3', '😀\n😁\r\n😂', '\r\n', '\n\n\r\r\n\r\n', 'café\r\nñ\n中文\r', 'one\ntwo\nthree', '\tindent\r\n    four\r\n']
const DOC_INSERTS = ['', 'x', 'XYZ', '\n', '\r\n', '\r', 'a\nb', 'a\r\nb\rc', '😀', 'é', '\n\n', ' ', '\t', '\r\r\n']
function docBridge(snapshot: DocSnapshot) {
  const same = async () => ({ ok: true as const, document: snapshot })
  return { ...DOC.authoring.unusedDocumentAuthoring, open: same, activate: same, release: same, close: same, reload: same, save: same, onCloseRequested: () => () => {} } as unknown as ConstructorParameters<typeof DOC.session.EditorSession>[0]
}
async function docSession(disk: string, bom: boolean) {
  const snapshot: DocSnapshot = { id: nodeCrypto.randomUUID(), revision: nodeCrypto.randomUUID(), name: 'fixture.txt', bom, text: disk }
  const session = new DOC.session.EditorSession(docBridge(snapshot))
  await session.open()
  return { session, id: snapshot.id }
}

function docDecodeInputs(): DocBytes[] {
  const u = (text: string) => [...Buffer.from(text, 'utf8')]
  const texts = ['', 'abc', 'olá 😀\r\nsecond\nlast', 'a\r\nb\nc\rd', '\r\n\r\n', '\r', '\n', '\t tab\t', 'x\u0085y', '\u0080', '\u009f', 'a\ufeffb', '\u2028\u2029', '😀', '中文', 'é', '\ufffd', '\uffff', '\u{10ffff}']
  const bytes = [[...DOC_BOM], [...DOC_BOM, ...u('abc')], [...DOC_BOM, ...DOC_BOM], [...DOC_BOM, ...DOC_BOM, ...u('x')], [0xef, 0xbb], [0xef, 0xbb, 0x41], [0xbb, 0xbf], [0xef],
    [...DOC_BOM, ...u('olá 😀\r\nsecond\nlast')], [0], [0x61, 0, 0x62], [1], [8], [0x0b], [0x0c], [0x1b], [0x1f], [0x7f], [...DOC_BOM, 0], [...DOC_BOM, 0x7f],
    [0x80], [0xbf], [0xc3, 0x28], [0xc3], [0xed, 0xa0, 0x80], [0xed, 0xbf, 0xbf], [0xed, 0x9f, 0xbf], [0xf4, 0x8f, 0xbf, 0xbf], [0xf4, 0x90, 0x80, 0x80], [0xc0, 0xaf], [0xc1, 0xbf],
    [0xe0, 0x80, 0xaf], [0xe0, 0x9f, 0xbf], [0xf0, 0x80, 0x80, 0xaf], [0xf0, 0x8f, 0xbf, 0xbf], [0xe2, 0x82], [0xf0, 0x9f, 0x98], [0xf0, 0x9f, 0x98, 0x80], [0x61, 0xf0, 0x9f, 0x98, 0x61],
    [0xff], [0xfe], [0xff, 0xfe, 0x61, 0], [0xfe, 0xff, 0, 0x61], [0xf8, 0x88, 0x80, 0x80, 0x80], [0xef, 0xbf, 0xbe], [...DOC_BOM, 0xc3, 0x28]]
  return [...texts.map(text => ({ text })), ...bytes.map(value => ({ bytes: value })),
    { fill: 0x78, count: DOC_LIMIT }, { fill: 0x78, count: DOC_LIMIT + 1 }, { fill: 0x78, count: DOC_LIMIT - 3, prefix: DOC_BOM }, { fill: 0x78, count: DOC_LIMIT - 2, prefix: DOC_BOM },
    { fill: 0x78, count: DOC_LIMIT - 2, suffix: [0xc3, 0xa9] }, { fill: 0x78, count: DOC_LIMIT - 1, suffix: [0xc3, 0xa9] }, { fill: 0x78, count: DOC_LIMIT - 1, suffix: [0xc3] },
    { fill: 0x78, count: DOC_LIMIT, suffix: [0xff] }, { fill: 0x0a, count: DOC_LIMIT }, { fill: 0x0d, count: DOC_LIMIT }, { fill: 0x78, count: DOC_LIMIT - 1, suffix: [0] },
    { fill: 0, count: DOC_LIMIT + 1 }, { fill: 0x78, count: 4096, suffix: [0xed, 0xa0, 0x80] }, { fill: 0x0d, count: 1000, suffix: [0x0a] }, { fill: 0x20, count: 70000, prefix: DOC_BOM, suffix: [0x09] },
    { repeat: 'ab\r\n', count: DOC_LIMIT / 4 }, { repeat: '😀', count: DOC_LIMIT / 4 }, { repeat: '😀', count: DOC_LIMIT / 4, prefix: DOC_BOM },
    { repeat: 'é\n', count: Math.floor((DOC_LIMIT - 3) / 3), prefix: DOC_BOM }]
}
const DOC_SAVE_TEXTS: DocText[] = ['', 'abc', 'abc', 'a\r\nb\rc\n', 'x\u0000', '\u0001', '\u001f', '\u007f', '\u0085', 'é😀', '\ufeffinner', '\t\r\n',
  { repeat: 'x', count: DOC_LIMIT - 3 }, { repeat: 'x', count: DOC_LIMIT - 2 }, { repeat: 'x', count: DOC_LIMIT }, { repeat: 'x', count: DOC_LIMIT + 1 },
  { repeat: 'é', count: DOC_LIMIT / 2 }, { repeat: '😀', count: DOC_LIMIT / 4 - 1, suffix: 'abc' }, { repeat: 'x', count: DOC_LIMIT + 1, suffix: '\u0000' }]

/** Decoding and saving on real files in a disposable directory, removed afterwards. */
async function docDisk() {
  const { main } = DOC
  const { tmpdir } = await import('node:os')
  const root = await fsPromises.realpath(await fsPromises.mkdtemp(join(tmpdir(), 'geppio-fixture-documents-')))
  const control = { authorize: async () => {}, check: () => {}, consume: () => {} }
  const failure = (error: unknown) => ({ ok: false, code: (main.documentFailure(error) as { code: string }).code })
  try {
    const decode: unknown[] = []
    for (const [index, input] of docDecodeInputs().entries()) {
      const path = join(root, `decode-${index}.txt`)
      await fsPromises.writeFile(path, docBytes(input))
      let expected: unknown
      try {
        const value = await main.inspectSearchDocument(path, control)
        expected = { ok: true, bom: value.bom, ...docOut(value.text) }
      } catch (error) { expected = failure(error) }
      decode.push({ input, expected })
      await fsPromises.unlink(path)
    }
    const save: unknown[] = []
    for (const bom of [false, true]) {
      const path = join(root, `save-${bom}.txt`)
      await fsPromises.writeFile(path, Buffer.from((bom ? '\ufeff' : '') + 'base', 'utf8'))
      const store = new main.DocumentStore()
      await store.select(path, null, async () => 'cancel' as const, store.guard())
      let current = store.snapshot!
      for (const text of DOC_SAVE_TEXTS) {
        let expected: unknown
        try {
          current = await store.save({ id: current.id, revision: current.revision, text: docText(text) }, store.guard())
          const bytes = await fsPromises.readFile(path), marked = bytes.subarray(0, 3).equals(Buffer.from(DOC_BOM))
          expected = { ok: true, written: bytes.length, bom: marked, ...docOut(bytes.subarray(marked ? 3 : 0).toString('utf8')) }
        } catch (error) { expected = failure(error) }
        save.push({ bom, text, expected })
      }
      store.revoke()
    }
    return { decode, save }
  } finally { await fsPromises.rm(root, { recursive: true, force: true }) }
}

function docChangeCase(previous: string, changes: DocChange[], fallback: string) {
  let expected: string | null
  try { expected = DOC.edits.applyDocumentChanges(previous, changes, fallback) } catch { expected = null }
  return { previous, changes: changes.map(docChangeOut), fallback, expected }
}
function docEdits() {
  const { runtime } = DOC
  const random = docRandom(0x5eed)
  const pick = <T>(items: readonly T[]) => items[random(items.length)]!
  const editorText: unknown[] = [], changes: unknown[] = []
  for (const base of DOC_BASES) {
    const model = runtime.editorText(base), points = docBoundaries(model)
    const variants = new Set<string>([model, model + '\n', '\n' + model, ''])
    for (let i = 0; i < 12; i++) {
      const a = pick(points), b = pick(points), [start, end] = a <= b ? [a, b] : [b, a]
      variants.add(model.slice(0, start) + runtime.editorText(pick(DOC_INSERTS)) + model.slice(end))
    }
    for (const next of variants) editorText.push({ previous: base, next, expected: runtime.applyEditorText(base, next) })
    for (let i = 0; i < 16; i++) {
      const count = 1 + random(3), cuts = Array.from({ length: count * 2 }, () => pick(points)).sort((x, y) => x - y)
      const list = Array.from({ length: count }, (_, k) => ({ rangeOffset: cuts[2 * k]!, rangeLength: cuts[2 * k + 1]! - cuts[2 * k]!, text: pick(DOC_INSERTS) }))
      for (let k = list.length - 1; k > 0; k--) { const j = random(k + 1); [list[k], list[j]] = [list[j]!, list[k]!] }
      changes.push(docChangeCase(base, list, pick(['\n', '\r\n', '\r'])))
    }
  }
  const source = 'a\r\nb\nc\rd😀', end = runtime.editorText(source).length
  const change = (rangeOffset: number, rangeLength: number, text = ''): DocChange => ({ rangeOffset, rangeLength, text })
  for (const [previous, list, fallback] of [
    [source, [change(0, 1, 'A'), change(4, 1, 'C')], '\n'], [source, [change(1, 0, '\nnew')], '\n'], ['', [change(0, 0, 'replacement\n')], '\r\n'],
    [source, [change(1, 3), change(2, 1)], '\n'], [source, [change(0, end + 1)], '\n'], [source, [change(end, 0, 'end\n')], '\n'], [source, [change(end + 1, 0, 'x')], '\n'],
    [source, [change(2, 0, 'x'), change(2, 0, 'y')], '\n'], [source, [change(2, 1, 'x'), change(2, 0, 'y')], '\n'], [source, [change(2, 0, 'y'), change(2, 1, 'x')], '\n'],
    [source, [], '\n'], [source, [change(0, end, '')], '\r'], ['', [change(0, 0, 'a\rb\nc\r\nd')], '\r'], ['x', [change(0, 1, '')], '\r\n'], [source, [change(3, 2, '\r\n'), change(0, 3, '\r')], '\n']
  ] as [string, DocChange[], string][]) changes.push(docChangeCase(previous, list, fallback))
  return { editorText, changes }
}

function docBudgets() {
  const { DocumentHistoryBudget } = DOC.edits
  const MAX = Number.MAX_SAFE_INTEGER
  const random = docRandom(0xb0d6e7)
  const values = [0, 1, 2, 10, 11, 20, 40, 50, 99, 100, 101, -1, MAX, MAX + 1, 2 ** 60]
  const out: unknown[] = []
  for (const [bytes, versions] of [[100, 2], [1, 1], [0, 1], [1, 0], [-1, 1], [MAX, 1], [MAX + 1, 1], [1, MAX], [100, MAX + 1], [96 * 1024 * 1024, 20000], [250, 5], [1000, 3]]) {
    let budget: InstanceType<typeof DocumentHistoryBudget>
    try { budget = new DocumentHistoryBudget(bytes, versions) } catch { out.push({ bytes, versions, valid: false }); continue }
    const script: unknown[] = []
    const fixed: [string, string, number?][] = bytes === 100 && versions === 2
      ? [['retain', 'first', 40], ['retain', 'second', 50], ['retain', 'first', 11], ['retain', 'first', -1], ['retain', 'first', 10], ['retain', 'first', 0], ['release', 'second'],
          ['retain', 'third', 50], ['retain', 'first', 0], ['release', 'first'], ['retain', 'first', 20], ['fits', 'first', 30], ['fits', 'first', 31], ['release', 'missing']]
      : Array.from({ length: 24 }, () => {
          const op = ['retain', 'retain', 'retain', 'fits', 'release'][random(5)]!, id = ['a', 'b', 'c'][random(3)]!
          return op === 'release' ? [op, id] : [op, id, values[random(values.length)]!]
        })
    for (const [op, id, value] of fixed) {
      if (op === 'release') { budget.release(id); script.push([op, id]) }
      else script.push([op, id, value, op === 'retain' ? budget.retain(id, value!) : budget.fits(id, value!)])
    }
    out.push({ bytes, versions, valid: true, script })
  }
  return out
}

async function docAccept() {
  const cases: [DocText, boolean, DocText][] = [
    ['a\r\nb', false, 'a\nb'], ['a\r\nb', false, 'a\r\nb'], ['a\r\nb', false, 'a\nb\n'], ['a\rb\r\n', true, 'a\nb\n'], ['a\rb\r\n', true, 'a\rb\n'], ['', false, ''], ['', false, 'x\u0000'],
    ['x', true, { repeat: 'x', count: DOC_LIMIT - 3 }], ['x', true, { repeat: 'x', count: DOC_LIMIT - 2 }], ['x', false, { repeat: 'x', count: DOC_LIMIT }], ['x', false, { repeat: 'x', count: DOC_LIMIT + 1 }],
    ['x', false, { repeat: 'é', count: DOC_LIMIT / 2 }], ['x', true, { repeat: 'é', count: DOC_LIMIT / 2 }], ['x', false, { repeat: '😀', count: DOC_LIMIT / 4 }], ['x', false, { repeat: '😀', count: DOC_LIMIT / 4, suffix: 'x' }],
    [{ repeat: 'ab\r\n', count: 1000 }, false, { repeat: 'ab\n', count: 1000 }], [{ repeat: 'ab\r\n', count: 1000 }, false, { repeat: 'ab\n', count: 999 }]]
  const out: unknown[] = []
  for (const [disk, bom, value] of cases) {
    const { session } = await docSession(docText(disk), bom)
    const accepted = session.editExact(docText(value)), state = session.snapshot()
    out.push({ disk, bom, value, accepted, dirty: session.dirty, error: state.error, ...docOut(state.text) })
  }
  return out
}

/** Model edits, undos and redos through the presentation's draft steps. */
async function docDrafts() {
  const { runtime, edits, eols } = DOC
  const random = docRandom(0xd0c5)
  const pick = <T>(items: readonly T[]) => items[random(items.length)]!
  const scripts: [DocText, boolean][] = [...DOC_BASES.map((disk): [DocText, boolean] => [disk, false]), ['a\r\nb\r\n', true], ['solo', true], ['\r\r\r', false],
    [{ repeat: 'x', count: DOC_LIMIT - 8, suffix: '\r\n' }, true], [{ repeat: 'ab\r\n', count: DOC_LIMIT / 4 - 2 }, false]]
  const out: unknown[] = []
  for (const [disk, bom] of scripts) {
    const exactDisk = docText(disk), { session, id } = await docSession(exactDisk, bom)
    const states: { text: string; id: number; change?: DocChange }[] = [{ text: runtime.editorText(exactDisk), id: 1 }]
    const ledger = new Map<number, string>([[1, eols.modelEndings(exactDisk)]])
    const newline = exactDisk.match(/\r\n|\r|\n/)?.[0] ?? '\n'
    let at = 0, issued = 1
    const steps: unknown[] = []
    for (let s = 0; s < 18; s++) {
      const roll = random(10), kind = roll < 6 ? 'edit' : roll < 8 ? 'undo' : 'redo'
      let change: DocChange
      if (kind === 'edit') {
        // Spans stay short in large models so undo payloads stay small.
        const model = states[at]!.text, points = docBoundaries(model), first = random(points.length)
        const last = Math.min(points.length - 1, first + random(model.length > 64 ? 4 : points.length))
        change = { rangeOffset: points[first]!, rangeLength: points[last]! - points[first]!, text: pick(DOC_INSERTS) }
        states.splice(at + 1, Infinity, { text: model.slice(0, change.rangeOffset) + runtime.editorText(change.text) + model.slice(points[last]), id: ++issued, change })
        at++
      } else if (kind === 'undo') {
        if (at === 0) { steps.push({ kind, skipped: true }); continue }
        const forward = states[at]!.change!
        change = { rangeOffset: forward.rangeOffset, rangeLength: runtime.editorText(forward.text).length, text: states[at - 1]!.text.slice(forward.rangeOffset, forward.rangeOffset + forward.rangeLength) }
        at--
      } else {
        if (at === states.length - 1) { steps.push({ kind, skipped: true }); continue }
        at++
        change = states[at]!.change!
      }
      const version = states[at]!.id, normalized = states[at]!.text
      const exact = session.documentState(id)!.text
      let candidate = edits.applyDocumentChanges(exact, [change], newline)
      const pattern = ledger.get(version)
      if (kind !== 'edit' && pattern !== undefined) candidate = eols.applyModelEndings(normalized, pattern)
      const accepted = session.editExact(candidate, id)
      if (accepted) ledger.set(version, eols.modelEndings(session.documentState(id)!.text))
      else at--
      // An undo or redo replays the model's own change; only edits carry theirs.
      steps.push({ kind, ...(kind === 'edit' ? { change: docChangeOut(change) } : {}), version, accepted, dirty: session.dirty, ...docOut(session.documentState(id)!.text) })
    }
    out.push({ disk, bom, steps })
  }
  return out
}

async function documentFixtures() {
  const { runtime, edits, main, status, eols } = DOC
  const untitled: unknown[] = []
  const store = new main.DocumentStore()
  for (let i = 0; i < 10; i++) {
    try { store.create(); untitled.push(store.snapshot!.name) } catch (error) { untitled.push({ code: (main.documentFailure(error) as { code: string }).code }) }
  }
  const kinds = ['invalid', 'stale', 'busy', 'unsupported', 'oversized', 'limit', 'unavailable', 'conflict', 'write', 'unconfirmed'] as const
  const messages = [...kinds.map(kind => main.documentFailure(new main.DocumentFailure(kind))), main.documentFailure(new Error('C:\\private\\secret.txt'))]
  const names = ['', '.', '..', 'a.', 'a.json', 'A.JSON', 'x.ts', 'x.tsx', 'x.TSX', 'x.mts', 'x.cts', 'x.js', 'x.jsx', 'x.mjs', 'x.cjs', 'x.md', 'x.MD', 'x.markdown', 'x.css', 'x.scss', 'x.html', 'x.htm',
    'x.HTM', 'x.xhtml', 'json', 'ts', 'md', 'a.json.bak', 'a.bak.json', 'Makefile', '.gitignore', '.json', 'x.Ts', 'x.d.ts', 'x.JSONC', 'ﬁle.json', 'x.\u212ajs', 'İ.ts', 'x. ts', 'x.ts ',
    'x.\u0130', 'x.json\u200b', 'x.ＪＳＯＮ', 'café 😀.ts', 'a/b.css', 'a\\b.html', 'x.ſs', 'X.JS', 'x.Js', 'noext.']
  const eolTexts = ['', 'x', 'x\n', 'x\r\n', 'x\r', 'x\r\ny\nz\r', '\r\n\r\n', '\r\r', '\n\n', '\r\n\n', '\n\r\n', '\r\r\n', 'a\r\nb\r\nc', '😀\r', '\u2028', '\r\n\r']
  const patternCases: [string, string][] = [['', ''], ['a', 'C'], ['\n', ''], ['\n', 'C'], ['\n', 'R'], ['\n', 'L'], ['\n', 'X'], ['\n', 'c'], ['a\nb\nc', 'CR'], ['a\nb\nc', 'RX'],
    ['\n\n\n', 'LLL'], ['\n\n\n', 'CCCCCC'], ['\n😀\n', 'RC'], ['x', 'CCC'], ['\n\n', 'L']]
  const cursorTexts = ['', 'a', 'a\r\nb\rc\n😀x', 'a\r\nb', '\r\n\r\n', '\r\r\n\n', '😀😀', 'é\n中\r\n😀a', 'x\ty', '\n']
  const disk = await docDisk()
  return document({
    limits: { document: runtime.DOCUMENT_LIMIT, count: runtime.DOCUMENT_SESSION_LIMITS.count, bytes: runtime.DOCUMENT_SESSION_LIMITS.bytes,
      historyBytes: edits.DOCUMENT_HISTORY_LIMITS.bytes, historyVersions: edits.DOCUMENT_HISTORY_LIMITS.versions },
    languages: [...status.DOCUMENT_LANGUAGES],
    messages,
    untitled,
    decode: disk.decode,
    save: disk.save,
    language: names.map(name => [name, status.documentLanguage(name)]),
    eol: [...eolTexts, ...DOC_BASES].map(text => ({ text, eol: status.documentEOL(text), model: runtime.editorText(text), endings: eols.modelEndings(text) })),
    patterns: patternCases.map(([normalized, pattern]) => [normalized, pattern, eols.applyModelEndings(normalized, pattern)]),
    cursor: [...cursorTexts, ...DOC_BASES].map(text => ({ text, positions: Array.from({ length: runtime.editorText(text).length + 3 }, (_, offset) => {
      const position = status.documentCursor(text, offset)
      return [offset, position.line, position.column]
    }) })),
    ...docEdits(),
    budgets: docBudgets(),
    accept: await docAccept(),
    drafts: await docDrafts()
  })
}
/** The document reference reads real disposable files; it runs once while this module loads. */
const DOCUMENTS_FIXTURE = await documentFixtures()

/* ---------------------------------------------------------------------------------------
 * Editor groups (native D1b-2). files-editor/editor-groups.ts EditorGroups over seeded random
 * operation scripts; shared/workspace.ts validTabArrangement and mapTabArrangement; and the
 * group and tab operations of EditorSession (files-editor/session.ts) over a bridge backed by
 * the real Main DocumentStore (create, activate, release; a release of a listed document
 * answers like an unsaved-changes "Cancelar"). Session ids are the untitled names.
 * FileEditor.tsx is React and cannot be imported: `tabActions` and `splitGeometry` quote its
 * TabActions items and its divider expressions verbatim.
 * ------------------------------------------------------------------------------------- */
const GROUPS = {
  groups: await import('../src/geppio/src/renderer/src/files-editor/editor-groups.ts'),
  workspace: await import('../src/geppio/src/shared/workspace.ts')
}
type GroupSide = 0 | 1
type Arrangement = import('../src/geppio/src/shared/workspace.ts').TabArrangement<string>
type EditorGroupsModel = InstanceType<typeof GROUPS.groups.EditorGroups>

/** A seeded Fisher-Yates shuffle. */
function shuffled<T>(items: readonly T[], random: (n: number) => number): T[] {
  const out = [...items]
  for (let i = out.length - 1; i > 0; i--) { const j = random(i + 1); [out[i], out[j]] = [out[j]!, out[i]!] }
  return out
}

function groupScripts() {
  const pool = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i']
  const scripts: unknown[] = []
  for (let s = 0; s < 24; s++) {
    const random = docRandom(0x96a0 + s)
    const groups = new GROUPS.groups.EditorGroups()
    const saved: Arrangement[] = []
    const ops: unknown[] = []
    for (let step = 0; step < 32; step++) {
      const roll = random(100), side = random(2) as GroupSide, any = pool[random(pool.length)]!
      const tabs = groups.sides[side].tabs
      const shown = tabs.length && random(4) ? tabs[random(tabs.length)]! : any
      let op: unknown[]
      if (roll < 28) {
        const ids = shuffled(pool.filter(() => random(3) > 0), random)
        const pick = random(6)
        const selected = pick === 0 ? null : pick === 1 ? any : ids.length ? ids[random(ids.length)]! : null
        groups.sync(ids, selected); op = ['sync', ids, selected]
      } else if (roll < 40) {
        const index = random(tabs.length + 3) - 1
        op = ['reorder', side, shown, index, groups.reorder(side, shown, index)]
      } else if (roll < 50) { groups.remove(side, shown); op = ['remove', side, shown] }
      else if (roll < 64) { const move = random(2) === 1; groups.send(shown, move); op = ['send', shown, move] }
      else if (roll < 72) { groups.merge(); op = ['merge'] }
      else if (roll < 84) { if (groups.pinned.has(shown)) groups.pinned.delete(shown); else groups.pinned.add(shown); op = ['pin', shown] }
      else if (roll < 92 && saved.length) { const value = saved[random(saved.length)]!; groups.restore(value); op = ['restore', value] }
      else { groups.active = side; op = ['active', side] }
      const snapshot = groups.snapshot()
      saved.push(snapshot)
      ops.push([...op, snapshot])
    }
    scripts.push(ops)
  }
  return scripts
}

function arrangementCases() {
  const base = { split: true, active: 1, sides: [['a'], ['b']], selected: ['a', 'b'], pinned: ['b'] }
  const ab = ['a', 'b']
  const cases: [unknown, (string | number)[]][] = [
    [base, ab], [{ ...base, split: false }, ab], [{ ...base, active: 0 }, ab], [{ ...base, active: 2 }, ab], [{ ...base, active: '1' }, ab],
    [{ ...base, split: 'true' }, ab], [{ ...base, extra: 1 }, ab], [{ split: true, active: 1, sides: [['a'], ['b']], selected: ['a', 'b'] }, ab],
    [{ ...base, sides: [['a', 'b'], []], selected: ['b', null], split: false, active: 0 }, ab], [{ ...base, sides: [['a', 'b'], []], selected: ['b', 'a'] }, ab],
    [{ ...base, sides: [['a', 'b'], ['b']], selected: ['a', 'b'] }, ab], [{ ...base, sides: [['a', 'a'], ['b']] }, ab], [{ ...base, sides: [['a'], ['b'], []] }, ab],
    [{ ...base, sides: [['a']] }, ab], [{ ...base, selected: ['a'] }, ab], [{ ...base, selected: ['b', 'b'] }, ab], [{ ...base, selected: [null, 'b'] }, ab],
    [{ ...base, pinned: ['c'] }, ab], [{ ...base, pinned: ['a', 'a'] }, ab], [{ ...base, pinned: 'a' }, ab], [{ ...base, pinned: [] }, ab], [base, ['a']], [base, ['a', 'b', 'c']],
    [{ ...base, sides: [['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i'], []], selected: ['a', null], split: false, active: 0 }, ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i']],
    [{ ...base, sides: [['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h'], []], selected: ['h', null], split: false, active: 0, pinned: ['h', 'a'] }, ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h']],
    [{ split: false, active: 0, sides: [[], []], selected: [null, null], pinned: [] }, []], [{ split: false, active: 0, sides: [[], []], selected: [null, 'x'], pinned: [] }, []],
    [{ split: true, active: 1, sides: [[], []], selected: [null, null], pinned: [] }, []], [[], ab], [null, ab], ['x', ab],
    [{ split: true, active: 0, sides: [[0], [1]], selected: [0, 1], pinned: [1] }, [0, 1]], [{ split: true, active: 0, sides: [[0], [1]], selected: [0, 1.5], pinned: [] }, [0, 1]],
    [{ split: true, active: 0, sides: [[0], ['1']], selected: [0, '1'], pinned: [] }, [0, 1]], [{ split: false, active: 0, sides: [[1, 0], []], selected: [0, null], pinned: [0, 1] }, [0, 1]],
    [{ split: false, active: 0, sides: [[2], []], selected: [2, null], pinned: [] }, [0, 1]], [{ split: true, active: 1, sides: [[0], [0]], selected: [0, 0], pinned: [] }, [0]]
  ]
  return cases.map(([value, available]) => ({ value, available, valid: GROUPS.workspace.validTabArrangement(value, available) }))
}

function mappedArrangements() {
  const input: Arrangement = { split: true, active: 1, sides: [['a', 'b'], ['c']], selected: ['b', 'c'], pinned: ['c', 'a'] }
  const cases: [Arrangement, [string, string][], string[]][] = [
    [input, [['a', 'A'], ['b', 'B'], ['c', 'C']], ['A', 'B', 'C']], [input, [['a', 'A'], ['c', 'C']], ['A', 'C', 'D']],
    [input, [], ['X', 'Y']], [{ ...input, active: 0 }, [['b', 'B']], ['B', 'Z']], [{ ...input, selected: [null, null] }, [['a', 'A'], ['c', 'C']], ['A', 'C']]
  ]
  return cases.map(([value, mapping, all]) => ({ input: value, mapping, all, output: GROUPS.workspace.mapTabArrangement(value, new Map(mapping), all) }))
}

/** FileEditor.tsx TabActions, quoted: [label, enabled, title] per item. */
function tabActions(groups: EditorGroupsModel, busy: boolean) {
  const side = groups.active, current = groups.sides[side].selected, tabs = groups.sides[side].tabs
  const index = current ? tabs.indexOf(current) : -1
  const item = (label: string, allowed: boolean, reason: string) => [label, !(busy || !allowed), busy ? 'Aguarde a operação em andamento.' : allowed ? label : reason]
  const unpinned = (id: string) => !groups.pinned.has(id)
  return [item('Mover aba para a esquerda', index > 0, 'A aba já está no início do grupo.'),
    item('Mover aba para a direita', index >= 0 && index < tabs.length - 1, 'A aba já está no fim do grupo.'),
    item(current && groups.pinned.has(current) ? 'Desafixar aba' : 'Fixar aba', !!current, 'Selecione uma aba.'),
    item('Fechar outras abas', tabs.some(id => id !== current && unpinned(id)), 'As demais abas estão fixadas ou o grupo tem apenas uma aba.'),
    item('Fechar grupo', tabs.some(unpinned), 'O grupo está vazio ou só contém abas fixadas.'),
    item('Fechar todas as abas', groups.sides.some(g => g.tabs.some(unpinned)), 'Há apenas abas fixadas ou nenhum documento aberto.')]
}

type SessionOp = { kind: 'create' } | { kind: 'focus'; side: GroupSide; id?: string | null } | { kind: 'close'; side: GroupSide; id?: string } | { kind: 'closeTabs'; scope: 'others' | 'group' | 'all' } |
  { kind: 'pin'; id: string } | { kind: 'reorder'; side: GroupSide; id: string; index: number } | { kind: 'send'; move: boolean } | { kind: 'merge' } | { kind: 'cancel'; id: string }

async function groupSessions() {
  const out: unknown[] = []
  for (let s = 0; s < 18; s++) {
    const random = docRandom(0x5e5510 + s)
    const store = new DOC.main.DocumentStore()
    const names = new Map<string, string>(), canceled = new Set<string>()
    const unexpected = () => { throw new Error('Unexpected document operation') }
    const remember = (result: import('@geppio/runtime/documents').DocumentResult) => {
      for (const doc of result.documents ?? []) names.set(doc.id, doc.name)
      return result
    }
    const bridge = { ...DOC.authoring.unusedDocumentAuthoring, create: async () => remember(store.create()), activate: async (id: string) => store.activate(id),
      release: async (draft: import('@geppio/runtime/documents').DocumentDraft) => canceled.has(names.get(draft.id)!) ? store.result(true)
        : store.release(draft, async () => 'discard' as const, () => true),
      open: unexpected, save: unexpected, reload: unexpected, close: unexpected, onCloseRequested: () => () => {} } as unknown as ConstructorParameters<typeof DOC.session.EditorSession>[0]
    const session = new DOC.session.EditorSession(bridge)
    const idOf = (name: string) => [...names].find(([, value]) => value === name)![0]
    const nameOf = (id: string | null | undefined) => id ? names.get(id)! : null
    const named = (a: Arrangement) => ({ active: a.active, split: a.split, sides: [a.sides[0].map(nameOf), a.sides[1].map(nameOf)],
      selected: [nameOf(a.selected[0]), nameOf(a.selected[1])], pinned: a.pinned.map(nameOf) })
    const steps: unknown[] = []
    for (let step = 0; step < 44; step++) {
      const groups = session.groups, open = session.snapshot().tabs.map(tab => tab.document.name)
      const side = random(2) as GroupSide, tabs = groups.sides[side].tabs.map(id => nameOf(id)!)
      const anyOpen = open.length ? open[random(open.length)]! : null
      const roll = random(100)
      let op: SessionOp
      if (roll < 16 && open.length < 8 || !open.length) op = { kind: 'create' }
      else if (roll < 34) { const pick = random(4); op = { kind: 'focus', side, ...(pick === 0 ? {} : pick === 1 ? { id: null } : { id: tabs.length && pick === 2 ? tabs[random(tabs.length)]! : anyOpen }) } }
      else if (roll < 48) { const pick = random(3); op = { kind: 'close', side, ...(pick === 0 || !tabs.length ? {} : { id: tabs[random(tabs.length)]! }) } }
      else if (roll < 54) op = { kind: 'closeTabs', scope: (['others', 'group', 'all'] as const)[random(3)]! }
      else if (roll < 62) op = { kind: 'pin', id: anyOpen! }
      else if (roll < 72) op = { kind: 'reorder', side, id: tabs.length ? tabs[random(tabs.length)]! : anyOpen!, index: random(tabs.length + 3) - 1 }
      else if (roll < 84) op = { kind: 'send', move: random(2) === 1 }
      else if (roll < 91) op = { kind: 'merge' }
      else op = { kind: 'cancel', id: anyOpen! }
      let result: unknown = null
      const before = session.snapshot().notice
      if (op.kind === 'create') result = await session.create()
      else if (op.kind === 'focus') result = await session.focusGroup(op.side, op.id === undefined ? undefined : op.id === null ? null : idOf(op.id))
      else if (op.kind === 'close') result = await session.closeOccurrence(op.side, op.id === undefined ? undefined : idOf(op.id))
      else if (op.kind === 'closeTabs') result = await session.closeTabs(op.scope)
      else if (op.kind === 'pin') session.togglePin(idOf(op.id))
      else if (op.kind === 'reorder') result = session.reorderTab(op.side, idOf(op.id), op.index)
      else if (op.kind === 'send') session.sendToOtherGroup(op.move)
      else if (op.kind === 'merge') await session.mergeGroups()
      else if (canceled.has(op.id)) canceled.delete(op.id)
      else canceled.add(op.id)
      const state = session.snapshot()
      steps.push({ op, result: result ?? null, current: nameOf(state.document?.id), arrangement: named(session.groups.snapshot()), menu: tabActions(session.groups, false),
        ...(state.notice !== before ? { notice: state.notice } : {}) })
    }
    out.push(steps)
  }
  return out
}

/** FileEditor.tsx's divider, quoted: the columns, the ARIA values and the ratio each key and drag sets. */
function splitGeometry() {
  const out: unknown[] = []
  const setRatio = (ratio: number) => Math.min(0.85, Math.max(0.15, ratio))
  for (const width of [0, 1, 8, 238, 300, 467, 468, 476, 700, 1008, 1366.5, 2560]) {
    for (const ratio of [0.15, 0.3, 0.5, 0.515, 0.85]) {
      const usable = Math.max(1, width - 8), first = Math.max(230, Math.min(usable - 230, usable * ratio))
      const key = (name: string) => setRatio((name === 'Home' ? 230 : name === 'End' ? usable - 230 : first + (name === 'ArrowLeft' ? -16 : 16)) / usable)
      out.push({ width, ratio, usable, first, valueMin: Math.round(230 / usable * 100), valueMax: Math.round((usable - 230) / usable * 100), valueNow: Math.round(first / usable * 100),
        keys: ['ArrowLeft', 'ArrowRight', 'Home', 'End'].map(key), drags: [0, 4, 120.5, 400, 5000].map(offset => setRatio((offset - 4) / usable)) })
    }
  }
  return out
}

async function groupFixtures() {
  const menuGroups = new GROUPS.groups.EditorGroups()
  menuGroups.sync(['a', 'b', 'c'], 'b'); menuGroups.pinned.add('a')
  return document({
    scripts: groupScripts(),
    arrangements: arrangementCases(),
    mapped: mappedArrangements(),
    sessions: await groupSessions(),
    busyMenu: tabActions(menuGroups, true),
    split: splitGeometry()
  })
}
const GROUPS_FIXTURE = await groupFixtures()

/* ---------------------------------------------------------------------------------------
 * Draft recovery (native D1b-2). main/draft-storage.ts encodeGeneration and decodeGeneration
 * over valid, over-quota and invalid generations and damaged files; node:crypto SHA-256 over
 * the padding boundaries; documentToken; main/draft-recovery.ts DraftRecovery scripts over a
 * scripted storage and a fake document store with node:crypto randomUUID issuing
 * `recoveryToken(1)`, `recoveryToken(2)`… (document ids and revisions use their own token
 * families); and files-editor/draft-recovery.ts EditorRecovery over a fake editor, a
 * scripted bridge and a fake clock (Date.now, setTimeout, clearTimeout). The recovery IPC
 * handler of main/document-bridge.ts lives inside its registration closure: `bridgeSnapshot`,
 * `bridgeRestore` and `bridgeConfigure` quote it. DraftRecoveryControls.tsx is React and
 * cannot be imported: `controlLabel` and `recoveryPopover` quote its expressions verbatim.
 * ------------------------------------------------------------------------------------- */
const RECOVERY = {
  storage: await import('../src/geppio/src/main/draft-storage.ts'),
  main: await import('../src/geppio/src/main/draft-recovery.ts'),
  editor: await import('../src/geppio/src/renderer/src/files-editor/draft-recovery.ts'),
  shared: await import('../src/geppio/src/shared/draft-recovery.ts')
}
type RecoveryStatusValue = import('../src/geppio/src/shared/draft-recovery.ts').RecoveryStatus
type Generation = import('../src/geppio/src/main/draft-storage.ts').DraftGeneration
type Draft = import('@geppio/runtime/documents').DocumentDraft
const recoveryToken = (n: number) => `00000000-0000-4000-8000-${String(n).padStart(12, '0')}`
const recoveryDoc = (n: number) => `00000000-0000-4000-9000-${String(n).padStart(12, '0')}`
const recoveryRevision = (n: number) => `00000000-0000-4000-a000-${String(n).padStart(12, '0')}`
const tokenNumber = (token: string) => Number(token.slice(24))
const sha256 = (bytes: Uint8Array) => nodeCrypto.createHash('sha256').update(bytes).digest('hex')
const bytesOut = (bytes: Uint8Array) => bytes.length <= 4096 ? { hex: Buffer.from(bytes).toString('hex') } : { size: bytes.length, sha256: sha256(bytes) }

type RecordSpec = { key: string; version: string; name: string; bom: boolean; text: DocText }
type GenerationSpec = { enabled: boolean; records: RecordSpec[] }
const generationOf = (spec: GenerationSpec): Generation => ({ enabled: spec.enabled, records: spec.records.map(r => ({ ...r, text: docText(r.text) })) })
const generationOut = (value: Generation) => ({ enabled: value.enabled, records: value.records.map(r => ({ key: r.key, version: r.version, name: r.name, bom: r.bom, ...docOut(r.text) })) })
const copy = (n: number, name: string, text: DocText, bom = false): RecordSpec => ({ key: recoveryToken(n), version: recoveryToken(100 + n), name, bom, text })

function encodeCases(): GenerationSpec[] {
  const big = DOC_LIMIT
  return [
    { enabled: true, records: [] }, { enabled: false, records: [] },
    { enabled: true, records: [copy(1, 'a.txt', 'abc')] }, { enabled: true, records: [copy(1, 'notes.md', 'olá\r\nmundo 😀', true)] },
    { enabled: true, records: [copy(1, 'Sem título 1', ''), copy(2, 'Rascunho', '﻿inner "quoted" \\ \u0001\t\n'), copy(3, '中文 名.ts', ' é')] },
    { enabled: true, records: Array.from({ length: 8 }, (_, i) => copy(i + 1, `f${i}.txt`, `text ${i}`)) },
    { enabled: true, records: Array.from({ length: 9 }, (_, i) => copy(i + 1, `f${i}.txt`, '')) },
    { enabled: false, records: [copy(1, 'a.txt', 'x')] }, { enabled: true, records: [copy(1, 'a.txt', 'x'), copy(1, 'b.txt', 'y')] },
    { enabled: true, records: [{ ...copy(1, 'a.txt', 'x'), key: recoveryToken(1).toUpperCase() }] }, { enabled: true, records: [{ ...copy(1, 'a.txt', 'x'), version: 'v1' }] },
    ...['', '.git', '.GIT', 'con', 'CON.txt', 'nul .txt', 'conin$', 'lpt¹', 'a/b', 'a\\b', 'x.', 'x ', 'a~1', 'a:b', 'x'.repeat(256)].map((name): GenerationSpec => ({ enabled: true, records: [copy(1, name, 'x')] })),
    { enabled: true, records: [copy(1, 'x'.repeat(255), 'x'), copy(2, 'ok.txt', '')] },
    { enabled: true, records: [copy(1, 'big.txt', { repeat: 'x', count: big })] }, { enabled: true, records: [copy(1, 'big.txt', { repeat: 'x', count: big }, true)] },
    { enabled: true, records: [copy(1, 'big.txt', { repeat: 'x', count: big - 3 }, true)] }, { enabled: true, records: [copy(1, 'big.txt', { repeat: 'é', count: big / 2 + 1 })] },
    { enabled: true, records: Array.from({ length: 8 }, (_, i) => copy(i + 1, `f${i}.txt`, { repeat: 'x', count: big - 3 }, true)) },
    { enabled: true, records: [copy(1, 'big.txt', { repeat: 'x', count: big + 1 }), copy(2, 'con', 'x')] },
    { enabled: true, records: [copy(1, 'con', 'x'), copy(2, 'big.txt', { repeat: 'x', count: big + 1 })] }
  ]
}

type Part = { hex: string } | { text: string } | { fill: number; count: number } | { u32: number }
function partsBytes(parts: Part[]) {
  return Buffer.concat(parts.map(part => {
    if ('hex' in part) return Buffer.from(part.hex, 'hex')
    if ('text' in part) return Buffer.from(part.text, 'utf8')
    if ('fill' in part) return Buffer.alloc(part.count, part.fill)
    const prefix = Buffer.alloc(4); prefix.writeUInt32BE(part.u32); return prefix
  }))
}
/** A file with `header` (an object, or raw text) and raw body parts. */
function framed(header: unknown, ...body: Part[]): Part[] {
  const text = typeof header === 'string' ? header : JSON.stringify(header)
  return [{ u32: Buffer.byteLength(text) }, { text }, ...body]
}
function decodeCases(): ({ encoded: number } | { parts: Part[] })[] {
  const valid = encodeCases().map((spec, index) => ({ spec, index })).filter(({ spec }) => {
    try { RECOVERY.storage.encodeGeneration(generationOf(spec)); return true } catch { return false }
  })
  const item = (text: string, patch: Record<string, unknown> = {}) => ({ key: recoveryToken(1), version: recoveryToken(2), name: 'a.txt', bom: false, length: Buffer.byteLength(text), hash: sha256(Buffer.from(text)), ...patch })
  const one = (patch: Record<string, unknown> = {}, text = 'abc', header: Record<string, unknown> = {}) => framed({ schemaVersion: 1, enabled: true, records: [item(text, patch)], ...header }, { text })
  const raw = (bytes: number[]) => ({ hex: Buffer.from(bytes).toString('hex') })
  const rawItem = (bytes: number[]) => ({ ...item(''), length: bytes.length, hash: sha256(Uint8Array.from(bytes)) })
  const cases: Part[][] = [
    [], [{ hex: '000000' }], [{ u32: 0 }], [{ u32: 2 }, { text: '{}' }], [{ u32: 16385 }, { fill: 0x20, count: 16385 }], [{ u32: 10 }, { text: '{}' }],
    framed({ schemaVersion: 1, enabled: true, records: [] }, { fill: 0x20, count: RECOVERY_FILE_LIMIT - 47 }),
    framed('{"schemaVersion":1,"enabled":true,"records":[]}'), framed(' {"schemaVersion" : 1.0, "enabled":true,\n"records":[ ]} '),
    framed('{"schemaVersion":1,"enabled":false,"records":[],"enabled":true}'), framed('{"schemaVersion":1,"enabled":true,"records":[]'),
    [{ u32: 50 }, { hex: 'efbbbf' }, { text: '{"schemaVersion":1,"enabled":true,"records":[]}' }], [{ u32: 4 }, { hex: '7bc3287d' }],
    framed([]), framed(null), framed('"x"'), framed({ schemaVersion: 1, enabled: true, records: [], extra: 1 }), framed({ schemaVersion: 1, enabled: true }),
    framed({ schemaVersion: 1, enabled: true, records: {} }), framed({ schemaVersion: 1, enabled: 'true', records: [] }), framed({ schemaVersion: 2, enabled: true, records: [] }),
    framed({ schemaVersion: '1', enabled: true, records: [] }), framed({ enabled: true, records: [] }),
    framed({ schemaVersion: 1, enabled: true, records: Array.from({ length: 9 }, (_, i) => ({ ...item(''), key: recoveryToken(i + 1) })) }),
    one(), one({}, 'olá 😀\r\n'), one({ extra: 1 }), one({ hash: undefined }), one({ key: recoveryToken(1).toUpperCase() }), one({ version: '1' }), one({ name: '.git' }),
    one({ name: 'con' }), one({ name: '' }), one({ bom: 1 }), one({ length: -1 }), one({ length: 1.5 }), one({ length: '3' }), one({ length: 4 }), one({ length: 2 }),
    one({ hash: sha256(Buffer.from('abd')) }), one({ hash: sha256(Buffer.from('abc')).toUpperCase() }), one({ hash: 1 }), one({}, 'abc', { enabled: false }),
    framed({ schemaVersion: 1, enabled: true, records: [item('a'), item('b')] }, { text: 'ab' }),
    framed({ schemaVersion: 1, enabled: true, records: [item('a'), { ...item('b'), key: recoveryToken(3) }] }, { text: 'ab' }),
    framed({ schemaVersion: 1, enabled: true, records: [item('abc')] }, { text: 'abcd' }), framed({ schemaVersion: 1, enabled: true, records: [item('abc')] }, { text: 'ab' }),
    framed({ schemaVersion: 1, enabled: true, records: [rawItem([0xff])] }, raw([0xff])), framed({ schemaVersion: 1, enabled: true, records: [rawItem([0xed, 0xa0, 0x80])] }, raw([0xed, 0xa0, 0x80])),
    framed({ schemaVersion: 1, enabled: true, records: [rawItem([0xc0, 0xaf])] }, raw([0xc0, 0xaf])), framed({ schemaVersion: 1, enabled: true, records: [rawItem([0xef, 0xbb, 0xbf, 0x78])] }, raw([0xef, 0xbb, 0xbf, 0x78])),
    framed({ schemaVersion: 1, enabled: true, records: [rawItem([0xef, 0xbf, 0xbf, 0xf4, 0x8f, 0xbf, 0xbf])] }, raw([0xef, 0xbf, 0xbf, 0xf4, 0x8f, 0xbf, 0xbf])),
    framed({ schemaVersion: 1, enabled: true, records: [{ ...item(''), length: DOC_LIMIT - 2, bom: true, hash: sha256(Buffer.alloc(DOC_LIMIT - 2, 0x78)) }] }, { fill: 0x78, count: DOC_LIMIT - 2 }),
    framed({ schemaVersion: 1, enabled: true, records: [{ ...item(''), length: DOC_LIMIT - 3, bom: true, hash: sha256(Buffer.alloc(DOC_LIMIT - 3, 0x78)) }] }, { fill: 0x78, count: DOC_LIMIT - 3 }),
    framed('{"schemaVersion":1,"enabled":true,"records":[{"key":"' + recoveryToken(1) + '","version":"' + recoveryToken(2) + '","name":"a.txt","bom":false,"length":0,"hash":"' + sha256(new Uint8Array()) + '","__proto__":{}}]}'),
    framed('{"schemaVersion":1,"enabled":true,"records":[{"key":"' + recoveryToken(1) + '","version":"' + recoveryToken(2) + '","name":"a\\u002etxt","bom":false,"length":0,"hash":"' + sha256(new Uint8Array()) + '"}]}')
  ]
  return [...valid.map(({ index }) => ({ encoded: index })), ...cases.map(parts => ({ parts }))]
}
const RECOVERY_FILE_LIMIT = DOC.runtime.DOCUMENT_SESSION_LIMITS.bytes + 16 * 1024 + 4

function codecFixtureCases() {
  const { encodeGeneration, decodeGeneration, RecoveryQuota } = RECOVERY.storage
  const specs = encodeCases()
  const encode = specs.map(spec => {
    try { return { spec, ...bytesOut(encodeGeneration(generationOf(spec))) } } catch (error) { return { spec, error: error instanceof RecoveryQuota ? 'quota' : 'invalid' } }
  })
  const decode = decodeCases().map(input => {
    const bytes = 'encoded' in input ? encodeGeneration(generationOf(specs[input.encoded]!)) : partsBytes(input.parts)
    try { return { input, ok: true, ...generationOut(decodeGeneration(bytes)) } } catch { return { input, ok: false } }
  })
  return { encode, decode }
}

function digestCases() {
  const random = docRandom(0x5a256)
  const lengths = [0, 1, 2, 3, 31, 32, 55, 56, 57, 63, 64, 65, 111, 112, 119, 120, 127, 128, 129, 191, 192, 200, 447, 1000]
  return lengths.map(length => {
    const bytes = Uint8Array.from({ length }, () => random(256))
    return [Buffer.from(bytes).toString('hex'), sha256(bytes)]
  })
}

/** document-bridge.ts `fail()`. */
const bridgeFail = (): RecoveryStatusValue => ({ epoch: '', enabled: false, choices: [], error: 'Pedido de recuperação expirado. Confira o estado das cópias.' })
type Recovery = InstanceType<typeof RECOVERY.main.DraftRecovery>
interface FakeDocument { id: string; revision: string; name: string; untitled?: true; bom: boolean; text: string }
class FakeDocuments {
  list: FakeDocument[] = []
  private ids = 0
  private revisions = 0
  get snapshots() { return this.list.map(doc => ({ ...doc })) }
  activate(id: string) { const doc = this.list.find(d => d.id === id); if (!doc) throw new Error('stale'); return { ok: true as const, document: { ...doc } } }
  create(recovered: { name: string; bom: boolean }) {
    if (this.list.length >= 8) throw new Error('limit')
    return this.add({ name: recovered.name, bom: recovered.bom, text: '', untitled: true })
  }
  add(doc: Omit<FakeDocument, 'id' | 'revision'>) {
    const created = { ...doc, id: recoveryDoc(++this.ids), revision: recoveryRevision(++this.revisions) }
    this.list.push(created)
    return { ok: true as const, document: { ...created }, documents: this.snapshots }
  }
  save(id: string, text: string) { const doc = this.list.find(d => d.id === id)!; doc.text = text; doc.revision = recoveryRevision(++this.revisions); delete doc.untitled }
  close(id: string) { this.list = this.list.filter(d => d.id !== id) }
}
/** The storage DraftRecovery drives, with scripted outcomes: `ok`, `fail` or `stale` for a write (after the real encodeGeneration), `expected`, `attempted` or `fail` for a reconciliation. */
class ScriptedStorage {
  interrupted: boolean
  outcomes: string[] = []
  used: string[] = []
  private loaded: Generation | null
  constructor(loaded: Generation | null, interrupted: boolean) { this.loaded = loaded; this.interrupted = interrupted }
  async load() { if (!this.loaded) throw new Error('damaged'); return this.loaded }
  async write(generation: Generation, current: () => boolean) {
    try { RECOVERY.storage.encodeGeneration(generation) } catch (error) { this.used.push(error instanceof RECOVERY.storage.RecoveryQuota ? 'write:quota' : 'write:invalid'); throw error }
    const outcome = this.outcomes.shift() ?? 'ok'
    this.used.push('write:' + outcome)
    if (!current() || outcome === 'stale') throw new RECOVERY.storage.RecoveryStale()
    if (outcome === 'fail') throw new Error('disk')
  }
  async reconcile(expected: Generation, current: () => boolean, attempted?: Generation) {
    const outcome = this.outcomes.shift() ?? 'expected'
    this.used.push('reconcile:' + outcome)
    if (!current()) throw new RECOVERY.storage.RecoveryStale()
    if (outcome === 'fail') throw new Error('disk')
    return outcome === 'attempted' && attempted ? attempted : expected
  }
}
async function withTokens<T>(run: () => Promise<T>): Promise<T> {
  const crypto = nodeCrypto as unknown as Record<string, unknown>, saved = crypto.randomUUID
  let issued = 0
  crypto.randomUUID = () => recoveryToken(++issued)
  syncBuiltinESMExports()
  try { return await run() } finally { crypto.randomUUID = saved; syncBuiltinESMExports() }
}
const statusOut = (status: RecoveryStatusValue | 'stale') => status === 'stale' ? status : {
  epoch: status.epoch, enabled: status.enabled, choices: status.choices.map(c => [c.key, c.name, c.bom]), error: status.error,
  ...(status.staleIds ? { staleIds: status.staleIds.map(tokenNumber) } : {}) }
interface RecoveryDriver {
  docs: FakeDocuments
  epoch(): string
  snapshot(sequence: number, drafts: [number, DocText][], options?: { epoch?: string; storage?: string[] }): Promise<void>
  capture(name: string): void
  retire(ids: number[], captured: string, resolved: [number, string][], storage?: string[]): Promise<void>
  restore(key: string, epoch?: string): Promise<void>
  configure(operation: 'configure' | 'clear', enabled: boolean, confirm: boolean, storage?: string[]): Promise<void>
  revoke(): void
  note(label: string): void
}
async function recoveryScenario(name: string, loaded: GenerationSpec | null, interrupted: boolean, script: (s: RecoveryDriver) => Promise<void>) {
  return await withTokens(async () => {
    const docs = new FakeDocuments(), storage = new ScriptedStorage(loaded && generationOf(loaded), interrupted)
    const recovery: Recovery = new RECOVERY.main.DraftRecovery('', docs as unknown as ConstructorParameters<typeof RECOVERY.main.DraftRecovery>[1], storage as unknown as ConstructorParameters<typeof RECOVERY.main.DraftRecovery>[2])
    const steps: unknown[] = [], captures = new Map<string, Map<string, number>>()
    const live = () => docs.list.map(d => [tokenNumber(d.id), tokenNumber(d.revision), d.name, !!d.untitled, d.bom, d.text])
    const draft = ([id, text]: [number, DocText]): Draft => ({ id: recoveryDoc(id), revision: docs.list.find(d => d.id === recoveryDoc(id))?.revision ?? recoveryRevision(999), text: docText(text) })
    const record = async (op: Record<string, unknown>, reply: unknown) => {
      const status = await recovery.read()
      steps.push({ ...op, docs: live(), storage: storage.used.splice(0), reply, status: statusOut(status), data: generationOut((recovery as unknown as { data: Generation }).data) })
    }
    const driver: RecoveryDriver = {
      docs,
      epoch: () => recovery.status().epoch,
      async snapshot(sequence, drafts, options = {}) {
        storage.outcomes.push(...options.storage ?? [])
        const epoch = options.epoch ?? recovery.status().epoch, values = drafts.map(draft)
        // document-bridge.ts `recovery:snapshot`, quoted.
        const reply = await (async () => {
          if (!RECOVERY.shared.validRecoveryRequest('snapshot', [epoch, sequence, values])) return bridgeFail()
          const status = await recovery.read()
          if (status.epoch !== epoch) return bridgeFail()
          try { return await recovery.snapshot(epoch, sequence, values, () => true) } catch (error) {
            if (error instanceof RECOVERY.storage.RecoveryStale) {
              const current = docs.snapshots
              return { ...recovery.status(), staleIds: values.filter(d => !current.some(doc => doc.id === d.id && doc.revision === d.revision)).map(d => d.id) }
            }
            return bridgeFail()
          }
        })()
        await record({ op: 'snapshot', epoch: options.epoch ?? 'current', sequence, drafts: values.map((d, i) => [tokenNumber(d.id), tokenNumber(d.revision), drafts[i]![1]]) }, statusOut(reply))
      },
      capture(label) { captures.set(label, recovery.capture()); steps.push({ op: 'capture', name: label }) },
      async retire(ids, captured, resolved, outcomes = []) {
        storage.outcomes.push(...outcomes)
        const values = resolved.map(draft)
        await recovery.retire(ids.map(recoveryDoc), captures.get(captured)!, () => true, values)
        await record({ op: 'retire', ids, captured, resolved: values.map(d => [tokenNumber(d.id), tokenNumber(d.revision), d.text]) }, null)
      },
      async restore(key, epoch) {
        const at = epoch ?? recovery.status().epoch, before = new Set(docs.list.map(d => d.id))
        // document-bridge.ts `recovery:restore`, quoted.
        const reply = await (async () => {
          const status = await recovery.read()
          if (!RECOVERY.shared.validRecoveryRequest('restore', [at, key]) || status.epoch !== at) return 'stale' as const
          try {
            const { result, text } = await recovery.restore(at, key, () => true)
            const document = result.ok ? result.document : null
            if (!document) return 'stale' as const
            return { target: before.has(document.id) ? { activate: tokenNumber(document.id) } : { create: [document.name, document.bom] }, id: tokenNumber(document.id), text }
          } catch { return 'stale' as const }
        })()
        await record({ op: 'restore', key, epoch: epoch === undefined ? 'current' : epoch }, reply)
      },
      async configure(operation, enabledArg, confirm, outcomes = []) {
        storage.outcomes.push(...outcomes)
        const epoch = recovery.status().epoch
        // document-bridge.ts `recovery:configure` / `recovery:clear`, quoted (the dialog answers `confirm`).
        const reply = await (async () => {
          const status = await recovery.read()
          if (status.epoch !== epoch) return bridgeFail()
          try {
            const enabled = operation === 'clear' ? status.enabled : enabledArg
            if (operation === 'configure' && enabled === status.enabled) return await recovery.reconcile(epoch, () => true)
            if ((operation === 'clear' || !enabled) && !confirm) return status
            return await recovery.configure(epoch, enabled, () => true)
          } catch { return bridgeFail() }
        })()
        await record({ op: operation, enabled: enabledArg, confirm }, statusOut(reply))
      },
      revoke() { recovery.revoke(); steps.push({ op: 'revoke', epoch: recovery.status().epoch }) },
      note(label) { steps.push({ op: 'note', label }) }
    }
    await recovery.read()
    steps.push({ op: 'start', status: statusOut(recovery.status()) })
    await script(driver)
    return { name, loaded, interrupted, steps }
  })
}

async function coordinatorScenarios() {
  const out: unknown[] = []
  out.push(await recoveryScenario('snapshots', { enabled: true, records: [] }, false, async s => {
    s.docs.add({ name: 'a.txt', bom: false, text: 'disk' }); s.docs.add({ name: 'Sem título 1', bom: false, text: '', untitled: true })
    await s.snapshot(1, [[1, 'edited'], [2, 'novo']])
    await s.snapshot(1, [[1, 'again']])
    await s.snapshot(2, [[1, 'edited'], [2, 'novo']])
    await s.snapshot(3, [[1, 'disk']])
    await s.snapshot(4, [[1, 'x']], { epoch: recoveryToken(900) })
    await s.snapshot(5, [[7, 'ghost']])
    await s.snapshot(6, [[1, 'x2']])
    s.capture('c1'); s.docs.save(recoveryDoc(1), 'x2')
    await s.retire([1], 'c1', [])
    await s.snapshot(7, [[1, 'y']])
    await s.snapshot(8, [[2, 'falha']], { storage: ['fail'] })
    await s.snapshot(9, [[2, 'depois']])
    s.capture('c2')
    await s.retire([2], 'c2', [])
    await s.configure('clear', true, false)
    await s.configure('configure', true, true, ['expected'])
    await s.snapshot(10, [[2, 'stale write']], { storage: ['stale'] })
    await s.configure('configure', false, true)
    await s.snapshot(1, [[2, 'disabled']])
    await s.configure('configure', true, false)
    await s.snapshot(1, [[2, 'again'], [1, 'x3']])
    await s.snapshot(2, [[2, 'again'], [1, 'x2']])
  }))
  out.push(await recoveryScenario('restore', { enabled: true, records: [copy(501, 'notes.md', 'texto', true), copy(502, 'Rascunho', 'b')] }, false, async s => {
    await s.restore(recoveryToken(501))
    await s.snapshot(1, [[1, 'texto']])
    await s.restore(recoveryToken(501))
    await s.restore(recoveryToken(502))
    await s.restore(recoveryToken(502))
    await s.snapshot(2, [[2, 'outro']])
    await s.restore(recoveryToken(502))
    s.capture('c1'); s.docs.close(recoveryDoc(2))
    await s.retire([2], 'c1', [])
    await s.restore(recoveryToken(502))
    await s.restore(recoveryToken(55))
    const old = s.epoch()
    s.revoke()
    await s.restore(recoveryToken(502), old)
    await s.restore(recoveryToken(502))
  }))
  out.push(await recoveryScenario('quota', { enabled: true, records: [] }, false, async s => {
    s.docs.add({ name: 'Sem título 1', bom: true, text: '', untitled: true })
    await s.snapshot(1, [[1, { repeat: 'x', count: DOC_LIMIT - 2 }]])
    await s.configure('configure', true, false)
    await s.snapshot(2, [[1, 'ok']])
    s.docs.add({ name: 'b.txt', bom: false, text: 'b' })
    await s.snapshot(3, [[1, 'ok'], [2, 'b!']], { storage: ['fail'] })
    s.capture('c1')
    await s.retire([1, 2], 'c1', [[2, 'b!']])
    await s.configure('configure', true, false, ['attempted'])
  }))
  out.push(await recoveryScenario('interrupted', { enabled: true, records: [copy(501, 'a.txt', 'kept')] }, true, async s => {
    s.docs.add({ name: 'Sem título 1', bom: false, text: '', untitled: true })
    await s.snapshot(1, [[1, 'held']])
    await s.configure('configure', true, false, ['fail'])
    await s.configure('configure', true, false, ['expected'])
    await s.snapshot(2, [[1, 'held']])
  }))
  out.push(await recoveryScenario('unreadable', null, false, async s => {
    await s.configure('configure', false, true, ['fail'])
    await s.configure('configure', false, true)
    await s.configure('configure', true, false)
  }))
  return out
}

/** DraftRecoveryControls.tsx, quoted: the control's label. */
function controlLabel(status: RecoveryStatusValue | null, phase: string) {
  const count = status?.choices.length ?? 0
  const label = phase === 'loading' ? 'Carregando cópias' : phase === 'failed' ? 'Falha na cópia local' :
    !status?.enabled ? 'Recuperação desativada' : phase === 'pending' ? 'Cópia pendente' : count ? `${count} para recuperar` :
      phase === 'confirmed' ? 'Cópia confirmada' : 'Recuperação ativa'
  return label + (status?.enabled ? ' · texto simples' : '')
}
/** DraftRecoveryControls.tsx, quoted: the popover's message, hint, buttons ([label, disabled, title]) and notice. */
function recoveryPopover(status: RecoveryStatusValue | null, phase: string, message: string | null, busy: boolean, blocked: boolean, full: boolean) {
  const count = status?.choices.length ?? 0, disabled = blocked || busy || !status
  return {
    message, hint: count > 0 ? 'Abra a cópia como documento sem destino. Salvar como permite escolher o arquivo.' : null,
    choices: (status?.choices ?? []).map(item => [`Recuperar ${item.name}`, disabled || full, full ? 'Feche uma aba para recuperar.' : disabled ? 'Aguarde a operação em andamento.' : item.name]),
    later: !!count,
    toggle: [status?.enabled ? 'Desativar recuperação' : 'Ativar recuperação', disabled, disabled ? 'Aguarde a leitura ou operação em andamento.' : null],
    clear: ['Limpar cópias locais', disabled, disabled ? 'Aguarde a leitura ou operação em andamento.' : null],
    retry: phase === 'failed' ? ['Conferir cópias', busy || blocked] : null,
    notice: status?.choices.length ? [`Ver rascunhos no Code (${status.choices.length})`, blocked, blocked ? 'Conclua a edição do layout.' : 'Consultar cópias no GeppIO Code'] : null
  }
}
function controlCases() {
  const statuses: (RecoveryStatusValue | null)[] = [null, { epoch: 'e', enabled: true, choices: [], error: null }, { epoch: 'e', enabled: false, choices: [], error: null },
    { epoch: 'e', enabled: true, choices: [{ key: 'k1', name: 'notes.md', bom: false }, { key: 'k2', name: 'Rascunho', bom: true }], error: null },
    { epoch: 'e', enabled: false, choices: [{ key: 'k1', name: 'a.txt', bom: false }], error: 'falhou' }]
  const out: unknown[] = []
  for (const status of statuses) for (const phase of ['loading', 'ready', 'pending', 'confirmed', 'failed']) {
    out.push({ status: status && statusOut(status), phase, label: controlLabel(status, phase), popovers: [[false, false, false], [true, false, false], [false, true, false], [false, false, true]]
      .map(([busy, blocked, full]) => ({ busy, blocked, full, ...recoveryPopover(status, phase, phase === 'failed' ? 'msg' : null, busy!, blocked!, full!) })) })
  }
  return out
}

interface EditorTab { id: number; revision: number; untitled: boolean; text: string; disk: string; detached: boolean }
type EditorReply = RecoveryStatusValue | 'reject' | 'hold' | { result: { ok: boolean; document?: { id: number; revision: number } }; text?: string }
interface EditorDriver {
  connect(): Promise<void>
  disconnect(): Promise<void>
  open(id: number, untitled: boolean, text: string, disk?: string): Promise<void>
  edit(id: number, text: string): Promise<void>
  save(id: number): Promise<void>
  close(id: number): Promise<void>
  busy(value: boolean): Promise<void>
  tick(to: number): Promise<void>
  server(status: Partial<RecoveryStatusValue>): void
  next(kind: string, reply: EditorReply): void
  configure(action: 'toggle' | 'clear'): Promise<void>
  retry(): Promise<void>
  restore(key: string): Promise<void>
  release(): Promise<void>
}
async function editorScenario(name: string, script: (s: EditorDriver) => Promise<void>) {
  const settle = async () => { for (let i = 0; i < 4; i++) await new Promise(resolve => setImmediate(resolve)) }
  let clock = 0, timerIds = 0
  const timers = new Map<number, { at: number; run: () => void }>()
  const saved = { setTimeout: globalThis.setTimeout, clearTimeout: globalThis.clearTimeout, now: Date.now }
  globalThis.setTimeout = ((run: () => void, delay = 0) => { const id = ++timerIds; timers.set(id, { at: clock + Math.max(0, delay), run }); return id }) as unknown as typeof setTimeout
  globalThis.clearTimeout = ((id: number) => { timers.delete(id) }) as unknown as typeof clearTimeout
  Date.now = () => clock
  try {
    const tabs: EditorTab[] = [], listeners = new Set<() => void>(), calls: unknown[] = [], feedback: string[] = []
    let diskVersion = 0, editorBusy = false, revisions = 100
    let server: RecoveryStatusValue = { epoch: recoveryToken(1), enabled: true, choices: [], error: null }
    const queued = new Map<string, EditorReply[]>(), held: (() => void)[] = []
    const notify = () => { for (const listen of [...listeners]) listen() }
    const editor = {
      snapshot: () => ({ tabs: tabs.map(t => ({ document: { id: recoveryDoc(t.id), revision: recoveryRevision(t.revision), name: 'x', text: t.disk, bom: false, ...(t.untitled ? { untitled: true } : {}) }, text: t.text, detached: t.detached })), diskVersion, busy: editorBusy }),
      subscribe: (listen: () => void) => { listeners.add(listen); return () => { listeners.delete(listen) } },
      documentState: (id: string) => { const t = tabs.find(tab => recoveryDoc(tab.id) === id); return t && { document: { revision: recoveryRevision(t.revision) }, text: t.text, detached: t.detached } },
      locked: false,
      openAuthorized: async (action: (draft: null) => Promise<{ ok: boolean; document?: { id: string; revision: string } | null; canceled?: boolean }>) => {
        const result = await action(null)
        if (result.ok && result.document) { tabs.push({ id: tokenNumber(result.document.id), revision: tokenNumber(result.document.revision), untitled: true, text: '', disk: '', detached: false }); notify() }
        return result.ok && !result.canceled
      },
      adoptRecoveredText: (id: string, revision: string, text: string) => {
        const t = tabs.find(tab => recoveryDoc(tab.id) === id)
        if (!t || !t.untitled || recoveryRevision(t.revision) !== revision || t.text && t.text !== text) return false
        t.text = text; notify(); return true
      },
      feedback: (notice: string) => { feedback.push(notice) }
    }
    const answer = async (kind: string, call: Record<string, unknown>): Promise<unknown> => {
      const reply: EditorReply = queued.get(kind)?.shift() ?? (kind === 'restore' ? { result: { ok: false } } : server)
      const entry: Record<string, unknown> = { ...call }
      calls.push(entry)
      if (reply === 'hold') {
        entry.held = true
        await new Promise<void>(resolve => held.push(resolve))
        const late = queued.get(kind)?.shift() ?? server
        entry.reply = late === 'reject' ? 'reject' : statusOut(late as RecoveryStatusValue)
        if (late === 'reject') throw new Error('rejected')
        return late
      }
      if (reply === 'reject') { entry.reply = 'reject'; throw new Error('rejected') }
      if (typeof reply === 'object' && 'result' in reply) {
        entry.reply = reply
        const document = reply.result.document
        return { result: { ...reply.result, ...(document ? { document: { id: recoveryDoc(document.id), revision: recoveryRevision(document.revision), name: 'r', text: '', bom: false, untitled: true } } : {}) }, text: reply.text }
      }
      entry.reply = statusOut(reply)
      return reply
    }
    const bridge = {
      read: () => answer('read', { op: 'read' }),
      snapshot: (epoch: string, sequence: number, drafts: Draft[]) => answer('snapshot', { op: 'snapshot', epoch, sequence, drafts: drafts.map(d => [tokenNumber(d.id), tokenNumber(d.revision), d.text]) }),
      configure: (epoch: string, enabled: boolean) => answer('configure', { op: 'configure', epoch, enabled }),
      clear: (epoch: string) => answer('configure', { op: 'clear', epoch }),
      restore: (epoch: string, key: string) => answer('restore', { op: 'restore', epoch, key })
    }
    const recovery = new RECOVERY.editor.EditorRecovery(editor as unknown as ConstructorParameters<typeof RECOVERY.editor.EditorRecovery>[0], bridge as unknown as ConstructorParameters<typeof RECOVERY.editor.EditorRecovery>[1])
    let disconnect: (() => void) | null = null
    const steps: unknown[] = []
    const step = async (event: Record<string, unknown>, run: () => void | Promise<void>) => {
      await run(); await settle()
      const view = recovery.view(), deadline = [...timers.values()].reduce<number | null>((at, timer) => at === null || timer.at < at ? timer.at : at, null)
      const pending = [...(recovery as unknown as { pending: Map<string, Draft> }).pending.values()].map(d => [tokenNumber(d.id), tokenNumber(d.revision), d.text])
      steps.push({ ...event, calls: calls.splice(0), phase: view.phase, message: view.message, busy: view.busy, status: view.status && statusOut(view.status), deadline, pending, feedback: feedback.splice(0) })
    }
    const tab = (id: number) => tabs.find(t => t.id === id)!
    const driver: EditorDriver = {
      connect: () => step({ event: 'connect', at: clock }, () => { disconnect = recovery.connect() }),
      disconnect: () => step({ event: 'disconnect', at: clock }, () => { disconnect?.(); disconnect = null }),
      open: (id, untitled, text, disk = untitled ? '' : text) => step({ event: 'open', at: clock, id, untitled, text, disk }, () => { tabs.push({ id, revision: ++revisions, untitled, text, disk, detached: false }); notify() }),
      edit: (id, text) => step({ event: 'edit', at: clock, id, text }, () => { tab(id).text = text; notify() }),
      save: id => step({ event: 'save', at: clock, id }, () => { const t = tab(id); t.disk = t.text; t.untitled = false; t.revision = ++revisions; diskVersion++; notify() }),
      close: id => step({ event: 'close', at: clock, id }, () => { tabs.splice(tabs.indexOf(tab(id)), 1); diskVersion++; notify() }),
      busy: value => step({ event: 'busy', at: clock, value }, () => { editorBusy = value; notify() }),
      tick: to => step({ event: 'tick', to }, async () => {
        for (;;) {
          const due = [...timers].filter(([, timer]) => timer.at <= to).sort((a, b) => a[1].at - b[1].at || a[0] - b[0])[0]
          if (!due) break
          timers.delete(due[0]); clock = due[1].at; due[1].run(); await settle()
        }
        clock = to
      }),
      server: status => { server = { ...server, ...status } },
      next: (kind, reply) => { queued.set(kind, [...queued.get(kind) ?? [], reply]) },
      configure: action => step({ event: 'configure', at: clock, action }, () => { void recovery.configure(action) }),
      retry: () => step({ event: 'retry', at: clock }, () => { void recovery.retry() }),
      restore: key => step({ event: 'restore', at: clock, key }, () => { void recovery.restore(key) }),
      release: () => step({ event: 'release', at: clock }, () => { held.shift()?.() })
    }
    await script(driver)
    return { name, steps }
  } finally {
    globalThis.setTimeout = saved.setTimeout; globalThis.clearTimeout = saved.clearTimeout; Date.now = saved.now
  }
}

async function editorScenarios() {
  const E = recoveryToken(1), E2 = recoveryToken(2), E3 = recoveryToken(3)
  const disk = 'Falha ao confirmar a cópia local. Confira as cópias disponíveis. Se o arquivo do perfil estiver danificado, recupere o texto antes de limpar as cópias.'
  const ok = (patch: Partial<RecoveryStatusValue> = {}): RecoveryStatusValue => ({ epoch: E, enabled: true, choices: [], error: null, ...patch })
  const out: unknown[] = []
  out.push(await editorScenario('debounce', async s => {
    await s.connect()
    await s.open(1, false, 'a')
    await s.tick(100); await s.edit(1, 'ab')
    await s.tick(300); await s.edit(1, 'abc')
    await s.tick(700); await s.edit(1, 'abcd')
    await s.tick(1150); await s.edit(1, 'abcde')
    await s.tick(1600); await s.edit(1, 'abcdef')
    await s.tick(1900); await s.edit(1, 'abcdefg')
    await s.tick(2100)
    await s.tick(2200); await s.edit(1, 'abcdefgh')
    await s.tick(3000)
    await s.edit(1, 'a')
    await s.tick(3600)
    await s.edit(1, 'saved'); await s.save(1)
    await s.tick(5000)
    await s.open(2, true, '')
    await s.open(3, false, 'c')
    await s.edit(3, 'c!')
    await s.close(2)
    await s.tick(6000)
  }))
  out.push(await editorScenario('writing', async s => {
    await s.connect()
    await s.open(1, true, 'x')
    s.next('snapshot', 'hold')
    await s.tick(600)
    await s.edit(1, 'xy')
    await s.tick(1200)
    await s.edit(1, 'xyz')
    s.next('snapshot', ok())
    await s.release()
    await s.tick(1300)
    await s.tick(2000)
  }))
  out.push(await editorScenario('failures', async s => {
    await s.connect()
    await s.open(1, true, 'x')
    s.next('snapshot', 'reject')
    await s.tick(600)
    await s.edit(1, 'xy')
    await s.tick(1500)
    await s.retry()
    s.server({ error: disk })
    s.next('snapshot', ok({ error: disk }))
    await s.tick(2500)
    await s.edit(1, 'xyz')
    s.server({ error: null })
    s.next('configure', ok())
    await s.retry()
    await s.tick(3500)
    await s.busy(true)
    await s.edit(1, 'busy')
    await s.tick(4500)
    await s.busy(false)
    await s.tick(5500)
  }))
  out.push(await editorScenario('stale', async s => {
    await s.connect()
    await s.open(1, false, 'a'); await s.open(2, true, '')
    await s.edit(1, 'a1'); await s.edit(2, 'b1')
    s.next('snapshot', ok({ staleIds: [recoveryDoc(1)] }))
    await s.tick(600)
    await s.tick(1200)
    s.next('snapshot', ok({ staleIds: [] }))
    await s.edit(2, 'b2')
    await s.tick(2000)
    await s.retry()
    await s.tick(3000)
    await s.edit(2, 'b3')
    s.next('snapshot', 'hold')
    await s.tick(3600)
    await s.save(2)
    s.next('snapshot', bridgeFail())
    await s.release()
    await s.edit(1, 'a2')
    s.next('snapshot', ok({ epoch: '', enabled: false, error: 'x' }))
    await s.tick(4500)
  }))
  out.push(await editorScenario('configure', async s => {
    s.server({ choices: [{ key: recoveryToken(50), name: 'notes.md', bom: false }] })
    await s.connect()
    await s.open(1, true, 'x')
    s.server({ epoch: E2, enabled: false, choices: [] })
    await s.configure('toggle')
    await s.edit(1, 'xy')
    await s.tick(1000)
    s.server({ epoch: E3, enabled: true })
    await s.configure('toggle')
    await s.tick(1600)
    s.next('configure', 'reject')
    await s.configure('clear')
    await s.edit(1, 'xyz')
    s.next('configure', { epoch: E3, enabled: true, choices: [], error: 'Cópias pausadas.' })
    await s.retry()
    await s.busy(true)
    await s.configure('toggle')
    await s.busy(false)
  }))
  out.push(await editorScenario('restore', async s => {
    s.server({ choices: [{ key: recoveryToken(50), name: 'notes.md', bom: true }, { key: recoveryToken(51), name: 'b.txt', bom: false }] })
    await s.connect()
    s.next('restore', { result: { ok: true, document: { id: 5, revision: 500 } }, text: 'texto' })
    s.next('snapshot', ok({ choices: [{ key: recoveryToken(51), name: 'b.txt', bom: false }] }))
    await s.restore(recoveryToken(50))
    s.next('restore', { result: { ok: false } })
    await s.restore(recoveryToken(51))
    await s.tick(2000)
    s.next('restore', { result: { ok: true, document: { id: 6, revision: 600 } }, text: 'b' })
    s.next('snapshot', ok({ staleIds: [] }))
    await s.restore(recoveryToken(51))
    await s.tick(4000)
  }))
  out.push(await editorScenario('lifecycle', async s => {
    await s.connect()
    await s.open(1, true, 'x')
    s.next('snapshot', 'hold')
    await s.tick(600)
    await s.disconnect()
    await s.release()
    await s.edit(1, 'xy')
    await s.tick(2000)
    s.next('read', 'reject')
    await s.connect()
    await s.tick(3000)
  }))
  return out
}

async function recoveryFixtures() {
  const { encode, decode } = codecFixtureCases()
  const tokens = [recoveryToken(1), '0f1e2d3c-4b5a-4978-8796-a5b4c3d2e1f0', '0F1E2D3C-4B5A-4978-8796-A5B4C3D2E1F0', '0f1e2d3c-4b5a-3978-8796-a5b4c3d2e1f0', '0f1e2d3c-4b5a-4978-c796-a5b4c3d2e1f0',
    '0f1e2d3c-4b5a-4978-b796-a5b4c3d2e1f0', '0f1e2d3c4b5a49788796a5b4c3d2e1f0', '0f1e2d3c-4b5a-4978-8796-a5b4c3d2e1f', '0f1e2d3c-4b5a-4978-8796-a5b4c3d2e1f00', ' 0f1e2d3c-4b5a-4978-8796-a5b4c3d2e1f0', '']
  return document({
    limits: { header: 16 * 1024, file: RECOVERY_FILE_LIMIT, name: RECOVERY.storage.recoveryFile },
    tokens: tokens.map(token => [token, DOC.runtime.documentToken(token)]),
    digests: digestCases(),
    encode,
    decode,
    coordinator: await coordinatorScenarios(),
    controls: controlCases(),
    editor: await editorScenarios()
  })
}
const RECOVERY_FIXTURE = await recoveryFixtures()

export function buildFixtures(): Record<string, string> {
  return { 'layout.json': layoutFixtures(), 'projection.json': projectionFixtures(), 'registry.json': registryFixtures(), 'codec.json': codecFixtures(),
    'commands.json': commandFixtures(), 'history.json': historyFixtures(), 'session.json': sessionFixtures(), 'compositions.json': compositionFixtures(),
    'presentations.json': presentationFixtures(), 'explorer.json': EXPLORER_FIXTURE, 'workspace.json': WORKSPACE_FIXTURE,
    'documents.json': DOCUMENTS_FIXTURE, 'groups.json': GROUPS_FIXTURE, 'recovery.json': RECOVERY_FIXTURE }
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  mkdirSync(FIXTURE_DIR, { recursive: true })
  for (const [name, text] of Object.entries(buildFixtures())) {
    writeFileSync(join(FIXTURE_DIR, name), text)
    console.log(`${name}: ${text.length} bytes`)
  }
}
