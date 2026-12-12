//! `flagscope`: find the hidden features of the installed Windows build.

mod console;
mod messages;

use std::fs::{self, OpenOptions};
use std::io::{self, BufWriter};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use flagscope_core::{Build, Feature, FeatureId};
use flagscope_scanner::{ListSource, ScanMode, ScanOptions};
use flagscope_store::{Action, Operation};

/// Command-line arguments.
#[derive(Debug, Parser)]
#[command(
    name = "flagscope",
    version,
    about = "Find the hidden features of the installed Windows build"
)]
struct Cli {
    /// The command to run.
    #[command(subcommand)]
    command: Command,
}

/// Available commands.
#[derive(Debug, Subcommand)]
enum Command {
    /// Print the feature list of the installed build as `Name: ID` lines.
    ///
    /// Uses the list saved for the build, or else the list published in
    /// flagscope/feature-lists; scans the build only when neither exists or when
    /// asked to.
    Scan {
        /// Also write the list to this file, one `Name: ID` line per feature.
        #[arg(long, value_name = "FILE")]
        output: Option<PathBuf>,
        /// Replace the output file if it already exists.
        #[arg(long, requires = "output")]
        overwrite: bool,
        /// Scan the build even if a list is saved for it, and save the new list.
        #[arg(long)]
        rescan: bool,
        /// Keep the downloaded symbol files instead of deleting them. Implies --rescan
        /// and --full.
        #[arg(long)]
        keep_symbol_files: bool,
        /// Download complete symbol files instead of only the parts the scan reads.
        #[arg(long)]
        full: bool,
        /// Scan only this system binary, given by file name (explorer.exe) or full path.
        /// Repeat to name several. The list is not saved as the list of the build.
        #[arg(long = "binary", value_name = "NAME")]
        binaries: Vec<String>,
        /// When the installed build has no published list, use the list of the
        /// nearest published build. That list is not saved as the list of the
        /// installed build. Conflicts with --rescan, --binary, and --keep-symbol-files.
        #[arg(long, conflicts_with_all = ["rescan", "binaries", "keep_symbol_files"])]
        use_nearest: bool,
    },
    /// Print the state of a feature ID as `ID: state`, or of every configured ID
    /// when no ID is given.
    State {
        /// The feature ID, as a decimal number.
        #[arg(value_name = "ID", allow_hyphen_values = true)]
        id: Option<String>,
    },
    /// Search a feature list by name (fuzzy) or by exact ID, and print each
    /// result as `Name: ID (state)`.
    Search {
        /// Part of a feature name, or a feature ID.
        #[arg(value_name = "QUERY", allow_hyphen_values = true)]
        query: String,
        /// Search the list of this build (`<major>.<revision>`) instead of the
        /// installed build's.
        #[arg(long, value_name = "BUILD")]
        build: Option<String>,
    },
    /// Import a feature list published by mach2 as the list of a build.
    Import {
        /// The mach2 list file (`Name: ID` lines).
        #[arg(value_name = "FILE")]
        file: PathBuf,
        /// The build the list belongs to, `<major>.<revision>`.
        #[arg(long, value_name = "BUILD")]
        build: String,
    },
    /// Enable feature IDs, now and after a reboot. Takes a snapshot first and
    /// asks for administrator rights once.
    Enable {
        /// The feature IDs, as decimal numbers.
        #[arg(value_name = "ID", required = true, allow_hyphen_values = true)]
        ids: Vec<String>,
    },
    /// Disable feature IDs, now and after a reboot. Takes a snapshot first and
    /// asks for administrator rights once.
    Disable {
        /// The feature IDs, as decimal numbers.
        #[arg(value_name = "ID", required = true, allow_hyphen_values = true)]
        ids: Vec<String>,
    },
    /// Remove flagscope's configuration of feature IDs, so they take the state
    /// they would have without it. Takes a snapshot first and asks for
    /// administrator rights once.
    Reset {
        /// The feature IDs, as decimal numbers.
        #[arg(value_name = "ID", required = true, allow_hyphen_values = true)]
        ids: Vec<String>,
    },
    /// List the snapshots taken before each change, newest first.
    Snapshots,
    /// Restore what a snapshot recorded. Takes a snapshot first and asks for
    /// administrator rights once.
    Revert {
        /// The snapshot's name, as `flagscope snapshots` lists it.
        #[arg(value_name = "NAME")]
        name: String,
    },
    /// The elevated step of a change (AD-37); started by flagscope itself.
    #[command(hide = true)]
    Apply {
        /// The operation file.
        #[arg(value_name = "FILE")]
        file: PathBuf,
    },
    /// Copy the scanned list of the installed build into a clone of
    /// flagscope/feature-lists, at <architecture>/<major>/<build>.txt, ready for a pull request.
    Contribute {
        /// The root folder of your clone of flagscope/feature-lists.
        #[arg(value_name = "FOLDER")]
        repository: PathBuf,
    },
}

