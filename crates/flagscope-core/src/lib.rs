//! Domain types shared by every flagscope crate.

use std::fmt;
use std::io;

/// A Windows build, identified as `major.revision` (for example `26300.10075`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Build {
    /// Build number (`CurrentBuildNumber`), for example `26300`.
    pub major: u32,
    /// Update build revision (`UBR`), for example `10075`.
    pub revision: u32,
}

impl fmt::Display for Build {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.revision)
    }
}

impl Build {
    /// Parses a build written `<major>.<revision>`, for example `26100.1`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let (major, revision) = text.split_once('.')?;
        Some(Self {
            major: FeatureId::parse(major)?.0,
            revision: FeatureId::parse(revision)?.0,
        })
    }
}

/// The `#` header of a feature list in `flagscope/feature-lists` (AD-16).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListHeader {
    /// The build the list belongs to.
    pub build: Build,
    /// The architecture, for example `x64`.
    pub architecture: String,
    /// The tool, its version and scan mode, for example `flagscope 0.1.0, light scan`.
    pub generator: String,
    /// The scan date, `YYYY-MM-DD`.
    pub scanned: String,
}

/// First line of a list header.
const LIST_TITLE: &str = "# flagscope feature list";

impl ListHeader {
    /// The header as text lines, title first.
    #[must_use]
    pub fn lines(&self) -> [String; 5] {
        [
            LIST_TITLE.to_owned(),
            format!("# Build: {}", self.build),
            format!("# Architecture: {}", self.architecture),
            format!("# Generator: {}", self.generator),
            format!("# Scanned: {}", self.scanned),
        ]
    }

    /// Reads the header from the start of a list, or `None` if the list has
    /// no complete header.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        if lines.next()?.trim_end() != LIST_TITLE {
            return None;
        }
        let mut field = |name: &str| {
            lines
                .next()?
                .strip_prefix("# ")?
                .strip_prefix(name)?
                .strip_prefix(": ")
                .map(|value| value.trim_end().to_owned())
        };
        let build = field("Build")?;
        let (major, revision) = build.split_once('.')?;
        Some(Self {
            build: Build {
                major: major.parse().ok()?,
                revision: revision.parse().ok()?,
            },
            architecture: field("Architecture")?,
            generator: field("Generator")?,
            scanned: field("Scanned")?,
        })
    }
}

/// Identifier of a feature in the Windows feature configuration store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FeatureId(pub u32);

impl fmt::Display for FeatureId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FeatureId {
    /// Parses a feature ID written as an unsigned 32-bit decimal number, with
    /// digits only (no sign, no spaces).
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        text.parse().ok().map(Self)
    }
}

/// The state the feature configuration store holds for a feature ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FeatureState {
    /// No configuration overrides the feature's built-in default.
    Default,
    /// The feature is configured as disabled.
    Disabled,
    /// The feature is configured as enabled.
    Enabled,
}

impl fmt::Display for FeatureState {
    /// Formats the state as `default`, `disabled`, or `enabled`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Default => "default",
            Self::Disabled => "disabled",
            Self::Enabled => "enabled",
        })
    }
}

/// A feature: its name as published in Microsoft's symbols, and its ID.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Feature {
    /// Feature name, for example `FileExplorerNavpaneFixes`.
    pub name: String,
    /// Feature ID in the configuration store.
    pub id: FeatureId,
}

impl fmt::Display for Feature {
    /// Formats the feature as one entry of a feature list: `Name: ID`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.name, self.id)
    }
}

/// Writes `features` in the mach2 list format: one `Name: ID` line each, in
/// the given order.
///
/// # Errors
///
/// Returns the first error reported by `writer`.
pub fn write_list<W: io::Write>(mut writer: W, features: &[Feature]) -> io::Result<()> {
    for feature in features {
        writeln!(writer, "{feature}")?;
    }
    writer.flush()
}

/// Reads a list in the mach2 format: one `Name: ID` line per feature.
///
/// Empty lines and lines that start with `#` are skipped, as are leading and
/// trailing spaces.
///
/// # Errors
///
/// Returns the reader's error, or [`io::ErrorKind::InvalidData`] naming the
/// first line that is not `Name: ID`.
pub fn read_list<R: io::BufRead>(reader: R) -> io::Result<Vec<Feature>> {
    let mut features = Vec::new();
    for (index, line) in reader.lines().enumerate() {
        let line = line?;
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let feature = line
            .split_once(": ")
            .and_then(|(name, id)| {
                let id = id.trim().parse().ok()?;
                (!name.is_empty()).then(|| Feature {
                    name: name.to_owned(),
                    id: FeatureId(id),
                })
            })
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("line {} is not `Name: ID`: {line}", index + 1),
                )
            })?;
        features.push(feature);
    }
    Ok(features)
}

/// The features of `features` that match `query`, best match first (RF-09,
/// AD-34).
///
/// When `query` is a feature ID, the feature with that ID comes first. Then
/// come the features whose lowercased name equals the lowercased query, then
/// those whose name contains it, then those whose name contains its
/// characters in order; within each group, shorter names first, then byte
/// order. Each feature appears once.
#[must_use]
pub fn search<'a>(features: &'a [Feature], query: &str) -> Vec<&'a Feature> {
    let id = FeatureId::parse(query);
    let query = query.to_lowercase();
    let mut ranked: Vec<(u8, &Feature)> = features
        .iter()
        .filter_map(|feature| {
            let name = feature.name.to_lowercase();
            let group = if Some(feature.id) == id {
                0
            } else if name == query {
                1
            } else if name.contains(&query) {
                2
            } else if in_order(&name, &query) {
                3
            } else {
                return None;
            };
            Some((group, feature))
        })
        .collect();
    ranked.sort_by(|(a_group, a), (b_group, b)| {
        (a_group, a.name.len(), &a.name).cmp(&(b_group, b.name.len(), &b.name))
    });
    ranked.into_iter().map(|(_, feature)| feature).collect()
}

