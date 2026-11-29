> Status: approved
> Last updated: 2026-11-28
> Mode: new-feature

# Requirements: toggle-features-safely

Feature for the advanced Windows user: enable, disable, or reset feature IDs, with a snapshot taken before every change so that any change can be reverted, and with administrator rights used only to apply the change (AD-03). Until the graphical user interface exists (`desktop-app`), these capabilities are delivered through the `flagscope` command line, as in the earlier features. [inferred]

"The configuration flagscope writes" below means the configuration at the one priority flagscope writes at, chosen in Phase 4. `read-feature-states` observed that an ID can hold configurations at several priorities, some of them set by Windows servicing or by experiments (AD-29). Writing the earlier effective state back would turn such a state into a permanent user override, so a snapshot records and a revert restores only the configuration flagscope writes (`docs/01-scope.md`, delivery order, feature 8).

## Functional

### RF-03.1: Change one or more feature IDs in one operation

Refines: RF-03
The system must enable, disable, or reset one or more feature IDs the user provides, in one operation. Reset removes the configuration flagscope writes, so that the ID takes the state it would have without flagscope.

### RF-03.2: Changes apply now and after a reboot

Refines: RF-03
A change must apply to the runtime store and to the boot store, so that it takes effect now and is still in effect after a reboot. (chosen by the user among the alternatives offered, 2026-11-28)

### RF-03.3: Invalid input changes nothing

Refines: RF-03
When any value the user provides is not a feature ID (RF-01.2), the system must say so, naming the value, and must change no feature state.

### RF-04.1: Snapshot of what flagscope writes

Refines: RF-04
Before an operation changes any state, the system must save a snapshot that records, for every affected ID and for each store, the configuration flagscope writes, or that there is none. The operation must not change any state if the snapshot could not be saved.

### RF-05.1: List snapshots

Refines: RF-05
The system must list the saved snapshots, newest first, each with when it was taken, the operation, and the IDs it covers.

### RF-05.2: Revert a snapshot

Refines: RF-05
The system must restore, in both stores, the configuration flagscope writes for every ID a snapshot covers, to what the snapshot recorded, and must not change configurations at any other priority. A revert is itself an operation that changes states, so RF-04.1 applies to it.

## Non-functional

### RNF-04.3: Elevation only to apply

Refines: RNF-04
Only the step that applies a change, or a revert, runs with administrator rights, measured as: an operation started from a console that is not elevated asks for elevation once, and the elevated step accepts only the operation the unelevated step passed to it, refusing any input that is not a valid operation without changing any state.
