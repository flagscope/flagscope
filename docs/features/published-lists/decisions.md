> Status: approved
> Last updated: 2026-11-26
> Mode: new-project

# Decisions: published-lists

## AD-16: Store published lists as one text file per build, grouped by architecture and major build

Date: 2026-11-26
Context: published lists (RF-14, RF-15, RF-18) live in the public repository `flagscope/feature-lists`. mach2 kept hundreds of list and patch files side by side in a few folders, which made them hard to browse. The user asked for the lists to be organised by build and the repository to stay simple and follow the same rules as `flagscope`.
Alternatives considered:
- One flat folder of files named by build (mach2 style): simple to write, hard to browse once there are hundreds of builds.
- A single index file listing every build: makes lookups one request, but every contribution edits the same file, so pull requests conflict.
- JSON or CSV files: easy for programs, but harder to read and to review line by line in a pull request, and not compatible with the mach2 format the tool already reads (RF-08).
Decision: the path of a list is `<architecture>/<major>/<major>.<revision>.txt`, for example `x64/26300/26300.10075.txt`. The file is UTF-8 text: a header of `#` comment lines (build, architecture, flagscope version, scan mode, scan date), then one `Name: ID` line per feature, sorted by name. The tool finds the exact list from the build alone; for the nearest build (RF-15) it lists the files in the `<architecture>/<major>/` folder. The data is licensed CC0-1.0. Chosen by the user among the alternatives offered.
Consequences: no index file to maintain and no merge conflicts between contributions to different builds. Adding ARM64 later adds an `arm64/` folder without moving files. Reviewers read a list as plain lines in the pull request diff. The `#` header is the only addition to the mach2 line format, so readers of this format must skip comment lines.
Status: active

## AD-22: Saved lists carry the AD-16 header and a local source mark; only lists scanned here can be contributed

Date: 2026-11-27
Context: HU-06 must refuse to contribute a list that did not come from a scan on this machine (RF-18.2). Saved lists written before HU-06 were plain `Name: ID` lines with no record of where they came from, and published lists (HU-07) will also be saved locally.
Alternatives considered:
- A separate metadata file next to each saved list: keeps the list format untouched, but two files can get out of step.
- Trust any saved list: simplest, but a downloaded list could be sent back to `flagscope/feature-lists` as if it were a new scan.
Decision: a saved list starts with the AD-16 header (title, build, architecture, generator with flagscope version and scan mode, UTC scan date), then `# Source: scanned on this machine` when it came from a scan here, then the `Name: ID` lines. `flagscope contribute <folder>` copies the header and the lines to `<folder>/<architecture>/<major>/<build>.txt`, without the source line, and refuses lists without that line or without a header; it never overwrites an existing file. Readers of saved lists skip `#` lines, so loading is unchanged.
Consequences: lists saved before HU-06 must be scanned again before they can be contributed (a rescan with stored results takes under a minute). Published lists saved by HU-07 will carry a different source line and stay non-contributable. The architecture is written as `x64`, the only one flagscope supports (RNF-01).
Status: active

## AD-23: Download published lists from the raw-file URL of `main`, validate them, and save them as non-contributable local lists

