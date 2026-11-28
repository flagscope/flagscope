> Status: approved
> Last updated: 2026-11-28
> Mode: new-feature

# Requirements: read-feature-states

Feature for the advanced Windows user: see the state the machine holds for one feature ID, and for every ID configured on it, without administrator rights. Until the graphical user interface exists (`desktop-app`), these capabilities are delivered through the `flagscope` command line, as the feature list was (RF-11). [inferred]

## Functional

### RF-01.1: State of one feature ID

Refines: RF-01
The system must show the state (default, enabled, or disabled) that the machine's feature configuration holds for a feature ID the user provides. An ID with no configuration on the machine is shown as default.

### RF-01.2: Invalid feature ID

Refines: RF-01
When the value the user provides is not a feature ID (an unsigned 32-bit decimal number), the system must say so, naming the value, and must not query the feature configuration.

### RF-02.1: Every configured feature ID

Refines: RF-02
The system must list every feature ID that has a configuration on the machine, each with its state.

## Non-functional

### RNF-04.2: Reading without administrator rights

Refines: RNF-04
Reading feature states must work in a process without administrator rights, measured as: RF-01.1 and RF-02.1 return their result from a console that is not elevated, with no elevation prompt.
