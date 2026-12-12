# Vibra language manual

This manual is for people writing Vibra programs with the v0.0.2 toolchain
after M3 and before M4. It covers writing, checking, testing, and running
programs on the reference interpreter. Use the feature map to find the
scope and evidence for each implemented area. [Feature map](features.md)

## Start writing

Build the CLI and run the hello project's tests. [Getting started](getting-started.md)

Use your own toolchain to read its syntax and checked examples.

```text
vibra reference card
vibra reference examples
vibra reference commands
```

The toolchain checks the card's examples. The command inventory reports
which commands the binary supports. [Generated reference](../reference/README.md)

## Topics

- [Values, types and control flow](language.md)
- [Contracts and invariants](contracts.md)
- [Standard library](standard-library.md)
- [Procedures, effects and grants](effects.md)
- [Projects and tests](projects.md)
- [Tooling and repair](tooling.md)
- [Feature map and implementation evidence](features.md)

The specification defines the language rules. The roadmap records delivery
plans. [Specification](../spec/00-charter.md), [roadmap](../roadmap/README.md)
