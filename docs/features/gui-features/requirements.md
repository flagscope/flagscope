> Status: approved
> Last updated: 2026-12-01
> Mode: new-feature

# Requirements: gui-features

Feature for the advanced Windows user: a desktop window, built with GPUI, in which to find features by name or ID, see their state, change them, and see the ones changed at flagscope's priority, without the command line. It is the first of three parts of the graphical user interface (RF-10); `gui-snapshots` and `gui-lists` follow. The window follows Zed's own interface, in a light and a dark theme (AD-46): a title bar, a panel of sections on the left, the content on the right, and a status bar, all on one family of surfaces.

`gpui` 0.2.2 from crates.io was observed building and painting a window on the user's machine on 2026-11-29 (`docs/01-scope.md`, "Open questions").

## Functional

### RF-10.1: The window and its sections

Refines: RF-10
The system must open a desktop window with a panel that lists the sections this part delivers, Features and Changed by you, and shows the content of the selected one.

### RF-10.2: The Features section

Refines: RF-10
The Features section must show the feature list saved for the installed build, one row per feature with its name, its ID, and its state on the machine (RF-20.1), and must narrow the rows to those that match a search by name or ID (RF-09.1, RF-09.2) and to those in one state (default, enabled, or disabled). When the search is a feature ID that the list does not contain, the section must also show a row for that ID, marked as not in the feature list, with its state, so that it can be changed like the others. (added 2026-11-30, chosen by the user among the alternatives offered)

### RF-10.3: No saved list

Refines: RF-10
When no list is saved for the installed build, the Features section must say so and name the command that produces one, instead of showing an empty list.

### RF-10.4: Pending changes

Refines: RF-10
The user must be able to choose the state of any row (default, enabled, or disabled) without applying it at once. Every row whose chosen state differs from its state on the machine must be marked as pending, with its state on the machine, and the window must show how many changes are pending and let the user discard them all, and restore the ones just discarded until another state is chosen.

### RF-10.5: Applying the pending changes

Refines: RF-10
The system must apply all pending changes in one operation, with a snapshot taken first (RF-04.1), and then show the result: the snapshot's name, or the error, after which the rows show the states on the machine again.

### RF-10.6: The Changed by you section

Refines: RF-10
The Changed by you section must list every feature ID that has a configuration at the priority flagscope writes (AD-35) in the runtime store, with its name when the saved list has one, and its state.

### RF-10.7: Light and dark appearance

Refines: RF-10
The window must follow the app mode the user set in Windows (light or dark), including a change made while the window is open. (AD-48)

### RF-10.8: The components of a feature

Refines: RF-10
For the selected row, the window must show the Windows components whose symbol files name that feature, as far as the stored scan results of this machine record them (AD-20), and a search must also find the features of a component by part of its name. (added 2026-12-01, chosen by the user among the proposals offered, because 2,778 of the 7,402 features of build 26300.10075 are named by a number only)

## Non-functional

### RNF-02.1: Translatable text

Refines: RNF-02
Every text the window shows comes from translation resources, measured as: with a test language whose resources wrap every text in `[[` and `]]`, every text in the window appears wrapped, and adding that language changes no file outside its resources.

### RNF-04.4: The window runs without administrator rights

Refines: RNF-04
The window runs in a process without administrator rights, measured as: it starts with no elevation prompt from a console at medium integrity, and only applying pending changes (RF-10.5) shows one elevation prompt.
