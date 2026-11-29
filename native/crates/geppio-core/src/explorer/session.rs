//! `ExplorerSession` (`renderer/src/files-editor/explorer-session.ts`): the navigation state
//! shared by the Explorer activity panel and its widget, driven through the grant by an
//! [`ExplorerBridge`].
//!
//! Only the navigation part is ported: root, cached listings, expansion, per-folder errors,
//! the confirmed active file, focus and scroll. The editor following, workspace and
//! mutation flows stay with their owners. The reference ignores every operation while it,
//! the editor or edit mode is busy; that gate belongs to the host, which calls these
//! operations one at a time. The bridge returns typed refusals; the reference's extra
//! messages for a bridge that throws (an IPC failure) have no native counterpart.

use std::collections::{BTreeMap, BTreeSet};

use super::limits::ExplorerError;
use super::{ExplorerNode, NodeId, NodeKind};

/// The navigation calls of the reference's `ExplorerBridge`, normally served by a
/// [`DirectoryStore`](super::DirectoryStore) and the host's folder picker.
pub trait ExplorerBridge {
    /// `select`: the picked and inspected root, or `Ok(None)` when the picker was canceled.
    fn select(&mut self) -> Result<Option<ExplorerNode>, ExplorerError>;
    /// `list`: the sorted children of a held folder.
    fn list(&mut self, root: NodeId, id: NodeId) -> Result<Vec<ExplorerNode>, ExplorerError>;
    /// `release`: drops the grant.
    fn release(&mut self, root: NodeId) -> Result<(), ExplorerError>;
}

/// The shared navigation state (`ExplorerState` plus the session's `focus` and `scroll`).
#[derive(Clone, Debug, Default)]
pub struct ExplorerSession {
    root: Option<ExplorerNode>,
    children: BTreeMap<NodeId, Vec<ExplorerNode>>,
    expanded: BTreeSet<NodeId>,
    errors: BTreeMap<NodeId, ExplorerError>,
    error: Option<String>,
    active: Option<NodeId>,
    disk_version: u64,
    focus: Option<NodeId>,
    scroll: f64,
}

impl ExplorerSession {
    /// No folder open.
    pub fn new() -> Self {
        Self::default()
    }

