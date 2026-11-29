> Status: approved
> Last updated: 2026-11-28
> Mode: new-feature

# Plan: toggle-features-safely

## Order

1. HU-26: first, because it adds writing to both stores and the snapshot, which every other story uses. It is implemented together with HU-27's elevation, because AD-03 makes the elevated step the one that takes the snapshot and applies the change; HU-27's criteria are observed separately.
2. HU-27: the elevation prompt and the validation of the elevated step's input.
3. HU-28: listing the snapshots HU-26 saves.
4. HU-29: last, because reverting needs snapshots to exist and is observed by comparing whole stores with the starting point.

## Dependencies

- HU-27, HU-28, and HU-29 depend on HU-26 (the snapshot and the writing code).
- HU-29's CA-29.2 needs the starting point saved before the first criterion.
- Every criterion needs ViVeTool on the user's machine (installed for `read-feature-states`), and the user to accept elevation prompts. CA-26.4 and CA-29.2 need the user to reboot.
- Phase 4 decided the priority and how each store is written (AD-35), the snapshots (AD-36), the elevated step (AD-37), and the commands (AD-38).

## Risks

- `RtlSetFeatureConfigurations` has not been observed on this machine (`docs/01-scope.md`, "Assumptions"). If it fails or behaves differently, HU-26 fails and the design is revisited with the user.
- Writing the boot store wrongly could affect the next boot. The criteria use IDs `1` and `2` only, and CA-29.2 compares whole stores with the starting point, before and after a reboot.
- If the list of all configurations does not include the configuration flagscope writes (`read-feature-states` found it can lack configurations, AD-29), a snapshot cannot tell "none" from "present" by listing. AD-36 reads the boot store from its registry key and the runtime store from that list; CA-26.2 and CA-29.3 observe whether the list holds the User configuration.
- The elevated step is a trust boundary (AD-03). An input it accepts is a feature change made with administrator rights, so it validates everything it reads, and CA-27.2 observes that.
