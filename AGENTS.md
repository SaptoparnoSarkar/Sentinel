# Workspace instructions

- Read any `AGENTS.md` files in the directories you modify and follow their more specific instructions.
- Preserve existing user changes and keep edits focused on the requested task.
- Follow the conventions of existing files. Keep reference material in `knowledge/` when it belongs in this workspace.
- Run relevant checks when available and report any verification you could not complete.

# Project Memory Protocol

The `knowledge/` directory is the project's persistent memory.

## Before starting a task

- Read knowledge/INDEX.md and knowledge/CURRENT_STATE.md.
- Retrieve relevant architecture, decisions, and feature notes.
- Check previous decisions before proposing architectural changes.
- Do not load the entire knowledge base unnecessarily.

## During a task

- Record significant technical decisions and their reasoning.
- Document investigated bugs and verified root causes.
- Distinguish confirmed facts from assumptions.
- Do not record secrets or credentials.

## Before completing a substantial task

- Update CURRENT_STATE.md.
- Create a dated session log when meaningful work was done.
- Record new architectural decisions in decisions/.
- Update INDEX.md when new knowledge is added.
- Include relevant source files and verification results.

## Memory hygiene

- Use ISO dates (YYYY-MM-DD).
- Avoid duplicate information.
- Preserve historical architectural decisions.
- Mark outdated decisions as superseded.
- Verify documentation against the current codebase.
- Keep current state files concise.

## Persistent Project Memory

Follow the memory management instructions defined in
knowledge/MEMORY_PROTOCOL.md throughout development.

Read knowledge/INDEX.md and knowledge/CURRENT_STATE.md
before starting substantial work.
