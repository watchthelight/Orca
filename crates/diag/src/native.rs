// <wtl> project: orca | file: crates/diag/src/native.rs | author: watchthelight </wtl>
//! The filter Windows calls when an exception in this process is handled nowhere, just before
//! it ends the process.
//!
//! The process is failing when this runs, and its heap may be what failed. So the filter does
//! not allocate: the note is formatted into a buffer on the stack, the file name was worked out
//! when the filter was installed, and the file is written with two system calls. It notes the
//! exception code and the module and offset of the address it happened at, which is enough to
//! find the place in a build of the same version, and nothing from the process's memory.
//! Then it lets Windows go on as it would have, so Windows Error Reporting still sees the end.
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::fmt::Write;
use std::path::Path;
use std::sync::OnceLock;

use windows::Win32::Foundation::{CloseHandle, GENERIC_WRITE, HMODULE};
use windows::Win32::Storage::FileSystem::{
    CREATE_ALWAYS, CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_NONE, WriteFile,
};
use windows::Win32::System::Diagnostics::Debug::{EXCEPTION_POINTERS, SetUnhandledExceptionFilter};
use windows::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    GetModuleFileNameW, GetModuleHandleExW,
};
use windows::core::PCWSTR;

/// `EXCEPTION_CONTINUE_SEARCH`: Windows goes on to end the process as it would have.
const CONTINUE_SEARCH: i32 = 0;

/// The note's file, as a wide string ending in a zero, made when the filter is installed.
static PATH: OnceLock<Vec<u16>> = OnceLock::new();
/// Taken the first time the filter runs, so a fault inside it cannot write twice.
static ONCE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn install(folder: &Path) {
    let name = folder.join(format!("crash-{}-native.txt", crate::unix_ms()));
    let mut wide: Vec<u16> = name.as_os_str().to_string_lossy().encode_utf16().collect();
    wide.push(0);
    if PATH.set(wide).is_ok() {
        // SAFETY: `filter` has the signature Windows calls and only reads what it is handed.
        unsafe {
            SetUnhandledExceptionFilter(Some(filter));
        }
    }
}

/// A fixed buffer that `write!` fills without allocating. What does not fit is dropped.
struct Buffer {
    bytes: [u8; 1024],
    used: usize,
}

impl Write for Buffer {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        let room = self.bytes.len() - self.used;
        let take = text.len().min(room);
        self.bytes[self.used..self.used + take].copy_from_slice(&text.as_bytes()[..take]);
        self.used += take;
        Ok(())
    }
}

/// Writes the file name of the module that holds `address`, and the offset into it.
fn module_of(buffer: &mut Buffer, address: *const c_void) {
    let mut module = HMODULE::default();
    // SAFETY: with FROM_ADDRESS the "name" is read as an address and not dereferenced, and
    // UNCHANGED_REFCOUNT takes no reference that would need giving back.
    let found = unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            PCWSTR(address.cast()),
            &raw mut module,
        )
    };
    if found.is_err() {
        let _ = writeln!(buffer, "module: none, address {address:p}");
        return;
    }
    let mut path = [0u16; 260];
    // SAFETY: the buffer is ours and its length is passed with it.
    let length = unsafe { GetModuleFileNameW(Some(module), &mut path) } as usize;
    let path = &path[..length.min(path.len())];
    // Only the file's own name: the folder could name the account.
    let start = path.iter().rposition(|unit| *unit == u16::from(b'\\')).map_or(0, |at| at + 1);
    let _ = buffer.write_str("module: ");
    for character in char::decode_utf16(path[start..].iter().copied()) {
        let _ = buffer.write_char(character.unwrap_or('?'));
    }
    let offset = (address as usize).wrapping_sub(module.0 as usize);
    let _ = writeln!(buffer, " + {offset:#x}");
}

unsafe extern "system" fn filter(pointers: *const EXCEPTION_POINTERS) -> i32 {
    if ONCE.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return CONTINUE_SEARCH;
    }
    let Some(path) = PATH.get() else { return CONTINUE_SEARCH };
    let mut buffer = Buffer { bytes: [0; 1024], used: 0 };
    let _ = writeln!(buffer, "Orca {} ended by an exception nothing handled", crate::VERSION);
    // SAFETY: Windows hands the filter a valid pointer, or null, which is checked.
    let record =
        unsafe { pointers.as_ref().and_then(|pointers| pointers.ExceptionRecord.as_ref()) };
    if let Some(record) = record {
        let _ = writeln!(buffer, "code: {:#010x}", record.ExceptionCode.0 as u32);
        module_of(&mut buffer, record.ExceptionAddress.cast_const());
        // An access violation says whether it read or wrote; the address it wanted is left out.
        if record.ExceptionCode.0 as u32 == 0xC000_0005 && record.NumberParameters >= 1 {
            let kind = match record.ExceptionInformation[0] {
                0 => "read",
                1 => "write",
                8 => "execute",
                _ => "other",
            };
            let _ = writeln!(buffer, "access: {kind}");
        }
    }
    // SAFETY: the path ends in a zero and lives for the whole process; the handle is closed.
    unsafe {
        if let Ok(file) = CreateFileW(
            PCWSTR(path.as_ptr()),
            GENERIC_WRITE.0,
            FILE_SHARE_NONE,
            None,
            CREATE_ALWAYS,
            FILE_ATTRIBUTE_NORMAL,
            None,
        ) {
            let _ = WriteFile(file, Some(&buffer.bytes[..buffer.used]), None, None);
            let _ = CloseHandle(file);
        }
    }
    CONTINUE_SEARCH
}

/// Writes through a null pointer, to see the filter work. Debug builds only.
#[cfg(debug_assertions)]
pub(crate) fn fault() {
    // SAFETY: none. This is meant to fault; it runs only when a developer asks for it.
    unsafe {
        std::ptr::write_volatile(std::ptr::null_mut::<u32>(), 1);
    }
}
