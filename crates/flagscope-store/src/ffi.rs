//! Declarations of the undocumented feature configuration functions of
//! `ntdll.dll` (AD-28). The only module of the workspace that allows `unsafe`.
//!
//! Signatures, structure layout, and values follow ViVe's source
//! (`ViVe/NativeMethods.Ntdll.cs`, `NativeStructs.cs`, `NativeEnums.cs`).

#![allow(unsafe_code)]

use std::ptr;

/// The runtime feature store (`RTL_FEATURE_CONFIGURATION_TYPE::Runtime`).
const RUNTIME: u32 = 1;

/// One `RTL_FEATURE_CONFIGURATION`: 12 bytes.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct Configuration {
    /// The feature ID.
    pub feature_id: u32,
    /// Packed bits: priority in 0 to 3, enabled state in 4 and 5, then flags
    /// and variant.
    pub compact_state: u32,
    /// Variant payload; not used.
    pub variant_payload: u32,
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
    if status == 0 {
        Ok(configuration)
    } else {
        Err(status)
    }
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
    if status != 0 {
        return Err(status);
    }
    buffer.truncate(count as usize);
    Ok(())
}