/// Errors of the command-line interface.
#[derive(Debug)]
enum CliError {
    /// The scan failed.
    Scan(flagscope_scanner::Error),
    /// The output file exists and `--overwrite` was not given.
    OutputExists(PathBuf),
    /// The output file could not be written.
    Output(PathBuf, io::Error),
    /// The value given as a feature ID is not one.
    InvalidFeatureId(String),
    /// The feature store could not be read.
    Store(flagscope_store::Error),
    /// The value given as a build is not one.
    InvalidBuild(String),
    /// The user declined the elevation prompt.
    ElevationDeclined,
    /// The elevated step could not be started.
    Elevation(io::Error),
    /// The elevated step failed; its message.
    Applied(String),
    /// The elevated step's input is not a valid operation.
    InvalidOperation(String),
    /// The value given as a snapshot name cannot be one.
    InvalidSnapshotName(String),
    /// A search found nothing.
    NoMatch {
        /// The query.
        query: String,
        /// The build whose list was searched.
        build: Build,
    },
}

impl From<flagscope_store::Error> for CliError {
    fn from(error: flagscope_store::Error) -> Self {
        Self::Store(error)
    }
}

impl From<flagscope_scanner::Error> for CliError {
    fn from(error: flagscope_scanner::Error) -> Self {
        Self::Scan(error)
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Scan {
            output,
            overwrite,
            rescan,
            keep_symbol_files,
            full,
            binaries,
            use_nearest,
        } => scan(
            output.as_deref(),
            overwrite,
            rescan,
            keep_symbol_files,
            full,
            binaries,
            use_nearest,
        ),
        Command::State { id } => state(id.as_deref()),
        Command::Search { query, build } => search(&query, build.as_deref()),
        Command::Import { file, build } => import(&file, &build),
        Command::Enable { ids } => change(Action::Enable, &ids),
        Command::Disable { ids } => change(Action::Disable, &ids),
        Command::Reset { ids } => change(Action::Reset, &ids),
        Command::Snapshots => list_snapshots(),
        Command::Revert { name } => revert(&name),
        Command::Apply { file } => apply(&file),
        Command::Contribute { repository } => contribute(&repository),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{}", messages::cli_error(&error));
            ExitCode::FAILURE
        }
    }
}

/// Prints the state of `id`, or of every configured feature ID.
fn state(id: Option<&str>) -> Result<(), CliError> {
    match id {
        Some(text) => {
            let id = FeatureId::parse(text)
                .ok_or_else(|| CliError::InvalidFeatureId(text.to_owned()))?;
            println!("{id}: {}", flagscope_store::feature_state(id)?);
        }
        None => {
            for (id, state) in flagscope_store::configured_states()? {
                println!("{id}: {state}");
            }
        }
    }
    Ok(())
}

/// Parses a `--build` value.
fn parse_build(text: &str) -> Result<Build, CliError> {
    Build::parse(text).ok_or_else(|| CliError::InvalidBuild(text.to_owned()))
}

/// Searches the list of the installed build, or of `build`, and prints each
/// result with its state (RF-09, RF-20).
fn search(query: &str, build: Option<&str>) -> Result<(), CliError> {
    let build = build.map(parse_build).transpose()?;
    let list = flagscope_scanner::saved_list(&ScanOptions::for_this_machine()?, build)?;
    let results = flagscope_core::search(&list.features, query);
    if results.is_empty() {
        return Err(CliError::NoMatch {
            query: query.to_owned(),
            build: list.build,
        });
    }
    for feature in &results {
        println!(
            "{feature} ({})",
            flagscope_store::feature_state(feature.id)?
        );
    }
    eprintln!(
        "{}",
        messages::searched(results.len(), list.build, &list.path)
    );
    Ok(())
}

/// Imports a mach2 list as the list of `build` (RF-08).
fn import(file: &Path, build: &str) -> Result<(), CliError> {
    let build = parse_build(build)?;
    let saved_at = flagscope_scanner::import_mach2(&ScanOptions::for_this_machine()?, file, build)?;
    eprintln!("{}", messages::imported(build, &saved_at));
    Ok(())
}

