//! The host's only native calls:
//! - the Windows "Animation effects" setting, which Chromium maps to `prefers-reduced-motion`;
//! - the user's display language (`GetUserDefaultUILanguage`), which stands in for the
//!   browser language of the reference's "Idioma do navegador";
//! - the local wall-clock hour and minute of an instant (`SystemTimeToTzSpecificLocalTime`
//!   with the current time-zone rules), for the notification times that `Intl` formats in the
//!   reference;
//! - the identity of a file system object ([`file_identity`], and [`handle_identity`] for a
//!   file the host already opened: volume serial number, file index, creation time and hard
//!   link count), which the Explorer's navigation grant and the remembered-project file
//!   freeze and compare like the reference's `lstat` `dev`/`ino`/`birthtimeNs`;
//! - the Explorer's one native write that the standard library cannot express:
//!   [`rename_no_replace`], a rename that never replaces an existing name, on a handle that
//!   is checked to be the expected file first;
//! - a document save's temporary and a Save As's new file: [`create_in`], an exclusive
//!   creation inside the pinned folder held as a [`PinnedFile`], renamed over the target
//!   through its own handle ([`PinnedFile::rename_replace`], the same checked handle rename
//!   with `ReplaceIfExists`) or deleted through it when the save does not commit;
//! - the restore consent ([`confirm`]) and the document dialogs ([`choose`]: unsaved
//!   changes, overwrite, reload), modal task dialogs owned by the app window, and the window
//!   that owns them ([`active_window`]).
//!
//! User-derived input crosses the boundary only as paths and dialog text. A path is a
//! folder the user picked or an entry the Explorer listed below it, in the verbatim
//! `\\?\C:\...` form the host uses for every Explorer call; it becomes a NUL-terminated
//! UTF-16 buffer (a path with an interior NUL is refused before any call).
//!
//! [`file_identity`] opens the object with `CreateFileW(path, 0, FILE_SHARE_READ |
//! FILE_SHARE_WRITE | FILE_SHARE_DELETE, null, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS |
//! FILE_FLAG_OPEN_REPARSE_POINT, null)`: no read, write or delete right is requested, nothing
//! is created or truncated, a link or junction is opened as itself rather than followed, and
//! sharing leaves every right to other processes. The one handle is queried with
//! `GetFileInformationByHandle` and always closed by its guard (`CloseHandle`), on success
//! and on failure.
//!
//! [`pin_folder`] holds the receiving folder of a write open as itself with the listing
//! right and without sharing delete access, so it cannot be renamed, moved or deleted while
//! held, after checking on that handle that it is a plain directory (not a reparse point)
//! with the expected identity.
//!
//! [`rename_no_replace`] requires a new name that is one bare component and a source that is
//! a direct child of the held folder. It opens the source like [`file_identity`] but with
//! the `DELETE` right (which a rename needs, and which fails with a sharing violation while
//! another process holds the file without `FILE_SHARE_DELETE`), checks on that very handle
//! that it is still the expected single-link regular file (same volume, index and creation
//! time, not a directory and not a reparse point) whose own name is the held folder's name
//! plus the source's, and only then renames that handle with
//! `SetFileInformationByHandle(FileRenameInfo)` and `ReplaceIfExists = FALSE`: an existing
//! destination, including one created after the Explorer's checks, fails with
//! `ERROR_ALREADY_EXISTS` and nothing is replaced. Win32 refuses a `RootDirectory` there
//! (`ERROR_INVALID_PARAMETER`), so the destination is the held folder's path plus the bare
//! name, built here; afterwards the renamed handle's name must be the held folder's current
//! name plus the new name, or the outcome is unconfirmed. The rename buffer is built on the
//! heap with its exact length.
//!
//! [`create_in`] builds the new name's path from the held folder's path and one bare
//! component and calls `CreateFileW(path, GENERIC_READ | GENERIC_WRITE | DELETE,
//! FILE_SHARE_READ, null, CREATE_NEW, FILE_ATTRIBUTE_NORMAL | FILE_FLAG_OPEN_REPARSE_POINT,
//! null)`: an existing name (a link included) fails, nothing is opened or truncated, and while
//! the handle is held nobody else can write, rename or delete the file. That handle must be a
//! single-link regular file whose own name is the held folder's current name plus the new
//! name; otherwise it is deleted through itself (`SetFileInformationByHandle(
//! FileDispositionInfo)`). A [`PinnedFile`] dropped before it is kept is deleted the same way,
//! never by path.
//!
//! [`PinnedFile::rename_replace`] runs the checks of [`rename_no_replace`] on the held handle
//! itself (no path is opened again) with the `ReplaceIfExists` byte set: the destination is
//! the pinned folder's path plus the target's bare name. A read-only target, or one another
//! process holds without delete sharing, refuses (`ERROR_ACCESS_DENIED`, a sharing
//! violation) and nothing is replaced; once the rename may have happened the file is kept.
//!
//! [`choose`] (and [`confirm`] through it) fills a `TASKDIALOGCONFIG` (packed, as
//! `commctrl.h` declares it) whose strings and button array live in local buffers for the
//! whole call, and blocks until the dialog closes; the host calls it on a thread of its own,
//! never on the UI thread. Every other buffer is a fixed-size struct on the caller's stack,
//! and the results are plain values (the pressed button's index, checked against the
//! button count).
#[cfg(windows)]
#[allow(unsafe_code)]
mod windows {
    use core::ffi::c_void;

