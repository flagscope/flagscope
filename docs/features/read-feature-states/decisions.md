> Status: approved
> Last updated: 2026-11-28
> Mode: new-feature

# Decisions: read-feature-states

The facts about the `ntdll.dll` functions below come from reading the source of ViVe (`thebookisclosed/ViVe`, branch `master`, GPL-3.0) on 2026-11-28: `ViVe/NativeMethods.Ntdll.cs`, `ViVe/NativeStructs.cs`, `ViVe/NativeEnums.cs`, `ViVe/FeatureManager.cs`, and `ViVeTool/Program.cs`. No code is copied from it; only the function signatures, the structure layout, and the enumeration values are used. They are not observed on this machine until HU-20 runs.

## AD-27: Create `flagscope-store` now, with the feature state type in `flagscope-core`

Date: 2026-11-28
Context: HU-20 is the first code that reads the Windows feature store. `docs/03-architecture.md` already plans a `flagscope-store` crate for the `toggle-features-safely` feature, owning the FFI to `ntdll.dll`, snapshots, and revert. The feature state (default, enabled, disabled) is a domain term in `docs/00-context.md`.
Alternatives considered:
- Put the reading code in `flagscope-scanner`: no new crate, but the scanner would gain `unsafe` FFI and a concern it must not know about ("Boundaries").
- Define the state type in `flagscope-store`: one crate fewer to touch, but the `search-feature-lists` feature and the user interface would depend on the FFI crate just to name a state.
Decision: `flagscope-store` is created in this feature and owns the FFI and a safe reading API. `FeatureState` (`Default`, `Disabled`, `Enabled`) lives in `flagscope-core` next to `FeatureId`. `flagscope-store` depends on `flagscope-core`, and `flagscope-cli` depends on `flagscope-store`. Snapshots and revert are added to the same crate by `toggle-features-safely`.
Consequences: the dependency direction in `docs/03-architecture.md` gains `flagscope-cli` → `flagscope-store` → `flagscope-core`. The store never depends on the scanner or the reverse.
Status: active

## AD-28: Declare the two `ntdll.dll` functions ourselves, linked with `raw-dylib`, in one module that allows `unsafe`

Date: 2026-11-28
Context: `RtlQueryFeatureConfiguration` and `RtlQueryAllFeatureConfigurations` are undocumented. The workspace denies `unsafe_code` except in the FFI module of `flagscope-store` (`docs/03-architecture.md`, "Lints"). According to ViVe's source, both return an `NTSTATUS`, and each configuration is a 12-byte structure: the feature ID, a packed 32-bit word (priority in bits 0 to 3, enabled state in bits 4 and 5, then flags and variant), and a variant payload.
Alternatives considered:
- `windows-sys` or `windows`: maintained, but generated from Microsoft's metadata, which does not describe these undocumented functions. [inferred]
- `ntapi`: hand-written NT declarations, but unmaintained, and it does not declare these functions. [inferred]
- Link against `ntdll.lib`: works, but it needs the import library from the Windows SDK at build time.
Decision: a `ffi` module in `flagscope-store`, with `#![allow(unsafe_code)]` on that module only, declares both functions in an `extern "system"` block with `#[link(name = "ntdll", kind = "raw-dylib")]`, plus a `#[repr(C)]` configuration structure of three `u32` fields. The rest of the crate calls safe wrappers. Every `unsafe` block has a `// SAFETY:` comment.
Consequences: no new dependency. The declarations are ours to maintain; a wrong declaration is caught only by observing the result (HU-20, HU-21), never by the compiler. Observed on build 26300.10075 on 2026-11-28: the count call of `RtlQueryAllFeatureConfigurations` with a null change stamp crashed the process (access violation), although ViVe's source says the null pointer is accepted; with a pointer to a local it returned a count of 4,946. Both calls always pass a change stamp.
Status: active

## AD-29: Read the runtime store: IDs from the all-configurations query, states from the single-feature query

Date: 2026-11-28
Context: Windows keeps two feature stores, boot (`0`) and runtime (`1`). ViVeTool's `/query`, the reference the criteria compare against, reads the runtime store unless `/store:boot` is given. Its all-features query first calls the function with no buffer to get the count, then again with a buffer of that size. Its single-feature query treats any non-zero status as "no configuration".
Alternatives considered:
- Read the boot store: shows what applies after a reboot, but it differs from the configuration the running system uses, and from ViVeTool's default.
- Read both stores and show both: more information, but RF-01 and RF-02 ask for one state per ID.
Decision: both reads use the runtime store. The list takes its IDs from the all-configurations query (a count call and a fill call; if the fill call fails, for example because more configurations appeared after counting, it is retried up to three times and then reported as an error), once per ID, and the state of each ID from the single-feature query, so that `flagscope state` and `flagscope state <ID>` always agree. For a single ID, success gives its state, and `STATUS_NOT_FOUND` (`0xC0000225`) gives `Default`. Any other non-zero status is an error that names the status in hexadecimal, never shown as `Default`. Priorities, the experiment flag, and variants are not shown. (Amended twice on 2026-11-28 during implementation, with the observations below: first to keep the highest-priority configuration of each ID, then, chosen by the user, to take every state from the single-feature query.)
Consequences: observed on build 26300.10075 on 2026-11-28: feature ID 1, absent from the list of all configurations, returned `STATUS_NOT_FOUND` (`0xC0000225`). The list of all configurations held 4,946 configurations for 4,878 IDs. For the 68 IDs with more than one, the highest-priority state equalled the single query's. For 78 IDs with one configuration it did not: for example ID 38922567 is listed at priority 0 as disabled (`0x10`), while the single query returns priority 4, enabled, with the experiment flag set (`0x64`), a configuration the list does not contain. Two full comparisons run one after the other found the same 78 IDs, so it is not a race between the reads. The list of all configurations is therefore not a complete record of what decides a state, and is used only for the IDs. The list costs one single query per ID (4,878 on this machine; the whole command took under 0.1 s). The criteria compare the IDs with ViVeTool's `/query` and each state with `/query /id:<ID>`, without `/store:`. A snapshot for `toggle-features-safely` must record the configuration at the priority flagscope writes, not the effective state (`docs/01-scope.md`). Reading the boot store is a scope change for later.
Status: active

## AD-30: One `flagscope state` command, printing `ID: state` lines

Date: 2026-11-28
Context: HU-20 and HU-21 need a command-line entry point. The existing command is `flagscope scan` (`clap`, AD-15), whose output is `Name: ID` lines.
Alternatives considered:
- Two commands (`state <ID>` and `states`): explicit, but two names for one thing.
- `state --all`: one command, but a flag for the case with no argument.
Decision: `flagscope state <ID>` prints one line, and `flagscope state` with no argument prints every configured ID, one line each, sorted by ID ascending. Each line is `<ID>: <state>`, with the ID in decimal and the state as `default`, `enabled`, or `disabled`. The argument is parsed as an unsigned 32-bit decimal; anything else exits with a non-zero code and a message naming the value (RF-01.2). The text comes from the CLI's messages module.
Consequences: the format matches the `Name: ID` style of the lists, so a later story can join both by ID. Sorting makes the output stable for the comparison script of CA-21.1.
Status: active
