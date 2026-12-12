//! Feature lists published in `flagscope/feature-lists` (RF-14, RF-15, AD-16,
//! AD-23, AD-50).

use std::io::Read as _;
use std::time::Duration;

use flagscope_core::{Build, Feature, ListHeader};

/// Raw-file base URL of the `main` branch of `flagscope/feature-lists`.
pub const FEATURE_LISTS_URL: &str =
    "https://raw.githubusercontent.com/flagscope/feature-lists/main";
/// Contents API of `flagscope/feature-lists`, which lists the files of a
/// folder (AD-50).
pub const FEATURE_LISTS_CONTENTS_URL: &str =
    "https://api.github.com/repos/flagscope/feature-lists/contents";
/// Architecture of the lists flagscope reads (RNF-01).
const ARCHITECTURE: &str = "x64";
/// Largest list accepted. Published lists are about 0.2 MB; anything far
/// larger is not a feature list.
const MAX_LIST_BYTES: u64 = 16 * 1024 * 1024;
/// Largest folder listing accepted. The API lists at most 1,000 entries, about
/// 1.5 MB of JSON.
const MAX_LISTING_BYTES: u64 = 8 * 1024 * 1024;
/// Longest wait for the whole download of a list or a listing.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(60);

/// A published list, checked against the build it was requested for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PublishedList {
    pub header: ListHeader,
    pub features: Vec<Feature>,
}

/// Why a published list could not be used.
#[derive(Debug)]
pub(crate) enum PublishedError {
    /// The repository could not be reached, or answered with an error other
    /// than "not found", or its answer could not be read.
    Unreachable { url: String, reason: String },
    /// The file is not a valid list for the build requested.
    Invalid { url: String, reason: String },
}

/// URL of the published list of `build`.
pub(crate) fn url(base: &str, build: Build) -> String {
    format!("{base}/{ARCHITECTURE}/{}/{build}.txt", build.major)
}

/// HTTP agent with Windows' own TLS stack, as for the symbol server (AD-07).
fn agent() -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::NativeTls)
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_global(Some(DOWNLOAD_TIMEOUT))
        .build()
        .new_agent()
}

/// Downloads the published list of `build`. Returns `Ok(None)` when no list is
/// published for it (HTTP 404).
pub(crate) fn fetch(base: &str, build: Build) -> Result<Option<PublishedList>, PublishedError> {
    let url = url(base, build);
    let unreachable = |reason: String| PublishedError::Unreachable {
        url: url.clone(),
        reason,
    };
    let response = match agent().get(&url).call() {
        Ok(response) => response,
        Err(ureq::Error::StatusCode(404)) => return Ok(None),
        Err(error) => return Err(unreachable(error.to_string())),
    };
    let mut bytes = Vec::new();
    response
        .into_body()
        .into_reader()
        .take(MAX_LIST_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| unreachable(error.to_string()))?;
    parse(&bytes, build)
        .map(Some)
        .map_err(|reason| PublishedError::Invalid { url, reason })
}

/// The builds of `major` that have a published list, from the folder
/// `x64/<major>` of `contents_url` (AD-50). A folder that does not exist has
/// none.
pub(crate) fn listed_builds(contents_url: &str, major: u32) -> Result<Vec<Build>, PublishedError> {
    let url = format!("{contents_url}/{ARCHITECTURE}/{major}");
    let unreachable = |reason: String| PublishedError::Unreachable {
        url: url.clone(),
        reason,
    };
    // GitHub refuses anonymous requests without a User-Agent.
    let response = match agent().get(&url).header("User-Agent", "flagscope").call() {
        Ok(response) => response,
        Err(ureq::Error::StatusCode(404)) => return Ok(Vec::new()),
        Err(error) => return Err(unreachable(error.to_string())),
    };
    let mut bytes = Vec::new();
    response
        .into_body()
        .into_reader()
        .take(MAX_LISTING_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| unreachable(error.to_string()))?;
    if bytes.len() as u64 > MAX_LISTING_BYTES {
        return Err(unreachable(format!(
            "larger than {MAX_LISTING_BYTES} bytes"
        )));
    }
    let text = std::str::from_utf8(&bytes).map_err(|_| unreachable("not UTF-8 text".to_owned()))?;
    let names = listing_names(text)
        .ok_or_else(|| unreachable("the answer is not a list of files".to_owned()))?;
    Ok(builds_of(&names, major))
}

/// The published build nearest to `installed` (RF-15.1): the build of the same
/// major build with the smallest difference in revision, other than
/// `installed` itself. On a tie, the lower revision. `None` if there is none.
pub(crate) fn nearest(builds: &[Build], installed: Build) -> Option<Build> {
    builds
        .iter()
        .copied()
        .filter(|build| build.major == installed.major && build.revision != installed.revision)
        .min_by_key(|build| (build.revision.abs_diff(installed.revision), build.revision))
}

