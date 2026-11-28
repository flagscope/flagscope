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
    /// Uses the list saved by an earlier scan of the same build; scans the build
    /// only when no list is saved or when asked to.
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
        } => scan(
            output.as_deref(),
            overwrite,
            rescan,
            keep_symbol_files,
            full,
            binaries,
        ),
        Command::State { id } => state(id.as_deref()),
        Command::Search { query, build } => search(&query, build.as_deref()),
        Command::Import { file, build } => import(&file, &build),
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
