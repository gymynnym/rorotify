# Per-Hook Check Flow

[🇺🇸 English](checks.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](checks.ko-KR.md)

Git hooks are configured in [lefthook.yml](../../../lefthook.yml). Install them locally from the repository root:

```sh
mise exec -- lefthook install
```

Before committing, Gitleaks, CJK character policy, Markdown links and inline formatting, Markdown index structure, and formatting checks run in parallel. Gitleaks scans staged changes using the rules in [.gitleaks.toml](../../../.gitleaks.toml). The other repository checks validate the scope defined by their respective [hook scripts](../../../scripts/hooks/README.md) and mise tasks.

Before pushing, `origin` branch name validation, linting, tests, and dependency auditing run in parallel. Branch name validation runs only when pushing to `origin` and allows `master`, `release/(client|server)-vX.Y[.Z]`, and `(feature|fix|perf|hotfix|docs|chore|refactor|ci|build|test)/<slug>`. Tag pushes, remote branch deletions, and pushes to remotes other than `origin` are skipped. If any check fails, resolve the diagnostic and retry the commit or push.

You can also run the hooks manually:

```sh
mise exec -- lefthook run pre-commit
mise exec -- lefthook run pre-push
```

Hooks provide fast local feedback and do not replace remote [CI](../ci/_index.md). See [Linting](../lint/_index.md), [Formatting](../format/_index.md), [Testing](../test/_index.md), and [Auditing](../audit/_index.md) for details on each check.
