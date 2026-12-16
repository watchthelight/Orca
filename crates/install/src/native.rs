// <wtl> project: orca | file: crates/install/src/native.rs | author: watchthelight </wtl>
//! Win32 operations with no overwrite and a Start menu link for this account.
#![allow(unsafe_code)]

use std::ffi::OsString;
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use windows::Win32::Storage::FileSystem::{CopyFileW, MOVE_FILE_FLAGS, MoveFileExW};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize, IPersistFile, STGM_READ,
};
use windows::Win32::System::Diagnostics::Debug::{GetErrorMode, SEM_NOGPFAULTERRORBOX};
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Programs, IShellLinkW, KF_FLAG_DEFAULT, SHGetKnownFolderPath,
    SLGP_RAWPATH, ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
use windows::core::{HSTRING, Interface, Result, w};

pub fn report(error: &str) {
    // SAFETY: reads this process's error mode. Respect an unattended caller.
    if unsafe { GetErrorMode() } & SEM_NOGPFAULTERRORBOX.0 != 0 {
        eprintln!("{error}");
        return;
    }
    // SAFETY: both strings live through the call. No window exists yet.
    unsafe {
        MessageBoxW(None, &HSTRING::from(error), w!("Orca"), MB_OK | MB_ICONERROR);
    }
}

pub fn programs() -> Result<PathBuf> {
    folder(&FOLDERID_Programs)
}

pub fn desktop() -> Result<PathBuf> {
    folder(&FOLDERID_Desktop)
}

fn folder(id: &windows::core::GUID) -> Result<PathBuf> {
    // SAFETY: Windows allocates the terminated folder name. Copy it before freeing it.
    unsafe {
        let path = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None)?;
        let owned = path.to_hstring();
        CoTaskMemFree(Some(path.as_ptr().cast()));
        Ok(PathBuf::from(owned.to_os_string()))
    }
}

/// No REPLACE_EXISTING or COPY_ALLOWED. A cross-volume move must leave the source
/// alone until the new process has started.
pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
    // SAFETY: these are terminated names of files owned by the caller.
    unsafe { MoveFileExW(&HSTRING::from(from), &HSTRING::from(to), MOVE_FILE_FLAGS(0)) }
        .map_err(|error| io::Error::from_raw_os_error(error.code().0 & 0xffff))
}

pub fn copy(from: &Path, to: &Path) -> io::Result<()> {
    // SAFETY: both strings live through the call. Fail if the destination exists.
    unsafe { CopyFileW(&HSTRING::from(from), &HSTRING::from(to), true) }
        .map_err(|error| io::Error::from_raw_os_error(error.code().0 & 0xffff))
}

fn with_link<T>(use_link: impl FnOnce(IShellLinkW, IPersistFile) -> Result<T>) -> Result<T> {
    // SAFETY: this runs before Tauri starts. Release both interfaces on their creating
    // thread before balancing each successful initialization, including S_FALSE.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let result = (|| {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            let file = link.cast()?;
            use_link(link, file)
        })();
        CoUninitialize();
        result
    }
}

pub fn shortcut(path: &Path, program: &Path, directory: &Path) -> Result<()> {
    // SAFETY: COM is initialized and all strings are valid through each call.
    with_link(|link, file| unsafe {
        link.SetPath(&HSTRING::from(program))?;
        link.SetWorkingDirectory(&HSTRING::from(directory))?;
        file.Save(&HSTRING::from(path), true)
    })
}

pub fn points_to(path: &Path, program: &Path) -> Result<bool> {
    // SAFETY: GetPath takes the buffer length from the slice. No find data requested.
    with_link(|link, file| unsafe {
        file.Load(&HSTRING::from(path), STGM_READ)?;
        let mut target = vec![0u16; 32768];
        link.GetPath(&mut target, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)?;
        let end = target.iter().position(|c| *c == 0).unwrap_or(target.len());
        Ok(same_file(&PathBuf::from(OsString::from_wide(&target[..end])), program))
    })
}

/// A link keeps the long name of its target. The program can be known by a short (8.3) name
/// or in another case: the temp folder of a CI runner is `RUNNER~1`, and a profile folder can
/// be. Compare what the two names resolve to. A name that resolves to nothing equals only
/// itself.
fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}
