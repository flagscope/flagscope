> Status: approved
> Last updated: 2026-11-28
> Mode: new-feature

# Requirements: search-feature-lists

Feature for the advanced Windows user: find a feature by name or by ID in a feature list, see its state on the machine, and load the lists that mach2 published for builds flagscope has not scanned. Until the graphical user interface exists (`desktop-app`), these capabilities are delivered through the `flagscope` command line, as in `read-feature-states`. [inferred]

The mach2 lists come from the archived repository `riverar/mach2` (archived on 2024-12-14, GPL-3.0), under `features/<channel>/<architecture>/<build>.txt`. Read on 2026-11-28 from `features/ge_release/amd64/26100.1.txt`: the file starts with a `## Unknown:` line, its entries are indented by two spaces (`  Name: ID`), some names are the ID itself (`27285228: 27285228`), and some carry a suffix mach2 added (`GraphRecentItemsManagerEnabled|mach2.warning.duplicate0: 38294196`). While verifying HU-25 the whole file was read: besides its 3,099 entries it holds only five `##` section lines (`Unknown`, `Always Enabled`, `Enabled By Default`, `Disabled By Default`, `Always Disabled`) and blank lines.

## Functional

### RF-08.1: Import a mach2 list from a file

Refines: RF-08
The system must read a local file in the mach2 format (`Name: ID` lines, with or without leading spaces, and `##` section lines, which carry no feature) and save its features as the list of the build the user states.

### RF-08.2: Names are kept as written

Refines: RF-08
The system must keep each imported name exactly as the file writes it, including names that are the ID itself and names with a suffix mach2 added. (chosen by the user among the alternatives offered)

### RF-08.3: A malformed file is not imported

Refines: RF-08
When a line of the file is neither a `Name: ID` line, a `##` section line, nor blank, the system must say so, naming the file and the line number, and must save nothing.

### RF-08.4: An import does not replace another list

Refines: RF-08
When a list scanned on the machine or downloaded from `flagscope/feature-lists` is already saved for the build, the system must not replace it with an imported list, and must say which list is kept. [inferred]

### RF-09.1: Search by exact ID

Refines: RF-09
When the query is a feature ID, the system must show the entry of the list whose ID equals it.

### RF-09.2: Fuzzy search by name

Refines: RF-09
The system must show every entry of the list whose name contains the characters of the query in order, ignoring letter case, even when other characters lie between them, ranked from best to worst match: a name equal to the query first, then names that contain the query as one unbroken piece, then the rest.

### RF-09.3: The list that is searched

Refines: RF-09
The system must search the list saved for the installed build, or the list saved for a build the user names, and must say which build's list it searched. [inferred]

### RF-20.1: State of each result

Refines: RF-20
Every result must show the state that `flagscope state <ID>` shows for its ID (RF-01.1) at the time of the search.