Date: 2026-11-27
Context: HU-07 uses the list published in `flagscope/feature-lists` when no list is saved locally (RF-14). The file comes from the Internet, and anyone can propose a list through a pull request.
Alternatives considered:
- The GitHub REST API (`/repos/.../contents/...`): returns metadata too, but anonymous use is limited to 60 requests per hour per IP address.
- GitHub Pages or release assets: another publishing step to maintain for every merged list.
- Trust the downloaded file as it is: simplest, but a malformed or mismatched file would become the local list.
Decision: the list is fetched from `https://raw.githubusercontent.com/flagscope/feature-lists/main/<architecture>/<major>/<build>.txt` with the Windows TLS stack and a 60-second limit. HTTP 404 means "not published" and the scan follows; any other failure stops with a message that names `flagscope/feature-lists`. A downloaded file is accepted only if it is UTF-8, at most 16 MB, starts with an AD-16 header for exactly the installed build and `x64`, and contains only `Name: ID` lines with unique names. It is saved as the local list with the line `# Source: flagscope/feature-lists`, so later runs need no network and `contribute` refuses it (AD-22). `--rescan` and targeted scans never use published lists.
Consequences: a list merged a few minutes ago may still be missing from `raw.githubusercontent.com` (observed after PR #1); flagscope then scans, as for an unpublished build. Lists are trusted as far as the repository review goes: the validation catches malformed or mismatched files, not wrong IDs in a well-formed file.
Status: active

## AD-50: Find the nearest published build with one listing request, and offer its list instead of downloading it

Date: 2026-12-11
Context: RF-15 (HU-08) needs the published build nearest to the installed build when the installed build has no published list. The raw-file URL of AD-23 names one file and says nothing about which revisions exist, and its 404 still means "not published", so the nearest build cannot be found by probing it. Anonymous GitHub API requests are limited to 60 per hour per IP address (`plan.md`). This refines AD-23: its 404 path is unchanged.
Alternatives considered:
- Request the raw-file URL of each revision near the installed one: needs no listing, but guesses which revisions exist, costs one request per candidate, and can use up the anonymous limit in one run.
- Clone the repository or read its web pages: heavier than one request, and it depends on the page layout.
- An index file listing every build: rejected by AD-16, because every contribution would edit the same file.
- Save the nearest list as the list of the installed build: the next run would take it for the installed build's list, which CA-08.3 forbids, and the difference between the builds would be hidden.
- Use the nearest list without asking: RF-15.2 requires the user to choose between it and a scan.
Decision: the folder `x64/<major>` of `flagscope/feature-lists` is listed with one request to `https://api.github.com/repos/flagscope/feature-lists/contents/x64/<major>`, sent with the `User-Agent` header `flagscope`. It is sent at most once per run, and only when no list exists for the exact build. HTTP 404 means that the folder does not exist, so no build is offered. The file names are read from the JSON answer by a small reader, without a JSON library; a name counts only if it is exactly `<major>.<revision>.txt`, with the revision written as `Build` writes it. The nearest build is the listed revision of the same major build with the smallest difference to the installed revision, other than the installed revision itself. On a tie, the lower revision wins. Other major builds are never considered.
Without `--use-nearest`, `flagscope scan` prints an offer to stderr and exits with a failure code. The offer names the nearest build, states that it is not the installed build, names the installed build, and names the options `--use-nearest` and `--rescan`. It downloads neither a list nor a symbol file, and it saves nothing. The offer is an exit with a failure code, not an interactive prompt, so that a script can see that no exact list exists and the user chooses the next command.
With `--use-nearest`, the list of the nearest build is downloaded from the raw-file URL and checked as AD-23 checks a list, with the nearest build as the expected build. It is printed with the build it belongs to, before and after the list. It is not saved as the list of the installed build, so the next run offers it again. `--use-nearest` conflicts with `--rescan`, `--binary`, and `--keep-symbol-files`, because the last one implies `--rescan`.
A failed listing or download, including any answer other than 404 from the raw-file URL, stops with a message that names `flagscope/feature-lists` and saves nothing. A file that the listing names but the raw-file URL answers with 404 is such a failure, not a reason to scan.
Consequences: a run that finds no list of its own makes at most one listing request, out of the 60 anonymous requests per hour. The contents API lists at most 1,000 entries per folder, and the listing is not paginated, so with more published revisions of one major build the nearest one may be missed (a `shortcut:` comment marks this in the code). The listing and the raw-file URL can disagree for a few minutes after a merge. The installed revision is excluded from the choice, so an offer can name another revision, or none, while the exact list is not yet served. For scripts, a run that finds only a nearest build exits with a failure code unless `--use-nearest` or `--rescan` is given. A nearest-build list is never a contribution: it is not saved, and it carries no scan (AD-22). A failed listing stops the run, and its message names `--rescan` as the way out.
Status: active
