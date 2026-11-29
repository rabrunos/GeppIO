//! The read-only Explorer model: every pure rule of the Electron reference's folder
//! navigation, so the native host only adds the operating-system calls and the drawing.
//!
//! Reference sources (behaviour unchanged since 91a221a):
//! - `src/geppio/src/shared/explorer.ts`: limits, name rules, node shape ([`limits`],
//!   [`names`]).
//! - `src/geppio/src/main/explorer.ts`: the per-window navigation grant `DirectoryStore`,
//!   its path inspection, listing and ordering ([`paths`], [`sort`], [`listing`], [`store`]).
//! - `src/geppio/src/renderer/src/files-editor/explorer-session.ts`: the shared navigation
//!   state `ExplorerSession` ([`session`]).
//! - `src/geppio/src/renderer/src/files-editor/Explorer.tsx`: visible rows and the roving
//!   tree keyboard ([`tree`]), the name form and rename rules ([`write`]).
//! - `src/geppio/src/main/explorer-write.ts`: the write target and its revalidation
//!   ([`DirectoryStore::mutation_target`]) and the receipts ([`write`]).
//!
//! No filesystem access happens here. [`store::ExplorerFs`] is the seam where the host
//! supplies `lstat`, `realpath` and directory enumeration; [`session::ExplorerBridge`] is the
//! reference's `ExplorerBridge` between the session and the grant. The differential tests in
//! `tests/differential.rs` replay `tests/fixtures/explorer.json`, produced by running the
//! TypeScript reference (`tools/native-fixtures.ts`).

pub mod limits;
pub mod listing;
pub mod names;
pub mod paths;
pub mod session;
pub mod sort;
pub mod store;
pub mod tree;
pub mod write;

pub use limits::ExplorerError;
pub use session::{ExplorerBridge, ExplorerSession};
pub use store::{DirectoryStore, ExplorerFs, MutationTarget, WriteRefusal};
pub use write::{Mutation, Outcome, Receipt};

/// An opaque node identity, valid only inside the [`DirectoryStore`] that issued it.
///
/// The reference issues `crypto.randomUUID()` strings; they never appear in output except
/// through the serialized-children byte budget, which counts every id as
/// [`limits::ID_LENGTH`] characters. The store issues one id wherever the reference calls
/// `randomUUID()`, in the same order, so a fixture's n-th UUID is `NodeId(n)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u64);

/// What a listed entry is (`ExplorerNode['kind']`). `Blocked` is a link, hardlinked file or
/// special file: shown disabled, never traversed or opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NodeKind {
    Directory,
    File,
    Blocked,
}

impl NodeKind {
    /// The reference's spelling (`'directory' | 'file' | 'blocked'`).
    pub fn as_str(self) -> &'static str {
        match self {
            NodeKind::Directory => "directory",
            NodeKind::File => "file",
            NodeKind::Blocked => "blocked",
        }
    }
    /// The kind spelled `text`, if any.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "directory" => Some(NodeKind::Directory),
            "file" => Some(NodeKind::File),
            "blocked" => Some(NodeKind::Blocked),
            _ => None,
        }
    }
}

/// The path-free display metadata of one node (`ExplorerNode`): what the tree shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExplorerNode {
    pub id: NodeId,
    pub name: String,
    pub kind: NodeKind,
}
