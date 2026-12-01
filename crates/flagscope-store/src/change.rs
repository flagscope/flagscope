//! Changing feature states at the User priority in both stores, with a
//! snapshot first, and reverting a snapshot (AD-35, AD-36).

use std::fmt;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use flagscope_core::FeatureId;

use crate::{Error, all_configurations, ffi, status};

/// The priority flagscope writes at: User (AD-35).
pub(crate) const USER: u32 = 8;
/// Registry key of the boot store's User-priority configurations (AD-35).
const BOOT_OVERRIDES: &str = r"SYSTEM\CurrentControlSet\Control\FeatureManagement\Overrides\8";
/// `HRESULT_FROM_WIN32(ERROR_FILE_NOT_FOUND)`: a registry key that does not exist.
const KEY_NOT_FOUND: i32 = 0x8007_0002_u32.cast_signed();
/// Update operation that sets the enabled state.
const SET_STATE: u32 = 1;
/// Update operation that removes the configuration.
const RESET: u32 = 4;

/// What a change does to each feature ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Configure the ID as enabled.
    Enable,
    /// Configure the ID as disabled.
    Disable,
    /// Remove the configuration flagscope writes.
    Reset,
}

impl Action {
    /// The word that names the action in operation lines and snapshot names.
    fn word(self) -> &'static str {
        match self {
            Self::Enable => "enable",
            Self::Disable => "disable",
            Self::Reset => "reset",
        }
    }
}

/// An operation that changes feature states (AD-37, AD-43).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operation {
    /// One or more groups of IDs, each enabled, disabled, or reset; no ID in
    /// two groups.
    Change(Vec<(Action, Vec<FeatureId>)>),
    /// Restore what the snapshot with this name recorded.
    Revert(String),
}

impl Operation {
    /// Parses one operation line: `revert <snapshot name>`, or one or more
    /// groups `enable|disable|reset <ID>...` separated by `; `. Anything else,
    /// including an empty group, an ID in two groups, or a snapshot name with
    /// characters other than letters, digits, and `-`, gives `None`.
    #[must_use]
    pub fn parse(line: &str) -> Option<Self> {
        if let Some(name) = line.strip_prefix("revert ") {
            let valid =
                !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
            return valid.then(|| Self::Revert(name.to_owned()));
        }
        let mut seen = std::collections::HashSet::new();
        let groups = line
            .split("; ")
            .map(|group| {
                let mut words = group.split(' ');
                let action = match words.next()? {
                    "enable" => Action::Enable,
                    "disable" => Action::Disable,
                    "reset" => Action::Reset,
                    _ => return None,
                };
                let ids = words
                    .map(|word| FeatureId::parse(word).filter(|&id| seen.insert(id)))
                    .collect::<Option<Vec<_>>>()?;
                (!ids.is_empty()).then_some((action, ids))
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Self::Change(groups))
    }

    /// The word that names the operation in snapshot names.
    fn verb(&self) -> &'static str {
        match self {
            Self::Change(groups) if groups.len() == 1 => groups[0].0.word(),
            Self::Change(_) => "change",
            Self::Revert(_) => "revert",
        }
    }
}

impl fmt::Display for Operation {
    /// Formats the operation as the line [`Operation::parse`] reads.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Change(groups) => {
                for (index, (action, ids)) in groups.iter().enumerate() {
                    if index > 0 {
                        f.write_str("; ")?;
                    }
                    f.write_str(action.word())?;
                    ids.iter().try_for_each(|id| write!(f, " {id}"))?;
                }
                Ok(())
            }
            Self::Revert(name) => write!(f, "revert {name}"),
        }
    }
}

/// The two feature stores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Store {
    Runtime,
    Boot,
}

/// The User-priority configuration of one ID in one store: its enabled state
/// and enabled-state options, or `None` when there is none.
type Written = Option<(u32, u32)>;

/// One line of a snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Entry {
    id: FeatureId,
    store: Store,
    written: Written,
}

impl fmt::Display for Entry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let store = match self.store {
            Store::Runtime => "runtime",
            Store::Boot => "boot",
        };
        match self.written {
            Some((state, options)) => write!(f, "{} {store} {state} {options}", self.id),
            None => write!(f, "{} {store} none", self.id),
        }
    }
}