/// `%LOCALAPPDATA%\flagscope`.
fn data_directory() -> Result<PathBuf, CliError> {
    std::env::var_os("LOCALAPPDATA")
        .map(|directory| PathBuf::from(directory).join("flagscope"))
        .ok_or(CliError::Scan(flagscope_scanner::Error::Environment {
            variable: "LOCALAPPDATA",
        }))
}

/// Enables, disables, or resets `ids` through the elevated step (RF-03).
fn change(action: Action, ids: &[String]) -> Result<(), CliError> {
    let ids = ids
        .iter()
        .map(|text| FeatureId::parse(text).ok_or_else(|| CliError::InvalidFeatureId(text.clone())))
        .collect::<Result<Vec<_>, _>>()?;
    run_operation(&Operation::Change(vec![(action, ids)]))
}

/// Reverts the snapshot `name` through the elevated step (RF-05.2).
fn revert(name: &str) -> Result<(), CliError> {
    let operation = Operation::parse(&format!("revert {name}"))
        .ok_or_else(|| CliError::InvalidSnapshotName(name.to_owned()))?;
    run_operation(&operation)
}

/// Writes `operation` for the elevated step, starts it (one elevation
/// prompt), waits for it, and shows its message (AD-37).
fn run_operation(operation: &Operation) -> Result<(), CliError> {
    let program = std::env::current_exe().map_err(CliError::Elevation)?;
    let operations = data_directory()?.join("operations");
    match flagscope_store::request(&program, &operations, operation) {
        Ok(message) => {
            eprint!("{message}");
            Ok(())
        }
        Err(flagscope_store::Error::Declined) => Err(CliError::ElevationDeclined),
        Err(flagscope_store::Error::Elevation(error)) => Err(CliError::Elevation(error)),
        Err(flagscope_store::Error::StepFailed(message)) => Err(CliError::Applied(message)),
        Err(error) => Err(CliError::Store(error)),
    }
}

/// The elevated step (AD-37): reads one operation from a file in this user's
/// operations folder, applies it, and writes its message next to the file.
fn apply(file: &Path) -> Result<(), CliError> {
    let data = data_directory()?;
    let operations = data.join("operations");
    let outcome = read_operation(file, &operations).and_then(|operation| {
        flagscope_store::apply(&operation, &data.join("snapshots"))
            .map(|name| messages::applied(&operation, &name))
            .map_err(CliError::Store)
    });
    let message = match &outcome {
        Ok(message) => message.clone(),
        Err(error) => messages::cli_error(error),
    };
    // The result is written only next to a valid input file, never at a path
    // an unelevated program chose freely.
    if let Some(input) = valid_input(file, &operations) {
        let _ = fs::write(input.with_extension("result"), format!("{message}\n"));
    }
    outcome.map(|message| eprintln!("{message}"))
}

/// `file` canonicalised, when it is `<digits>.txt` directly inside `operations`.
fn valid_input(file: &Path, operations: &Path) -> Option<PathBuf> {
    let file = fs::canonicalize(file).ok()?;
    let named = file
        .file_stem()
        .and_then(|stem| stem.to_str())
        .is_some_and(|stem| !stem.is_empty() && stem.bytes().all(|b| b.is_ascii_digit()))
        && file.extension().is_some_and(|extension| extension == "txt");
    let inside = file.parent() == Some(fs::canonicalize(operations).ok()?.as_path());
    (named && inside).then_some(file)
}

/// The one operation in `file`, which must be a valid input file (AD-37).
fn read_operation(file: &Path, operations: &Path) -> Result<Operation, CliError> {
    let invalid =
        |reason: &str| CliError::InvalidOperation(format!("{}: {reason}", file.display()));
    let input = valid_input(file, operations)
        .ok_or_else(|| invalid("not an operation file of flagscope"))?;
    let text = fs::read_to_string(&input).map_err(|error| invalid(&error.to_string()))?;
    let line = text.strip_suffix('\n').unwrap_or(&text);
    if line.contains(['\n', '\r']) {
        return Err(invalid("more than one line"));
    }
    Operation::parse(line).ok_or_else(|| invalid("not a valid operation"))
}

/// Prints the saved snapshots, newest first (RF-05.1).
fn list_snapshots() -> Result<(), CliError> {
    let directory = data_directory()?.join("snapshots");
    let found = flagscope_store::snapshots(&directory)?;
    if found.is_empty() {
        eprintln!("{}", messages::no_snapshots(&directory));
    }
    for snapshot in &found {
        println!("{}", messages::snapshot_line(snapshot));
    }
    Ok(())
}

