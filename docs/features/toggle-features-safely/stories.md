> Status: approved
> Last updated: 2026-11-28
> Mode: new-feature

# User stories: toggle-features-safely

These criteria change the real feature store of the user's machine (Windows 11 x64), with the user's agreement (2026-11-28). They change only feature IDs `1` and `2`, which are absent from the feature list of build 26300.10075 and on 2026-11-28 ViVeTool reported no configuration for either of them in the runtime store or the boot store, so no feature changes behaviour, and every criterion ends with those IDs reverted. The reference for what the machine holds is ViVeTool 0.3.4, run on the same machine: `/query /id:<ID>` for the runtime store, `/query /id:<ID> /store:boot` for the boot store, and `/query` and `/query /store:boot` for the whole of each store. Before the first criterion, the output of `/query` and `/query /store:boot` is saved as the starting point. Criteria that need a reboot say so; the user reboots. The assistant's commands run inside the Claude desktop app, which is an MSIX package: Windows redirects what they write under `%LOCALAPPDATA%` to `%LOCALAPPDATA%\Packages\Claude_pzs8sxrjxfjjc\LocalCache\Local`, so the snapshots and operation files of these criteria live there, while feature stores and the registry are not redirected (the user's administrator console saw the same registry keys, 2026-11-29).

## HU-26: Change feature states with a snapshot first

Covers: RF-03.1, RF-03.2, RF-03.3, RF-04.1

**Story.** As an advanced Windows user, I want to enable, disable, or reset features by ID, with a snapshot taken first, so that I can try a hidden feature knowing I can undo the change.

**Acceptance criteria.**

1. CA-26.1: Enabling IDs `1` and `2` in one command makes ViVeTool report both as enabled, at the priority flagscope writes, in the runtime store and in the boot store.
2. CA-26.2: After CA-26.1, a new snapshot exists that records, for IDs `1` and `2` and for each store, that there was no configuration at that priority before.
3. CA-26.3: Disabling ID `1` makes ViVeTool report it as disabled in both stores; resetting it makes ViVeTool report no configuration for it at that priority in either store, and `flagscope state 1` print `1: default`.
4. CA-26.4: After a reboot, ViVeTool still reports ID `2` as enabled in the runtime store.
5. CA-26.5: When the snapshot cannot be saved (its folder is made read-only for the test), enabling ID `1` prints a message about the snapshot, exits with a non-zero code, and ViVeTool's output for ID `1` in both stores is the same as before the command.
6. CA-26.6: Enabling `1 abc` prints a message that names `abc` as not a feature ID, exits with a non-zero code, and ViVeTool's output for ID `1` in both stores is the same as before the command.

**Status.** verified

## HU-27: Administrator rights only to apply

Covers: RNF-04.3

**Story.** As an advanced Windows user, I want flagscope to ask for administrator rights only when it applies a change, so that nothing else it does runs with those rights.

**Acceptance criteria.**

1. CA-27.1: Enabling ID `1` from a console at `Mandatory Label\Medium Mandatory Level` shows one elevation prompt; declining it prints a message, exits with a non-zero code, and leaves ViVeTool's output for ID `1` in both stores as before.
2. CA-27.2: Starting the elevated step directly, from an elevated console, with an input that is not a valid operation (an empty file, and a file naming the ID `abc`) prints a message, exits with a non-zero code, and leaves ViVeTool's output for IDs `1` and `2` in both stores as before.

**Status.** verified

## HU-28: List snapshots

Covers: RF-05.1

**Story.** As an advanced Windows user, I want to see the snapshots flagscope took, so that I can choose which change to undo.

**Acceptance criteria.**

1. CA-28.1: After CA-26.1 and CA-26.3, listing snapshots shows one entry per operation, newest first, each with its date and time, its operation (enable, disable, reset, or revert), and its IDs.

**Status.** verified

## HU-29: Revert a snapshot

Covers: RF-05.2, RF-04.1

**Story.** As an advanced Windows user, I want to revert a snapshot, so that the features I changed return to how they were.

**Acceptance criteria.**

1. CA-29.1: Reverting the snapshot of CA-26.1 makes ViVeTool report no configuration at the priority flagscope writes for IDs `1` and `2` in either store.
2. CA-29.2: After CA-29.1, the output of ViVeTool's `/query` and `/query /store:boot` equals the starting point, compared by a script, with zero differences, and the same holds after a reboot.
3. CA-29.3: After disabling ID `1` (snapshot A) and then enabling it (snapshot B), reverting snapshot B makes ViVeTool report ID `1` as disabled at the priority flagscope writes in both stores.
4. CA-29.4: A revert creates a snapshot of its own, and reverting that snapshot undoes the revert.

**Status.** verified