    const SPI_GETCLIENTAREAANIMATION: u32 = 0x1042;
    const LANG_PORTUGUESE: u16 = 0x16;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn SystemParametersInfoW(action: u32, param: u32, value: *mut c_void, win_ini: u32) -> i32;
        fn GetActiveWindow() -> *mut c_void;
        fn IsWindow(window: *mut c_void) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateFileW(
            name: *const u16,
            access: u32,
            share: u32,
            security: *const c_void,
            disposition: u32,
            flags: u32,
            template: *mut c_void,
        ) -> *mut c_void;
        fn GetFileInformationByHandle(file: *mut c_void, info: *mut ByHandleFileInformation)
        -> i32;
        fn SetFileInformationByHandle(
            file: *mut c_void,
            class: i32,
            info: *const c_void,
            size: u32,
        ) -> i32;
        fn GetFileInformationByHandleEx(
            file: *mut c_void,
            class: i32,
            info: *mut c_void,
            size: u32,
        ) -> i32;
        fn GetLastError() -> u32;
        fn CloseHandle(handle: *mut c_void) -> i32;
        fn GetUserDefaultUILanguage() -> u16;
        fn FileTimeToSystemTime(file_time: *const FileTime, system_time: *mut SystemTime) -> i32;
        fn SystemTimeToTzSpecificLocalTime(
            time_zone: *const c_void,
            universal: *const SystemTime,
            local: *mut SystemTime,
        ) -> i32;
    }

    // `comctl32.dll` version 6 (the application manifest selects it; GPUI's own prompts use
    // the same entry point).
    #[link(name = "comctl32")]
    unsafe extern "system" {
        fn TaskDialogIndirect(
            config: *const TaskDialogConfig,
            button: *mut i32,
            radio: *mut i32,
            verification: *mut i32,
        ) -> i32;
    }

    /// `FILETIME`: 100 ns intervals since 1601-01-01 UTC.
    #[repr(C)]
    #[derive(Default)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    /// `SYSTEMTIME`.
    #[repr(C)]
    #[derive(Default)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }

    /// `BY_HANDLE_FILE_INFORMATION`.
    #[repr(C)]
    #[derive(Default)]
    struct ByHandleFileInformation {
        file_attributes: u32,
        creation_time: FileTime,
        last_access_time: FileTime,
        last_write_time: FileTime,
        volume_serial_number: u32,
        file_size_high: u32,
        file_size_low: u32,
        number_of_links: u32,
        file_index_high: u32,
        file_index_low: u32,
    }

    /// `FILE_BASIC_INFO`.
    #[repr(C)]
    #[derive(Default)]
    struct FileBasicInfo {
        creation_time: u64,
        last_access_time: u64,
        last_write_time: u64,
        change_time: u64,
        file_attributes: u32,
    }

    /// `TASKDIALOG_BUTTON` (`commctrl.h` packs the task dialog structures to 1 byte).
    #[repr(C, packed(1))]
    struct TaskDialogButton {
        id: i32,
        text: *const u16,
    }

    /// `TASKDIALOGCONFIG`, packed like `commctrl.h`; the icon unions are their pointer form.
    #[repr(C, packed(1))]
    struct TaskDialogConfig {
        size: u32,
        parent: *mut c_void,
        instance: *mut c_void,
        flags: u32,
        common_buttons: u32,
        title: *const u16,
        main_icon: *const u16,
        main_instruction: *const u16,
        content: *const u16,
        button_count: u32,
        buttons: *const TaskDialogButton,
        default_button: i32,
        radio_count: u32,
        radios: *const TaskDialogButton,
        default_radio: i32,
        verification: *const u16,
        expanded_information: *const u16,
        expanded_control: *const u16,
        collapsed_control: *const u16,
        footer_icon: *const u16,
        footer: *const u16,
        callback: *const c_void,
        callback_data: isize,
        width: u32,
    }

    // The documented x64 size of `TASKDIALOGCONFIG`.
    #[cfg(target_pointer_width = "64")]
    const _: () = assert!(core::mem::size_of::<TaskDialogConfig>() == 160);

    const FILE_SHARE_READ: u32 = 0x1;
    const FILE_SHARE_WRITE: u32 = 0x2;
    const FILE_SHARE_DELETE: u32 = 0x4;
    const OPEN_EXISTING: u32 = 3;
    /// Creates only when the name is free (a link of that name counts as taken).
    const CREATE_NEW: u32 = 1;
    const GENERIC_READ: u32 = 0x8000_0000;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;
    /// `FILE_INFO_BY_HANDLE_CLASS::FileDispositionInfo`.
    const FILE_DISPOSITION_INFO: i32 = 4;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    /// The standard right a rename needs on the source.
    const DELETE: u32 = 0x0001_0000;
    const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    /// `FILE_INFO_BY_HANDLE_CLASS::FileRenameInfo`.
    const FILE_RENAME_INFO: i32 = 3;
    const ERROR_INVALID_NAME: u32 = 123;
    /// The listing right (`FILE_READ_DATA` on a directory).
    const FILE_LIST_DIRECTORY: u32 = 0x1;
    /// `FILE_INFO_BY_HANDLE_CLASS::FileBasicInfo` and `FileNameInfo`.
    const FILE_BASIC_INFO_CLASS: i32 = 0;
    const FILE_NAME_INFO_CLASS: i32 = 2;
    const TDF_ALLOW_DIALOG_CANCELLATION: u32 = 0x0008;
    const TDF_POSITION_RELATIVE_TO_WINDOW: u32 = 0x1000;
    const TDF_SIZE_TO_CONTENT: u32 = 0x0100_0000;
    /// `TD_INFORMATION_ICON` (`MAKEINTRESOURCEW(-3)`) and `TD_WARNING_ICON` (`-1`).
    const TD_INFORMATION_ICON: usize = 0xFFFD;
    const TD_WARNING_ICON: usize = 0xFFFF;
    /// The first custom button's id (`IDOK` and friends stay below 100).
    const FIRST_ID: i32 = 100;

    /// An open handle, closed when dropped whatever path the call took.
    struct Handle(*mut c_void);

    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: the handle came from a successful `CreateFileW` and is closed exactly
            // once, here.
            unsafe { CloseHandle(self.0) };
        }
    }

    impl Handle {
        /// Gives the handle up to a new owner, which closes it.
        fn into_raw(self) -> *mut c_void {
            let raw = self.0;
            core::mem::forget(self);
            raw
        }
    }

    /// Opens the object at `wide` as itself (a link is not followed), with `access` and
    /// `share`; the error code on failure. `wide` must be NUL-terminated without an interior
    /// NUL (see `super::wide_path`).
    fn open_shared(wide: &[u16], access: u32, share: u32) -> Result<Handle, u32> {
        if wide.last() != Some(&0) || wide[..wide.len() - 1].contains(&0) {
            return Err(ERROR_INVALID_NAME);
        }
        // SAFETY: `wide` is a live NUL-terminated UTF-16 buffer; the security attributes and
        // the template are null ("none"); OPEN_EXISTING never creates or truncates.
        let raw = unsafe {
            CreateFileW(
                wide.as_ptr(),
                access,
                share,
                core::ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                core::ptr::null_mut(),
            )
        };
        // `INVALID_HANDLE_VALUE` is -1; a null handle is never valid either.
        if raw.is_null() || raw as isize == -1 {
            // SAFETY: takes no arguments; reads this thread's last error.
            return Err(unsafe { GetLastError() });
        }
        Ok(Handle(raw))
    }

    /// [`open_shared`] with full sharing.
    fn open(wide: &[u16], access: u32) -> Result<Handle, u32> {
        open_shared(
            wide,
            access,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
        )
    }

    /// The identity and attributes of an open handle.
    fn query(handle: *mut c_void) -> Option<(super::Identity, u32)> {
        let mut info = ByHandleFileInformation::default();
        // SAFETY: the caller guarantees `handle` is open for the duration of the call; `info`
        // is a live, aligned local of the documented `#[repr(C)]` layout, which the call
        // fills.
        let ok = unsafe { GetFileInformationByHandle(handle, &mut info) } != 0;
        ok.then(|| {
            (
                super::Identity {
                    volume_serial: info.volume_serial_number,
                    file_index: (u64::from(info.file_index_high) << 32)
                        | u64::from(info.file_index_low),
                    creation_time: (u64::from(info.creation_time.high) << 32)
                        | u64::from(info.creation_time.low),
                    links: info.number_of_links,
                },
                info.file_attributes,
            )
        })
    }

    /// The identity, attributes and change time (`FILE_BASIC_INFO.ChangeTime`) of an open
    /// handle.
    fn stamp(handle: *mut c_void) -> Option<super::Stamp> {
        let (identity, attributes) = query(handle)?;
        let mut basic = FileBasicInfo::default();
        // SAFETY: the handle is open; `basic` is a live, aligned local of the documented
        // `FILE_BASIC_INFO` layout and `size` is its exact size; the call fills it.
        let ok = unsafe {
            GetFileInformationByHandleEx(
                handle,
                FILE_BASIC_INFO_CLASS,
                (&mut basic as *mut FileBasicInfo).cast(),
                core::mem::size_of::<FileBasicInfo>() as u32,
            )
        } != 0;
        ok.then_some(super::Stamp {
            identity,
            attributes,
            change_time: basic.change_time,
        })
    }

    /// The volume-relative name of an open handle (`FILE_NAME_INFO`, e.g. `\proj\a.txt`).
    fn handle_name(handle: *mut c_void) -> Option<Vec<u16>> {
        // `FileNameLength` (bytes) then the name; 32,767 UTF-16 units at most.
        let mut buffer = vec![0u32; 1 + 32_768 / 2];
        let size = u32::try_from(buffer.len() * 4).ok()?;
        // SAFETY: the handle is open; `buffer` is a live, 4-byte aligned buffer of `size`
        // bytes, which the call fills with one `FILE_NAME_INFO`.
        let ok = unsafe {
            GetFileInformationByHandleEx(
                handle,
                FILE_NAME_INFO_CLASS,
                buffer.as_mut_ptr().cast(),
                size,
            )
        } != 0;
        if !ok {
            return None;
        }
        let bytes: Vec<u8> = buffer.iter().flat_map(|w| w.to_ne_bytes()).collect();
        let length = u32::from_ne_bytes(bytes[..4].try_into().ok()?) as usize;
        let name = bytes.get(4..4 + length)?;
        Some(
            name.as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_ne_bytes(*pair))
                .collect(),
        )
    }

    /// No access right is requested.
    pub fn file_identity(wide: &[u16]) -> Option<super::Identity> {
        let handle = open(wide, 0).ok()?;
        query(handle.0).map(|(identity, _)| identity)
    }

    /// `handle` is the raw handle of a `std::fs::File` the caller keeps open.
    pub fn handle_identity(handle: *mut c_void) -> Option<super::Identity> {
        query(handle).map(|(identity, _)| identity)
    }

    /// The stamp of the object at `wide`, opened as itself without any access right.
    pub fn file_stamp(wide: &[u16]) -> Option<super::Stamp> {
        let handle = open(wide, 0).ok()?;
        stamp(handle.0)
    }

    /// `handle` is the raw handle of a `std::fs::File` the caller keeps open.
    pub fn handle_stamp(handle: *mut c_void) -> Option<super::Stamp> {
        stamp(handle)
    }

    /// A folder held open as itself: it cannot be renamed, moved or deleted while held
    /// (its handle reads the listing and does not share delete access); a rename's source
    /// and destination are checked against it.
    pub struct FolderPin {
        handle: Handle,
        /// The verbatim path it was opened with, without its NUL.
        path: Vec<u16>,
        /// Its volume-relative name, read from the handle.
        name: Vec<u16>,
    }

    /// See `super::pin_folder`.
    pub fn pin_folder(wide: &[u16], expected: super::Identity) -> Option<FolderPin> {
        let handle = open_shared(
            wide,
            FILE_LIST_DIRECTORY,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
        )
        .ok()?;
        let (actual, attributes) = query(handle.0)?;
        let same = actual.volume_serial == expected.volume_serial
            && actual.file_index == expected.file_index
            && actual.creation_time == expected.creation_time;
        if !same
            || attributes & FILE_ATTRIBUTE_DIRECTORY == 0
            || attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
        {
            return None;
        }
        let name = handle_name(handle.0)?;
        Some(FolderPin {
            handle,
            path: wide[..wide.len() - 1].to_vec(),
            name,
        })
    }

    const SEPARATOR: u16 = b'\\' as u16;

    /// `parent` + `\` + `child` (no doubled separator after a volume root).
    fn joined(parent: &[u16], child: &[u16]) -> Vec<u16> {
        let mut out = parent.to_vec();
        if out.last() != Some(&SEPARATOR) {
            out.push(SEPARATOR);
        }
        out.extend_from_slice(child);
        out
    }

    /// Case-insensitive equality of two UTF-16 names (`toLowerCase()`).
    fn same_name(a: &[u16], b: &[u16]) -> bool {
        String::from_utf16_lossy(a).to_lowercase() == String::from_utf16_lossy(b).to_lowercase()
    }

    /// One bare component: not empty, no NUL, separator, `:`, `.` or `..`.
    fn bare(name: &[u16]) -> bool {
        let dot = u16::from(b'.');
        !name.is_empty()
            && !name
                .iter()
                .any(|&u| u == 0 || u == SEPARATOR || u == u16::from(b'/') || u == u16::from(b':'))
            && name != [dot]
            && name != [dot, dot]
    }

    /// See `super::rename_no_replace`. `source` is
    /// NUL-terminated; `name` is not.
    pub fn rename_in(
        pin: &FolderPin,
        source: &[u16],
        name: &[u16],
        expected: super::Identity,
        replace: bool,
    ) -> super::RenameOutcome {
        use super::RenameOutcome;
        // The new name is one bare component, and the source is a direct child of the
        // pinned folder, both by its path and by its handle's name.
        if !bare(name) || source.last() != Some(&0) {
            return RenameOutcome::Denied;
        }
        let source_path = &source[..source.len() - 1];
        let Some(base) = source_path
            .strip_prefix(joined(&pin.path, &[]).as_slice())
            .filter(|base| bare(base))
        else {
            return RenameOutcome::Denied;
        };
        // Nothing can have changed before the handle is open and checked.
        let Ok(handle) = open(source, DELETE) else {
            return RenameOutcome::Denied;
        };
        rename_checked(pin, handle.0, base, name, expected, replace)
    }

    /// Renames the open `handle` (DELETE access), which must be the single-link regular file
    /// `expected` named `base` directly inside the pinned folder, to the bare `name` there.
    pub fn rename_checked(
        pin: &FolderPin,
        handle: *mut c_void,
        base: &[u16],
        name: &[u16],
        expected: super::Identity,
        replace: bool,
    ) -> super::RenameOutcome {
        use super::RenameOutcome;
        if !bare(name) || !bare(base) {
            return RenameOutcome::Denied;
        }
        let Some((actual, attributes)) = query(handle) else {
            return RenameOutcome::Denied;
        };
        if actual.volume_serial != expected.volume_serial
            || actual.file_index != expected.file_index
            || actual.creation_time != expected.creation_time
            || actual.links != 1
            || attributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT) != 0
        {
            return RenameOutcome::Denied;
        }
        if !handle_name(handle).is_some_and(|n| same_name(&n, &joined(&pin.name, base))) {
            return RenameOutcome::Denied;
        }
        // The destination is the pinned folder's own path plus the bare name, built here.
        // `SetFileInformationByHandle` refuses a `RootDirectory` (ERROR_INVALID_PARAMETER for
        // `FileRenameInfo` and `FileRenameInfoEx`), so the new name is a full path; the
        // folder stays held meanwhile and the landing is verified on the handles below.
        let mut destination = joined(&pin.path, name);
        destination.push(0);
        // `FILE_RENAME_INFO`: the `ReplaceIfExists`/`Flags` union (its first byte is the
        // `ReplaceIfExists` BOOLEAN: zero never replaces), the pointer-aligned
        // `RootDirectory` (null: `FileName` is a full path), the name length in bytes
        // without its NUL, then the name and its NUL.
        let pointer = core::mem::size_of::<*mut c_void>();
        let Ok(length) = u32::try_from((destination.len() - 1) * 2) else {
            return RenameOutcome::Denied;
        };
        let offset = 2 * pointer + 4;
        let mut bytes = vec![0u8; offset + destination.len() * 2];
        bytes[0] = u8::from(replace);
        bytes[2 * pointer..2 * pointer + 4].copy_from_slice(&length.to_ne_bytes());
        for (i, unit) in destination.iter().enumerate() {
            bytes[offset + 2 * i..offset + 2 * i + 2].copy_from_slice(&unit.to_ne_bytes());
        }
        // An 8-byte aligned copy: the structure holds a pointer-sized field.
        let mut aligned = vec![0u64; bytes.len().div_ceil(8)];
        for (word, chunk) in aligned.iter_mut().zip(bytes.chunks(8)) {
            let mut eight = [0u8; 8];
            eight[..chunk.len()].copy_from_slice(chunk);
            *word = u64::from_ne_bytes(eight);
        }
        let Ok(size) = u32::try_from(aligned.len() * 8) else {
            return RenameOutcome::Denied;
        };
        // SAFETY: the caller keeps the handle open with DELETE access; `aligned` is a live, 8-byte
        // aligned buffer of `size` bytes holding a complete `FILE_RENAME_INFO` (header and
        // the NUL-terminated name), which the call only reads.
        let ok = unsafe {
            SetFileInformationByHandle(handle, FILE_RENAME_INFO, aligned.as_ptr().cast(), size)
        } != 0;
        if !ok {
            // SAFETY: takes no arguments; reads this thread's last error.
            return match unsafe { GetLastError() } {
                80 | 183 => RenameOutcome::Exists,
                2 | 3 | 5 | 32 | 33 => RenameOutcome::Denied,
                _ => RenameOutcome::Unknown,
            };
        }
        // The renamed file, by its own handle, is the new name inside the held folder, by
        // the folder's handle; anything else is reported as unconfirmed.
        let landed = match (handle_name(handle), handle_name(pin.handle.0)) {
            (Some(file), Some(folder)) => {
                same_name(&folder, &pin.name) && same_name(&file, &joined(&folder, name))
            }
            _ => false,
        };
        if landed {
            RenameOutcome::Moved
        } else {
            RenameOutcome::Unknown
        }
    }

    /// How [`create_in`] failed: the name is taken, the system refused before anything
    /// existed (or a mismatching creation was deleted again), or the outcome is unknown.
    pub enum CreateFailure {
        Exists,
        Denied,
        Unknown,
    }

    /// Creates the new file `name` (one bare component) inside the pinned folder: exclusive
    /// (`CREATE_NEW`, a link of that name counts as taken), held with read, write and delete
    /// access and shared for reading only, so nobody else can write, rename or delete it while
    /// held. The created handle must be a single-link regular file named `name` under the
    /// pinned folder's current name; otherwise it is deleted through its own handle.
    pub fn create_in(
        pin: &FolderPin,
        name: &[u16],
    ) -> Result<(std::fs::File, super::Identity), CreateFailure> {
        if !bare(name) {
            return Err(CreateFailure::Denied);
        }
        let mut path = joined(&pin.path, name);
        path.push(0);
        // SAFETY: `path` is a live NUL-terminated UTF-16 buffer without an interior NUL (a
        // bare name joined to the pinned folder's path); the security attributes and the
        // template are null ("none"); CREATE_NEW never opens or truncates an existing object.
        let raw = unsafe {
            CreateFileW(
                path.as_ptr(),
                GENERIC_READ | GENERIC_WRITE | DELETE,
                FILE_SHARE_READ,
                core::ptr::null(),
                CREATE_NEW,
                FILE_ATTRIBUTE_NORMAL | FILE_FLAG_OPEN_REPARSE_POINT,
                core::ptr::null_mut(),
            )
        };
        if raw.is_null() || raw as isize == -1 {
            // SAFETY: takes no arguments; reads this thread's last error.
            return Err(match unsafe { GetLastError() } {
                80 | 183 => CreateFailure::Exists,
                2 | 3 | 5 | 19 | 32 | 33 | 123 | 206 => CreateFailure::Denied,
                _ => CreateFailure::Unknown,
            });
        }
        let handle = Handle(raw);
        let checked = query(handle.0).filter(|(identity, attributes)| {
            identity.links == 1
                && attributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT) == 0
        });
        let placed = match (handle_name(handle.0), handle_name(pin.handle.0)) {
            (Some(file), Some(folder)) => {
                same_name(&folder, &pin.name) && same_name(&file, &joined(&pin.name, name))
            }
            _ => false,
        };
        match checked {
            Some((identity, _)) if placed => {
                use std::os::windows::io::FromRawHandle as _;
                // SAFETY: the handle is a valid file handle this call opened; `into_raw` gives
                // it up, and the `File` becomes its only owner and closes it.
                let file = unsafe { std::fs::File::from_raw_handle(handle.into_raw()) };
                Ok((file, identity))
            }
            _ if dispose(handle.0) => Err(CreateFailure::Denied),
            _ => Err(CreateFailure::Unknown),
        }
    }

    /// Deletes the file behind the open `handle` (DELETE access) when its last handle closes.
    pub fn dispose(handle: *mut c_void) -> bool {
        // `FILE_DISPOSITION_INFO`: one BOOLEAN, `DeleteFile`.
        let delete: u8 = 1;
        // SAFETY: the caller keeps the handle open with DELETE access; `delete` is a live
        // one-byte `FILE_DISPOSITION_INFO`, which the call only reads.
        unsafe {
            SetFileInformationByHandle(
                handle,
                FILE_DISPOSITION_INFO,
                (&delete as *const u8).cast(),
                1,
            ) != 0
        }
    }

    /// The calling thread's active window, if any.
    pub fn active_window() -> Option<isize> {
        // SAFETY: takes no arguments and returns a window handle by value.
        let window = unsafe { GetActiveWindow() };
        (!window.is_null()).then_some(window as isize)
    }

    /// See `super::choose`. Every text buffer is NUL-terminated and outlives the call.
    pub fn choose(
        owner: Option<isize>,
        title: &[u16],
        instruction: &[u16],
        content: &[u16],
        labels: &[Vec<u16>],
        default: usize,
        warning: bool,
    ) -> Option<usize> {
        // A window that closed meanwhile is not an owner.
        // SAFETY: `IsWindow` accepts any value and only reports whether it names a window.
        let parent = owner
            .map(|w| w as *mut c_void)
            .filter(|&w| unsafe { IsWindow(w) } != 0)
            .unwrap_or(core::ptr::null_mut());
        let buttons: Vec<TaskDialogButton> = labels
            .iter()
            .enumerate()
            .map(|(i, text)| TaskDialogButton {
                id: FIRST_ID + i as i32,
                text: text.as_ptr(),
            })
            .collect();
        let default_id = FIRST_ID + default.min(labels.len().saturating_sub(1)) as i32;
        let icon = if warning {
            TD_WARNING_ICON
        } else {
            TD_INFORMATION_ICON
        };
        let config = TaskDialogConfig {
            size: core::mem::size_of::<TaskDialogConfig>() as u32,
            parent,
            instance: core::ptr::null_mut(),
            flags: TDF_ALLOW_DIALOG_CANCELLATION
                | TDF_POSITION_RELATIVE_TO_WINDOW
                | TDF_SIZE_TO_CONTENT,
            common_buttons: 0,
            title: title.as_ptr(),
            main_icon: icon as *const u16,
            main_instruction: instruction.as_ptr(),
            content: content.as_ptr(),
            button_count: buttons.len() as u32,
            buttons: buttons.as_ptr(),
            default_button: default_id,
            radio_count: 0,
            radios: core::ptr::null(),
            default_radio: 0,
            verification: core::ptr::null(),
            expanded_information: core::ptr::null(),
            expanded_control: core::ptr::null(),
            collapsed_control: core::ptr::null(),
            footer_icon: core::ptr::null(),
            footer: core::ptr::null(),
            callback: core::ptr::null(),
            callback_data: 0,
            width: 0,
        };
        let mut pressed: i32 = 0;
        // SAFETY: `config` and `buttons` are live locals of the packed `commctrl.h` layouts;
        // every string they point to is a NUL-terminated buffer borrowed for this call; the
        // instance is null (no resource strings are used); only the pressed button is
        // written back, to a live local; the radio and verification outputs are null.
        let result = unsafe {
            TaskDialogIndirect(
                &config,
                &mut pressed,
                core::ptr::null_mut(),
                core::ptr::null_mut(),
            )
        };
        // Escape, the close button and any failure answer none of the buttons.
        let index = usize::try_from(pressed.checked_sub(FIRST_ID)?).ok()?;
        (result >= 0 && index < labels.len()).then_some(index)
    }

    /// Milliseconds between 1601-01-01 and 1970-01-01.
    const EPOCH_1601_MS: i64 = 11_644_473_600_000;

    pub fn local_hour_minute(epoch_ms: f64) -> Option<(u16, u16)> {
        if !epoch_ms.is_finite() {
            return None;
        }
        let ticks = (epoch_ms as i64)
            .checked_add(EPOCH_1601_MS)?
            .checked_mul(10_000)?;
        let ticks = u64::try_from(ticks).ok()?;
        let file_time = FileTime {
            low: ticks as u32,
            high: (ticks >> 32) as u32,
        };
        let (mut utc, mut local) = (SystemTime::default(), SystemTime::default());
        // SAFETY: both pointers are live, aligned locals of the documented `#[repr(C)]`
        // layouts; the call reads the first and writes the second.
        if unsafe { FileTimeToSystemTime(&file_time, &mut utc) } == 0 {
            return None;
        }
        // SAFETY: a null time zone selects the current one; `utc` is read and `local` is
        // written, both live, aligned locals of the `SYSTEMTIME` layout.
        if unsafe { SystemTimeToTzSpecificLocalTime(core::ptr::null(), &utc, &mut local) } == 0 {
            return None;
        }
        Some((local.hour, local.minute))
    }

    pub fn portuguese_ui() -> bool {
        // SAFETY: takes no arguments and returns a LANGID by value.
        let lang = unsafe { GetUserDefaultUILanguage() };
        lang & 0x3ff == LANG_PORTUGUESE
    }

    pub fn reduced_motion() -> bool {
        let mut enabled: i32 = 1;
        // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL (i32) to the pointer, which is a
        // live, aligned local; no other argument is a pointer.
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                (&mut enabled as *mut i32).cast(),
                0,
            )
        };
        ok != 0 && enabled == 0
    }
}