/// The builds of `major` named by `names`. Only names that are exactly
/// `<major>.<revision>.txt` count (AD-16); others are ignored.
fn builds_of(names: &[String], major: u32) -> Vec<Build> {
    names
        .iter()
        .filter_map(|name| {
            let build = Build::parse(name.strip_suffix(".txt")?)?;
            (build.major == major && *name == format!("{build}.txt")).then_some(build)
        })
        .collect()
}

/// The `name` of each entry of a GitHub contents listing, which is a JSON array
/// of objects. Returns `None` if `json` is not a complete array. Only the `name`
/// members of the entries count: strings in other members are skipped.
// shortcut: a folder listing is not paginated, so folders beyond 1,000 files
// are read incompletely; upgrade with the git trees API when one nears that size.
fn listing_names(json: &str) -> Option<Vec<String>> {
    if !json.trim_start().starts_with('[') {
        return None;
    }
    let bytes = json.as_bytes();
    let mut names = Vec::new();
    let mut depth = 0_usize;
    // Set after a key `name` of an entry, until its value has been read.
    let mut name_follows = false;
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => {
                let (text, after) = string_at(json, index)?;
                if bytes.get(skip_whitespace(bytes, after)) == Some(&b':') {
                    name_follows = depth == 2 && text == "name";
                } else if name_follows {
                    names.push(text.to_owned());
                    name_follows = false;
                }
                index = after;
            }
            b'[' | b'{' => {
                depth += 1;
                name_follows = false;
                index += 1;
            }
            b']' | b'}' => {
                depth = depth.checked_sub(1)?;
                name_follows = false;
                index += 1;
            }
            b':' | b' ' | b'\t' | b'\r' | b'\n' => index += 1,
            _ => {
                name_follows = false;
                index += 1;
            }
        }
    }
    (depth == 0).then_some(names)
}

/// The text of the JSON string whose opening quote is at `start`, and the index
/// after its closing quote. Escapes stay as written: a name with an escape can
/// never be a file name (AD-16), so it is ignored.
fn string_at(json: &str, start: usize) -> Option<(&str, usize)> {
    let bytes = json.as_bytes();
    let mut index = start + 1;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => index += 2,
            b'"' => return Some((&json[start + 1..index], index + 1)),
            _ => index += 1,
        }
    }
    None
}

/// The index of the first byte at or after `index` that is not white space.
fn skip_whitespace(bytes: &[u8], mut index: usize) -> usize {
    while bytes.get(index).is_some_and(u8::is_ascii_whitespace) {
        index += 1;
    }
    index
}

