> Status: approved
> Last updated: 2026-11-28
> Mode: new-feature

# User stories: read-feature-states

The criteria are observed on the user's machine (Windows 11 x64), from a console that is not elevated. The reference for what the machine holds is ViVeTool, the reference tool named in `docs/00-context.md`, run on the same machine at the same time: `/query /id:<ID>` for the state of one ID, and `/query` for the set of configured IDs. These criteria only read; none of them changes a feature state.

## HU-20: See the state of one feature ID

Covers: RF-01.1, RF-01.2, RNF-04.2

**Story.** As an advanced Windows user, I want to see the state of a feature ID on my machine, so that I know whether a feature is enabled before I look into changing it.

**Acceptance criteria.**

1. CA-20.1: For an ID that ViVeTool reports as enabled and for an ID it reports as disabled, flagscope prints the same state as ViVeTool.
2. CA-20.2: For an ID that ViVeTool reports as having no configuration, flagscope prints `default`.
3. CA-20.3: For the values `abc`, `-1`, and `4294967296`, flagscope prints a message that names the value as not a feature ID, prints no state, and exits with a non-zero code.
4. CA-20.4: CA-20.1 and CA-20.2 are observed in a console whose `whoami /groups` shows `Mandatory Label\Medium Mandatory Level`, and no elevation prompt appears.

**Status.** verified

## HU-21: See every configured feature ID

Covers: RF-02.1, RNF-04.2

**Story.** As an advanced Windows user, I want to see every feature ID configured on my machine with its state, so that I can tell which features have been changed from their default.

**Acceptance criteria.**

1. CA-21.1: flagscope prints one line for each feature ID that ViVeTool's `/query` lists and no other, and the state on each line equals the state ViVeTool's `/query /id:<ID>` prints for that ID, compared by a script that reads both outputs, with zero differences. (Reworded and approved on 2026-11-28: the store can hold several configurations for one ID, and the list of all configurations can lack the one that decides the state, AD-29.)
2. CA-21.2: CA-21.1 is observed in a console whose `whoami /groups` shows `Mandatory Label\Medium Mandatory Level`, and no elevation prompt appears.

**Status.** verified
