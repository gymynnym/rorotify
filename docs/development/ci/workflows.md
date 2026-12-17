# Check Workflows and PR Policy

[🇺🇸 English](workflows.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](workflows.ko-KR.md)

This repository uses a single main branch (`master`) with no separate `develop` branch. All regular contribution PRs target `master`; maintenance branches (`release/(client|server)-vX.Y[.Z]`) are used only when patching an earlier release. Working branches follow the prefixes `feature/`, `fix/`, `perf/`, `hotfix/`, `docs/`, `chore/`, `refactor/`, `ci/`, `build/`, and `test/`, which are validated by a [Git hook](../git-hooks/checks.md) before pushing to `origin`.

The [CI workflow](../../../.github/workflows/ci.yml) checks out the latest commit of PRs targeting `master` or `release/*`. It runs formatting, linting, testing, and auditing as separate jobs, cancelling any previous run for the same PR when a new run starts. The lint job also runs Gitleaks to scan commits in the PR for secrets. All workflow definitions are managed in the [workflows directory](../../../.github/workflows); tag-based deployments are covered in [Releases](../release/_index.md).

The [shared setup action](../../../.github/actions/setup/action.yml) installs mise tools and restores Rust and Go caches. On Linux, it also installs the required GPUI system libraries appropriate for each job.

The [PR policy workflow](../../../.github/workflows/pr-policy.yml) enforces two rules:

1. **Fast-forward-only linear history**: Verifies that the PR branch is rebased on top of the latest commit of the target branch (`master` or `release/*`) so it can be fast-forwarded cleanly, and fails if any merge commits are present.
2. **Approval after CI passes**: Approvals must be submitted after CI succeeds on the latest PR commit. Any approval that does not satisfy this requirement is dismissed by the workflow and must be re-submitted after CI passes.

## Merge Strategy

Rorotify uses fast-forward merges exclusively and does not use squash merges or merge commits. In the GitHub repository settings, merge commits and squash merges are disabled, and the ruleset requires linear history (`Require linear history`) and up-to-date branches (`Require branches to be up to date`). Because GitHub's web UI "Rebase and merge" regenerates commit SHAs, use `git merge --ff-only` and push when you need a pure fast-forward merge that preserves commit SHAs.
