> Status: approved
> Last updated: 2026-11-28
> Mode: new-feature

# Decisions: toggle-features-safely

The facts about how Windows stores feature configurations come from reading the source of ViVe (`thebookisclosed/ViVe`, branch `master`, GPL-3.0) on 2026-11-28: `ViVe/NativeMethods.Ntdll.cs`, `NativeStructs.cs`, `NativeEnums.cs`, `FeatureManager.cs`, `ObfuscationHelpers.cs`, and `ViVeTool/Program.cs`, `ArgumentBlock.cs`, `app.manifest`. None of it is observed on this machine until HU-26 runs.

## AD-35: Write at the User priority, the runtime store through `ntdll.dll` and the boot store through the registry

Date: 2026-11-28
Context: RF-03.2 asks for changes in both stores. In ViVe's source, the runtime store is written with `RtlSetFeatureConfigurations(&changeStamp, type, updates, count)`, each update a 32-byte structure of eight `u32` fields (ID, priority, enabled state, enabled-state options, variant, variant payload kind, variant payload, operation flags: 1 state, 2 variant, 4 reset), with a change stamp of 0. The boot store is not written through `ntdll.dll`: it is the registry key `HKLM\SYSTEM\CurrentControlSet\Control\FeatureManagement\Overrides\<priority>\<obfuscated ID>`, with `DWORD` values `EnabledState` and `EnabledStateOptions`, and a reset deletes the key. The obfuscated ID is the decimal form of a fixed bit transformation of the ID (`ObfuscateFeatureId`). After a boot-store write, ViVeTool marks the boot status item 17 as "boot pending" (`RtlSetSystemBootStatus`). ViVeTool writes at the User priority (8) by default.
Alternatives considered:
- Write the boot store with `RtlSetFeatureConfigurations` and type boot: one code path, but ViVe never does so, and no source shows that it works.
- Write at another priority, such as Test (12): it would win over more Windows layers, but it is not what the reference tool writes, and other tools reading User overrides would not see it.
- Skip the boot-status mark: less FFI, but ViVeTool sets it after every boot-store write, and nothing documents what happens without it.
Decision: flagscope writes only at priority User (8). Enable and disable send one update per ID with the state operation only (variants untouched); reset sends the reset operation. The same change is written to the registry key (enable or disable set `EnabledState` 2 or 1 and `EnabledStateOptions` 0; reset deletes the key), through the `windows-registry` crate already in the workspace, and then the boot status is marked as ViVeTool does. The ID transformation is a pure function with unit tests.
Consequences: up to four more `ntdll.dll` functions in the FFI module (`RtlSetFeatureConfigurations`, `RtlGetSystemBootStatus`, `RtlSetSystemBootStatus`, and `RtlCreateBootStatusDataFile` when the status file is missing). The obfuscation and the registry layout were checked without writing on 2026-11-28: the 557 keys under `Overrides\4` on the user's machine, transformed back, include all 545 IDs that ViVeTool lists at priority Service (4) in the boot store, and none is missing (12 keys have no listed ID). Whether writing and the boot-status mark work is observed through ViVeTool and a reboot (CA-26.1, CA-26.4, CA-29.2).
Status: active

## AD-36: Snapshots read the User-priority configuration of each store, and are text files under the user's local application data

