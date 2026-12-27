# The Settlers 3 Recomp

A recompiler for *The Settlers 3 - Ultimate Collection* (GOG): the game's
x86 code is translated to Rust on the player's machine and runs without
Wine. Start with `docs/README.md`.

## Rules

- **No game files.** Never commit the game, anything taken from it or
  anything made from it: no `S3.EXE`, no data, no pictures, no maps, no
  music, no screenshots of the game's art. The translation is made on the
  player's machine, from the copy the player owns. See `LEGAL.md`.
- **No emulation.** The game is not run by an interpreter. Its
  instructions become Rust statements and the Rust compiler does the rest.
  A tracer is fine as a tool to look at the game, not as a way to run it.
- **No rewritten game logic.** Fixes are small and switchable, and the
  behaviour of the original stays available.
- **Nothing is guessed.** An address, a structure or a format is read from
  the game and written down in `docs/`, then used. A missing import or an
  instruction the translator does not know stops the game and says what it
  was, so the list grows with evidence.
- **The change is the smallest one that works.** No layer, no option and no
  configuration nobody asked for.
- **No file over 600 lines.** Every source file of the workspace stays at 600
  lines or fewer: `crates/**/*.rs`, the scripts in `tools/` and the
  configuration files. `tools/check_file_sizes.ps1` checks it and must
  pass before a commit. A file that grows past the limit is split by job
  (one file, one kind of work), never only to make a function shorter.
- **The tests run.** `cargo test` before a commit.
- **The docs are current.** The page of what changed is changed in the same
  commit: `README.md` for the players, `docs/` for the rest,
  `CHANGELOG.md` before a release.
- **Keep private data local.** Do not commit issue exports, local logs, private
  filesystem paths, credentials, or personal emails. Use GitHub noreply commit
  metadata; inspect outbound files and history before pushing.
- **The work is tracked with beads.** Always use `bd` as the source of truth
  for the next work; markdown TODO lists, TodoWrite and TaskCreate are not
  allowed. At session start run `bd prime` and `bd list --label trivarda
  --status open` (or `bd ready`), pick a task, claim it with `bd update <id>
  --claim`, implement it, then close it with `bd close <id> --reason "..."`.
  The tool is `bd` v1.4.2 and the database schema is v74: if a machine has
  an older `bd`, update it instead of bypassing the schema check. The current
  roadmap epic is `pietr-3vub` (children `pietr-3vub.1`) .. `.20`:
  each task has description and acceptance criteria; follow its
  dependencies. Sync work with `bd export` / `bd dolt push` when the owner
  allows it.
- **Commit only when the owner asks.** One line, no body, no trailers.
- **Keep `.recomp.json` current after every progress.** Update its status,
  targets, launcher, links, help and notes to match the repository, and
  check it against `https://recomp.fyi/schema/v1.json`.

## The language

The code, the comments, the docs and the commits are in English. The
answers to the owner are in Italian.

## Commands

```
cargo build --release
cargo test
s3-launcher                                            the window of the launcher
s3-launcher detect "C:\\GOG Galaxy\\Games\\Settlers 3 Ultimate"
s3-launcher prepare "C:\\GOG Galaxy\\Games\\Settlers 3 Ultimate"
s3-launcher run    "C:\\GOG Galaxy\\Games\\Settlers 3 Ultimate"
bd list
```

<!-- BEGIN BEADS INTEGRATION v:1 profile:minimal hash:970c3bf2 -->
## Beads Issue Tracker

This project uses **bd (beads)** for issue tracking. Run `bd prime` to see full workflow context and commands.

### Quick Reference

```bash
bd ready              # Find available work
bd show <id>          # View issue details
bd update <id> --claim  # Claim work
bd close <id>         # Complete work
```

### Rules

- Use `bd` for ALL task tracking — do NOT use TodoWrite, TaskCreate, or markdown TODO lists
- Run `bd prime` for detailed command reference and session close protocol
- Use `bd remember` for persistent knowledge — do NOT use MEMORY.md files

**Architecture in one line:** issues live in a local Dolt DB; sync uses `refs/dolt/data` on your git remote; `.beads/issues.jsonl` is a passive export. See https://github.com/gastownhall/beads/blob/main/docs/SYNC_CONCEPTS.md for details and anti-patterns.

## Agent Context Profiles

The managed Beads block is task-tracking guidance, not permission to override repository, user, or orchestrator instructions.

- **Conservative (default)**: Use `bd` for task tracking. Do not run git commits, git pushes, or Dolt remote sync unless explicitly asked. At handoff, report changed files, validation, and suggested next commands.
- **Minimal**: Keep tool instruction files as pointers to `bd prime`; use the same conservative git policy unless active instructions say otherwise.
- **Team-maintainer**: Only when the repository explicitly opts in, agents may close beads, run quality gates, commit, and push as part of session close. A current "do not commit" or "do not push" instruction still wins.

## Session Completion

This protocol applies when ending a Beads implementation workflow. It is subordinate to explicit user, repository, and orchestrator instructions.

1. **File issues for remaining work** - Create beads for anything that needs follow-up
2. **Run quality gates** (if code changed) - Tests, linters, builds
3. **Update issue status** - Close finished work, update in-progress items
4. **Handle git/sync by active profile**:
   ```bash
   # Conservative/minimal/default: report status and proposed commands; wait for approval.
   git status

   # Team-maintainer opt-in only, unless current instructions forbid it:
   git pull --rebase
   bd dolt push
   git push
   git status
   ```
5. **Hand off** - Summarize changes, validation, issue status, and any blocked sync/commit/push step

**Critical rules:**
- Explicit user or orchestrator instructions override this Beads block.
- Do not commit or push without clear authority from the active profile or the current user request.
- If a required sync or push is blocked, stop and report the exact command and error.
<!-- END BEADS INTEGRATION -->

<!-- BEGIN BEADS CODEX SETUP: generated by bd setup codex -->
## Beads Issue Tracker

Use Beads (`bd`) for durable task tracking in repositories that include it. Use the `beads` skill at `.agents/skills/beads/SKILL.md` (project install) or `~/.agents/skills/beads/SKILL.md` (global install) for Beads workflow guidance, then use the `bd` CLI for issue operations.

### Quick Reference

```bash
bd ready                # Find available work
bd show <id>            # View issue details
bd update <id> --claim  # Claim work
bd close <id>           # Complete work
bd prime                # Refresh Beads context
```

### Rules

- Use `bd` for all task tracking; do not create markdown TODO lists.
- Run `bd prime` when Beads context is missing or stale. Codex 0.129.0+ can load Beads context automatically through native hooks; use `/hooks` to inspect or toggle them.
- Keep persistent project memory in Beads via `bd remember`; do not create ad hoc memory files.

**Architecture in one line:** issues live in a local Dolt DB; sync uses `refs/dolt/data` on your git remote; `.beads/issues.jsonl` is a passive export. See https://github.com/gastownhall/beads/blob/main/docs/SYNC_CONCEPTS.md for details and anti-patterns.
<!-- END BEADS CODEX SETUP -->
- **No secrets.** Before a commit, `tools/scan-secrets.ps1` must say that
  nothing was found. It runs betterleaks and gitleaks. The rules are in
  `.gitleaks.toml`.
- **Nothing personal.** The settings of the tools of the owner
  (`.claude/`, `.codex/`, `.agents/`), the database of the tracker and
  everything the launcher writes for the player stay out of the
  repository. See `.gitignore`.