    /// The open root.
    pub fn root(&self) -> Option<&ExplorerNode> {
        self.root.as_ref()
    }
    /// The cached listing of a folder, if it was listed.
    pub fn children(&self, id: NodeId) -> Option<&[ExplorerNode]> {
        self.children.get(&id).map(Vec::as_slice)
    }
    /// Every cached listing, by folder id.
    pub fn listings(&self) -> impl Iterator<Item = (NodeId, &[ExplorerNode])> {
        self.children
            .iter()
            .map(|(&id, nodes)| (id, nodes.as_slice()))
    }
    /// Whether a folder is expanded.
    pub fn is_expanded(&self, id: NodeId) -> bool {
        self.expanded.contains(&id)
    }
    /// The expanded folder ids, ascending. Like the reference, this may briefly hold an id
    /// that a listing during [`toggle`](Self::toggle) detached; the next prune drops it.
    pub fn expanded(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.expanded.iter().copied()
    }
    /// The refusal of a folder's last listing, shown inline with a retry.
    pub fn error_of(&self, id: NodeId) -> Option<ExplorerError> {
        self.errors.get(&id).copied()
    }
    /// Every per-folder refusal, by folder id.
    pub fn errors(&self) -> impl Iterator<Item = (NodeId, ExplorerError)> + '_ {
        self.errors.iter().map(|(&id, &error)| (id, error))
    }
    /// The panel-level feedback message.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }
    /// The file whose open was confirmed (the selected tree item).
    pub fn active(&self) -> Option<NodeId> {
        self.active
    }
    /// Advances whenever the disk may have changed under cached results (refresh, refused
    /// listings, failed opens); other owners expire their results with it.
    pub fn disk_version(&self) -> u64 {
        self.disk_version
    }
    /// The roving focus as last set; see [`tree::focused`](super::tree::focused).
    pub fn focus(&self) -> Option<NodeId> {
        self.focus
    }
    /// Moves the roving focus.
    pub fn set_focus(&mut self, focus: Option<NodeId>) {
        self.focus = focus;
    }
    /// The tree's scroll offset, restored when a presentation remounts.
    pub fn scroll(&self) -> f64 {
        self.scroll
    }
    /// Remembers the tree's scroll offset.
    pub fn set_scroll(&mut self, scroll: f64) {
        self.scroll = scroll;
    }

    /// Opens a folder (`select`): a refusal keeps the current tree and shows the message, a
    /// canceled picker changes nothing, and a new root starts focused with its listing
    /// loaded and expanded.
    pub fn select(&mut self, bridge: &mut impl ExplorerBridge) {
        self.error = None;
        match bridge.select() {
            Err(error) => self.error = Some(error.message().to_owned()),
            Ok(None) => {}
            Ok(Some(root)) => {
                let id = root.id;
                self.scroll = 0.0;
                self.focus = Some(id);
                self.reset(Some(root));
                self.load(id, bridge);
                self.expanded = BTreeSet::from([id]);
            }
        }
    }

    /// Closes the folder (`release`).
    pub fn release(&mut self, bridge: &mut impl ExplorerBridge) {
        let Some(root) = self.root.as_ref().map(|root| root.id) else {
            return;
        };
        self.error = None;
        match bridge.release(root) {
            Err(error) => self.error = Some(error.message().to_owned()),
            Ok(()) => {
                self.scroll = 0.0;
                self.focus = None;
                self.reset(None);
            }
        }
    }

    fn reset(&mut self, root: Option<ExplorerNode>) {
        self.root = root;
        self.children.clear();
        self.expanded.clear();
        self.errors.clear();
        self.active = None;
    }

    /// Whether expanding a folder lists it: never listed, or its last listing was refused.
    /// Unopened folders are never scanned.
    pub fn needs_listing(&self, id: NodeId) -> bool {
        !self.children.contains_key(&id) || self.errors.contains_key(&id)
    }

    /// Collapses an expanded folder or expands it (`toggle`), listing it first when
    /// [`needs_listing`](Self::needs_listing). A refused listing still expands, showing
    /// its error. Files and blocked entries are ignored.
    pub fn toggle(&mut self, id: NodeId, kind: NodeKind, bridge: &mut impl ExplorerBridge) {
        if kind != NodeKind::Directory {
            return;
        }
        // The reference copies the set before listing and writes the copy back afterwards.
        let mut expanded = self.expanded.clone();
        if expanded.remove(&id) {
            self.expanded = expanded;
            return;
        }
        if self.needs_listing(id) {
            self.load(id, bridge);
        }
        expanded.insert(id);
        self.expanded = expanded;
    }

    /// Lists again only the root and the expanded folders reachable through expanded
    /// folders, depth first in tree order, skipping below a refused listing, then prunes
    /// detached metadata (`refresh`).
    pub fn refresh(&mut self, bridge: &mut impl ExplorerBridge) {
        let Some(root) = self.root.as_ref().map(|root| root.id) else {
            return;
        };
        self.error = None;
        self.disk_version += 1;
        self.visit(root, bridge);
        self.prune();
    }

    fn visit(&mut self, id: NodeId, bridge: &mut impl ExplorerBridge) {
        self.load(id, bridge);
        if self.errors.contains_key(&id) {
            return;
        }
        let listed = self.children.get(&id).cloned().unwrap_or_default();
        for child in listed {
            if child.kind == NodeKind::Directory && self.expanded.contains(&child.id) {
                self.visit(child.id, bridge);
            }
        }
    }

    /// Lists one folder and applies the result (`load`): a refusal is kept for that folder
    /// (its previous listing stays cached); a listing replaces the cache, clears the error
    /// and prunes.
    pub fn load(&mut self, id: NodeId, bridge: &mut impl ExplorerBridge) {
        let Some(root) = self.root.as_ref().map(|root| root.id) else {
            return;
        };
        match bridge.list(root, id) {
            Err(error) => {
                self.errors.insert(id, error);
                self.disk_version += 1;
            }
            Ok(children) => {
                self.errors.remove(&id);
                self.children.insert(id, children);
                self.prune();
            }
        }
    }

    /// Keeps only metadata reachable from the root through cached listings (`prune`).
    pub fn prune(&mut self) {
        let Some(root) = self.root.as_ref().map(|root| root.id) else {
            return;
        };
        let mut reachable = BTreeSet::from([root]);
        let mut pending = vec![root];
        while let Some(id) = pending.pop() {
            for node in self.children.get(&id).into_iter().flatten() {
                if reachable.insert(node.id) {
                    pending.push(node.id);
                }
            }
        }
        self.children.retain(|id, _| reachable.contains(id));
        self.expanded.retain(|id| reachable.contains(id));
        self.errors.retain(|id, _| reachable.contains(id));
        self.active = self.active.filter(|id| reachable.contains(id));
    }

    /// Opens a file through the document owner (`open`): `open(root, id)` confirms it or
    /// returns the editor's message. Confirmation selects the file; failure shows the
    /// message and advances [`disk_version`](Self::disk_version). Non-files are ignored.
    pub fn open(
        &mut self,
        id: NodeId,
        kind: NodeKind,
        open: impl FnOnce(NodeId, NodeId) -> Result<(), Option<String>>,
    ) {
        let Some(root) = self.root.as_ref().map(|root| root.id) else {
            return;
        };
        if kind != NodeKind::File {
            return;
        }
        self.error = None;
        match open(root, id) {
            Ok(()) => self.active = Some(id),
            Err(error) => {
                self.error = error;
                self.disk_version += 1;
            }
        }
    }
}

/// `findExplorerChild`: the display association of a tab's name in a listing. The exact
/// name wins; with `case_insensitive` (Windows), a unique lowercase match is accepted and
/// an ambiguous one is not. This never authorizes a native operation.
pub fn find_child<'a>(
    nodes: &'a [ExplorerNode],
    name: &str,
    case_insensitive: bool,
) -> Option<&'a ExplorerNode> {
    let exact = nodes.iter().find(|node| node.name == name);
    if exact.is_some() || !case_insensitive {
        return exact;
    }
    let folded = name.to_lowercase();
    let mut matches = nodes
        .iter()
        .filter(|node| node.name.to_lowercase() == folded);
    match (matches.next(), matches.next()) {
        (Some(only), None) => Some(only),
        _ => None,
    }
}