/// The native identity of a file system object (`BY_HANDLE_FILE_INFORMATION`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identity {
    pub volume_serial: u32,
    /// `nFileIndexHigh:nFileIndexLow`.
    pub file_index: u64,
    /// `ftCreationTime` in 100 ns intervals since 1601-01-01 UTC.
    pub creation_time: u64,
    /// `nNumberOfLinks`.
    pub links: u32,
}

/// `path` as the NUL-terminated UTF-16 the wide API reads, or `None` when it holds an
/// interior NUL. The Explorer passes verbatim paths (`\\?\C:\...`), which are used exactly as
/// given (never prefixed twice). Any other drive path long enough to reach `MAX_PATH` takes
/// the `\\?\` prefix, as the standard library does.
fn wide_path(path: &str) -> Option<Vec<u16>> {
    if path.contains('\0') {
        return None;
    }
    let bytes = path.as_bytes();
    let drive = bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && &bytes[1..3] == b":\\";
    let mut wide: Vec<u16> = Vec::with_capacity(path.len() + 5);
    if drive && !path.starts_with(r"\\?\") && path.encode_utf16().count() >= 248 {
        wide.extend(r"\\?\".encode_utf16());
    }
    wide.extend(path.encode_utf16());
    wide.push(0);
    Some(wide)
}

/// The identity of the object at `path`, opened as itself (a link or junction is not
/// followed) and without any access right; `None` when it cannot be queried.
pub fn file_identity(path: &str) -> Option<Identity> {
    let wide = wide_path(path)?;
    #[cfg(windows)]
    {
        windows::file_identity(&wide)
    }
    #[cfg(not(windows))]
    {
        let _ = wide;
        None
    }
}

/// The identity of a file the host opened (`fstat`): the same fields as [`file_identity`],
/// read from the handle itself, so a path replaced after the open cannot answer for it.
pub fn handle_identity(file: &std::fs::File) -> Option<Identity> {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle as _;
        windows::handle_identity(file.as_raw_handle())
    }
    #[cfg(not(windows))]
    {
        let _ = file;
        None
    }
}

