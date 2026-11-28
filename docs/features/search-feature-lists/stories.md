> Status: approved
> Last updated: 2026-11-28
> Mode: new-feature

# User stories: search-feature-lists

The criteria are observed on the user's machine (Windows 11 x64), from a console that is not elevated. The searched list is the one saved for build 26300.10075 (7,402 entries), which contains `FileExplorerNavpaneFixes: 40767182`. The mach2 list is `features/ge_release/amd64/26100.1.txt` from `riverar/mach2`, downloaded by the user to a folder outside the repository. Imported lists created while verifying are deleted afterwards.

## HU-22: Search a list by feature ID

Covers: RF-09.1, RF-09.3

**Story.** As an advanced Windows user, I want to look up a feature ID in the feature list, so that I learn the name of a feature I only know by number.

**Acceptance criteria.**

1. CA-22.1: Searching for `40767182` shows the entry `FileExplorerNavpaneFixes: 40767182` first, and names build 26300.10075 as the list searched.
2. CA-22.2: Searching for an ID that the list does not contain shows a message that names the query and the build, and shows no entry.
3. CA-22.3: Searching with the build named as `26300.10075` gives the same result as CA-22.1, and naming a build that has no saved list shows a message that names that build.

**Status.** verified

## HU-23: Search a list by part of a name

Covers: RF-09.2, RF-09.3

**Story.** As an advanced Windows user, I want to find features by typing part of their name, however it is spelled, so that I find a feature without knowing its exact name.

**Acceptance criteria.**

1. CA-23.1: Searching for `explorernavfix` shows `FileExplorerNavpaneFixes: 40767182` among its results.
2. CA-23.2: Searching for `FILEEXPLORERNAVPANEFIXES` shows `FileExplorerNavpaneFixes: 40767182` as its first result.
3. CA-23.3: Searching for `navpane` shows every entry whose name contains `navpane` ignoring case before any entry that only matches with characters between them, and the number of results equals the number of names in the list that a script finds matching the rule of RF-09.2. (Reworded and approved on 2026-11-28 from `fileexplorer`, whose matches are all unbroken, so its ordering was never exercised.)

**Status.** verified

## HU-24: See the state of each search result

Covers: RF-20.1

**Story.** As an advanced Windows user, I want each search result to show its state on my machine, so that I see at once whether the feature I found is enabled.

**Acceptance criteria.**

1. CA-24.1: For every result of the search for `fileexplorer`, the state shown equals the state `flagscope state <ID>` prints for that ID, compared by a script, with zero differences.

**Status.** verified

## HU-25: Import a mach2 list

Covers: RF-08.1, RF-08.2, RF-08.3, RF-08.4

**Story.** As an advanced Windows user, I want to load the list mach2 published for an earlier build, so that I can search the features of a build flagscope has not scanned.

**Acceptance criteria.**

1. CA-25.1: Importing `26100.1.txt` as build 26100.1 saves a list whose entries equal, line for line after removing leading spaces, the file's `Name: ID` lines, as compared by a script, including the names that are the ID itself and the names with a `|mach2.warning` suffix.
2. CA-25.2: After CA-25.1, searching the list of build 26100.1 for one of its IDs shows that entry.
3. CA-25.3: Importing a copy of that file with one line changed to `not a feature` shows a message that names the file and that line number, and saves no list.
4. CA-25.4: Importing `26100.1.txt` as build 26300.10075, whose list was scanned on the machine, shows a message that names the list kept, and the saved list is unchanged byte for byte.

**Status.** verified
