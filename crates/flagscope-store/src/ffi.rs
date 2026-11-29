//! Declarations of the undocumented feature configuration functions of
//! `ntdll.dll` (AD-28, AD-35), and of the shell and kernel functions that
//! start the elevated step (AD-37). The only module of the workspace that
//! allows `unsafe`.
//!
//! Signatures, structure layout, and values follow ViVe's source
//! (`ViVe/NativeMethods.Ntdll.cs`, `NativeStructs.cs`, `NativeEnums.cs`).

#![allow(unsafe_code)]

use std::ffi::{OsStr, c_void};
use std::io;
use std::os::windows::ffi::OsStrExt as _;
use std::path::Path;
use std::ptr;

/// The runtime feature store (`RTL_FEATURE_CONFIGURATION_TYPE::Runtime`).
const RUNTIME: u32 = 1;

/// Boot status item of the feature configuration state (ViVeTool's
/// `UpdateLKGStatus`).
const BOOT_STATUS_FEATURE_CONFIGURATION: u32 = 17;

/// `STATUS_OBJECT_NAME_NOT_FOUND`: the boot status file does not exist.
const STATUS_OBJECT_NAME_NOT_FOUND: u32 = 0xC000_0034;

/// One `RTL_FEATURE_CONFIGURATION`: 12 bytes.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct Configuration {
    /// The feature ID.
    pub feature_id: u32,
    /// Packed bits: priority in 0 to 3, enabled state in 4 and 5, experiment
    /// flag in 6, then other flags and variant.
    pub compact_state: u32,
    /// Variant payload; not used.
    pub variant_payload: u32,
}

/// One `RTL_FEATURE_CONFIGURATION_UPDATE`: eight `u32` fields, 32 bytes.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Update {
    /// The feature ID.
    pub feature_id: u32,
    /// The priority written at.
    pub priority: u32,
    /// 0 default, 1 disabled, 2 enabled.
    pub enabled_state: u32,
    /// 1 marks an experiment configuration.
    pub enabled_state_options: u32,
    /// Variant; not written.
    pub variant: u32,
    /// Variant payload kind; not written.
    pub variant_payload_kind: u32,
    /// Variant payload; not written.
    pub variant_payload: u32,
    /// 1 sets the state, 4 removes the configuration.
    pub operation: u32,
}

#[link(name = "ntdll", kind = "raw-dylib")]
unsafe extern "system" {
    fn RtlQueryFeatureConfiguration(
        feature_id: u32,
        configuration_type: u32,
        change_stamp: *mut u64,
        configuration: *mut Configuration,
    ) -> i32;

    fn RtlQueryAllFeatureConfigurations(
        configuration_type: u32,
        change_stamp: *mut u64,
        configurations: *mut Configuration,
        count: *mut u32,
    ) -> i32;

    fn RtlSetFeatureConfigurations(
        previous_change_stamp: *mut u64,
        configuration_type: u32,
        updates: *const Update,
        count: u32,
    ) -> i32;

    fn RtlGetSystemBootStatus(
        item: u32,
        data: *mut u32,
        length: u32,
        return_length: *mut u32,
    ) -> i32;

    fn RtlSetSystemBootStatus(
        item: u32,
        data: *const u32,
        length: u32,
        return_length: *mut u32,
    ) -> i32;

    fn RtlCreateBootStatusDataFile(path: *const u16) -> i32;
}

/// `Ok` for a zero `NTSTATUS`, the status otherwise.
fn check(status: i32) -> Result<(), i32> {
    if status == 0 { Ok(()) } else { Err(status) }
}

/// Queries the runtime configuration of one feature ID.
///
/// Returns the `NTSTATUS` on failure.
pub fn query(feature_id: u32) -> Result<Configuration, i32> {
    let mut change_stamp = 0u64;
    let mut configuration = Configuration::default();
    // SAFETY: both pointers come from live, writable locals of the declared
    // types; the single-feature query requires a non-null change stamp.
    let status = unsafe {
        RtlQueryFeatureConfiguration(feature_id, RUNTIME, &mut change_stamp, &mut configuration)
    };
    check(status).map(|()| configuration)
}

/// Asks how many runtime configurations exist, without reading them.
pub fn count_all() -> u32 {
    let mut count = 0u32;
    let mut change_stamp = 0u64;
    // SAFETY: a null buffer with a count asks only for the count; the count and
    // change stamp pointers are live locals. A null change stamp crashed this
    // call on build 26300.10075, so one is always passed.
    // The status is ignored: a non-zero status is expected when the buffer is
    // too small, and the count is what this call is for.
    let _ = unsafe {
        RtlQueryAllFeatureConfigurations(RUNTIME, &mut change_stamp, ptr::null_mut(), &mut count)
    };
    count
}

/// Reads the runtime configurations into `buffer`, truncating it to the
/// number written.
///
/// Returns the `NTSTATUS` on failure, for example when more configurations
/// exist than `buffer` holds.
pub fn query_all(buffer: &mut Vec<Configuration>) -> Result<(), i32> {
    let mut count = u32::try_from(buffer.len()).unwrap_or(u32::MAX);
    let mut change_stamp = 0u64;
    // SAFETY: `buffer` holds `count` initialised elements of the declared
    // layout, and the function writes at most `count` of them; the count and
    // change stamp pointers are live locals.
    let status = unsafe {
        RtlQueryAllFeatureConfigurations(
            RUNTIME,
            &mut change_stamp,
            buffer.as_mut_ptr(),
            &mut count,
        )
    };
    check(status)?;
    buffer.truncate(count as usize);
    Ok(())
}