/// The identity, attributes and change time of a file system object: the witness the
/// remembered-project file compares on its path and on its open handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp {
    pub identity: Identity,
    /// `FILE_ATTRIBUTE_*`.
    pub attributes: u32,
    /// `FILE_BASIC_INFO.ChangeTime`: any metadata or content change moves it.
    pub change_time: u64,
}

/// The [`Stamp`] of the object at `path`, opened as itself without any access right.
pub fn file_stamp(path: &str) -> Option<Stamp> {
    let wide = wide_path(path)?;
    #[cfg(windows)]
    {
        windows::file_stamp(&wide)
    }
    #[cfg(not(windows))]
    {
        let _ = wide;
        None
    }
}

/// The [`Stamp`] of a file the host opened, read from the handle itself.
pub fn handle_stamp(file: &std::fs::File) -> Option<Stamp> {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle as _;
        windows::handle_stamp(file.as_raw_handle())
    }
    #[cfg(not(windows))]
    {
        let _ = file;
        None
    }
}

/// A folder held open as itself for the duration of a write: while held it cannot be
/// renamed, moved or deleted, and a rename's source and destination are checked against it.
pub struct FolderPin {
    #[cfg(windows)]
    inner: windows::FolderPin,
}

/// Holds the folder at `path` (a verbatim path) open without following a link, provided it
/// is a plain directory (not a reparse point) with identity `expected` (same volume, index
/// and creation time), checked on the held handle.
pub fn pin_folder(path: &str, expected: Identity) -> Option<FolderPin> {
    let wide = wide_path(path)?;
    #[cfg(windows)]
    {
        windows::pin_folder(&wide, expected).map(|inner| FolderPin { inner })
    }
    #[cfg(not(windows))]
    {
        let _ = (wide, expected);
        None
    }
}

