//! The Explorer's operating-system side: the four read-only calls of
//! [`ExplorerFs`] over the standard library and [`crate::platform::file_identity`], the
//! bridge that serves an [`ExplorerSession`] from the [`DirectoryStore`] grant, and the one
//! operation the host runs off the UI thread at a time ([`run`]).
//!
//! Nothing here writes, creates, renames or deletes: `lstat` is `symlink_metadata` plus the
//! identity query (which opens the object itself with no access right), `realpath` is
//! `canonicalize`, and listing is `read_dir`. Paths stay in the store; the session and the UI
//! only see names and ids.
//!
//! Every host call receives the same verbatim spelling (`\\?\` + the drive path the core
//! validated), so the standard library and the identity query always name the same object,
//! and Win32 normalization never rewrites a component: a trailing dot or space stays part of
//! the name and a name like `COM1 .txt` is never mapped to a DOS device.
use std::path::{Path, PathBuf};

use geppio_core::explorer::listing::{Stat, StatKind};
use geppio_core::explorer::names::RawName;
use geppio_core::explorer::{
    DirectoryStore, ExplorerBridge, ExplorerError, ExplorerFs, ExplorerNode, ExplorerSession,
    NodeId, NodeKind,
};

/// The verbatim form of a drive path (`C:\x` → `\\?\C:\x`). The core only hands out
/// lexical drive paths; anything else is refused rather than guessed.
fn verbatim(path: &str) -> Result<String, ExplorerError> {
    let bytes = path.as_bytes();
    let drive = bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && &bytes[1..3] == b":\\";
    if !drive || path.contains('\0') {
        return Err(ExplorerError::Unsupported);
    }
    Ok(format!(r"\\?\{path}"))
}

/// The host file system: every failure it cannot classify is `Unavailable`, as the
/// reference maps non-Explorer errors.
#[derive(Clone, Copy, Debug, Default)]
pub struct HostFs;

impl ExplorerFs for HostFs {
    type Dir = std::fs::ReadDir;

    /// `lstat`: never follows a link. On Windows the standard library reports symbolic links
    /// and junctions (mount points) as links, like Node's `lstat`; other reparse points
    /// (cloud placeholders, for example) are their directory or file kind, as in the
    /// reference. The kind and the identity are read from the same verbatim path.
    fn lstat(&mut self, path: &str) -> Result<Stat, ExplorerError> {
        let path = verbatim(path)?;
        let meta = std::fs::symlink_metadata(&path).map_err(|_| ExplorerError::Unavailable)?;
        let kind = meta.file_type();
        let kind = if kind.is_symlink() {
            StatKind::Link
        } else if kind.is_dir() {
            StatKind::Directory
        } else if kind.is_file() {
            StatKind::File
        } else {
            StatKind::Other
        };
        let id = crate::platform::file_identity(&path).ok_or(ExplorerError::Unavailable)?;
        Ok(Stat {
            kind,
            links: u64::from(id.links),
            identity: format!(
                "{}:{}:{}",
                id.volume_serial, id.file_index, id.creation_time
            ),
        })
    }

    /// `realpath`: the canonical spelling without the verbatim `\\?\` prefix; a canonical
    /// UNC path or one that is not Unicode cannot be compared and is refused.
    fn realpath(&mut self, path: &str) -> Result<String, ExplorerError> {
        let path = verbatim(path)?;
        let canonical = std::fs::canonicalize(&path).map_err(|_| ExplorerError::Unavailable)?;
        plain_path(&canonical).ok_or(ExplorerError::Unsupported)
    }

    fn open_dir(&mut self, path: &str) -> Result<Self::Dir, ExplorerError> {
        let path = verbatim(path)?;
        std::fs::read_dir(&path).map_err(|_| ExplorerError::Unavailable)
    }

    /// The next name as enumerated (UTF-16 on Windows, so an unpaired surrogate is kept as
    /// [`RawName::Invalid`] and refused by the listing rules).
    fn next_entry(&mut self, dir: &mut Self::Dir) -> Option<Result<RawName, ExplorerError>> {
        let entry = dir.next()?;
        Some(
            entry
                .map(|entry| raw_name(&entry.file_name()))
                .map_err(|_| ExplorerError::Unavailable),
        )
    }
}

