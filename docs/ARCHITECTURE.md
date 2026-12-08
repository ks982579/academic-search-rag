# Architecture

How the pieces fit together. Read this before changing code; read
[CODING-PRINCIPLES.md](CODING-PRINCIPLES.md) before writing any.

This is a long-lived document: name code by file and symbol, never by line number.
Line numbers go stale.

## Overview

<!-- TODO: a diagram of the main parts and how data moves between them. Mermaid is welcome. -->

```mermaid
flowchart LR
    input[Input] --> core[Core] --> output[Output]
```

## Module map

| Path | Role |
|---|---|
| <!-- TODO --> | |

## Data flow

<!-- TODO: numbered steps of the main flow. Name the file and function for each step. -->

## Third-party wrappers

Each third-party package is used only through its wrapper
([CODING-PRINCIPLES.md § 4](CODING-PRINCIPLES.md#4-third-party-packages-behind-a-facade)).

| Package | Wrapper | Offers |
|---|---|---|
| <!-- TODO --> | | |

## Known limits

<!-- TODO: what the design does not handle yet, with ticket IDs. -->
