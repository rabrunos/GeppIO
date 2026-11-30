//! The documents' operating-system side (`main/documents.ts` `inspect`, `replaceBytes`,
//! `saveAs`): reading a file into a document, the safe save over it, Save As to a new or
//! an existing file and the reload. Every function blocks and runs off the UI thread; paths
//! stay here and in the host's evidence map, never in the document registry or the UI.
//!
//! - **Read**: the path's identity chain ([`store::inspect`]: drive path, no link or
//!   junction ancestor, a single-link regular file, canonical spelling), then the size cap,
//!   then a handle whose stamp must equal the path's and whose identity must be the chain's
//!   leaf before a byte is read (the reference's `authorize`), one read sized from that
//!   handle, strict decoding ([`codec::decode`]), the handle's stamp again, and the path's
//!   stamp before and after the final chain check. The evidence keeps the chain, the stamp
//!   (identity, attributes, change time), the size and the exact bytes. A read bound to a
//!   grant's frozen chain ([`read_frozen`]: the Explorer, project search and Quick Open) also
//!   requires that chain, refuses a file that is not local (a reparse point, offline or
//!   recall-on-access content) and opens the object at the path as itself.
//! - **Save** (`replaceBytes`): the target must still match its evidence byte for byte; equal
//!   bytes write nothing; a read-only target refuses; the folder is pinned as the identity
//!   the chain froze; the new bytes go to an exclusive temporary `.geppio-<random>.tmp`
//!   created under the pin ([`crate::platform::create_in`]), are flushed and verified, the
//!   target is checked again, then the temporary replaces it by a rename of its own handle
//!   ([`crate::platform::PinnedFile::rename_replace`]) and the result is read back. The
//!   original is never truncated; a failure before the rename keeps it and deletes only this
//!   operation's temporary, through its handle; a doubtful outcome after it is `unconfirmed`.
//! - **Save As**: a destination outside the app profiles with a valid basename and no `.git`
//!   component in a plain folder; a new file is created exclusively under the pinned folder,
//!   written, flushed and verified (a refusal before the flush deletes it through its
//!   handle); an existing supported text file (after the native confirmation) is replaced
//!   like a save.
use std::io::{Read as _, Write as _};

use geppio_core::document::codec::{self, Decoded, DocumentError};
use geppio_core::document::{DOCUMENT_LIMIT, session};
use geppio_core::explorer::ExplorerError;
use geppio_core::explorer::names::{is_git, valid_basename};
use geppio_core::explorer::paths;
use geppio_core::explorer::store::{self, Expect};

use crate::explorer_fs::{HostFs, frozen_identity, verbatim};
use crate::platform::{self, CreateOutcome, RenameOutcome, Stamp};

/// `FILE_ATTRIBUTE_READONLY`.
const READ_ONLY: u32 = 0x1;

/// What the host froze when it read a document's file: the reference's evidence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Evidence {
    /// The drive path (`C:\x\a.txt`).
    pub path: String,
    /// The identity chain: the file, then every ancestor up to the volume.
    pub chain: String,
    pub stamp: Stamp,
    pub size: u64,
    pub bytes: Vec<u8>,
}

impl Evidence {
    /// The ancestors' part of the chain (the reference's `chain`, which leaves the leaf out).
    pub fn parent_chain(&self) -> &str {
        parent_chain(&self.chain)
    }
}

fn parent_chain(chain: &str) -> &str {
    chain.split_once('/').map_or("", |(_, rest)| rest)
}

/// A file read into a document: its evidence, decoded text and tab name and label.
#[derive(Clone, Debug)]
pub struct Opened {
    pub evidence: Evidence,
    pub decoded: Decoded,
    pub name: String,
    pub label: String,
}

/// Explorer refusals as document refusals: a refused path is unsupported; anything else
/// (missing, unreadable) is unavailable, as the reference maps foreign errors.
fn explorer(error: ExplorerError) -> DocumentError {
    match error {
        ExplorerError::Unsupported => DocumentError::Unsupported,
        _ => DocumentError::Unavailable,
    }
}

fn plain(path: &str) -> Result<String, DocumentError> {
    verbatim(path).map_err(explorer)
}

/// The tab name and label of a path (`basename`, `parent/name`).
pub fn name_and_label(path: &str) -> (String, String) {
    let name = paths::basename(path);
    let parent = paths::parent(path).map(paths::basename).unwrap_or("");
    (
        session::document_name(name).to_owned(),
        session::document_label(parent, name),
    )
}