#[cfg(windows)]
fn raw_name(name: &std::ffi::OsStr) -> RawName {
    use std::os::windows::ffi::OsStrExt;
    RawName::from_utf16(&name.encode_wide().collect::<Vec<u16>>())
}

#[cfg(not(windows))]
fn raw_name(name: &std::ffi::OsStr) -> RawName {
    name.to_str()
        .map_or(RawName::Invalid, |name| RawName::Text(name.to_owned()))
}

/// A canonical path as the drive spelling the Explorer compares: `\\?\C:\x` → `C:\x`.
/// `\\?\UNC\…`, any other device form and non-Unicode paths give `None`.
fn plain_path(path: &Path) -> Option<String> {
    let text = path.to_str()?;
    let text = text.strip_prefix(r"\\?\").unwrap_or(text);
    let bytes = text.as_bytes();
    let drive = bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && &bytes[1..3] == b":\\";
    drive.then(|| text.to_owned())
}

/// Whether choosing `project` would expose a protected folder (an app profile): `project`
/// is that folder or one of its ancestors. Windows paths compare without regard to case and
/// lexically, like the reference's `path.relative(project, profile)`; the canonical
/// spellings of the protected folders join the list beforehand ([`protected_spellings`]).
pub fn contains_protected(project: &str, protected: &[String]) -> bool {
    let fold = |p: &str| p.trim_end_matches('\\').to_lowercase();
    let project = fold(project);
    protected.iter().any(|dir| {
        let dir = fold(dir);
        dir == project || dir.starts_with(&format!("{project}\\"))
    })
}

/// The canonical drive spelling of `dir` even when it does not exist yet: the deepest
/// existing ancestor is canonicalized (links, junctions and short names resolved) and the
/// missing components are appended as they are.
fn canonical_with_tail(dir: &Path) -> Option<String> {
    let mut missing = Vec::new();
    let mut current = dir;
    loop {
        if let Ok(canonical) = std::fs::canonicalize(current) {
            let mut path = PathBuf::from(plain_path(&canonical)?);
            for part in missing.iter().rev() {
                path.push(part);
            }
            return path.to_str().map(str::to_owned);
        }
        missing.push(current.file_name()?.to_owned());
        current = current.parent()?;
    }
}

/// The protected folders as the check compares them: each given spelling and the canonical
/// spelling of its deepest existing ancestor with the missing tail (a junction or short name
/// may hide a profile that does not exist yet).
fn protected_spellings(protected: &[PathBuf]) -> Vec<String> {
    let mut out = Vec::new();
    for dir in protected {
        if let Some(text) = dir.to_str() {
            out.push(text.to_owned());
        }
        if let Some(canonical) = canonical_with_tail(dir) {
            out.push(canonical);
        }
    }
    out
}

/// The reference's `ExplorerBridge` over the grant. `select` takes the path the picker
/// returned, so the session's own select flow (error reset, root, first listing) runs here.
struct HostBridge<'a> {
    store: &'a mut DirectoryStore,
    fs: HostFs,
    pick: Option<Result<String, ExplorerError>>,
    protected: &'a [String],
}

impl ExplorerBridge for HostBridge<'_> {
    fn select(&mut self) -> Result<Option<ExplorerNode>, ExplorerError> {
        let Some(pick) = self.pick.take() else {
            return Ok(None);
        };
        let path = pick?;
        // `WorkspaceOwner.validateSeparateStorage`: a plain error, which the Explorer shows
        // as its generic "could not read" message. Without any known profile folder the
        // check cannot hold, so every project is refused (fail closed).
        if self.protected.is_empty() || contains_protected(&path, self.protected) {
            return Err(ExplorerError::Unavailable);
        }
        self.store.select(&path, &mut self.fs).map(Some)
    }
    fn list(&mut self, root: NodeId, id: NodeId) -> Result<Vec<ExplorerNode>, ExplorerError> {
        self.store.list(root, id, &mut self.fs)
    }
    fn release(&mut self, root: NodeId) -> Result<(), ExplorerError> {
        self.store.release(root)
    }
}

/// A bridge for the operations that need no disk access (collapsing, expanding a folder
/// that is already listed, releasing the grant): listing and picking are refused as busy
/// and never happen.
pub struct MemoryBridge<'a>(pub &'a mut DirectoryStore);