impl Entry {
    /// Parses a line written by [`Entry`]'s `Display`.
    fn parse(line: &str) -> Option<Self> {
        let words: Vec<_> = line.split(' ').collect();
        let store = match *words.get(1)? {
            "runtime" => Store::Runtime,
            "boot" => Store::Boot,
            _ => return None,
        };
        let written = match words[2..] {
            ["none"] => None,
            [state, options] => Some((state.parse().ok()?, options.parse().ok()?)),
            _ => return None,
        };
        let id = FeatureId::parse(words[0])?;
        Some(Self { id, store, written })
    }
}

/// One saved snapshot, as listed (RF-05.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    /// The snapshot's name, which `revert` takes.
    pub name: String,
    /// When it was taken, `YYYY-MM-DD HH:MM:SS UTC`.
    pub taken: String,
    /// The operation it was taken before.
    pub operation: String,
}

/// The ID's name in the registry: ViVe's `ObfuscateFeatureId`.
fn obfuscate(id: FeatureId) -> u32 {
    ((id.0 ^ 0x7416_1A4E).swap_bytes() ^ 0x8FB2_3D4F).rotate_left(1) ^ 0x833E_A8FF
}

/// The boot-store registry key of `id` at the User priority.
fn boot_key(id: FeatureId) -> String {
    format!(r"{BOOT_OVERRIDES}\{}", obfuscate(id))
}

/// Reads the User-priority configuration of `ids` in both stores.
fn read(ids: &[FeatureId]) -> Result<Vec<Entry>, Error> {
    let runtime = all_configurations()?;
    let mut entries = Vec::new();
    for &id in ids {
        let written = runtime
            .iter()
            .find(|c| c.feature_id == id.0 && c.compact_state & 0xF == USER)
            .map(|c| ((c.compact_state >> 4) & 0b11, (c.compact_state >> 6) & 1));
        entries.push(Entry {
            id,
            store: Store::Runtime,
            written,
        });
        let written = match windows_registry::LOCAL_MACHINE.open(boot_key(id)) {
            Ok(key) => Some((
                key.get_u32("EnabledState").map_err(registry)?,
                key.get_u32("EnabledStateOptions").unwrap_or(0),
            )),
            Err(error) if error.code().0 == KEY_NOT_FOUND => None,
            Err(error) => return Err(registry(error)),
        };
        entries.push(Entry {
            id,
            store: Store::Boot,
            written,
        });
    }
    Ok(entries)
}

/// Converts a registry error.
fn registry(error: impl fmt::Display) -> Error {
    Error::Registry(error.to_string())
}

/// Writes `entries`: each store's User-priority configuration of each ID
/// becomes what the entry holds.
fn write(entries: &[Entry]) -> Result<(), Error> {
    let updates: Vec<_> = entries
        .iter()
        .filter(|e| e.store == Store::Runtime)
        .map(|e| {
            let (operation, (state, options)) = match e.written {
                Some(written) => (SET_STATE, written),
                None => (RESET, (0, 0)),
            };
            ffi::Update {
                feature_id: e.id.0,
                priority: USER,
                enabled_state: state,
                enabled_state_options: options,
                operation,
                ..ffi::Update::default()
            }
        })
        .collect();
    if !updates.is_empty() {
        ffi::set_runtime(&updates).map_err(|code| Error::Status(status(code)))?;
    }
    let mut boot = false;
    for entry in entries.iter().filter(|e| e.store == Store::Boot) {
        boot = true;
        let path = boot_key(entry.id);
        match entry.written {
            Some((state, options)) => {
                let key = windows_registry::LOCAL_MACHINE
                    .create(&path)
                    .map_err(registry)?;
                key.set_u32("EnabledState", state).map_err(registry)?;
                key.set_u32("EnabledStateOptions", options)
                    .map_err(registry)?;
            }
            None => match windows_registry::LOCAL_MACHINE.remove_tree(&path) {
                Err(error) if error.code().0 != KEY_NOT_FOUND => return Err(registry(error)),
                _ => {}
            },
        }
    }
    if boot {
        ffi::mark_boot_pending().map_err(|code| Error::Status(status(code)))?;
    }
    Ok(())
}

/// The current UTC time as `(YYYY-MM-DD, HH, MM, SS)`.
fn now() -> (String, u64, u64, u64) {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    let day = seconds % 86_400;
    (
        flagscope_core::utc_date(seconds),
        day / 3600,
        day / 60 % 60,
        day % 60,
    )
}

