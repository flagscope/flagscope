> Status: approved
> Last updated: 2026-11-28
> Mode: new-feature

# Plan: read-feature-states

## Order

1. HU-20: first, because it creates the `flagscope-store` crate and its FFI module (`docs/03-architecture.md`, "Boundaries"), and with them the first observation that the `ntdll.dll` feature functions exist on the installed build and can be read without administrator rights (`docs/01-scope.md`, "Assumptions").
2. HU-21: adds the query of all configured IDs to the same crate and FFI module.

HU-20 and HU-21 were implemented together on 2026-11-28, because both are a few lines over the same FFI module; their criteria are observed separately.

## Dependencies

- HU-21 depends on HU-20 (same crate, FFI module, and state type).
- Every criterion needs ViVeTool on the user's machine, as the independent reference for what the machine holds.
- Phase 4 decided the store read (runtime, AD-29), the command (`flagscope state`, AD-30), the crate layout (AD-27), and the FFI declaration (AD-28). AD-29 is completed with the status code observed in CA-20.2.

## Risks

- `RtlQueryFeatureConfiguration` and `RtlQueryAllFeatureConfigurations` are undocumented. If they are missing or behave differently on the installed build, HU-20 fails and `toggle-features-safely` must be replanned too.
- If reading needs administrator rights after all, CA-20.4 and CA-21.2 fail, and the privilege model (AD-03) must be revisited with the user.
- A configuration can carry more than a state (priority, variant). This feature shows only the state that RF-01 and RF-02 name; anything more is a scope change taken back to `docs/02-requirements.md`.
- If ViVeTool and flagscope read different stores, their outputs differ for reasons unrelated to correctness. The store flagscope reads must be the one ViVeTool's command reads, or the criterion must name the ViVeTool option that matches.