impl ExplorerBridge for MemoryBridge<'_> {
    fn select(&mut self) -> Result<Option<ExplorerNode>, ExplorerError> {
        Ok(None)
    }
    fn list(&mut self, _: NodeId, _: NodeId) -> Result<Vec<ExplorerNode>, ExplorerError> {
        Err(ExplorerError::Busy)
    }
    fn release(&mut self, root: NodeId) -> Result<(), ExplorerError> {
        self.0.release(root)
    }
}

/// One Explorer operation that may read the disk.
#[derive(Clone, Debug)]
pub enum Op {
    /// Open the folder the picker returned (or the refusal of its path).
    Select(Result<String, ExplorerError>),
    /// Expand a folder that still needs its listing.
    Toggle(NodeId, NodeKind),
    /// List the root and the expanded folders again.
    Refresh,
}

/// What a finished operation hands back to the UI thread: the session as the operation
/// left it, the grant, and whether the open root holds a `.git` entry (`None` when the
/// operation did not look).
pub struct Outcome {
    pub session: ExplorerSession,
    pub store: DirectoryStore,
    pub git: Option<bool>,
}

/// Whether the selected root holds a `.git` entry (file, folder or link), looked up
/// through the revalidated root path; the listing itself never inspects `.git`.
fn root_has_git(store: &DirectoryStore, root: NodeId) -> Option<bool> {
    let folder = store.folder(root, &mut HostFs).ok()?;
    let git = geppio_core::explorer::paths::join(&folder, ".git");
    Some(std::fs::symlink_metadata(verbatim(&git).ok()?).is_ok())
}

