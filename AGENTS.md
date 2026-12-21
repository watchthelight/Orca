<!-- <wtl> project: orca | file: AGENTS.md | author: watchthelight </wtl> -->
# Orca contributor instructions

Read PROJECT_STATE.md, TODO.md, CONTRIBUTING.md and CLAUDE.md before
editing. Use your own Git identity. The maintainer's identity in
CLAUDE.md is for the maintainer alone. Follow the project directive,
player test limits, privacy rules and repository hooks.

## Keep main current

Start each task from a fresh `origin/main`. Push each green commit and
open a pull request to `main`. Resolve conflicts with other contributors,
run CI and merge the reviewed work. Fetch again and verify that the
result is on `origin/main` before reporting completion. If review or CI
is pending, give the pull request link and the outstanding check.
Do not start another audit from an unmerged branch.

Release only with the owner's approval. Tag the tested commit on
`origin/main`. Include audit evidence, TODO updates and post-release
records in the same workflow. Keep the linked GitHub issues current.
