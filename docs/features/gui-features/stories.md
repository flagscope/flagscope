> Status: approved
> Last updated: 2026-12-01
> Mode: new-feature

# User stories: gui-features

The criteria are observed on the user's machine (Windows 11 x64, build 26300.10075), with the window started from a console at medium integrity. What the window shows is observed by the user, and recorded as observed by the user. The command line (`flagscope state`, `flagscope search`, and ViVeTool 0.3.4) is the reference for what the machine holds. Criteria that change states use only feature IDs `1` and `2` (as in `toggle-features-safely`), and end with them reverted. Before a story's screen is presented, it is reviewed with the `better-interface` skill (`AGENTS.md`, "Rules").

## HU-30: Find a feature in the window

Covers: RF-10.1, RF-10.2, RF-10.3, RNF-04.4

**Story.** As an advanced Windows user, I want to open flagscope as a window and find a feature by typing part of its name or its ID, so that I see its state without the command line.

**Acceptance criteria.**

1. CA-30.1: Started from a console at medium integrity, the window opens with no elevation prompt, shows the panel with Features and Changed by you, and shows the Features section with the 7,402 features of the saved list of build 26300.10075.
2. CA-30.2: Typing `navpane` in the search leaves the same 6 features that `flagscope search navpane` prints, in the same order, each with the same state.
3. CA-30.3: Typing `40767182` leaves `FileExplorerNavpaneFixes` first.
4. CA-30.4: Choosing the Enabled filter after CA-30.2 leaves only the rows whose state is enabled.
5. CA-30.5: With `LOCALAPPDATA` pointing to an empty folder, the Features section says that no list is saved for build 26300.10075 and names `flagscope scan`.

**Status.** verified

## HU-31: Change states and apply them

Covers: RF-10.4, RF-10.5, RNF-04.4

**Story.** As an advanced Windows user, I want to choose the state of several features and apply them together, so that I make one set of changes with one snapshot and one administrator prompt.

**Acceptance criteria.**

1. CA-31.1: Choosing Enabled on IDs `1` and `2`, each searched by its ID and shown as not in the feature list, marks both rows as pending with their state on the machine (`default`), and shows `2` pending changes; ViVeTool still reports no configuration for either.
2. CA-31.2: Discarding clears both marks and the count; ViVeTool still reports no configuration for either.
3. CA-31.3: Choosing them again and applying shows one elevation prompt; after accepting it, the window shows the snapshot's name, both rows show `enabled` with no pending mark, and ViVeTool reports both enabled at the User priority in the runtime store.
4. CA-31.4: Applying with the elevation prompt declined shows a message that no state was changed, keeps the pending marks, and ViVeTool's output for IDs `1` and `2` is the same as before.
5. CA-31.5: After `flagscope revert <the snapshot of CA-31.3>` from the command line, ViVeTool reports no configuration for IDs `1` and `2` in the runtime store.

**Status.** verified

## HU-32: See what was changed at flagscope's priority

Covers: RF-10.6

**Story.** As an advanced Windows user, I want one place that lists the features changed at flagscope's priority, so that I find my changes again without searching thousands of features.

**Acceptance criteria.**

1. CA-32.1: After CA-31.3, Changed by you lists IDs `1` and `2` as enabled, and lists no ID that ViVeTool `/query` does not show at `User (8)` in the runtime store, compared by a script with zero differences.
2. CA-32.2: After CA-31.5, Changed by you no longer lists IDs `1` and `2`.

**Status.** verified

## HU-33: Text ready for translation

Covers: RNF-02.1

**Story.** As a contributor who translates flagscope, I want every text of the window to come from translation resources, so that I add a language without changing code.

**Acceptance criteria.**

1. CA-33.1: Started with the test language, every text in the title bar, the panel, the Features section with a pending change, the apply result, and Changed by you appears between `[[` and `]]`, observed by the user on each of those views.
2. CA-33.2: Adding one more language file under the translation resources and rebuilding, with no other file changed, shows the window in that language.

**Status.** verified

## HU-34: A window that reads like a developer tool, in light and dark

Covers: RF-10.1, RF-10.2, RF-10.4, RF-10.7, RNF-04.4

**Story.** As an advanced Windows user, I want the window to look and behave like the tools I work in, such as Zed, in the light or dark appearance I chose for Windows, so that browsing thousands of features is quick and the window fits the rest of my desktop. (asked for by the user on 2026-11-30)

**Acceptance criteria.**

1. CA-34.1: With Windows set to the dark app mode, the window opens in its dark theme; switching Windows to the light app mode while it is open turns it to its light theme with no restart, and back again.
2. CA-34.2: The window draws its own title bar with the application's name and the build; dragging the title bar moves the window, double-clicking it maximizes and restores it, its minimize, maximize, and close buttons work, and the window still resizes from its edges.
3. CA-34.3: With the focus in the list of all 7,402 features, the Down and Up keys move the selected row and keep it in view, Page Down, Page Up, Home, and End move by a page or to the ends (End reaches the last row), and Enter opens the state menu of the selected row.
4. CA-34.4: After choosing a state on two rows, Discard clears both pending marks and shows a message with Undo; choosing Undo restores both pending marks.
5. CA-34.5: At the window's minimum size, every control of the Features section, the state menu, and the pending changes is visible without clipping, observed in both themes.
6. CA-34.6: Every text and control colour pair the window draws is measured in both themes, and recorded in `docs/04-quality.md`: text at least 4.5:1, control edges and the focus ring at least 3:1 against what they sit on.
7. CA-34.7: The pending mark of a row is told apart from every state label without colour: it is a label with its own text, in a colour no state label uses.

**Status.** verified

## HU-35: Know where a feature lives

Covers: RF-10.8

**Story.** As an advanced Windows user, I want to see which Windows component holds a feature and to search by component, so that a feature named only by a number still tells me what part of Windows it touches. (added 2026-12-01)

**Acceptance criteria.**

1. CA-35.1: Selecting the row `1001620794` (ID `62763728`), by click or by the arrow keys, shows `PrintWorkflowService` in the status bar beside its name and ID.
2. CA-35.2: Searching `printworkflow` lists `1001620794` among its rows, after the rows whose name matches.
3. CA-35.3: With no stored scan results (`LOCALAPPDATA` pointing to a folder that holds only the saved list), the window opens, the status bar shows the selected row's name and ID only, and searching `printworkflow` finds no feature by component.

**Status.** verified