/// Whether `name` contains the characters of `query` in order.
fn in_order(name: &str, query: &str) -> bool {
    let mut name = name.chars();
    query.chars().all(|wanted| name.any(|c| c == wanted))
}

/// The UTC date of a Unix time, `YYYY-MM-DD` (proleptic Gregorian calendar).
#[must_use]
pub fn utc_date(seconds: u64) -> String {
    // Days since 1970-01-01 shifted to 0000-03-01, so leap days fall at the end of a year.
    let days = seconds / 86_400 + 719_468;
    let era = days / 146_097;
    let day_of_era = days % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_dates_follow_the_gregorian_calendar() {
        assert_eq!(utc_date(0), "1970-01-01");
        assert_eq!(utc_date(951_782_400), "2000-02-29");
        assert_eq!(utc_date(1_795_737_599), "2026-11-26");
    }

    fn feature(name: &str, id: u32) -> Feature {
        Feature {
            name: name.to_owned(),
            id: FeatureId(id),
        }
    }

    #[test]
    fn search_ranks_id_then_equal_then_piece_then_in_order() {
        let features = [
            feature("FileExplorerNavpaneFixes", 40_767_182),
            feature("ExplorerNav", 1),
            feature("XExplorerNavY", 2),
            feature("ExplorerX", 3),
            feature("Unrelated", 4),
            feature("40767182", 5),
        ];
        let names = |query| {
            search(&features, query)
                .iter()
                .map(|f| f.name.as_str())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            names("explorernav"),
            ["ExplorerNav", "XExplorerNavY", "FileExplorerNavpaneFixes"]
        );
        assert_eq!(names("EXPLORERNAVFIX"), ["FileExplorerNavpaneFixes"]);
        // An ID query finds its entry first, then names made of those digits.
        assert_eq!(names("40767182"), ["FileExplorerNavpaneFixes", "40767182"]);
        assert!(names("zzz").is_empty());
    }

    #[test]
    fn build_parses_major_and_revision_only() {
        assert_eq!(
            Build::parse("26100.1"),
            Some(Build {
                major: 26_100,
                revision: 1
            })
        );
        for text in ["26100", "26100.2314_WNC", "a.1", "1.2.3", ""] {
            assert_eq!(Build::parse(text), None, "{text:?}");
        }
    }

    #[test]
    fn feature_id_accepts_only_unsigned_32_bit_decimals() {
        assert_eq!(FeatureId::parse("0"), Some(FeatureId(0)));
        assert_eq!(FeatureId::parse("4294967295"), Some(FeatureId(u32::MAX)));
        for text in ["", "abc", "-1", "+1", " 1", "4294967296", "0x10"] {
            assert_eq!(FeatureId::parse(text), None, "{text:?}");
        }
    }

    #[test]
    fn write_list_writes_one_line_per_feature_in_order() {
        let features = [
            Feature {
                name: "Beta".to_owned(),
                id: FeatureId(2),
            },
            Feature {
                name: "Alpha".to_owned(),
                id: FeatureId(1),
            },
        ];
        let mut out = Vec::new();
        write_list(&mut out, &features).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "Beta: 2\nAlpha: 1\n");
    }

    #[test]
    fn read_list_reads_what_write_list_writes() {
        let features = vec![
            Feature {
                name: "Alpha".to_owned(),
                id: FeatureId(1),
            },
            Feature {
                name: "Beta".to_owned(),
                id: FeatureId(40_767_182),
            },
        ];
        let mut out = Vec::new();
        write_list(&mut out, &features).unwrap();
        assert_eq!(read_list(out.as_slice()).unwrap(), features);
    }

    #[test]
    fn read_list_skips_comments_blank_lines_and_indentation() {
        let text = "# Build: 26300.10075\n\n  Alpha: 1\nBeta: 2\n";
        let features = read_list(text.as_bytes()).unwrap();
        assert_eq!(features.len(), 2);
        assert_eq!(features[0].name, "Alpha");
    }

    #[test]
    fn read_list_rejects_malformed_lines() {
        for text in ["Alpha 1\n", "Alpha: x\n", ": 1\n", "Alpha: 99999999999\n"] {
            let error = read_list(text.as_bytes()).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidData, "{text}");
        }
    }

    #[test]
    fn list_header_round_trips_and_rejects_incomplete_headers() {
        let header = ListHeader {
            build: Build {
                major: 26_300,
                revision: 10_075,
            },
            architecture: "x64".to_owned(),
            generator: "flagscope 0.1.0, light scan".to_owned(),
            scanned: "2026-11-26".to_owned(),
        };
        let text = header.lines().join("\n") + "\nAlpha: 1\n";
        assert!(text.starts_with("# flagscope feature list\n# Build: 26300.10075\n"));
        assert_eq!(ListHeader::parse(&text), Some(header));
        assert_eq!(ListHeader::parse("Alpha: 1\n"), None);
        assert_eq!(
            ListHeader::parse("# flagscope feature list\n# Build: 26300\n"),
            None
        );
    }

    #[test]
    fn build_displays_as_major_dot_revision() {
        let build = Build {
            major: 26_300,
            revision: 10_075,
        };
        assert_eq!(build.to_string(), "26300.10075");
    }

    #[test]
    fn feature_displays_as_list_entry() {
        let feature = Feature {
            name: "FileExplorerNavpaneFixes".to_owned(),
            id: FeatureId(40_767_182),
        };
        assert_eq!(feature.to_string(), "FileExplorerNavpaneFixes: 40767182");
    }
}