/// The names from `root` to `path` (case-insensitive containment), or `None` outside it.
pub fn names_below(root: &str, path: &str) -> Option<Vec<String>> {
    let root = root.trim_end_matches('\\');
    // Compared on the same byte span (never sliced off a character boundary).
    let head = path.get(..root.len())?;
    if head.to_lowercase() != root.to_lowercase() {
        return None;
    }
    let rest = path.get(root.len()..)?.strip_prefix('\\')?;
    let names: Vec<String> = rest.split('\\').map(str::to_owned).collect();
    (!names.is_empty() && names.iter().all(|n| !n.is_empty())).then_some(names)
}

/// Reads the file at `path` (see the module documentation).
pub fn read(path: &str) -> Result<(Evidence, Decoded), DocumentError> {
    let chain = store::inspect(path, Expect::File, &mut HostFs)
        .map_err(explorer)?
        .chain;
    checked_read(path, &chain, Binding::Inspected)
}

/// How a read is bound to its chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Binding {
    /// The chain this read inspected itself: another leaf object is a conflict.
    Inspected,
    /// A grant's frozen chain, for an explicit open of a listed file (the Explorer, Quick
    /// Open): another leaf object is stale; content that is not local (a cloud placeholder,
    /// for example) opens as in the reference.
    Granted,
    /// A grant's frozen chain for a scanned search result: the object is also opened as
    /// itself and must be local, as the scan that matched it was.
    Local,
}

/// Reads the file at `path` through a grant's frozen `chain` for a scanned result
/// ([`Binding::Local`]): the path must still carry the chain, the file must be local and is
/// opened as itself, and the handle must be the chain's leaf before anything is read.
pub fn read_frozen(path: &str, chain: &str) -> Result<(Evidence, Decoded), DocumentError> {
    read_bound(path, chain, Binding::Local)
}

/// [`read_frozen`] for an explicit open of a listed file ([`Binding::Granted`]).
pub fn read_granted(path: &str, chain: &str) -> Result<(Evidence, Decoded), DocumentError> {
    read_bound(path, chain, Binding::Granted)
}

fn read_bound(
    path: &str,
    chain: &str,
    binding: Binding,
) -> Result<(Evidence, Decoded), DocumentError> {
    let observed = store::inspect(path, Expect::File, &mut HostFs)
        .map_err(explorer)?
        .chain;
    if observed != chain {
        return Err(DocumentError::Stale);
    }
    checked_read(path, chain, binding)
}

/// The reference's `authorize(initial)`: a handle on the verbatim `target` whose stamp
/// equals the path's (taken first) and whose identity is `chain`'s leaf. With
/// [`Binding::Local`] the object is opened as itself and must be local. Nothing is read
/// here: the caller reads only through the handle this returns, sized from it.
pub(crate) fn authorize(
    target: &str,
    chain: &str,
    binding: Binding,
) -> Result<(std::fs::File, Stamp, u64), DocumentError> {
    let local = binding == Binding::Local;
    let frozen = frozen_identity(chain).ok_or(DocumentError::Conflict)?;
    let before = platform::file_stamp(target).ok_or(DocumentError::Unavailable)?;
    if local && before.attributes & platform::NOT_LOCAL != 0 {
        return Err(DocumentError::Unsupported);
    }
    let meta = std::fs::symlink_metadata(target).map_err(|_| DocumentError::Unavailable)?;
    if meta.len() > DOCUMENT_LIMIT as u64 {
        return Err(DocumentError::Oversized);
    }
    let file = platform::open_read(target, local).map_err(|_| DocumentError::Unavailable)?;
    let initial = platform::handle_stamp(&file).ok_or(DocumentError::Unavailable)?;
    if initial != before {
        return Err(DocumentError::Conflict);
    }
    // Another object than the chain's leaf: a grant's frozen chain is stale (the reference's
    // `authorize`); the chain this read inspected itself was raced.
    if !same_identity(initial.identity, frozen) {
        return Err(if binding != Binding::Inspected {
            DocumentError::Stale
        } else {
            DocumentError::Conflict
        });
    }
    if local && initial.attributes & platform::NOT_LOCAL != 0 {
        return Err(DocumentError::Unsupported);
    }
    let size = file
        .metadata()
        .map_err(|_| DocumentError::Unavailable)?
        .len();
    if size > DOCUMENT_LIMIT as u64 {
        return Err(DocumentError::Oversized);
    }
    Ok((file, initial, size))
}

