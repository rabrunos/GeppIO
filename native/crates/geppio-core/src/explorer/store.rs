//! `DirectoryStore`: the per-window, memory-only navigation grant of `main/explorer.ts`.
//!
//! Native paths and identity chains stay here; callers only see [`ExplorerNode`] metadata.
//! Every operating-system call goes through [`ExplorerFs`] in the reference's order, so the
//! host implements four calls and nothing else. Each operation runs to completion with
//! exclusive access (`&mut self`), so the reference's `current()` and same-object guards
//! across asynchronous waits always hold here; the identity-chain comparisons remain.

use std::collections::{BTreeMap, HashMap};

use super::limits::{self, DEPTH, ExplorerError, NODES};
use super::listing::{Admit, Stat, StatKind, admit, classify};
use super::names::{RawName, safe_name};
use super::{ExplorerNode, NodeId, NodeKind, paths, sort};

/// The operating-system calls of the reference (`lstat` with `bigint`, `realpath`,
/// `opendir`). Any failure the host cannot classify is [`ExplorerError::Unavailable`], as
/// the reference maps every non-Explorer error.
pub trait ExplorerFs {
    /// An open directory enumeration; dropping it closes the directory.
    type Dir;
    /// `lstat`: never follows a link.
    fn lstat(&mut self, path: &str) -> Result<Stat, ExplorerError>;
    /// `realpath`: the canonical spelling of an existing path. A canonical path the host
    /// cannot express as `str` should be refused with [`ExplorerError::Unsupported`].
    fn realpath(&mut self, path: &str) -> Result<String, ExplorerError>;
    /// `opendir`.
    fn open_dir(&mut self, path: &str) -> Result<Self::Dir, ExplorerError>;
    /// The next enumerated name (without `.` and `..`), `None` at the end.
    fn next_entry(&mut self, dir: &mut Self::Dir) -> Option<Result<RawName, ExplorerError>>;
}

/// What the inspected target must be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expect {
    Directory,
    /// A regular file with exactly one link.
    File,
}

/// The evidence of one inspection: the path and its identity chain, the target first and
/// the volume root last, joined by `/`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Evidence {
    pub path: String,
    pub chain: String,
}

/// `inspectExplorerPath`: the [`paths::lexical`] rules, then every lexical ancestor up to
/// the volume root is a [`safe_name`] component and an `lstat`-ed directory that is not a
/// link (the target being a single-link file for [`Expect::File`]), then the canonical path
/// may differ only in case.
pub fn inspect(
    path: &str,
    expect: Expect,
    fs: &mut impl ExplorerFs,
) -> Result<Evidence, ExplorerError> {
    if !paths::lexical(path) {
        return Err(ExplorerError::Unsupported);
    }
    let mut chain = Vec::new();
    for (current, name) in paths::ancestors(path) {
        if name.is_some_and(|name| !safe_name(name)) {
            return Err(ExplorerError::Unsupported);
        }
        let stat = fs.lstat(current)?;
        let wrong = if current == path && expect == Expect::File {
            stat.kind != StatKind::File || stat.links != 1
        } else {
            stat.kind != StatKind::Directory
        };
        if stat.kind == StatKind::Link || wrong {
            return Err(ExplorerError::Unsupported);
        }
        chain.push(stat.identity);
    }
    let canonical = fs.realpath(path)?;
    if !paths::same_canonical(&canonical, path) {
        return Err(ExplorerError::Unsupported);
    }
    Ok(Evidence {
        path: path.to_owned(),
        chain: chain.join("/"),
    })
}

/// One retained node: its native path, frozen identity chain and depth below the root.
#[derive(Clone, Debug)]
struct Node {
    path: String,
    chain: String,
    kind: NodeKind,
    display: ExplorerNode,
    depth: usize,
}

/// The navigation grant: at most one selected root and the nodes listed below it.
#[derive(Clone, Debug, Default)]
pub struct DirectoryStore {
    root: Option<NodeId>,
    nodes: BTreeMap<NodeId, Node>,
    generation: u64,
    issued: u64,
}

impl DirectoryStore {
    /// An empty grant.
    pub fn new() -> Self {
        Self::default()
    }