/// How [`rename_no_replace`] ended, classified like the reference's rename helper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenameOutcome {
    /// Renamed.
    Moved,
    /// The destination name exists (`ERROR_FILE_EXISTS`, `ERROR_ALREADY_EXISTS`): nothing
    /// was replaced.
    Exists,
    /// Refused before anything changed: a new name that is not one bare component, a source
    /// outside the pinned folder, a source that could not be opened for the rename or is no
    /// longer the expected single-link regular file, or the system denied the rename (not
    /// found, access denied, sharing or lock violation).
    Denied,
    /// Any other failure: the outcome cannot be confirmed.
    Unknown,
}

/// Renames the file at `source` (a verbatim path directly inside the pinned folder) to the
/// bare `name` in that same folder, without ever replacing an existing name, and only while
/// `source` is still the file with identity `expected` (same volume, index and creation
/// time, one link, not a directory or reparse point). The source's identity and its name
/// under the pinned folder are checked on the very handle that is renamed; the destination
/// path is the pinned folder's own path plus the bare name, and the renamed handle must end
/// up under the pinned folder's current name (else the outcome is [`RenameOutcome::Unknown`]).
pub fn rename_no_replace(
    pin: &FolderPin,
    source: &str,
    name: &str,
    expected: Identity,
) -> RenameOutcome {
    let Some(source) = wide_path(source) else {
        return RenameOutcome::Denied;
    };
    let name: Vec<u16> = name.encode_utf16().collect();
    #[cfg(windows)]
    {
        windows::rename_in(&pin.inner, &source, &name, expected, false)
    }
    #[cfg(not(windows))]
    {
        let _ = (pin, source, name, expected);
        RenameOutcome::Denied
    }
}