/// [`authorize`], then the read and the checks after it.
fn checked_read(
    path: &str,
    chain: &str,
    binding: Binding,
) -> Result<(Evidence, Decoded), DocumentError> {
    let target = plain(path)?;
    let (mut file, initial, size) = authorize(&target, chain, binding)?;
    // One byte past the authorized size tells growth apart.
    let mut bytes = Vec::with_capacity(size as usize);
    (&mut file)
        .take(size + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| DocumentError::Unavailable)?;
    if bytes.len() > DOCUMENT_LIMIT {
        return Err(DocumentError::Oversized);
    }
    let decoded = codec::decode(&bytes)?;
    let after = platform::handle_stamp(&file).ok_or(DocumentError::Unavailable)?;
    let length = file
        .metadata()
        .map_err(|_| DocumentError::Unavailable)?
        .len();
    drop(file);
    // The path's stamp brackets the last chain check, so a swap and a swap back between the
    // two cannot pass.
    let first = platform::file_stamp(&target);
    let again = store::inspect(path, Expect::File, &mut HostFs).map_err(explorer)?;
    let last = platform::file_stamp(&target);
    if after != initial
        || first != Some(after)
        || last != Some(after)
        || length != bytes.len() as u64
        || again.chain != chain
    {
        return Err(DocumentError::Conflict);
    }
    Ok((
        Evidence {
            path: path.to_owned(),
            chain: chain.to_owned(),
            stamp: after,
            size: length,
            bytes,
        },
        decoded,
    ))
}

/// Opens a file for a new document: [`read`] plus its name and label.
pub fn open(path: &str) -> Result<Opened, DocumentError> {
    let (evidence, decoded) = read(path)?;
    Ok(opened(path, evidence, decoded))
}

/// Opens a scanned search result through its frozen `chain` ([`read_frozen`]).
pub fn open_frozen(path: &str, chain: &str) -> Result<Opened, DocumentError> {
    let (evidence, decoded) = read_frozen(path, chain)?;
    Ok(opened(path, evidence, decoded))
}

/// Opens a listed file (the Explorer, Quick Open) through its frozen `chain`
/// ([`read_granted`]).
pub fn open_granted(path: &str, chain: &str) -> Result<Opened, DocumentError> {
    let (evidence, decoded) = read_granted(path, chain)?;
    Ok(opened(path, evidence, decoded))
}

fn opened(path: &str, evidence: Evidence, decoded: Decoded) -> Opened {
    let (name, label) = name_and_label(path);
    Opened {
        evidence,
        decoded,
        name,
        label,
    }
}

/// The file still holds exactly what `original` froze (`sameEvidence`); a read refusal
/// propagates (the file is gone, or is no longer supported text).
fn unchanged(original: &Evidence) -> Result<bool, DocumentError> {
    let (disk, _) = read(&original.path)?;
    Ok(disk == *original)
}

/// The same file system object: volume, index and creation time (the link count may move).
pub fn same_file(a: platform::Identity, b: platform::Identity) -> bool {
    same_identity(a, b)
}

fn same_identity(a: platform::Identity, b: platform::Identity) -> bool {
    a.volume_serial == b.volume_serial
        && a.file_index == b.file_index
        && a.creation_time == b.creation_time
}

/// A random temporary name in the target's folder (`.geppio-<uuid>.tmp`): 128 bits from
/// the process's randomly seeded hasher keys, the time and a counter. Exclusive creation
/// is the collision guarantee; the name only needs to be unpredictable enough not to
/// collide.
fn temporary_name() -> String {
    use std::hash::{BuildHasher as _, Hasher as _};
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let count = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let word = |salt: u64| {
        let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
        hasher.write_u128(nanos);
        hasher.write_u64(count);
        hasher.write_u64(salt);
        hasher.write_u32(std::process::id());
        hasher.finish()
    };
    let (a, b) = (word(1), word(2));
    format!(
        ".geppio-{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}.tmp",
        a >> 32,
        (a >> 16) & 0xffff,
        a & 0xfff,
        0x8000 | (b >> 48) & 0x3fff,
        b & 0xffff_ffff_ffff
    )
}