/// Saves the snapshot of `entries` before `operation` in `directory`, and
/// returns its name. Nothing is saved, and an error is returned, when the
/// file cannot be written completely.
fn save(directory: &Path, operation: &Operation, entries: &[Entry]) -> Result<String, Error> {
    let (date, hour, minute, second) = now();
    let name = format!(
        "{date}T{hour:02}-{minute:02}-{second:02}Z-{}",
        operation.verb()
    );
    let path = directory.join(format!("{name}.txt"));
    let io_error = |source| Error::Io {
        path: path.clone(),
        source,
    };
    fs::create_dir_all(directory).map_err(io_error)?;
    if path.exists() {
        return Err(io_error(io::Error::from(io::ErrorKind::AlreadyExists)));
    }
    let temporary = path.with_extension("txt.partial");
    let written = fs::File::create(&temporary)
        .and_then(|mut file| {
            writeln!(
                file,
                "# Taken: {date} {hour:02}:{minute:02}:{second:02} UTC"
            )?;
            writeln!(file, "# Operation: {operation}")?;
            entries.iter().try_for_each(|e| writeln!(file, "{e}"))?;
            file.sync_all()
        })
        .and_then(|()| fs::rename(&temporary, &path));
    if let Err(error) = written {
        let _ = fs::remove_file(&temporary);
        return Err(io_error(error));
    }
    Ok(name)
}

/// The entries of the snapshot `name` in `directory`.
fn load(directory: &Path, name: &str) -> Result<Vec<Entry>, Error> {
    let path = directory.join(format!("{name}.txt"));
    let text = fs::read_to_string(&path).map_err(|source| {
        if source.kind() == io::ErrorKind::NotFound {
            Error::NoSnapshot(name.to_owned())
        } else {
            Error::Io {
                path: path.clone(),
                source,
            }
        }
    })?;
    let entries = text
        .lines()
        .filter(|line| !line.starts_with('#') && !line.is_empty())
        .map(Entry::parse)
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| Error::InvalidSnapshot(name.to_owned()))?;
    if entries.is_empty() {
        return Err(Error::InvalidSnapshot(name.to_owned()));
    }
    Ok(entries)
}

/// Applies `operation`: saves a snapshot of the User-priority configuration
/// of every affected ID in both stores in `snapshots`, then writes both stores
/// (RF-03, RF-04.1, RF-05.2). Returns the snapshot's name. Needs
/// administrator rights.
///
/// # Errors
///
/// Returns [`Error::NoSnapshot`] or [`Error::InvalidSnapshot`] when a revert
/// names a snapshot that is missing or unreadable, [`Error::Io`] when the
/// snapshot cannot be saved (nothing is changed then), and
/// [`Error::Status`] or [`Error::Registry`] when a store cannot be read or
/// written.
pub fn apply(operation: &Operation, snapshots: &Path) -> Result<String, Error> {
    let target = match operation {
        Operation::Change(groups) => groups
            .iter()
            .flat_map(|(action, ids)| {
                let written = match action {
                    Action::Enable => Some((2, 0)),
                    Action::Disable => Some((1, 0)),
                    Action::Reset => None,
                };
                ids.iter().flat_map(move |&id| {
                    [Store::Runtime, Store::Boot].map(|store| Entry { id, store, written })
                })
            })
            .collect(),
        Operation::Revert(name) => load(snapshots, name)?,
    };
    let mut ids: Vec<_> = target.iter().map(|e| e.id).collect();
    ids.dedup();
    let name = save(snapshots, operation, &read(&ids)?)?;
    write(&target)?;
    Ok(name)
}

/// Asks `program`'s elevated step to apply `operation` (AD-37, AD-40): writes
/// the operation to `<operations>\<process ID>.txt`, starts
/// `<program> apply <that file>` with one elevation prompt, waits for it, and
/// returns the message it wrote. Both files are deleted afterwards.
///
/// # Errors
///
/// Returns [`Error::Declined`] when the user declines the prompt (nothing
/// changed), [`Error::Elevation`] when the step cannot be started,
/// [`Error::StepFailed`] with the step's message when it ran and failed, and
/// [`Error::Io`] when the operation file cannot be written.
pub fn request(program: &Path, operations: &Path, operation: &Operation) -> Result<String, Error> {
    let input = operations.join(format!("{}.txt", std::process::id()));
    let result = input.with_extension("result");
    fs::create_dir_all(operations)
        .and_then(|()| fs::write(&input, format!("{operation}\n")))
        .map_err(|source| Error::Io {
            path: input.clone(),
            source,
        })?;
    let outcome = ffi::run_elevated(program, &format!("apply \"{}\"", input.display()));
    let message = fs::read_to_string(&result).unwrap_or_default();
    let _ = fs::remove_file(&input);
    let _ = fs::remove_file(&result);
    match outcome {
        Ok(0) => Ok(message),
        Ok(_) => Err(Error::StepFailed(message)),
        // ERROR_CANCELLED: the user declined the elevation prompt.
        Err(error) if error.raw_os_error() == Some(1223) => Err(Error::Declined),
        Err(error) => Err(Error::Elevation(error)),
    }
}