/// Prepares the saved list of the installed build for a pull request to
/// flagscope/feature-lists.
fn contribute(repository: &Path) -> Result<(), CliError> {
    let options = ScanOptions::for_this_machine()?;
    let written = flagscope_scanner::prepare_contribution(&options, repository)?;
    eprintln!("{}", messages::contribution_written(&written));
    Ok(())
}

/// Gets the feature list of the installed build (saved or scanned), prints it,
/// and writes it to `output` when given.
fn scan(
    output: Option<&Path>,
    overwrite: bool,
    rescan: bool,
    keep_symbol_files: bool,
    full: bool,
    binaries: Vec<String>,
    use_nearest: bool,
) -> Result<(), CliError> {
    // Checked before scanning so that a scan of almost an hour is not lost at the end.
    if let Some(path) = output
        && !overwrite
        && path.exists()
    {
        return Err(CliError::OutputExists(path.to_owned()));
    }

    let mut options = ScanOptions::for_this_machine()?;
    options.keep_symbol_files = keep_symbol_files;
    if full {
        options.mode = ScanMode::Full;
    }
    options.binaries = binaries;
    options.use_nearest = use_nearest;
    // Keeping symbol files only makes sense for a scan that downloads them.
    let rescan = rescan || keep_symbol_files;
    let build = flagscope_scanner::installed_build()?;
    eprintln!(
        "{}",
        messages::starting(
            build,
            rescan,
            options.effective_mode(),
            keep_symbol_files,
            &options.binaries
        )
    );
    let mut progress = console::ConsoleProgress::new();
    let list = flagscope_scanner::feature_list(&options, rescan, &mut progress);
    progress.finish();
    let list = list?;

    if let Some(path) = output {
        write_output(path, &list.features, overwrite)?;
    }
    println!("{}", messages::build_line(&list));
    for feature in &list.features {
        println!("{feature}");
    }
    match &list.source {
        ListSource::Saved => eprintln!("{}", messages::loaded(&list)),
        ListSource::Published(header) => eprintln!("{}", messages::published(&list, header)),
        ListSource::Nearest(header) => eprintln!("{}", messages::nearest_used(&list, header)),
        ListSource::Scanned(report) | ListSource::Targeted(report) => {
            let kept = keep_symbol_files.then_some(report.symbol_directory.as_path());
            let mode = options.effective_mode();
            let saved_at = matches!(list.source, ListSource::Scanned(_)).then_some(&list.saved_at);
            eprintln!(
                "{}",
                messages::summary(report, saved_at.map(PathBuf::as_path), mode, kept)
            );
            eprintln!("{}", messages::actual(report, progress.estimate.as_ref()));
        }
    }
    if let Some(path) = output {
        eprintln!("{}", messages::written(path));
    }
    Ok(())
}

/// Writes the list to `path`, refusing to replace an existing file unless
/// `overwrite` is set.
fn write_output(path: &Path, features: &[Feature], overwrite: bool) -> Result<(), CliError> {
    let output_error = |error| CliError::Output(path.to_owned(), error);
    let mut options = OpenOptions::new();
    options.write(true);
    if overwrite {
        options.create(true).truncate(true);
    } else {
        // Fails if the file appeared during the scan.
        options.create_new(true);
    }
    let file = options.open(path).map_err(|error| {
        if error.kind() == io::ErrorKind::AlreadyExists {
            CliError::OutputExists(path.to_owned())
        } else {
            output_error(error)
        }
    })?;
    if let Err(error) = flagscope_core::write_list(BufWriter::new(file), features) {
        // A partly written list is worse than none.
        let _ = fs::remove_file(path);
        return Err(output_error(error));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory as _;

    use super::*;

    #[test]
    fn the_command_line_definition_is_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn use_nearest_conflicts_with_rescan_binary_and_keep_symbol_files() {
        let conflicts: [&[&str]; 3] = [
            &["--rescan"],
            &["--binary", "explorer.exe"],
            &["--keep-symbol-files"],
        ];
        for extra in conflicts {
            let args = ["flagscope", "scan", "--use-nearest"]
                .into_iter()
                .chain(extra.iter().copied());
            assert!(Cli::try_parse_from(args).is_err(), "{extra:?}");
        }
        assert!(Cli::try_parse_from(["flagscope", "scan", "--use-nearest"]).is_ok());
    }
}
