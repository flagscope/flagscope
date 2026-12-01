> Status: approved
> Last updated: 2026-12-01
> Mode: new-feature

# Plan: gui-features

## Order

1. HU-30: first, because it creates the `flagscope-gui` crate, the window, the panel of sections, and the Features section that every other story adds to.
2. HU-33: second, so that the translation resources exist before most of the text is written, and HU-31 and HU-32 add their text to them from the start.
3. HU-31: pending changes and applying them, on the rows of HU-30.
4. HU-32: the Changed by you section, observed after HU-31 makes a change.
5. HU-34: the window's look in light and dark (AD-46 to AD-48).
6. HU-35: the components of a feature (AD-49), added on 2026-12-01.

## Dependencies

- Every story depends on HU-30 (the window and the Features section).
- HU-31 and HU-32 depend on `flagscope-store` (AD-27 to AD-38), and their criteria need ViVeTool on the user's machine and the user to accept or decline elevation prompts.
- HU-32's criteria are observed after HU-31's change and before its revert.
- Every screen is designed with the matching `better-*` skills and reviewed with `better-interface` before it is presented (`AGENTS.md`, "Rules").
- Phase 4 decided the crate and the GPUI version (AD-39), how the window requests the elevated step (AD-40), the translation resources (AD-41), and the list and search field (AD-42). AD-40 moves code that CA-27.1 covers, so CA-27.1 is observed again from the command line.

## Risks

- `gpui` 0.2.2 is the only release on crates.io, and Zed has said a new release is coming. An upgrade may change the API; pinning the exact version keeps builds repeatable until a decision moves it.
- GPUI is built and tested by Zed for its editor; controls such as text inputs and lists may need more code than in a toolkit with ready-made widgets.
- A clean build of `gpui` took 4 min 30 s on the user's machine, which lengthens the `Tests` check of continuous integration (AD-24).
- The window shows the state of 7,402 features; reading each state with the single-feature query takes about 0.02 ms (`read-feature-states`), so reading all of them is not expected to be slow, but drawing 7,402 rows at once may be.

## Status on 2026-12-01

Nothing of this feature is committed; the code and documents are in the working tree of `main`.

- Built: `flagscope-gui` (the title bar, the panel, Features with search, filters, the state label and "⋯" menu of AD-45, pending changes with Undo, the apply bar, Changed by you, the status bar, the light and dark themes, the `en` and `qps` languages); `flagscope-store` gained `request` (AD-40), multi-group operations (AD-43), and `user_configured`; `flagscope-scanner` gained `components` (AD-49).
- Verified (`docs/04-quality.md`): every criterion of HU-30 to HU-35, CA-27.1 and CA-27.2 of `toggle-features-safely` again (AD-40 and AD-43 changed that code), and the `better-interface` review of the window.
- Approved by the user on 2026-12-01: `requirements.md` and `stories.md`.
- Left to do: the commit and pull request.
