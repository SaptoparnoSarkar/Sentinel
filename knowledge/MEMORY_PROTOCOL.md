# Project Memory Protocol

## Purpose

The knowledge directory serves as the persistent,
shared memory of the ProductivityOS project.

Its purpose is to preserve engineering knowledge,
historical decisions, project context and development
progress across sessions and AI agents.

## Directory Structure

- INDEX.md — Navigation and knowledge discovery.
- PROJECT.md — Project overview and fundamental context.
- CURRENT_STATE.md — Current development state.
- architecture/ — System design and technical documentation.
- decisions/ — Architectural and engineering decisions.
- sessions/ — Chronological development records.
- bugs/ — Bug investigations and resolutions.
- features/ — Feature specifications and implementation details.
- research/ — Technical investigations and experiments.

## Before Starting a Task

1. Read PROJECT.md and CURRENT_STATE.md.
2. Consult INDEX.md to locate relevant documentation.
3. Retrieve previous decisions related to the task.
4. Inspect the relevant source code.
5. Identify any inconsistencies between documentation
   and implementation.

Do not unnecessarily read the entire knowledge base.
Retrieve information based on the current task.

## During a Task

Record information that has long-term engineering value:

- Architectural decisions.
- Reasoning behind implementation choices.
- Significant trade-offs.
- Database and API changes.
- Difficult bugs and their root causes.
- Performance findings.
- Research findings and experiments.
- Important constraints and dependencies.

Distinguish verified facts from assumptions,
hypotheses and proposed changes.

Do not document trivial implementation details
unless they have future relevance.

## Before Completing a Substantial Task

1. Update CURRENT_STATE.md.
2. Create a session log if meaningful work was done.
3. Document significant engineering decisions.
4. Update affected feature or architecture documentation.
5. Update INDEX.md if new documents were created.
6. Record unresolved issues and recommended next steps.
7. Record verification and testing results.

Do not mark incomplete or unverified work as complete.

## Documentation Standards

All substantial knowledge documents should contain
YAML frontmatter.

Required or applicable metadata:

- title
- created
- updated
- type
- status
- tags
- related

Use ISO date format: YYYY-MM-DD.

Use descriptive filenames.

For dated records, use:

YYYY-MM-DD-descriptive-title.md

For architectural decisions, use:

ADR-001-descriptive-title.md

Use relative Markdown links to connect related documents.

Every document should be concise, searchable and
understandable without relying on chat history.

## Decision Management

For every significant engineering decision, record:

- Context and problem.
- Decision taken.
- Alternatives considered.
- Reasoning.
- Trade-offs.
- Related source files.
- Status.
- Verification, if applicable.

Never silently overwrite a historical decision.

When a decision changes, mark the previous decision
as superseded and link to its replacement.

## Knowledge Integrity

- The source code is authoritative for actual behavior.
- Accepted decision records describe intended behavior.
- Never fabricate information or historical reasoning.
- Never store API keys, passwords, tokens or user secrets.
- Avoid duplicating information across documents.
- Preserve meaningful historical records.
- Update stale documentation when discovered.
- Report inconsistencies that require clarification.

## Multi-Agent Collaboration

Codex and Claude Code share this knowledge base.

Before editing a document, read its latest contents.

Do not overwrite another agent's unrelated changes.

Record the responsible agent in session logs where known.

If agents disagree on an architectural decision,
document the alternatives rather than silently
changing an accepted decision.

## Context Efficiency

Keep INDEX.md and CURRENT_STATE.md concise.

Store detailed explanations in dedicated documents.

Prefer retrieving relevant information over loading
large amounts of context into every session.
