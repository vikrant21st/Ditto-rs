---
name: phased-impl
description: Implement one selected phase from a detailed implementation plan, tracking resumable steps and codebase findings in numbered phase folders.
---

# Phased implementation

Use this skill when asked to implement a phase from a detailed todo plan. Implement only the selected phase; do not jump ahead into dependent phases.

## Inputs and phase selection

1. Locate and read the supplied plan, including its scope, constraints, dependencies, and completion gates. A phase breakdown such as `phases.md` can be used when the plan has already been decomposed.
2. Select the phase explicitly requested by the user. If no phase is identified and there is no unambiguous in-progress phase to resume, ask which phase to implement.
3. Before changing code, inspect the repository state and relevant existing code, tests, and documentation. Preserve unrelated work and follow repository conventions.

## Persistent phase workspace

Use the directory containing the source plan as the tracking root. Create one directory per phase, named with its plan number and a short kebab-case title, for example `01-inventory-and-contracts/`. Keep all phase tracking files in that directory:

- `todo.md` — ordered, actionable implementation steps and their status.
- `analysis.md` — codebase findings, decisions, assumptions, and validation notes.

Do not overwrite existing phase files when resuming. Read them first and continue from their statuses. If the requested phase directory already exists, treat its `todo.md` as the source of progress, not as a fresh run.

## Planning and execution

1. Turn the selected phase's objective, scope, dependencies, and exit criteria into a complete, ordered checklist in `todo.md` before implementation. Split work into steps small enough to verify independently; include focused tests and directly related documentation where applicable.
2. Use exactly these statuses for checklist items: `pending`, `in_progress`, `done`, or `blocked`. Start eligible work by marking it `in_progress`; mark it `done` only after the step's result is verified. Record a blocker and its reason rather than implying success. Keep the checklist current as work proceeds.
3. During every stage, record relevant discoveries and decisions in `analysis.md`, including evidence such as file paths, existing behavior, dependencies, risks, and validation results. Separate confirmed facts from assumptions. Add findings as they emerge; do not wait until the end.
4. Implement the phase in small, coherent changes that follow the repository's patterns. Preserve all plan constraints and existing behavior. Do not silently broaden scope or perform work belonging to another phase.
5. Run the smallest relevant existing tests, checks, or build that verify each change. Record the commands and outcomes in `analysis.md` and update checklist statuses accordingly. If validation cannot run, explain why and leave the affected step incomplete or blocked.
6. On completion, verify the phase exit criteria, ensure `todo.md` accurately reports every step, and summarize the code changes, validation, and any remaining blockers. A phase is complete only when its required steps and exit criteria are verified.

## Resuming

When resuming, read `todo.md` and `analysis.md` first. Continue pending or in-progress items from the last verified point; do not repeat completed work unless new evidence shows it needs revalidation. Update statuses and append new findings before stopping, so a later run can continue without relying on chat history.