/// Saves `bytes` over the file `original` describes (see the module documentation).
/// Returns the new evidence, or `original` itself when the bytes are unchanged.
pub fn save(original: &Evidence, bytes: &[u8]) -> Result<Evidence, DocumentError> {
    let check = || -> Result<(), DocumentError> {
        if unchanged(original)? {
            Ok(())
        } else {
            Err(DocumentError::Conflict)
        }
    };
    check()?;
    if bytes == original.bytes.as_slice() {
        return Ok(original.clone());
    }
    // Mode bits in the reference; the Windows read-only attribute here.
    if original.stamp.attributes & READ_ONLY != 0 {
        return Err(DocumentError::Write);
    }
    let folder = paths::parent(&original.path).ok_or(DocumentError::Unsupported)?;
    let name = paths::basename(&original.path).to_owned();
    // The folder is held as the identity the chain froze from before the temporary exists
    // until the replacement is done: it cannot be renamed, moved or replaced meanwhile, and
    // the temporary is created, renamed and (when the save does not commit) deleted through
    // its own handle under it.
    let folder_identity =
        frozen_identity(original.parent_chain()).ok_or(DocumentError::Conflict)?;
    let pin =
        platform::pin_folder(&plain(folder)?, folder_identity).ok_or(DocumentError::Conflict)?;
    let temporary_name = temporary_name();
    let temporary = paths::join(folder, &temporary_name);
    let mut staged =
        platform::create_in(&pin, &temporary_name).map_err(|_| DocumentError::Write)?;
    let identity = staged.identity();
    {
        let file = staged.file().ok_or(DocumentError::Write)?;
        file.write_all(bytes).map_err(|_| DocumentError::Write)?;
        file.sync_all().map_err(|_| DocumentError::Write)?;
    }
    check()?;
    let (ready, _) = read(&temporary).map_err(|_| DocumentError::Conflict)?;
    if ready.parent_chain() != original.parent_chain()
        || !same_identity(ready.stamp.identity, identity)
        || ready.bytes != bytes
    {
        return Err(DocumentError::Conflict);
    }
    check()?;
    match staged.rename_replace(&pin, &name) {
        RenameOutcome::Moved => {}
        RenameOutcome::Denied => {
            // Nothing was replaced: the temporary goes (through its handle), then the
            // target is compared once more.
            drop(staged);
            drop(pin);
            return match unchanged(original) {
                Ok(true) => Err(DocumentError::Write),
                _ => Err(DocumentError::Unconfirmed),
            };
        }
        RenameOutcome::Exists | RenameOutcome::Unknown => return Err(DocumentError::Unconfirmed),
    }
    staged.close();
    drop(pin);
    let (evidence, _) = read(&original.path).map_err(|_| DocumentError::Unconfirmed)?;
    if !same_identity(evidence.stamp.identity, identity)
        || evidence.bytes != bytes
        || evidence.parent_chain() != original.parent_chain()
    {
        return Err(DocumentError::Unconfirmed);
    }
    Ok(evidence)
}

/// A Save As destination after its checks: the folder's chain, and the existing file's
/// evidence when the name is taken (it needs the native confirmation, then [`save`]).
#[derive(Clone, Debug)]
pub struct Destination {
    pub path: String,
    pub parent_chain: String,
    pub existing: Option<Evidence>,
}

/// Checks a Save As destination (`saveAs` up to the overwrite confirmation): an absolute
/// drive path at most 8192 bytes long, a valid basename, no `.git` component, outside every
/// protected folder, in a plain folder; an existing name must be a supported text file.
pub fn destination(
    path: &str,
    protected: &[std::path::PathBuf],
) -> Result<Destination, DocumentError> {
    let name = paths::basename(path);
    if path.len() > 8192
        || !paths::lexical(path)
        || !valid_basename(name)
        || path
            .split('\\')
            .any(|part| is_git(part) || part.eq_ignore_ascii_case(".git"))
        || protected.is_empty()
        || crate::explorer_fs::inside_protected(path, protected)
    {
        return Err(DocumentError::Unsupported);
    }
    let folder = paths::parent(path).ok_or(DocumentError::Unsupported)?;
    let parent_chain = store::inspect(folder, Expect::Directory, &mut HostFs)
        .map_err(explorer)?
        .chain;
    let existing = match std::fs::symlink_metadata(plain(path)?) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => return Err(DocumentError::Unavailable),
        Ok(_) => {
            let (evidence, _) = read(path)?;
            if evidence.parent_chain() != parent_chain {
                return Err(DocumentError::Conflict);
            }
            Some(evidence)
        }
    };
    Ok(Destination {
        path: path.to_owned(),
        parent_chain,
        existing,
    })
}

