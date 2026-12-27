# Vibra language manual

This manual covers the development toolchain in this checkout. You can
write, check, test and run a program on the reference interpreter. With
the matching system tools installed, you can also
[build a native executable](projects.md#build-a-native-executable).
See the [feature map](features.md) for supported platforms and limits.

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
