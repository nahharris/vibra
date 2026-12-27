# Vibra

Shared vocabulary for discussing execution, tooling and distribution.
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

## Interactive programming

**Session** is a workspace-scoped interpreter environment pinned to a
**workspace revision**. A **draft** holds checked experimental changes
that have not been applied to the workspace.

**Recording** is the history of one execution and the inputs needed to
revisit its points. An audit trace alone records fewer observations.

**Checkpoint** is saved state used to resume or reconstruct a point.
A **branch** preserves its parent history and records the intervention
that starts an alternative execution.

**Simulated world** is isolated provider state. A world document describes
inputs. **TestWorld** is the test runner's root grant for a test.

**Schedule** records choices at concurrency kernel actions. It can explain
ordering without recording every expression evaluated by a child.

## Builds

**Workspace revision** identifies the exact captured inputs, including
policy and approval documents when present.

**Semantic identity** identifies a prepared target's portable build inputs,
including the **workspace revision**. Two platforms can share it.

**Artifact identity** identifies the exact executable bytes.
_Avoid_ using this term for the recipe that produced them.

**Admission** is the check that an executable's requirements are compatible
with its runtime before startup. It does not acquire a **grant**.