/// The snapshots in `directory`, newest first (RF-05.1).
///
/// # Errors
///
/// Returns [`Error::Io`] when the folder or a snapshot cannot be read.
pub fn snapshots(directory: &Path) -> Result<Vec<Snapshot>, Error> {
    let io_error = |path: PathBuf| move |source| Error::Io { path, source };
    let listed = match fs::read_dir(directory) {
        Ok(listed) => listed,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(io_error(directory.to_owned())(error)),
    };
    let mut found = Vec::new();
    for item in listed {
        let path = item.map_err(io_error(directory.to_owned()))?.path();
        let Some(name) = path
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_suffix(".txt"))
        else {
            continue;
        };
        let text = fs::read_to_string(&path).map_err(io_error(path.clone()))?;
        let field = |label: &str| {
            text.lines()
                .find_map(|line| line.strip_prefix(label))
                .unwrap_or_default()
                .to_owned()
        };
        found.push(Snapshot {
            name: name.to_owned(),
            taken: field("# Taken: "),
            operation: field("# Operation: "),
        });
    }
    // Names start with the UTC time, so name order is time order.
    found.sort_by(|a, b| b.name.cmp(&a.name));
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obfuscation_matches_registry_names_observed_on_this_machine() {
        // Key 1001258639 under Overrides\4 is listed by ViVeTool as ID 58778013.
        assert_eq!(obfuscate(FeatureId(58_778_013)), 1_001_258_639);
        assert_eq!(obfuscate(FeatureId(1)), 40_828_552);
    }

    #[test]
    fn operations_parse_only_in_their_exact_form() {
        let ids = |list: &[u32]| list.iter().copied().map(FeatureId).collect::<Vec<_>>();
        assert_eq!(
            Operation::parse("enable 1 2"),
            Some(Operation::Change(vec![(Action::Enable, ids(&[1, 2]))]))
        );
        assert_eq!(
            Operation::parse("enable 1; disable 2 3"),
            Some(Operation::Change(vec![
                (Action::Enable, ids(&[1])),
                (Action::Disable, ids(&[2, 3]))
            ]))
        );
        assert_eq!(
            Operation::parse("revert 2026-11-28T21-05-03Z-enable"),
            Some(Operation::Revert("2026-11-28T21-05-03Z-enable".to_owned()))
        );
        for line in [
            "",
            "enable",
            "enable abc",
            "enable 1 abc",
            "enable  1",
            "Enable 1",
            "delete 1",
            "revert",
            "revert ..\\x",
            "revert a b",
            "enable 1; ",
            "enable 1;disable 2",
            "enable 1; disable 1",
            "enable 1 1",
        ] {
            assert_eq!(Operation::parse(line), None, "{line:?}");
        }
        let operation = Operation::Change(vec![
            (Action::Reset, ids(&[7])),
            (Action::Enable, ids(&[8])),
        ]);
        assert_eq!(operation.to_string(), "reset 7; enable 8");
        assert_eq!(operation.verb(), "change");
        assert_eq!(Operation::parse(&operation.to_string()), Some(operation));
    }

    #[test]
    fn snapshot_lines_round_trip() {
        for entry in [
            Entry {
                id: FeatureId(1),
                store: Store::Runtime,
                written: None,
            },
            Entry {
                id: FeatureId(2),
                store: Store::Boot,
                written: Some((1, 0)),
            },
        ] {
            assert_eq!(Entry::parse(&entry.to_string()), Some(entry));
        }
        assert_eq!(Entry::parse("1 boot"), None);
        assert_eq!(Entry::parse("1 other none"), None);
    }
}
