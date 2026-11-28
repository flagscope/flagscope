> Status: approved
> Last updated: 2026-11-28
> Mode: new-feature

# Plan: search-feature-lists

## Order

1. HU-22: first, because it adds the search command and the choice of which build's list is searched, on a list that already exists on the machine (no import needed).
2. HU-23: adds fuzzy name search to the same command.
3. HU-24: adds each result's state, read through `flagscope-store` (`read-feature-states`).
4. HU-25: last, because its criteria are observed by searching the imported list (CA-25.2), so search must exist first.

## Dependencies

- HU-23 and HU-24 depend on HU-22 (same command and the same choice of list).
- HU-24 depends on `flagscope-store` (AD-27 to AD-30).
- HU-25 depends on HU-22 for CA-25.2, and needs the user to download `26100.1.txt` from `riverar/mach2`.
- Phase 4 decided where the code lives (AD-31), where imported lists are saved and that `flagscope scan` never uses them (AD-32), the commands (AD-33), and the treatment of all-digits queries and the ranking within each group, without a dependency (AD-34).

## Risks

- Only the start of a mach2 list was read. If other files hold lines that are neither entries nor `##` sections, CA-25.1 fails and RF-08.1 must be revisited with the user. On 2026-11-28 the whole of `26100.1.txt` held only entries, five `##` sections, and blank lines; other mach2 files were not read.
- Showing a state per result costs one store query per result (about 0.02 ms each on the user's machine, measured for 4,878 IDs in `read-feature-states`), so a query that matches thousands of names stays fast.
