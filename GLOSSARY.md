# Vibra

Shared vocabulary for discussing native execution and distribution.
The [specification](docs/index.md#normative-specification) defines behavior.

## Execution

**Executable case** is an accepted program in an interpret, workspaceRun
or workspaceTest case. Its execution may end in failure.

**Observation** is the comparable outcome of an **executable case**,
including its result or failure, source origins, startup and ordered events.
_Avoid_ treating the process status as the complete observation.

**Parity** is agreement of the required **observations** with the same
independently written expectation across executors and scheduling quotas.

**Qualification** is the evidence that a named profile meets its gate on
the actual target. Producing an object for that target establishes less.

**Grant** is a live capability to perform an operation within a scope.

**Binding recipe** describes how startup requests a **grant**.
_Avoid_ calling the recipe itself a grant.

## Builds

**Workspace revision** identifies the exact captured inputs, including
policy and approval documents when present.

**Semantic identity** identifies a prepared target's portable build inputs,
including the **workspace revision**. Two platforms can share it.

**Artifact identity** identifies the exact executable bytes.
_Avoid_ using this term for the recipe that produced them.

**Admission** is the check that an executable's requirements are compatible
with its runtime before startup. It does not acquire a **grant**.