/// How [`create_in`] failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreateOutcome {
    /// The name is taken (also by a link): nothing was created.
    Exists,
    /// Refused before anything existed, or a creation that was not the expected file was
    /// deleted again through its own handle.
    Denied,
    /// The outcome cannot be confirmed.
    Unknown,
}

/// A new file this host created inside a pinned folder and still holds: read, write and
/// delete access, shared for reading only, so while it is held nobody else can write,
/// rename or delete it. Dropped before [`PinnedFile::keep`] or a rename that may have
/// happened, it is deleted through its own handle (never by path).
pub struct PinnedFile {
    file: Option<std::fs::File>,
    identity: Identity,
    name: String,
    keep: bool,
}

impl PinnedFile {
    pub fn identity(&self) -> Identity {
        self.identity
    }

    /// The open file (`None` only after [`PinnedFile::close`]).
    pub fn file(&mut self) -> Option<&mut std::fs::File> {
        self.file.as_mut()
    }

    /// Keeps the file: dropping it then only closes the handle.
    pub fn keep(&mut self) {
        self.keep = true;
    }

    /// Closes the handle (the file is kept or deleted as [`Drop`] decides).
    pub fn close(mut self) {
        self.release();
    }

    /// Deletes the file through its handle (unless it was kept) and closes it; whether the
    /// file is gone.
    pub fn discard(mut self) -> bool {
        !self.keep && self.release()
    }

    /// Closes the handle, deleting the file first unless it is kept; whether a delete that
    /// was due succeeded (`true` when none was due).
    fn release(&mut self) -> bool {
        let Some(file) = self.file.take() else {
            return true;
        };
        #[cfg(windows)]
        let deleted = self.keep || {
            use std::os::windows::io::AsRawHandle as _;
            windows::dispose(file.as_raw_handle())
        };
        #[cfg(not(windows))]
        let deleted = self.keep;
        drop(file);
        deleted
    }

    /// Renames this file, which must still be directly inside the pinned folder under the
    /// name it was created with, to the bare `name` there, replacing an existing file of that
    /// name (a save's replacement of its target, the reference's `fs.rename`). The checks of
    /// [`rename_no_replace`] run on this very handle. Once the rename may have happened the
    /// file is kept (it may be the target now). A read-only or busy target refuses
    /// (`Denied`): nothing was replaced.
    pub fn rename_replace(&mut self, pin: &FolderPin, name: &str) -> RenameOutcome {
        let Some(file) = self.file.as_ref() else {
            return RenameOutcome::Denied;
        };
        let name: Vec<u16> = name.encode_utf16().collect();
        let base: Vec<u16> = self.name.encode_utf16().collect();
        #[cfg(windows)]
        let outcome = {
            use std::os::windows::io::AsRawHandle as _;
            windows::rename_checked(
                &pin.inner,
                file.as_raw_handle(),
                &base,
                &name,
                self.identity,
                true,
            )
        };
        #[cfg(not(windows))]
        let outcome = {
            let _ = (pin, file, name, base);
            RenameOutcome::Denied
        };
        if !matches!(outcome, RenameOutcome::Denied | RenameOutcome::Exists) {
            self.keep = true;
        }
        outcome
    }
}

impl Drop for PinnedFile {
    fn drop(&mut self) {
        self.release();
    }
}

