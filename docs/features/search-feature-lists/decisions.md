> Status: approved
> Last updated: 2026-11-28
> Mode: new-feature

# Decisions: search-feature-lists

## AD-31: Search is a pure function in `flagscope-core`; importing and finding lists live in `flagscope-scanner`

Date: 2026-11-28
Context: HU-22 to HU-25 add searching a list, importing a mach2 file, and finding which saved list belongs to a build. `flagscope-core` owns the domain types and the mach2 format with no I/O beyond readers and writers; `flagscope-scanner` owns saving lists per build (AD-09, AD-22); `flagscope-store` reads states (AD-27).
Alternatives considered:
- A new `flagscope-search` crate: clear name, but one function and its tests do not justify a crate.
- Put the search in `flagscope-cli`: no new public API, but the graphical user interface (`desktop-app`) would have to copy it.
Decision: `flagscope-core` gains `search(features, query)`, which returns the matching features in RF-09.2's order, with no I/O. `flagscope-scanner`'s list module gains importing a mach2 file and finding the saved list of a build (AD-32). `flagscope-cli` joins the results with `flagscope-store::feature_state` (RF-20.1). `read_list` in `flagscope-core` already skips `#` lines and leading spaces, so it reads mach2 files as they are.
Consequences: no new crate and no new dependency edge. The search is tested without the file system or Windows.
Status: active

## AD-32: Imported lists are saved apart from scanned and downloaded lists, and never replace one

Date: 2026-11-28
Context: saved lists live in `%LOCALAPPDATA%\flagscope\lists\<build>.txt` (AD-09), and `flagscope scan` uses the saved list of the installed build without scanning (AD-17). If an imported mach2 list were saved there for the installed build, `flagscope scan` would print it as that build's list. RF-08.4 forbids replacing a scanned or downloaded list.
Alternatives considered:
- Save imported lists in `lists\` with a source mark, and make `flagscope scan` skip them: one folder, but the scan pipeline would change to read source marks.
- Allow `--overwrite` on import: flexible, but it reopens RF-08.4.
Decision: imported lists are saved in `%LOCALAPPDATA%\flagscope\imported\<build>.txt`, with a header of three lines (`# flagscope feature list`, `# Build: <build>`, `# Source: imported from mach2 (<file name>)`) and then the entries as the file wrote them, without leading spaces. An import is refused, with a message naming the existing file, when `lists\<build>.txt` or `imported\<build>.txt` already exists. A search uses `lists\<build>.txt` when it exists and `imported\<build>.txt` otherwise, and names the file it read. The file is written through a temporary file and a rename, like saved lists.
Consequences: `flagscope scan`, `flagscope contribute` (AD-22), and the published-list path (AD-23) never see imported lists, so none of them changes. To import a build again, the user deletes the earlier imported file. Entries keep mach2's order, not sorted.
Status: active

## AD-33: `flagscope search <QUERY>` and `flagscope import <FILE> --build <BUILD>`

Date: 2026-11-28
Context: HU-22 to HU-25 need two command-line entry points (`clap`, AD-15). The other commands print data lines on standard output and messages on standard error.
Alternatives considered:
- Take the build of an import from the file name: no argument, but mach2 names files `26100.2314_WNC.txt`, so the name is not always a build.
- Print results as `Name: ID` with the state on another line: keeps the list format, but two lines per result.
Decision: `flagscope search <QUERY> [--build <BUILD>]` searches the list of the installed build, or of `--build`. It prints one line per result, `<Name>: <ID> (<state>)`, on standard output, and on standard error the file searched and the number of results. With no result it prints a message naming the query and the build, and exits with code 1. `flagscope import <FILE> --build <BUILD>` requires the build, written `<major>.<revision>`. Every message comes from the CLI's messages module.
Consequences: a line starts with `Name: ID`, so the list format still splits on the first `: `. The exit code lets scripts test whether anything was found.
Status: active

## AD-34: A query that is all digits matches an ID and names; ranking is our own code

Date: 2026-11-28
Context: the list of build 26300.10075 has names that are all digits (`1001620794: 62763728`), so a query such as `40767182` can be an ID and part of a name. RF-09.2 orders results in three groups: equal, unbroken piece, characters in order. Crates such as `fuzzy-matcher` and `nucleo` score matches their own way, which does not give those three groups.
Alternatives considered:
- Treat an all-digits query only as an ID: simple, but names made of digits could never be found by name.
- Use a fuzzy-matching crate and sort by its score: tested code, but its order is not RF-09.2's, and it adds a dependency to check against AD-11.
Decision: when the query is a feature ID (`FeatureId::parse`), the entry with that ID comes first, then the name matches. Name matching lowercases the query and each name, and puts each name in the first group it fits: equal, contains the query, contains its characters in order. Within a group, shorter names come first, then names in byte order. An entry appears once.
Consequences: about twenty lines with unit tests, no dependency. The order within a group is fixed and repeatable, which the comparison script of CA-23.3 needs. Lowercasing uses Unicode rules; the observed names are ASCII.
Status: active
