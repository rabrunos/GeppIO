//! The host's only native calls, all read-only queries:
//! - the Windows "Animation effects" setting, which Chromium maps to `prefers-reduced-motion`;
//! - the user's display language (`GetUserDefaultUILanguage`), which stands in for the
//!   browser language of the reference's "Idioma do navegador";
//! - the local wall-clock hour and minute of an instant (`SystemTimeToTzSpecificLocalTime`
//!   with the current time-zone rules), for the notification times that `Intl` formats in the
//!   reference;
//! - the identity of a file system object ([`file_identity`]: volume serial number, file
//!   index, creation time and hard link count), which the Explorer's navigation grant freezes
//!   and compares like the reference's `lstat` `dev`/`ino`/`birthtimeNs`.
//!
//! One piece of user-derived input crosses the boundary: the path given to [`file_identity`],
//! a folder the user picked or an entry the Explorer listed below it, in the verbatim
//! `\\?\C:\...` form the host uses for every Explorer call. It becomes a NUL-terminated
//! UTF-16 buffer (a path with an interior NUL is refused before any call) and is opened
//! with `CreateFileW(path, 0, FILE_SHARE_READ | FILE_SHARE_WRITE |
//! FILE_SHARE_DELETE, null, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS |
//! FILE_FLAG_OPEN_REPARSE_POINT, null)`: no read, write or delete right is requested, nothing
//! is created or truncated, a link or junction is opened as itself rather than followed, and
//! sharing leaves every right to other processes. The one handle is queried with
//! `GetFileInformationByHandle` and always closed by its guard (`CloseHandle`), on success
//! and on failure. Every other buffer is a fixed-size struct on the caller's stack, and the
//! results are plain values.
#[cfg(windows)]
#[allow(unsafe_code)]
mod windows {
    use core::ffi::c_void;

    const SPI_GETCLIENTAREAANIMATION: u32 = 0x1042;
    const LANG_PORTUGUESE: u16 = 0x16;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn SystemParametersInfoW(action: u32, param: u32, value: *mut c_void, win_ini: u32) -> i32;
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
        fn CloseHandle(handle: *mut c_void) -> i32;
        fn GetUserDefaultUILanguage() -> u16;
        fn FileTimeToSystemTime(file_time: *const FileTime, system_time: *mut SystemTime) -> i32;
        fn SystemTimeToTzSpecificLocalTime(
            time_zone: *const c_void,
            universal: *const SystemTime,
            local: *mut SystemTime,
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

    const FILE_SHARE_READ: u32 = 0x1;
    const FILE_SHARE_WRITE: u32 = 0x2;
    const FILE_SHARE_DELETE: u32 = 0x4;
    const OPEN_EXISTING: u32 = 3;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;

    /// An open handle, closed when dropped whatever path the query took.
    struct Handle(*mut c_void);

    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: the handle came from a successful `CreateFileW` and is closed exactly
            // once, here.
            unsafe { CloseHandle(self.0) };
        }
    }

    /// `wide` is NUL-terminated without an interior NUL (see `super::wide_path`).
    pub fn file_identity(wide: &[u16]) -> Option<super::Identity> {
        if wide.last() != Some(&0) || wide[..wide.len() - 1].contains(&0) {
            return None;
        }
        // SAFETY: `wide` is a live NUL-terminated UTF-16 buffer; the security attributes and
        // the template are null ("none"); no access right is requested and OPEN_EXISTING
        // never creates or truncates.
        let raw = unsafe {
            CreateFileW(
                wide.as_ptr(),
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                core::ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                core::ptr::null_mut(),
            )
        };
        // `INVALID_HANDLE_VALUE` is -1; a null handle is never valid either.
        if raw.is_null() || raw as isize == -1 {
            return None;
        }
        let handle = Handle(raw);
        let mut info = ByHandleFileInformation::default();
        // SAFETY: the handle is open; `info` is a live, aligned local of the documented
        // `#[repr(C)]` layout, which the call fills.
        let ok = unsafe { GetFileInformationByHandle(handle.0, &mut info) } != 0;
        drop(handle);
        ok.then(|| super::Identity {
            volume_serial: info.volume_serial_number,
            file_index: (u64::from(info.file_index_high) << 32) | u64::from(info.file_index_low),
            creation_time: (u64::from(info.creation_time.high) << 32)
                | u64::from(info.creation_time.low),
            links: info.number_of_links,
        })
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
}