/// Checks downloaded bytes and turns them into a list for `build`.
///
/// The bytes come from the Internet, so they are accepted only if they are
/// UTF-8, not too large, start with an AD-16 header for this exact build and
/// architecture, and contain only `Name: ID` lines with unique names.
fn parse(bytes: &[u8], build: Build) -> Result<PublishedList, String> {
    if bytes.len() as u64 > MAX_LIST_BYTES {
        return Err(format!("larger than {MAX_LIST_BYTES} bytes"));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "not UTF-8 text".to_owned())?;
    let header = ListHeader::parse(text).ok_or("no flagscope list header")?;
    if header.build != build {
        return Err(format!(
            "the header names build {}, not {build}",
            header.build
        ));
    }
    if header.architecture != ARCHITECTURE {
        return Err(format!(
            "the header names architecture {}",
            header.architecture
        ));
    }
    let features = flagscope_core::read_list(text.as_bytes()).map_err(|error| error.to_string())?;
    let mut names: Vec<&str> = features
        .iter()
        .map(|feature| feature.name.as_str())
        .collect();
    names.sort_unstable();
    if let Some(pair) = names.windows(2).find(|pair| pair[0] == pair[1]) {
        return Err(format!("the name {} appears twice", pair[0]));
    }
    Ok(PublishedList { header, features })
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUILD: Build = Build {
        major: 26_300,
        revision: 10_075,
    };

    fn build(revision: u32) -> Build {
        Build {
            major: 26_300,
            revision,
        }
    }

    fn list(header_build: &str, architecture: &str, body: &str) -> String {
        format!(
            "# flagscope feature list\n# Build: {header_build}\n# Architecture: {architecture}\n\
             # Generator: flagscope 0.1.0, light scan\n# Scanned: 2026-11-27\n{body}"
        )
    }

    /// A listing as the GitHub contents API answers it, with a value that
    /// contains a quoted `"name"` that must not be read.
    const LISTING: &str = r#"[
  {
    "name": "26300.10070.txt",
    "path": "x64/26300/26300.10070.txt",
    "type": "file",
    "_links": {
      "self": "https://api.github.com/repos/flagscope/feature-lists/contents/x64/26300/26300.10070.txt"
    }
  },
  {
    "name": "26300.10090.txt",
    "path": "x64/26300/26300.10090.txt",
    "description": "a \"name\": \"26300.10000.txt\" inside a value",
    "type": "file"
  }
]"#;

    #[test]
    fn url_follows_the_repository_layout() {
        assert_eq!(
            url(FEATURE_LISTS_URL, BUILD),
            "https://raw.githubusercontent.com/flagscope/feature-lists/main/x64/26300/26300.10075.txt"
        );
    }

    #[test]
    fn names_are_read_from_the_entries_of_a_listing() {
        assert_eq!(
            listing_names(LISTING),
            Some(vec![
                "26300.10070.txt".to_owned(),
                "26300.10090.txt".to_owned()
            ])
        );
        assert_eq!(
            listing_names(r#"[{"name":"26300.10070.txt","type":"file"},{"name" : "README.md"}]"#),
            Some(vec!["26300.10070.txt".to_owned(), "README.md".to_owned()])
        );
        assert_eq!(listing_names("[]"), Some(Vec::new()));
    }

    #[test]
    fn answers_that_are_not_complete_listings_have_no_names() {
        for text in ["", r#"{"message":"Not Found"}"#, r#"[{"name":"a""#, "[{"] {
            assert_eq!(listing_names(text), None, "{text}");
        }
    }

    #[test]
    fn only_canonical_names_of_the_major_build_are_builds() {
        let names: Vec<String> = [
            "26300.10070.txt",
            "26300.10090.txt.bak",
            "26300.010071.txt",
            "26300.+10072.txt",
            "26200.10080.txt",
            "README.md",
        ]
        .map(str::to_owned)
        .to_vec();
        assert_eq!(builds_of(&names, 26_300), vec![build(10_070)]);
    }

    #[test]
    fn the_closest_lower_revision_is_nearest_when_it_is_closer() {
        let builds = [build(10_070), build(10_100)];
        assert_eq!(nearest(&builds, BUILD), Some(build(10_070)));
    }

    #[test]
    fn the_closest_higher_revision_is_nearest_when_it_is_closer() {
        let builds = [build(10_000), build(10_078)];
        assert_eq!(nearest(&builds, BUILD), Some(build(10_078)));
    }

    #[test]
    fn a_tie_goes_to_the_lower_revision() {
        let builds = [build(10_080), build(10_070)];
        assert_eq!(nearest(&builds, BUILD), Some(build(10_070)));
    }

    #[test]
    fn the_installed_revision_and_other_major_builds_are_never_nearest() {
        assert_eq!(nearest(&[BUILD], BUILD), None);
        let other_major = Build {
            major: 26_200,
            revision: 10_075,
        };
        assert_eq!(nearest(&[other_major], BUILD), None);
        assert_eq!(
            nearest(&[BUILD, build(10_090), other_major], BUILD),
            Some(build(10_090))
        );
        assert_eq!(nearest(&[], BUILD), None);
    }

    #[test]
    fn a_nearest_list_is_checked_against_its_own_build() {
        let text = list("26300.10070", "x64", "Alpha: 1\n");
        assert!(parse(text.as_bytes(), build(10_070)).is_ok());
        assert!(parse(text.as_bytes(), BUILD).is_err());
    }

    #[test]
    fn valid_list_for_the_build_is_accepted() {
        let parsed = parse(
            list("26300.10075", "x64", "Alpha: 1\nBeta: 2\n").as_bytes(),
            BUILD,
        )
        .unwrap();
        assert_eq!(parsed.features.len(), 2);
        assert_eq!(parsed.header.build, BUILD);
    }

    #[test]
    fn lists_that_do_not_match_or_are_malformed_are_rejected() {
        let cases = [
            list("26300.10076", "x64", "Alpha: 1\n"),
            list("26300.10075", "arm64", "Alpha: 1\n"),
            list("26300.10075", "x64", "Alpha 1\n"),
            list("26300.10075", "x64", "Alpha: 1\nAlpha: 2\n"),
            "Alpha: 1\n".to_owned(),
        ];
        for case in cases {
            assert!(parse(case.as_bytes(), BUILD).is_err(), "{case}");
        }
        assert!(parse(&[0xFF, 0xFE], BUILD).is_err());
        let huge = vec![b'a'; usize::try_from(MAX_LIST_BYTES).unwrap() + 1];
        assert!(parse(&huge, BUILD).is_err());
    }
}