/// Writes `bytes` to the new file `destination` names (no file existed when it was
/// checked): exclusive creation under the pinned folder, flush, then the read-back. A
/// refusal before the creation keeps everything as it was; a refusal before the flush
/// deletes the new file through its handle (`unconfirmed` if that delete fails); any doubt
/// after the flush is `unconfirmed`.
pub fn create(destination: &Destination, bytes: &[u8]) -> Result<Evidence, DocumentError> {
    let folder = paths::parent(&destination.path).ok_or(DocumentError::Unsupported)?;
    let name = paths::basename(&destination.path);
    let same_folder = || {
        store::inspect(folder, Expect::Directory, &mut HostFs)
            .is_ok_and(|evidence| evidence.chain == destination.parent_chain)
    };
    // The folder is held as the identity its chain froze through the creation and the write.
    let folder_identity =
        frozen_identity(&destination.parent_chain).ok_or(DocumentError::Conflict)?;
    let pin =
        platform::pin_folder(&plain(folder)?, folder_identity).ok_or(DocumentError::Conflict)?;
    if !same_folder() {
        return Err(DocumentError::Conflict);
    }
    let target = plain(&destination.path)?;
    let mut created = match platform::create_in(&pin, name) {
        Ok(created) => created,
        Err(CreateOutcome::Exists) => return Err(DocumentError::Conflict),
        Err(CreateOutcome::Denied) => return Err(DocumentError::Write),
        Err(CreateOutcome::Unknown) => return Err(DocumentError::Unconfirmed),
    };
    let identity = created.identity();
    // Until it is written and flushed, a refusal deletes the new file through its handle.
    let refuse = |created: platform::PinnedFile, code: DocumentError| {
        if created.discard() {
            code
        } else {
            DocumentError::Unconfirmed
        }
    };
    let leaf = platform::file_identity(&target);
    if !leaf.is_some_and(|l| same_identity(l, identity)) || !same_folder() {
        return Err(refuse(created, DocumentError::Conflict));
    }
    let written = created
        .file()
        .is_some_and(|file| file.write_all(bytes).and_then(|()| file.sync_all()).is_ok());
    if !written {
        return Err(refuse(created, DocumentError::Write));
    }
    created.keep();
    created.close();
    drop(pin);
    let (evidence, _) = read(&destination.path).map_err(|_| DocumentError::Unconfirmed)?;
    if !same_identity(evidence.stamp.identity, identity)
        || evidence.bytes != bytes
        || evidence.parent_chain() != destination.parent_chain
    {
        return Err(DocumentError::Unconfirmed);
    }
    Ok(evidence)
}

