Read `init_prompt.md` and use it as the primary specification to scaffold the repository's folder structure, starter files, and configurations. Also read `blueprint.md` for context so the directory layout, module/package boundaries, and conventions align cleanly with the planned architecture—later coding agents will execute that plan directly in this repo.

### Scope
- **Scaffold only.** Create directories, minimal valid starter/stub files, configuration files, and documentation/agent-guidance files.
- **Do not** implement business logic, features, integrations, or phase tasks from `blueprint.md`.
- **Inspect first.** Check the existing repository contents before writing anything; do not overwrite, rename, or delete existing files without flagging the conflict.
- **Flag, don't guess.** If `init_prompt.md` and `blueprint.md` contradict each other, or if a critical configuration detail is missing or ambiguous, stop and report it rather than silently inventing an answer.

### What to Set Up (aligned with `init_prompt.md`)
1. **Directory & file structure:** Create the specified folders and minimal, valid stub/entry-point files so the workspace layout matches the plan and parses cleanly.
2. **Tooling & configuration:** Add only the required workspace/build manifests, dependency definitions, formatter, linter, test, and CI configs specified in the docs—no unrequested services, heavy infrastructure, or extra dependencies.
3. **Repo hygiene & docs:** Add `.gitignore`, `.env.example` (if applicable—variable names and placeholder notes only, never real secrets), and a concise `README.md` covering prerequisites, layout, and setup/check commands.
4. **Coding-agent readiness:** Add a concise agent-instructions file (e.g., `AGENTS.md`, or whichever convention `init_prompt.md` specifies) documenting module boundaries, coding conventions, exact build/lint/test commands, and guardrails, referencing `blueprint.md` rather than duplicating it.

### Verification & Output
- Run the toolchain's non-destructive baseline checks (workspace/syntax check, format/lint config validation, or dry-run build as applicable) to confirm the scaffold is valid.
- In your final response, include:
  1. The resulting directory tree.
  2. A brief summary of created files and key configuration choices.
  3. Baseline verification results (passed, failed, or skipped and why).
  4. Any conflicts, assumptions, or open questions to resolve before coding agents start `blueprint.md`.