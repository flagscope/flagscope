//! The Windows feature configuration store: reading states through
//! `ntdll.dll` without administrator rights (AD-29, RNF-04.2), and changing
//! them with a snapshot first, in an elevated step (AD-35 to AD-37).

mod change;
mod ffi;

use std::io;
use std::path::PathBuf;

pub use change::{Action, Operation, Snapshot, apply, request, snapshots};
pub use ffi::run_elevated;
use flagscope_core::{FeatureId, FeatureState};

/// How many times the list of all configurations is read again when it
/// changes between counting and reading.
const ATTEMPTS: usize = 3;

/// `STATUS_NOT_FOUND`: what the single-feature query returns for an ID with no
/// configuration (observed on build 26300.10075, AD-29).
const STATUS_NOT_FOUND: u32 = 0xC000_0225;

/// Errors of reading the feature store.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A function of `ntdll.dll` returned a failure status.
    #[error("the feature store returned status 0x{0:08X}")]
    Status(u32),
    /// A configuration holds an enabled state outside default, disabled, and
    /// enabled.
    #[error("feature {0} has an unknown enabled state {1}")]
    UnknownState(FeatureId, u32),
    /// The boot store's registry key could not be read or written.
    #[error("the boot store's registry key failed: {0}")]
    Registry(String),
    /// A snapshot file could not be read or written.
    #[error("{path}: {source}")]
    Io {
        /// The file.
        path: PathBuf,
        /// The underlying error.
        source: io::Error,
    },
    /// No snapshot has this name.
    #[error("no snapshot is named {0}")]
    NoSnapshot(String),
    /// The snapshot file is not in the format flagscope writes.
    #[error("the snapshot {0} is not readable")]
    InvalidSnapshot(String),
    /// The user declined the elevation prompt.
    #[error("administrator rights were declined")]
    Declined,
    /// The elevated step could not be started.
    #[error("cannot start the elevated step: {0}")]
    Elevation(io::Error),
    /// The elevated step ran and failed; its message.
    #[error("{0}")]
    StepFailed(String),
}

/// Reinterprets an `NTSTATUS` as the unsigned value it is written as.
pub(crate) fn status(status: i32) -> u32 {
    u32::from_ne_bytes(status.to_ne_bytes())
}

/// Decodes the enabled state from bits 4 and 5 of a configuration.
fn state(configuration: &ffi::Configuration) -> Result<FeatureState, Error> {
    match (configuration.compact_state >> 4) & 0b11 {
        0 => Ok(FeatureState::Default),
        1 => Ok(FeatureState::Disabled),
        2 => Ok(FeatureState::Enabled),
        other => Err(Error::UnknownState(
            FeatureId(configuration.feature_id),
            other,
        )),
    }
}

/// The state the runtime store holds for `id`; `Default` when it holds no
/// configuration for it.
///
/// # Errors
///
/// Returns [`Error::Status`] when the store fails for any reason other than
/// having no configuration for `id`, and [`Error::UnknownState`] when the
/// configuration holds an unknown state.
pub fn feature_state(id: FeatureId) -> Result<FeatureState, Error> {
    match ffi::query(id.0) {
        Ok(configuration) => state(&configuration),
        Err(code) if status(code) == STATUS_NOT_FOUND => Ok(FeatureState::Default),
        Err(code) => Err(Error::Status(status(code))),
    }
}

/// Every feature ID the runtime store holds a configuration for, with the
/// state [`feature_state`] returns for it, sorted by ID.
///
/// The list of all configurations gives only the IDs: for some IDs it lacks
/// the configuration that decides their state (AD-29).
///
/// # Errors
///
/// Returns [`Error::Status`] when the store fails, or keeps changing between
/// counting and reading, and [`Error::UnknownState`] when a configuration
/// holds an unknown state.
pub fn configured_states() -> Result<Vec<(FeatureId, FeatureState)>, Error> {
    configured_ids()?
        .into_iter()
        .map(|id| feature_state(id).map(|state| (id, state)))
        .collect()
}

/// Every feature ID with a configuration at the priority flagscope writes
/// (User, AD-35) in the runtime store, with that configuration's state, sorted
/// by ID (RF-10.6).
///
/// # Errors
///
/// Returns [`Error::Status`] when the store cannot be read, and
/// [`Error::UnknownState`] when a configuration holds an unknown state.
pub fn user_configured() -> Result<Vec<(FeatureId, FeatureState)>, Error> {
    let mut found = all_configurations()?
        .iter()
        .filter(|c| c.compact_state & 0xF == change::USER)
        .map(|c| state(c).map(|state| (FeatureId(c.feature_id), state)))
        .collect::<Result<Vec<_>, _>>()?;
    found.sort_by_key(|&(id, _)| id);
    found.dedup_by_key(|&mut (id, _)| id);
    Ok(found)
}

/// Every feature ID the runtime store lists a configuration for, sorted, once
/// each.
fn configured_ids() -> Result<Vec<FeatureId>, Error> {
    let mut ids: Vec<_> = all_configurations()?
        .iter()
        .map(|c| FeatureId(c.feature_id))
        .collect();
    ids.sort_unstable();
    ids.dedup();
    Ok(ids)
}

/// Every configuration the runtime store lists.
pub(crate) fn all_configurations() -> Result<Vec<ffi::Configuration>, Error> {
    let mut last = 0;
    for _ in 0..ATTEMPTS {
        let mut buffer = vec![ffi::Configuration::default(); ffi::count_all() as usize];
        if buffer.is_empty() {
            return Ok(buffer);
        }
        match ffi::query_all(&mut buffer) {
            Ok(()) => return Ok(buffer),
            Err(code) => last = code,
        }
    }
    Err(Error::Status(status(last)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn configuration(compact_state: u32) -> ffi::Configuration {
        ffi::Configuration {
            feature_id: 7,
            compact_state,
            variant_payload: 0,
        }
    }

    #[test]
    fn state_is_read_from_bits_4_and_5_only() {
        // Priority 8 (user) in bits 0 to 3, a variant in bits 8 to 13.
        assert_eq!(
            state(&configuration(0x0508)).unwrap(),
            FeatureState::Default
        );
        assert_eq!(
            state(&configuration(0x0518)).unwrap(),
            FeatureState::Disabled
        );
        assert_eq!(
            state(&configuration(0x0528)).unwrap(),
            FeatureState::Enabled
        );
        assert!(matches!(
            state(&configuration(0x0038)),
            Err(Error::UnknownState(FeatureId(7), 3))
        ));
    }

    #[test]
    fn status_is_shown_as_written() {
        assert_eq!(status(-1_073_741_275), 0xC000_0225);
    }
}