/// Rereads the file `original` describes (`reload`): its folder chain must be the one the
/// document was opened in, and two complete reads must agree.
pub fn reload(original: &Evidence) -> Result<(Evidence, Decoded), DocumentError> {
    let (candidate, decoded) = read(&original.path)?;
    if candidate.parent_chain() != original.parent_chain() {
        return Err(DocumentError::Conflict);
    }
    let (verified, _) = read(&original.path)?;
    if verified != candidate {
        return Err(DocumentError::Conflict);
    }
    Ok((verified, decoded))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_labels_and_temporaries() {
        assert_eq!(
            name_and_label(r"C:\proj\src\a.ts"),
            ("a.ts".to_owned(), "src/a.ts".to_owned())
        );
        assert_eq!(
            name_and_label(r"C:\a.txt"),
            ("a.txt".to_owned(), "a.txt".to_owned())
        );
        assert_eq!(
            names_below(r"C:\Proj", r"c:\proj\src\a.ts"),
            Some(vec!["src".to_owned(), "a.ts".to_owned()])
        );
        assert_eq!(names_below(r"C:\Proj", r"C:\Project\a.ts"), None);
        // Case variants of different UTF-8 lengths never slice off a character boundary.
        assert_eq!(names_below("C:\\K", "C:\\\u{212A}\\a.txt"), None);
        assert_eq!(names_below("C:\\\u{212A}", "C:\\k\\a.txt"), None);
        assert_eq!(names_below(r"C:\Proj", r"C:\Proj"), None);
        let (a, b) = (temporary_name(), temporary_name());
        assert_ne!(a, b);
        assert!(a.starts_with(".geppio-") && a.ends_with(".tmp") && a.len() == 48);
        assert!(valid_basename(&a));
    }

    /// A disposable canonical folder under the temp folder, removed afterwards.
    #[cfg(windows)]
    struct Scratch(std::path::PathBuf);

    #[cfg(windows)]
    impl Scratch {
        fn new(tag: &str) -> Self {
            let unique = format!(
                "geppio-docfs-{tag}-{}-{}",
                std::process::id(),
                temporary_name()
            );
            let base = std::fs::canonicalize(std::env::temp_dir()).expect("temp");
            let root = base.join(unique);
            std::fs::create_dir(&root).expect("scratch");
            Self(root)
        }
        /// The plain drive spelling of a child.
        fn path(&self, name: &str) -> String {
            let text = self.0.join(name).to_str().expect("unicode").to_owned();
            text.strip_prefix(r"\\?\")
                .map(str::to_owned)
                .unwrap_or(text)
        }
        fn names(&self) -> Vec<String> {
            let mut names: Vec<String> = std::fs::read_dir(&self.0)
                .expect("list")
                .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        }
    }

    #[cfg(windows)]
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[cfg(windows)]
    #[test]
    #[allow(clippy::permissions_set_readonly_false)]
    fn read_save_and_conflicts_keep_exact_bytes() {
        let dir = Scratch::new("save");
        let path = dir.path("a.txt");
        std::fs::write(&path, b"\xef\xbb\xbfol\xc3\xa1\r\nb\n").expect("seed");
        let (evidence, decoded) = read(&path).expect("read");
        assert_eq!((decoded.text.as_str(), decoded.bom), ("olá\r\nb\n", true));
        // Unchanged bytes write nothing.
        assert_eq!(save(&evidence, &evidence.bytes).expect("same"), evidence);
        let next = codec::encode("novo\r\n", true).expect("encode");
        let saved = save(&evidence, &next).expect("save");
        assert_eq!(std::fs::read(&path).expect("bytes"), next);
        assert_ne!(
            saved.stamp.identity.file_index,
            evidence.stamp.identity.file_index
        );
        assert_eq!(
            dir.names(),
            vec!["a.txt".to_owned()],
            "no temporary is left"
        );
        // An external change after the read is a conflict and keeps the disk bytes.
        std::fs::write(&path, b"externo").expect("external");
        assert_eq!(save(&saved, b"x"), Err(DocumentError::Conflict));
        assert_eq!(std::fs::read(&path).expect("bytes"), b"externo");
        let (reloaded, decoded) = reload(&saved).expect("reload");
        assert_eq!(decoded.text, "externo");
        // A read-only target refuses before any temporary exists.
        let mut permissions = std::fs::metadata(&path).expect("meta").permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&path, permissions.clone()).expect("readonly");
        let (locked, _) = read(&path).expect("read");
        assert_eq!(save(&locked, b"y"), Err(DocumentError::Write));
        permissions.set_readonly(false);
        std::fs::set_permissions(&path, permissions).expect("writable");
        assert_eq!(dir.names(), vec!["a.txt".to_owned()]);
        let _ = reloaded;
    }

    #[cfg(windows)]
    #[test]
    fn refusals_and_save_as() {
        let dir = Scratch::new("as");
        let binary = dir.path("b.bin");
        std::fs::write(&binary, b"a\0b").expect("seed");
        assert_eq!(read(&binary).unwrap_err(), DocumentError::Unsupported);
        let big = dir.path("big.txt");
        std::fs::write(&big, vec![b'x'; DOCUMENT_LIMIT + 1]).expect("seed");
        assert_eq!(read(&big).unwrap_err(), DocumentError::Oversized);
        assert_eq!(
            read(&dir.path("missing.txt")).unwrap_err(),
            DocumentError::Unavailable
        );
        let protected = vec![std::path::PathBuf::from(r"C:\geppio-protected-none")];
        let fresh = destination(&dir.path("novo.md"), &protected).expect("destination");
        assert!(fresh.existing.is_none());
        let evidence = create(&fresh, b"# Novo\n").expect("create");
        assert_eq!(std::fs::read(&evidence.path).expect("bytes"), b"# Novo\n");
        // The name is now taken: a second create refuses; the destination reports the file.
        assert_eq!(create(&fresh, b"x").unwrap_err(), DocumentError::Conflict);
        let taken = destination(&dir.path("novo.md"), &protected).expect("taken");
        assert_eq!(taken.existing.as_ref(), Some(&evidence));
        let inside = vec![dir.0.clone()];
        assert_eq!(
            destination(&dir.path("x.txt"), &inside).unwrap_err(),
            DocumentError::Unsupported
        );
        assert_eq!(
            destination(&dir.path(".git"), &protected).unwrap_err(),
            DocumentError::Unsupported
        );
        assert_eq!(
            destination(&dir.path("a:b"), &protected).unwrap_err(),
            DocumentError::Unsupported
        );
    }
}