    /// The selected root's metadata (`snapshot`).
    pub fn snapshot(&self) -> Option<&ExplorerNode> {
        self.root
            .and_then(|root| self.nodes.get(&root))
            .map(|node| &node.display)
    }

    /// The selected root's path and identity chain (`descriptor`): a restoration witness,
    /// never an authorization by itself.
    pub fn descriptor(&self) -> Option<(&str, &str)> {
        self.root
            .and_then(|root| self.nodes.get(&root))
            .map(|node| (node.path.as_str(), node.chain.as_str()))
    }

    /// Advances on every revocation (`guard()`): work started under an older generation is
    /// stale.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Retained metadata nodes, root and blocked entries included (the [`NODES`] budget).
    pub fn retained(&self) -> usize {
        self.nodes.len()
    }

    /// Drops the grant and every node (`revoke`).
    pub fn revoke(&mut self) {
        self.generation += 1;
        self.root = None;
        self.nodes.clear();
    }

    /// `randomUUID()`: one fresh id, in the reference's call order.
    fn issue(&mut self) -> NodeId {
        self.issued += 1;
        NodeId(self.issued)
    }

    /// Selects `path` as the root (`select`), replacing the previous grant only once the new
    /// one is inspected. The root is named after its last component, or `Pasta` for a volume.
    pub fn select(
        &mut self,
        path: &str,
        fs: &mut impl ExplorerFs,
    ) -> Result<ExplorerNode, ExplorerError> {
        let evidence = inspect(path, Expect::Directory, fs)?;
        self.revoke();
        let id = self.issue();
        let name = match paths::basename(path) {
            "" => "Pasta",
            name => name,
        };
        let display = ExplorerNode {
            id,
            name: name.to_owned(),
            kind: NodeKind::Directory,
        };
        self.nodes.insert(
            id,
            Node {
                path: evidence.path,
                chain: evidence.chain,
                kind: NodeKind::Directory,
                display: display.clone(),
                depth: 0,
            },
        );
        self.root = Some(id);
        Ok(display)
    }

    /// `target`: a held node of the current root, not blocked, inside the root, whose
    /// native identity chain is unchanged.
    fn target(
        &self,
        root: NodeId,
        id: NodeId,
        fs: &mut impl ExplorerFs,
    ) -> Result<&Node, ExplorerError> {
        let selected = self
            .root
            .filter(|&held| held == root)
            .and_then(|held| self.nodes.get(&held));
        let (Some(selected), Some(node)) = (selected, self.nodes.get(&id)) else {
            return Err(ExplorerError::Stale);
        };
        if node.kind == NodeKind::Blocked {
            return Err(ExplorerError::Unsupported);
        }
        if !paths::inside(&selected.path, &node.path) {
            return Err(ExplorerError::Unsupported);
        }
        let expect = if node.kind == NodeKind::File {
            Expect::File
        } else {
            Expect::Directory
        };
        let actual = inspect(&node.path, expect, fs)?;
        if actual.chain != node.chain {
            return Err(ExplorerError::Stale);
        }
        Ok(node)
    }

    /// The native path of a held, revalidated file node (`file`), for the document owner.
    pub fn file(
        &self,
        root: NodeId,
        id: NodeId,
        fs: &mut impl ExplorerFs,
    ) -> Result<String, ExplorerError> {
        let node = self.target(root, id, fs)?;
        if node.kind != NodeKind::File {
            return Err(ExplorerError::Unsupported);
        }
        Ok(node.path.clone())
    }

    /// The revalidated native path of the selected root (`folder`), for host-side owners.
    pub fn folder(&self, root: NodeId, fs: &mut impl ExplorerFs) -> Result<String, ExplorerError> {
        Ok(self.target(root, root, fs)?.path.clone())
    }

    /// Releases the current root (`release`); any other id is stale.
    pub fn release(&mut self, root: NodeId) -> Result<(), ExplorerError> {
        if self.root != Some(root) {
            return Err(ExplorerError::Stale);
        }
        self.revoke();
        Ok(())
    }