/// Writes `updates` to the runtime store.
///
/// Returns the `NTSTATUS` on failure.
pub fn set_runtime(updates: &[Update]) -> Result<(), i32> {
    let count = u32::try_from(updates.len()).unwrap_or(u32::MAX);
    // A change stamp of 0 asks for no check, as ViVe passes it.
    let mut change_stamp = 0u64;
    // SAFETY: `updates` holds `count` initialised elements of the declared
    // layout, which the function only reads; the change stamp is a live local.
    let status =
        unsafe { RtlSetFeatureConfigurations(&mut change_stamp, RUNTIME, updates.as_ptr(), count) };
    check(status)
}

/// Marks the feature configuration as pending for the next boot, as ViVeTool
/// does after writing the boot store, creating the boot status file when it
/// is missing.
///
/// Returns the `NTSTATUS` on failure.
pub fn mark_boot_pending() -> Result<(), i32> {
    const BOOT_PENDING: u32 = 1;
    const LENGTH: u32 = 4;
    let mut current = 0u32;
    // SAFETY: `current` is a live, writable `u32` of `LENGTH` bytes; a null
    // return length is accepted, as ViVe passes it.
    let status = unsafe {
        RtlGetSystemBootStatus(
            BOOT_STATUS_FEATURE_CONFIGURATION,
            &mut current,
            LENGTH,
            ptr::null_mut(),
        )
    };
    if status.cast_unsigned() == STATUS_OBJECT_NAME_NOT_FOUND {
        // SAFETY: a null path asks for the default boot status file, as ViVe passes it.
        check(unsafe { RtlCreateBootStatusDataFile(ptr::null()) })?;
    } else {
        check(status)?;
    }
    if current == BOOT_PENDING {
        return Ok(());
    }
    // SAFETY: `BOOT_PENDING` is a `u32` of `LENGTH` bytes that the function
    // only reads; a null return length is accepted.
    check(unsafe {
        RtlSetSystemBootStatus(
            BOOT_STATUS_FEATURE_CONFIGURATION,
            &BOOT_PENDING,
            LENGTH,
            ptr::null_mut(),
        )
    })
}

/// `SHELLEXECUTEINFOW`, laid out as on x64.
#[repr(C)]
struct ShellExecuteInfo {
    size: u32,
    mask: u32,
    window: *mut c_void,
    verb: *const u16,
    file: *const u16,
    parameters: *const u16,
    directory: *const u16,
    show: i32,
    instance: *mut c_void,
    id_list: *mut c_void,
    class: *const u16,
    class_key: *mut c_void,
    hot_key: u32,
    icon_or_monitor: *mut c_void,
    process: *mut c_void,
}

#[link(name = "shell32", kind = "raw-dylib")]
unsafe extern "system" {
    fn ShellExecuteExW(info: *mut ShellExecuteInfo) -> i32;
}

#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn WaitForSingleObject(handle: *mut c_void, milliseconds: u32) -> u32;
    fn GetExitCodeProcess(process: *mut c_void, exit_code: *mut u32) -> i32;
    fn CloseHandle(handle: *mut c_void) -> i32;
}

/// A null-terminated UTF-16 copy of `text`.
fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain(Some(0)).collect()
}

/// Starts `program` with `parameters` through the shell's `runas` verb (one
/// elevation prompt), in a hidden window, waits for it, and returns its exit
/// code.
///
/// # Errors
///
/// Returns the operating system error, for example `ERROR_CANCELLED` (1223)
/// when the user declines the prompt.
pub fn run_elevated(program: &Path, parameters: &str) -> io::Result<u32> {
    const SEE_MASK_NOCLOSEPROCESS: u32 = 0x40;
    const SEE_MASK_NOASYNC: u32 = 0x100;
    const SW_HIDE: i32 = 0;
    const INFINITE: u32 = u32::MAX;
    let verb = wide(OsStr::new("runas"));
    let file = wide(program.as_os_str());
    let parameters = wide(OsStr::new(parameters));
    let mut info = ShellExecuteInfo {
        size: u32::try_from(size_of::<ShellExecuteInfo>()).unwrap_or(0),
        mask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        window: ptr::null_mut(),
        verb: verb.as_ptr(),
        file: file.as_ptr(),
        parameters: parameters.as_ptr(),
        directory: ptr::null(),
        show: SW_HIDE,
        instance: ptr::null_mut(),
        id_list: ptr::null_mut(),
        class: ptr::null(),
        class_key: ptr::null_mut(),
        hot_key: 0,
        icon_or_monitor: ptr::null_mut(),
        process: ptr::null_mut(),
    };
    // SAFETY: `info` is a fully initialised `SHELLEXECUTEINFOW` whose string
    // pointers point to live, null-terminated buffers kept until the call returns.
    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if info.process.is_null() {
        return Err(io::Error::other("the elevated process was not started"));
    }
    let mut exit_code = 0u32;
    // SAFETY: `info.process` is the process handle `ShellExecuteExW` returned
    // because of `SEE_MASK_NOCLOSEPROCESS`; it is waited on, read, and closed
    // exactly once, here.
    let got = unsafe {
        WaitForSingleObject(info.process, INFINITE);
        let got = GetExitCodeProcess(info.process, &mut exit_code);
        CloseHandle(info.process);
        got
    };
    if got == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(exit_code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_match_the_windows_structures() {
        assert_eq!(size_of::<Configuration>(), 12);
        assert_eq!(size_of::<Update>(), 32);
        assert_eq!(size_of::<ShellExecuteInfo>(), 112);
    }
}