Date: 2026-11-28
Context: RF-04.1 asks for the configuration flagscope writes, or its absence, per ID and store. The single-feature query returns only the winning configuration (AD-29), and ViVe has no way to read one priority except listing all configurations and filtering. In the boot store, what flagscope writes is exactly the registry key of AD-35.
Alternatives considered:
- Record the effective state from the single-feature query: simple, but restoring it would pin states set by Windows (`docs/01-scope.md`, feature 8).
- Store snapshots in one database file: queryable, but a new dependency and a file nobody can read by hand (as in AD-20).
Decision: for the boot store, a snapshot reads the registry key `Overrides\8\<obfuscated ID>`: absent means none, present means its `EnabledState` and `EnabledStateOptions`. For the runtime store, it lists all configurations and keeps those of the ID at priority 8; none found means none. Each snapshot is `%LOCALAPPDATA%\flagscope\snapshots\<UTC date and time>-<operation>.txt`: header lines `# Taken:` and `# Operation:`, then one line per ID and store, `<ID> <runtime|boot> none` or `<ID> <runtime|boot> <state> <options>`. It is written through a temporary file and a rename before any change, and the change does not start if that fails. The elevated step writes it under its own `LOCALAPPDATA`.
Consequences: snapshots are readable and listable by name. If the runtime list lacks a User configuration that exists (as AD-29 saw for other priorities), the snapshot would record none and a revert would remove it; CA-26.2 and CA-29.3 observe this. When the administrator who accepts the elevation prompt is another account, its snapshots go to that account's profile; that case is not supported. [inferred]
Status: active

## AD-37: The elevated step is `flagscope apply <FILE>`, started with `ShellExecuteExW` and validated line by line

Date: 2026-11-28
Context: AD-03 makes the application start an elevated copy of itself with a command and an input file, and calls that command a trust boundary. A console program started elevated through the shell opens its own window, so its output does not reach the user's console.
Alternatives considered:
- Pass the operation on the command line instead of a file: no file, but AD-03 and CA-27.2 name an input file.
- Start the elevated copy through `powershell Start-Process -Verb RunAs`: no new FFI, but it depends on PowerShell and on quoting arguments correctly.
- Declare `ShellExecuteExW` through the `windows-sys` crate: maintained declarations, but a new dependency for one function, while AD-28 already declares functions by hand.
Decision: the unelevated process writes the operation to `%LOCALAPPDATA%\flagscope\operations\<process ID>.txt`, one of `enable <ID>...`, `disable <ID>...`, `reset <ID>...`, or `revert <snapshot name>`, and starts `flagscope apply <that file>` with `ShellExecuteExW` and the `runas` verb, with a hidden window, then waits for it and reads its exit code and the result file `<process ID>.result` it writes next to the input. `apply` accepts exactly one line in one of those forms, IDs as in `FeatureId::parse`, and snapshot names only as names in its own snapshot folder (no path separators); anything else exits with a non-zero code before reading or changing any state. The input file must be `<digits>.txt` directly inside the elevated step's own `%LOCALAPPDATA%\flagscope\operations` folder, and the result file is written only next to such a file, so an unelevated program cannot make the elevated step read or write elsewhere. The unelevated process deletes both files afterwards. A line ending in CRLF is refused as more than one line; flagscope itself writes LF. `ShellExecuteExW`, `WaitForSingleObject`, `GetExitCodeProcess`, and `CloseHandle` are declared in the FFI module of `flagscope-store` with `raw-dylib`, like AD-28.
Consequences: the elevated step never trusts its input file, so another program of the same user that rewrites the file can at most request one valid operation, which still needs the user's elevation prompt. Declining the prompt is reported by `ShellExecuteExW` and changes nothing (CA-27.1).
Status: active

## AD-38: Commands `enable`, `disable`, `reset`, `snapshots`, and `revert`

Date: 2026-11-28
Context: HU-26 to HU-29 need command-line entry points (`clap`, AD-15), next to `state` (AD-30) and `search` (AD-33).
Alternatives considered:
- One `set <ID> <state>` command: fewer names, but reset is not a state, and one command per action reads like ViVeTool's `/enable`, `/disable`, and `/reset`.
Decision: `flagscope enable <ID>...`, `flagscope disable <ID>...`, `flagscope reset <ID>...`, `flagscope snapshots` (one line per snapshot, newest first: name, date and time, operation, IDs), and `flagscope revert <NAME>`. `apply` is hidden from the help. Every message comes from the CLI's messages module.
Consequences: the IDs are validated before the elevation prompt (RF-03.3), so a mistyped ID never asks for administrator rights, and again in `apply`.
Status: active