/// Runs `op` to completion; called on a background thread with the session copy and the
/// grant the UI handed over.
pub fn run(
    op: Op,
    mut session: ExplorerSession,
    mut store: DirectoryStore,
    protected: &[PathBuf],
) -> Outcome {
    let spellings = match op {
        Op::Select(_) => protected_spellings(protected),
        _ => Vec::new(),
    };
    let looks = !matches!(op, Op::Toggle(..));
    {
        let mut bridge = HostBridge {
            store: &mut store,
            fs: HostFs,
            pick: None,
            protected: &spellings,
        };
        match op {
            Op::Select(pick) => {
                bridge.pick = Some(pick);
                session.select(&mut bridge);
            }
            Op::Toggle(id, kind) => session.toggle(id, kind, &mut bridge),
            Op::Refresh => session.refresh(&mut bridge),
        }
    }
    let git = session
        .root()
        .map(|root| root.id)
        .filter(|_| looks)
        .and_then(|root| root_has_git(&store, root));
    Outcome {
        session,
        store,
        git,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_may_not_contain_the_profile() {
        let protected = [r"C:\Users\Dev\AppData\Roaming\geppio-native".to_owned()];
        for project in [
            r"C:\",
            r"C:\Users",
            r"c:\users\dev",
            r"C:\Users\Dev\AppData\Roaming\GEPPIO-NATIVE",
            r"C:\Users\Dev\AppData\Roaming\geppio-native\",
        ] {
            assert!(contains_protected(project, &protected), "{project}");
        }
        for project in [
            r"C:\Users\Dev\AppData\Roaming\geppio-native\plugins",
            r"C:\Users\Dev\AppData\Roaming\geppio",
            r"C:\Users\Dev\Projects",
            r"D:\",
        ] {
            assert!(!contains_protected(project, &protected), "{project}");
        }
    }

    #[test]
    fn host_paths_are_verbatim_drive_paths() {
        assert_eq!(verbatim(r"C:\a\b.").as_deref(), Ok(r"\\?\C:\a\b."));
        assert_eq!(verbatim(r"C:\").as_deref(), Ok(r"\\?\C:\"));
        for refused in [r"\\?\C:\a", r"\\server\share", r"C:a", "", "C:\\a\0b"] {
            assert_eq!(
                verbatim(refused),
                Err(ExplorerError::Unsupported),
                "{refused}"
            );
        }
    }

    #[test]
    fn canonical_paths_drop_only_the_verbatim_drive_prefix() {
        assert_eq!(
            plain_path(Path::new(r"\\?\C:\Projetos\a")).as_deref(),
            Some(r"C:\Projetos\a")
        );
        assert_eq!(plain_path(Path::new(r"\\?\UNC\server\share")), None);
        assert_eq!(plain_path(Path::new(r"\\.\pipe\x")), None);
        assert_eq!(plain_path(Path::new(r"D:\x")).as_deref(), Some(r"D:\x"));
    }

    #[test]
    fn memory_operations_never_list() {
        let mut store = DirectoryStore::new();
        let mut bridge = MemoryBridge(&mut store);
        assert_eq!(bridge.select(), Ok(None));
        assert_eq!(bridge.list(NodeId(1), NodeId(1)), Err(ExplorerError::Busy));
        assert_eq!(bridge.release(NodeId(1)), Err(ExplorerError::Stale));
    }

    #[test]
    fn without_a_known_profile_every_project_is_refused() {
        let refused = run(
            Op::Select(Ok(r"C:\Projetos".to_owned())),
            ExplorerSession::new(),
            DirectoryStore::new(),
            &[],
        );
        assert!(refused.session.root().is_none());
        assert_eq!(
            refused.session.error(),
            Some(ExplorerError::Unavailable.message())
        );
    }

    /// Disposable folders for the host tests, under the canonical temp folder. A junction
    /// made inside is unlinked with `rmdir` (never a recursive delete through it) before the
    /// folder itself is removed.
    #[cfg(windows)]
    struct Scratch {
        root: PathBuf,
        junctions: Vec<PathBuf>,
    }

    #[cfg(windows)]
    impl Scratch {
        fn new(tag: &str) -> Option<Self> {
            let temp = std::fs::canonicalize(std::env::temp_dir()).ok()?;
            let unique = format!(
                "geppio-explorer-{tag}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .ok()?
                    .as_nanos()
            );
            let root = PathBuf::from(plain_path(&temp)?).join(unique);
            std::fs::create_dir(&root).ok()?;
            Some(Self {
                root,
                junctions: Vec::new(),
            })
        }
        fn text(&self, relative: &str) -> String {
            let path = if relative.is_empty() {
                self.root.clone()
            } else {
                self.root.join(relative)
            };
            path.to_str().expect("unicode temp path").to_owned()
        }
        fn dir(&self, relative: &str) {
            std::fs::create_dir_all(self.root.join(relative)).expect("scratch folder");
        }
        fn file(&self, relative: &str) {
            std::fs::write(self.root.join(relative), b"x").expect("scratch file");
        }
        /// `mklink /J link target`, both relative to the scratch folder.
        fn junction(&mut self, link: &str, target: &str) -> bool {
            let (link, target) = (self.root.join(link), self.root.join(target));
            let made = std::process::Command::new("cmd")
                .args(["/c", "mklink", "/J"])
                .arg(&link)
                .arg(&target)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok_and(|s| s.success());
            if made {
                self.junctions.push(link);
            }
            made
        }
    }

    #[cfg(windows)]
    impl Drop for Scratch {
        fn drop(&mut self) {
            for link in self.junctions.drain(..) {
                let _ = std::process::Command::new("cmd")
                    .args(["/c", "rmdir"])
                    .arg(&link)
                    .status();
                if std::fs::symlink_metadata(&link).is_ok() {
                    // The junction is still there: leave everything rather than recurse.
                    return;
                }
            }
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    /// Selects `path` with nothing protected but a sibling of the scratch folder.
    #[cfg(windows)]
    fn select(scratch: &Scratch, path: String) -> Outcome {
        run(
            Op::Select(Ok(path)),
            ExplorerSession::new(),
            DirectoryStore::new(),
            &[scratch.root.with_extension("profile")],
        )
    }

    /// The visible children of the root as `(name, kind)`.
    #[cfg(windows)]
    fn children(outcome: &Outcome) -> Vec<(String, NodeKind)> {
        let root = outcome.session.root().expect("root").id;
        outcome
            .session
            .children(root)
            .unwrap_or_default()
            .iter()
            .map(|node| (node.name.clone(), node.kind))
            .collect()
    }

    /// A read-only walk of the temp folder through the real host calls: the grant inspects
    /// the chain to the volume and lists without writing anything.
    #[cfg(windows)]
    #[test]
    fn the_host_lists_a_real_folder() {
        let temp = std::env::temp_dir();
        let temp = plain_path(&std::fs::canonicalize(&temp).unwrap()).unwrap();
        let drive = temp[..3].to_owned();
        let outcome = run(
            Op::Select(Ok(temp)),
            ExplorerSession::new(),
            DirectoryStore::new(),
            &[PathBuf::from(r"Z:\geppio-explorer-test-profile")],
        );
        // The temp folder may sit under a link on some machines; either way the result is a
        // root or a typed message, never a panic or a write.
        if let Some(root) = outcome.session.root() {
            assert!(outcome.session.is_expanded(root.id));
            assert!(outcome.store.snapshot().is_some());
            assert!(outcome.git.is_some());
        } else {
            assert!(outcome.session.error().is_some());
        }
        // The protected check runs before any inspection.
        let refused = run(
            Op::Select(Ok(drive)),
            ExplorerSession::new(),
            DirectoryStore::new(),
            &[std::env::temp_dir()],
        );
        assert!(refused.session.root().is_none());
        assert_eq!(
            refused.session.error(),
            Some(ExplorerError::Unavailable.message())
        );
    }

    /// `dir.` is a different name from `dir` for the verbatim calls, so a trailing-dot
    /// component never reaches `dir`, and the core refuses the name itself.
    #[cfg(windows)]
    #[test]
    fn a_trailing_dot_component_never_reaches_the_plain_folder() {
        let Some(scratch) = Scratch::new("dot") else {
            return;
        };
        scratch.dir(r"dir\sub");
        let outcome = select(&scratch, scratch.text(r"dir.\sub"));
        assert!(outcome.session.root().is_none());
        let error = outcome.session.error().expect("refused");
        assert!(
            error == ExplorerError::Unavailable.message()
                || error == ExplorerError::Unsupported.message()
        );
        // The host calls themselves do not fold `dir.` into `dir`.
        assert!(HostFs.lstat(&scratch.text(r"dir.\sub")).is_err());
        assert!(HostFs.lstat(&scratch.text(r"dir\sub")).is_ok());
    }

    /// A folder whose path passes `MAX_PATH` is inspected and listed like any other.
    #[cfg(windows)]
    #[test]
    fn a_long_path_lists() {
        let Some(scratch) = Scratch::new("long") else {
            return;
        };
        let segment = "a".repeat(60);
        let nested = [segment.as_str(); 4].join("\\");
        scratch.dir(&nested);
        scratch.file(&format!(r"{nested}\leia.txt"));
        let path = scratch.text(&nested);
        assert!(path.encode_utf16().count() >= 260);
        let outcome = select(&scratch, path);
        if outcome.session.root().is_none() {
            // The temp folder itself is not selectable here (under a link): nothing to list.
            return;
        }
        assert_eq!(
            children(&outcome),
            [("leia.txt".to_owned(), NodeKind::File)]
        );
    }

    /// A junction is listed as a blocked entry and refused as an ancestor of a selection.
    #[cfg(windows)]
    #[test]
    fn junctions_are_blocked_and_never_traversed() {
        let Some(mut scratch) = Scratch::new("junction") else {
            return;
        };
        scratch.dir(r"real\inner");
        if !scratch.junction("link", "real") {
            return;
        }
        let outcome = select(&scratch, scratch.text(""));
        if outcome.session.root().is_none() {
            return;
        }
        let mut listed = children(&outcome);
        listed.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(
            listed,
            [
                ("link".to_owned(), NodeKind::Blocked),
                ("real".to_owned(), NodeKind::Directory),
            ]
        );
        let through = select(&scratch, scratch.text(r"link\inner"));
        assert!(through.session.root().is_none());
        assert_eq!(
            through.session.error(),
            Some(ExplorerError::Unsupported.message())
        );
    }

    /// A profile that does not exist yet behind a junction still protects the real folder
    /// it would land in.
    #[cfg(windows)]
    #[test]
    fn a_missing_profile_behind_a_junction_is_protected() {
        let Some(mut scratch) = Scratch::new("profile") else {
            return;
        };
        scratch.dir("data");
        if !scratch.junction("alias", "data") {
            return;
        }
        let profile = scratch.root.join(r"alias\geppio-native");
        let canonical = canonical_with_tail(&profile).expect("canonical tail");
        assert!(canonical.to_lowercase().ends_with(r"\data\geppio-native"));
        let refused = run(
            Op::Select(Ok(scratch.text("data"))),
            ExplorerSession::new(),
            DirectoryStore::new(),
            &[profile],
        );
        assert!(refused.session.root().is_none());
        assert_eq!(
            refused.session.error(),
            Some(ExplorerError::Unavailable.message())
        );
    }
}