/// Creates the new file `name` (one bare component) inside the pinned folder, exclusively
/// (a link of that name counts as taken), and holds it as a [`PinnedFile`]. The created
/// handle must be a single-link regular file named `name` under the pinned folder's current
/// name; otherwise it is deleted again through its own handle ([`CreateOutcome::Denied`]).
pub fn create_in(pin: &FolderPin, name: &str) -> Result<PinnedFile, CreateOutcome> {
    let wide: Vec<u16> = name.encode_utf16().collect();
    #[cfg(windows)]
    {
        match windows::create_in(&pin.inner, &wide) {
            Ok((file, identity)) => Ok(PinnedFile {
                file: Some(file),
                identity,
                name: name.to_owned(),
                keep: false,
            }),
            Err(windows::CreateFailure::Exists) => Err(CreateOutcome::Exists),
            Err(windows::CreateFailure::Denied) => Err(CreateOutcome::Denied),
            Err(windows::CreateFailure::Unknown) => Err(CreateOutcome::Unknown),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (pin, wide);
        Err(CreateOutcome::Denied)
    }
}

/// The UI thread's active window (the app window while the user works in it), the owner of
/// the restore consent. GPUI does not expose its window handle without a new dependency, so
/// the host captures this on the UI thread when the action starts.
pub fn active_window() -> Option<isize> {
    #[cfg(windows)]
    {
        windows::active_window()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// NUL-terminated UTF-16 dialog text (an interior NUL would end the text early; it is
/// dropped instead).
fn wide_text(text: &str) -> Vec<u16> {
    text.encode_utf16()
        .filter(|&unit| unit != 0)
        .chain(std::iter::once(0))
        .collect()
}

/// A modal task dialog owned by `owner` (disabled while it shows) with the window `title`,
/// the main `instruction`, the `content`, and two buttons, `yes` and `no`, where `no` is the
/// default and Escape or closing answers it. Blocks until the dialog closes: call it on a
/// thread of its own, never on the UI thread. True only for `yes`.
pub fn confirm(
    owner: Option<isize>,
    title: &str,
    instruction: &str,
    content: &str,
    yes: &str,
    no: &str,
) -> bool {
    choose(owner, title, instruction, content, &[yes, no], 1, false) == Some(0)
}

/// A modal task dialog owned by `owner` with the window `title`, the main `instruction`,
/// the `content` and one button per label, `default` focused (the reference's `defaultId`),
/// with the warning icon when `warning` (Electron's `type: 'warning'`), else the information
/// icon. Blocks until the dialog closes: call it on a thread of its own, never on the UI
/// thread. The pressed button's index; `None` for Escape, the close button or a failure
/// (the caller answers its `cancelId`).
pub fn choose(
    owner: Option<isize>,
    title: &str,
    instruction: &str,
    content: &str,
    labels: &[&str],
    default: usize,
    warning: bool,
) -> Option<usize> {
    if labels.is_empty() {
        return None;
    }
    #[cfg(windows)]
    {
        let labels: Vec<Vec<u16>> = labels.iter().map(|l| wide_text(l)).collect();
        windows::choose(
            owner,
            &wide_text(title),
            &wide_text(instruction),
            &wide_text(content),
            &labels,
            default,
            warning,
        )
    }
    #[cfg(not(windows))]
    {
        let _ = (
            owner,
            wide_text(title),
            instruction,
            content,
            default,
            warning,
        );
        None
    }
}

/// True when the Windows display language is Portuguese.
pub fn portuguese_ui() -> bool {
    #[cfg(windows)]
    {
        windows::portuguese_ui()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// The local wall-clock hour and minute of an instant (milliseconds since 1970 UTC), under
/// the current time-zone rules; `None` off Windows or when the instant cannot be converted.
pub fn local_hour_minute(epoch_ms: f64) -> Option<(u16, u16)> {
    #[cfg(windows)]
    {
        windows::local_hour_minute(epoch_ms)
    }
    #[cfg(not(windows))]
    {
        let _ = epoch_ms;
        None
    }
}

/// True when the OS asks applications to reduce motion.
pub fn reduced_motion() -> bool {
    #[cfg(windows)]
    {
        windows::reduced_motion()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(test)]
mod identity_tests {
    use super::*;

    #[test]
    fn wide_paths_end_in_nul_and_refuse_interior_nuls() {
        assert_eq!(wide_path("C:\\a"), Some("C:\\a\0".encode_utf16().collect()));
        assert_eq!(wide_path("C:\\a\0b"), None);
        let long = format!("C:\\{}", "a".repeat(300));
        let wide = wide_path(&long).unwrap();
        assert!(wide.starts_with(&r"\\?\C:\".encode_utf16().collect::<Vec<_>>()));
        assert_eq!(wide.last(), Some(&0));
        // Verbatim input is kept as it is, long or short.
        let verbatim = format!(r"\\?\{long}");
        let wide = wide_path(&verbatim).unwrap();
        assert_eq!(wide.len(), verbatim.encode_utf16().count() + 1);
        assert!(!wide.starts_with(&r"\\?\\\?\".encode_utf16().collect::<Vec<_>>()));
        assert_eq!(
            wide_path(r"\\?\C:\a"),
            Some("\\\\?\\C:\\a\0".encode_utf16().collect())
        );
    }

    #[cfg(windows)]
    #[test]
    fn identity_is_stable_and_missing_objects_have_none() {
        let dir = std::env::temp_dir();
        let dir = dir.to_str().expect("temp path").trim_end_matches('\\');
        let a = file_identity(dir).expect("temp identity");
        assert_eq!(file_identity(dir), Some(a));
        assert!(a.links >= 1);
        let missing = format!("{dir}\\geppio-identity-missing-7f3a");
        assert_eq!(file_identity(&missing), None);
    }

    /// A disposable folder under the canonical temp folder. A junction made inside is
    /// unlinked with `rmdir` (never a recursive delete through it) before the folder itself
    /// is removed; if one cannot be unlinked, everything is left in place.
    #[cfg(windows)]
    struct Scratch {
        root: std::path::PathBuf,
        junctions: Vec<std::path::PathBuf>,
    }

    #[cfg(windows)]
    impl Scratch {
        fn new(tag: &str) -> Self {
            let unique = format!(
                "geppio-platform-{tag}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0)
            );
            let root = std::fs::canonicalize(std::env::temp_dir())
                .expect("temp")
                .join(unique);
            std::fs::create_dir(&root).expect("scratch");
            Self {
                root,
                junctions: Vec::new(),
            }
        }
        /// The verbatim spelling of a child (canonical paths already carry the prefix).
        fn path(&self, name: &str) -> String {
            self.root.join(name).to_str().expect("unicode").to_owned()
        }
        /// `mklink /J link target`, both relative to the scratch folder.
        fn junction(&mut self, link: &str, target: &str) -> bool {
            let plain = |p: std::path::PathBuf| {
                let text = p.to_str().expect("unicode").to_owned();
                text.strip_prefix(r"\\?\")
                    .map(str::to_owned)
                    .unwrap_or(text)
            };
            let (link, target) = (self.root.join(link), self.root.join(target));
            let made = std::process::Command::new("cmd")
                .args(["/c", "mklink", "/J"])
                .arg(plain(link.clone()))
                .arg(plain(target))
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
                let text = link.to_str().unwrap_or_default();
                let plain = text.strip_prefix(r"\\?\").unwrap_or(text).to_owned();
                let _ = std::process::Command::new("cmd")
                    .args(["/c", "rmdir"])
                    .arg(plain)
                    .status();
                if std::fs::symlink_metadata(&link).is_ok() {
                    // The junction is still there: leave everything rather than recurse.
                    return;
                }
            }
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    #[cfg(windows)]
    #[test]
    fn renames_never_replace_and_check_the_identity_on_the_handle() {
        let scratch = Scratch::new("rename");
        let folder = scratch.root.to_str().expect("unicode").to_owned();
        let (a, b, c) = (
            scratch.path("a.txt"),
            scratch.path("b.txt"),
            scratch.path("c.txt"),
        );
        std::fs::write(&a, b"a").unwrap();
        std::fs::write(&b, b"b").unwrap();
        let file = std::fs::File::open(&a).unwrap();
        let id = handle_identity(&file).expect("handle identity");
        let stamp = handle_stamp(&file).expect("handle stamp");
        drop(file);
        assert_eq!(file_identity(&a), Some(id));
        assert_eq!(file_stamp(&a), Some(stamp));
        let pin = pin_folder(&folder, file_identity(&folder).unwrap()).expect("pin");
        // An existing destination is never replaced, in any case.
        assert_eq!(
            rename_no_replace(&pin, &a, "b.txt", id),
            RenameOutcome::Exists
        );
        assert_eq!(
            rename_no_replace(&pin, &a, "B.TXT", id),
            RenameOutcome::Exists
        );
        assert_eq!(std::fs::read(&b).unwrap(), b"b");
        // Another file's identity is refused before anything changes.
        let other = file_identity(&b).unwrap();
        assert_eq!(
            rename_no_replace(&pin, &a, "c.txt", other),
            RenameOutcome::Denied
        );
        assert!(std::fs::symlink_metadata(&c).is_err());
        // The new name is one bare component.
        for name in [
            "",
            ".",
            "..",
            r"sub\x.txt",
            "sub/x.txt",
            "x:stream",
            r"..\x.txt",
        ] {
            assert_eq!(
                rename_no_replace(&pin, &a, name, id),
                RenameOutcome::Denied,
                "{name}"
            );
        }
        assert_eq!(
            rename_no_replace(&pin, &a, "c.txt", id),
            RenameOutcome::Moved
        );
        assert!(std::fs::symlink_metadata(&a).is_err());
        assert_eq!(file_identity(&c), Some(id));
        assert_eq!(
            rename_no_replace(&pin, &a, "d.txt", id),
            RenameOutcome::Denied
        );
        // A hard-linked file is not renamed.
        let link = scratch.path("link.txt");
        if std::fs::hard_link(&c, &link).is_ok() {
            let linked = file_identity(&c).unwrap();
            assert_eq!(linked.links, 2);
            assert_eq!(
                rename_no_replace(&pin, &c, "d.txt", linked),
                RenameOutcome::Denied
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn pinned_files_are_exclusive_held_and_deleted_through_their_handle() {
        use std::io::Write as _;
        let scratch = Scratch::new("pinned");
        let folder = scratch.root.to_str().expect("unicode").to_owned();
        let target = scratch.path("alvo.txt");
        std::fs::write(&target, b"antigo").unwrap();
        let pin = pin_folder(&folder, file_identity(&folder).unwrap()).expect("pin");
        // An existing name is never opened; a name that is not one bare component refuses.
        assert_eq!(
            create_in(&pin, "alvo.txt").err(),
            Some(CreateOutcome::Exists)
        );
        for name in ["", "..", r"sub\x.tmp", "x:stream"] {
            assert_eq!(
                create_in(&pin, name).err(),
                Some(CreateOutcome::Denied),
                "{name}"
            );
        }
        // Dropped before it is kept: deleted through its handle.
        let temporary = scratch.path("t1.tmp");
        let mut staged = create_in(&pin, "t1.tmp").expect("create");
        staged.file().unwrap().write_all(b"novo").unwrap();
        assert_eq!(staged.identity().links, 1);
        // While held, nobody else can write, rename or delete it.
        assert!(
            std::fs::OpenOptions::new()
                .write(true)
                .open(&temporary)
                .is_err()
        );
        assert!(std::fs::rename(&temporary, scratch.path("t2.tmp")).is_err());
        assert_eq!(std::fs::read(&temporary).unwrap(), b"novo");
        drop(staged);
        assert!(std::fs::symlink_metadata(&temporary).is_err());
        // Renamed over the target through its own handle: the target is replaced and kept.
        let mut staged = create_in(&pin, "t3.tmp").expect("create");
        staged.file().unwrap().write_all(b"novo").unwrap();
        let identity = staged.identity();
        assert_eq!(
            staged.rename_replace(&pin, "alvo.txt"),
            RenameOutcome::Moved
        );
        staged.close();
        assert_eq!(std::fs::read(&target).unwrap(), b"novo");
        assert_eq!(file_identity(&target), Some(identity));
        assert!(std::fs::symlink_metadata(scratch.path("t3.tmp")).is_err());
        // A read-only target refuses; the temporary is then deleted when dropped.
        let mut permissions = std::fs::metadata(&target).unwrap().permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&target, permissions.clone()).unwrap();
        let mut staged = create_in(&pin, "t4.tmp").expect("create");
        assert_eq!(
            staged.rename_replace(&pin, "alvo.txt"),
            RenameOutcome::Denied
        );
        drop(staged);
        assert!(std::fs::symlink_metadata(scratch.path("t4.tmp")).is_err());
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        std::fs::set_permissions(&target, permissions).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"novo");
        // A kept file stays.
        let mut kept = create_in(&pin, "novo.md").expect("create");
        kept.keep();
        kept.close();
        assert!(std::fs::symlink_metadata(scratch.path("novo.md")).is_ok());
    }

    /// The rename lands in the pinned folder; a source outside it is refused; a folder
    /// swapped for a junction (or another folder) behind the same path is never pinned.
    #[cfg(windows)]
    #[test]
    fn renames_resolve_against_the_verified_parent_only() {
        let mut scratch = Scratch::new("parent");
        let (real, other) = (scratch.path("real"), scratch.path("other"));
        std::fs::create_dir(&real).unwrap();
        std::fs::create_dir(&other).unwrap();
        let (a, outside) = (scratch.path(r"real\a.txt"), scratch.path(r"other\o.txt"));
        std::fs::write(&a, b"a").unwrap();
        std::fs::write(&outside, b"o").unwrap();
        let (real_id, a_id) = (file_identity(&real).unwrap(), file_identity(&a).unwrap());
        let outside_id = file_identity(&outside).unwrap();
        let pin = pin_folder(&real, real_id).expect("pin");
        // A pinned folder cannot be renamed away meanwhile.
        assert!(std::fs::rename(&real, scratch.path("moved")).is_err());
        assert_eq!(
            rename_no_replace(&pin, &outside, "x.txt", outside_id),
            RenameOutcome::Denied
        );
        assert_eq!(
            rename_no_replace(&pin, &a, "b.txt", a_id),
            RenameOutcome::Moved
        );
        assert_eq!(
            std::fs::read(scratch.path(r"real\b.txt")).ok(),
            Some(b"a".to_vec())
        );
        assert!(std::fs::symlink_metadata(scratch.path(r"other\b.txt")).is_err());
        drop(pin);
        // Another identity at the path is refused.
        assert!(pin_folder(&other, real_id).is_none());
        // The folder swapped for a junction to another folder.
        std::fs::rename(&real, scratch.path("real-old")).unwrap();
        if scratch.junction("real", "other") {
            assert!(pin_folder(&real, real_id).is_none());
            let other_id = file_identity(&other).unwrap();
            assert!(pin_folder(&real, other_id).is_none());
        }
    }
}