    /// Lists the immediate children of a held folder (`list`).
    ///
    /// The folder must be inside the root and unchanged, and above [`DEPTH`]. Entries are
    /// admitted with [`admit`] before their `lstat`, so `.git` is never inspected, the first
    /// excess or refused name refuses everything, and enumeration stops there. Unchanged
    /// identities (same path, chain and kind) keep their ids. After a final revalidation
    /// of the folder, the sorted children must fit the byte budget; then the previous
    /// descendants that are neither listed again nor below an unchanged listed folder are
    /// pruned, and the grant must stay within [`NODES`]. A refused listing changes nothing.
    pub fn list(
        &mut self,
        root: NodeId,
        id: NodeId,
        fs: &mut impl ExplorerFs,
    ) -> Result<Vec<ExplorerNode>, ExplorerError> {
        let parent = self.target(root, id, fs)?;
        if parent.kind != NodeKind::Directory {
            return Err(ExplorerError::Unsupported);
        }
        if parent.depth >= DEPTH {
            return Err(ExplorerError::Limit);
        }
        let (path, chain, depth) = (parent.path.clone(), parent.chain.clone(), parent.depth);
        let prefix = paths::descendant_prefix(&path);
        // The reference searches every node; only descendants can share a child's path.
        let mut held: HashMap<&str, Vec<&Node>> = HashMap::new();
        for node in self
            .nodes
            .values()
            .filter(|node| node.path.starts_with(&prefix))
        {
            held.entry(node.path.as_str()).or_default().push(node);
        }
        let mut candidates: Vec<Node> = Vec::new();
        let mut dir = fs.open_dir(&path)?;
        while let Some(entry) = fs.next_entry(&mut dir) {
            let raw = entry?;
            let Admit::Inspect(name) = admit(candidates.len(), &raw)? else {
                continue;
            };
            let child = paths::join(&path, name);
            let stat = fs.lstat(&child)?;
            let kind = classify(stat.kind, stat.links);
            self.issued += 1;
            let fresh = NodeId(self.issued);
            // A child is inspected only on access; its identity and parent chain freeze now.
            let child_chain = format!("{}/{chain}", stat.identity);
            let child_id = held
                .get(child.as_str())
                .and_then(|nodes| {
                    nodes
                        .iter()
                        .find(|node| node.chain == child_chain && node.kind == kind)
                })
                .map_or(fresh, |node| node.display.id);
            candidates.push(Node {
                path: child,
                chain: child_chain,
                kind,
                display: ExplorerNode {
                    id: child_id,
                    name: name.to_owned(),
                    kind,
                },
                depth: depth + 1,
            });
        }
        drop(dir);
        self.target(root, id, fs)?;
        let mut children: Vec<ExplorerNode> =
            candidates.iter().map(|c| c.display.clone()).collect();
        sort::sort_nodes(&mut children);
        limits::within_bytes(children.iter().map(|c| (c.name.as_str(), c.kind)))?;
        let mut listed: HashMap<&str, Vec<&Node>> = HashMap::new();
        for candidate in &candidates {
            listed
                .entry(candidate.display.name.as_str())
                .or_default()
                .push(candidate);
        }
        let replaced: Vec<NodeId> = self
            .nodes
            .iter()
            .filter(|&(&key, node)| {
                key != id && node.path.starts_with(&prefix) && !kept(node, &prefix, &listed)
            })
            .map(|(&key, _)| key)
            .collect();
        let added = candidates
            .iter()
            .filter(|c| !self.nodes.contains_key(&c.display.id))
            .count();
        if self.nodes.len() - replaced.len() + added > NODES {
            return Err(ExplorerError::Limit);
        }
        for key in &replaced {
            self.nodes.remove(key);
        }
        for candidate in candidates {
            self.nodes.entry(candidate.display.id).or_insert(candidate);
        }
        Ok(children)
    }
}

/// Whether a previous descendant survives a new listing of its folder: it was listed again
/// with the same path and chain, or it lies below a listed folder whose chain it extends.
fn kept(node: &Node, prefix: &str, listed: &HashMap<&str, Vec<&Node>>) -> bool {
    let rest = &node.path[prefix.len()..];
    let (first, deeper) = match rest.find(paths::SEPARATOR) {
        Some(at) => (&rest[..at], true),
        None => (rest, false),
    };
    listed.get(first).is_some_and(|candidates| {
        candidates.iter().any(|candidate| {
            if deeper {
                candidate.kind == NodeKind::Directory
                    && node.chain.ends_with(&format!("/{}", candidate.chain))
            } else {
                node.chain == candidate.chain
            }
        })
    })
}
