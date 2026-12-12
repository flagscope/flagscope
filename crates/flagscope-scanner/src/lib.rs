//! Extraction of feature names and IDs from Windows binaries and their PDBs.
//!
//! Each feature compiled into a binary has a descriptor structure in the
//! binary's read-only data. The binary's public PDB names that structure
//! `Feature_<Name>__descriptor`; the feature ID is stored inside it (AD-12).

mod build;
mod candidates;
mod descriptor;
mod lists;
mod pdb_symbols;
mod progress;
mod published;
mod results;
mod scan;

pub use build::installed_build;
pub use progress::{Estimate, NoObserver, Progress, ScanObserver};
pub use scan::{
    Conflict, FeatureList, ListSource, SavedList, ScanMode, ScanOptions, ScanReport, ScanStats,
    feature_list, import_mach2, prepare_contribution, saved_list, scan_installed_build,
};

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use flagscope_core::{Feature, FeatureId};

/// The Windows components that hold each feature, by feature ID: the names of
/// the symbol files whose stored scan results list it (RF-10.8, AD-49). Empty
/// when this machine has no stored results.
#[must_use]
pub fn components(options: &ScanOptions) -> std::collections::HashMap<FeatureId, Vec<String>> {
    results::components(&options.results_directory)
}

/// Errors returned by this crate.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A file could not be read.
    #[error("I/O error on {path}: {source}")]
    Io {
        /// The file the operation was working on.
        path: PathBuf,
        /// The underlying error.
        source: io::Error,
    },
    /// The PDB could not be read.
    #[error("cannot read PDB {path}: {message}")]
    Pdb {
        /// The PDB file.
        path: PathBuf,
        /// Description of the failure reported by the PDB reader.
        message: String,
    },
    /// The binary is not a PE image the parser understands.
    #[error("{path} is not a readable PE image: {source}")]
    Binary {
        /// The binary file.
        path: PathBuf,
        /// The underlying parser error.
        source: object::Error,
    },
    /// The installed build could not be detected.
    #[error("cannot detect the installed Windows build: {message}")]
    Build {
        /// Description of the registry failure.
        message: String,
    },
    /// A required environment variable is not set.
    #[error("the environment variable {variable} is not set")]
    Environment {
        /// The variable name.
        variable: &'static str,
    },
    /// `flagscope/feature-lists` could not be reached (RF-14.4).
    #[error("cannot reach flagscope/feature-lists ({url}): {reason}")]
    PublishedUnreachable {
        /// The URL requested.
        url: String,
        /// What failed.
        reason: String,
    },
    /// The published list is not a valid list for the installed build.
    #[error("the published list {url} is not valid: {reason}")]
    PublishedInvalid {
        /// The URL requested.
        url: String,
        /// What is wrong with it.
        reason: String,
    },
    /// No list is published for the installed build, but one is for its nearest
    /// build, and the caller did not choose that list (RF-15.2). Nothing was
    /// downloaded or saved.
    #[error("no list is published for build {installed}; build {nearest} is the nearest one")]
    NearestOffered {
        /// The installed build.
        installed: flagscope_core::Build,
        /// The nearest published build, which is not the installed build.
        nearest: flagscope_core::Build,
    },
    /// The installed build has no saved list.
    #[error("no list is saved at {path}")]
    NoSavedList {
        /// Where the list would be.
        path: PathBuf,
    },
    /// The saved list did not come from a scan on this machine.
    #[error("the list at {path} was not scanned on this machine")]
    NotScannedHere {
        /// The saved list.
        path: PathBuf,
    },
    /// No list is saved or imported for the build.
    #[error("no list is saved for build {build}")]
    NoListForBuild {
        /// The build searched for.
        build: flagscope_core::Build,
    },
    /// An import found a list already saved for its build (RF-08.4).
    #[error("a list is already saved at {path}")]
    ListExists {
        /// The list that is kept.
        path: PathBuf,
    },
    /// A file to import is not a list in the mach2 format (RF-08.3).
    #[error("{path} is not a mach2 list: {reason}")]
    NotAList {
        /// The file.
        path: PathBuf,
        /// What is wrong, with the line number.
        reason: String,
    },
    /// The contribution file already exists.
    #[error("{path} already exists")]
    ContributionExists {
        /// The existing file.
        path: PathBuf,
    },
    /// A targeted scan named binaries that are not system binaries.
    #[error("no system binary matches {}", names.join(", "))]
    NoMatchingBinary {
        /// The names that matched nothing.
        names: Vec<String>,
    },
    /// The symbol server could not be reached.
    #[error("cannot reach the symbol server ({url})")]
    NoConnection {
        /// The URL that could not be reached.
        url: String,
    },
    /// A symbol file download failed for a reason other than a missing file
    /// or a missing connection.
    #[error(transparent)]
    Download {
        /// The underlying download error.
        source: flagscope_symbols::Error,
    },
}

/// The features found in one binary.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Extraction {
    /// Features with a name and an ID, sorted by name.
    pub features: Vec<Feature>,
    /// Names whose descriptor could not be read from the binary, sorted.
    pub unreadable: Vec<String>,
}

/// Extracts the features of `binary` using its public PDB at `pdb`.
///
/// # Errors
///
/// Returns [`Error::Pdb`] if the PDB cannot be read, [`Error::Io`] if the
/// binary cannot be read, and [`Error::Binary`] if it is not a PE image.
pub fn extract_features(pdb: &Path, binary: &Path) -> Result<Extraction, Error> {
    let symbols = pdb_symbols::descriptor_symbols(pdb)?;
    read_descriptors(symbols, binary)
}

/// Reads from `binary` the ID of each descriptor named in its PDB.
pub(crate) fn read_descriptors(
    symbols: Vec<pdb_symbols::DescriptorSymbol>,
    binary: &Path,
) -> Result<Extraction, Error> {
    use object::Object as _;
    use object::ObjectSection as _;

    let data = fs::read(binary).map_err(|source| Error::Io {
        path: binary.to_owned(),
        source,
    })?;
    let image = object::File::parse(&*data).map_err(|source| Error::Binary {
        path: binary.to_owned(),
        source,
    })?;

    let mut extraction = Extraction::default();
    for symbol in symbols {
        // PDB segments and `object` section indices are both 1-based section-table positions.
        let section_data = image
            .section_by_index(object::SectionIndex(usize::from(symbol.segment)))
            .ok()
            .and_then(|section| section.data().ok());
        match section_data.and_then(|bytes| descriptor::read_id(bytes, symbol.offset)) {
            Some(id) => extraction.features.push(Feature {
                name: symbol.name,
                id: FeatureId(id),
            }),
            None => extraction.unreadable.push(symbol.name),
        }
    }
    extraction.features.sort();
    extraction.unreadable.sort();
    Ok(extraction)
}
