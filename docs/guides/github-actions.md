# GitHub Actions

Pull requests and main are checked by [`check.yml`](../../.github/workflows/check.yml). [`advisories.yml`](../../.github/workflows/advisories.yml) looks each day for a security advisory among the dependencies. [`benchmark.yml`](../../.github/workflows/benchmark.yml) runs a benchmark that you pick ([guide](benchmarks.md#run-a-benchmark-on-github)). Why they are built this way: [ADR-0603](../adr/ADR-0603-github-actions-check-pull-requests.md).

## The jobs

| Job | What it does |
|---|---|
| Gate | Refuses a pull request from a fork, and decides whether the change needs tests: a change to documents that no test reads does not |
| Lint | `actions.lock` against the workflows, `actionlint` and `zizmor` on them, `cargo deny` without the advisories, `cargo xtask check --fast`, and the title of the pull request, which becomes the commit |
| Vanilla data | Takes Mojang's data and the recordings from the cache, or makes them with [`test-data.sh`](../../.github/scripts/test-data.sh). The cache is named by the Minecraft version and a number. Only main makes the recordings, which takes hours; until it has, a pull request extracts Mojang's data alone and the tests that read a recording skip themselves |
| Tests of the change | `cargo xtask check --changed --tests`, only for a pull request |
| Build the tests | Builds the test plugins and every test once |
| Full suite | Runs what was built, in shards; a missing recording fails, except in a pull request before main has made them |
| Doc tests, Templates, Skill examples | The rest of the full check |
| Result | Passes when every job that had to run passed |

A new push to a pull request ends its older run, and so does its merge.

## Before the repository is public

These settings are what keeps others from starting a run. A pull request can change a workflow file, so the check in the workflow alone is not enough.

1. **Settings, Actions, General, Approval for running fork pull request workflows from contributors**: *Require approval for all external contributors*. GitHub's default asks only for a person's first contribution.
2. **Settings, Actions, General, Actions permissions**: allow the actions of the owner and of GitHub, and `Swatinem/rust-cache@*`. Turn on *Require actions to be pinned to a full-length commit SHA*: the lockfile meets it.
3. **Settings, Actions, General, Workflow permissions**: read only. Turn off *Allow GitHub Actions to create and approve pull requests*.
4. **Settings, Actions, Policies**: add an active policy whose actors are the role Write and above and `dependabot[bot]`, and whose events are `pull_request`, `push`, `schedule` and `workflow_dispatch`.
5. **Settings, Advanced Security**: turn on private vulnerability reporting ([SECURITY.md](../../SECURITY.md) sends people there), secret scanning with push protection, Dependabot alerts, and the default setup of CodeQL.

GitHub offers some of these only once the repository is public. Set the rest first, and those straight after.

6. Start *Check* on main once (**Actions**, **Check**, **Run workflow**), before any pull request does. It records the vanilla data, which can take two hours or more, and fills the caches that every pull request reads.
7. **Settings, Rules, Rulesets**: for `main`, block deletions and force pushes and require a pull request. To make merges wait for the checks, require the status check `Result` from the source GitHub Actions.

## A pull request from a fork

`Gate` is skipped and `Result` fails, whoever approves the run. Read the change, the build scripts and the workflows first of all, then push it to a branch of this repository, where it is checked:

```sh
git fetch origin pull/<number>/head
git push origin FETCH_HEAD:refs/heads/fork-<number>
```

## Change a workflow

- Name an action by its full version, such as `actions/checkout@v7.0.1`, then run `gh actions-lock` and commit the change to [`actions.lock`](../../.github/workflows/actions.lock) with it. The [lockfile](https://docs.github.com/en/actions/concepts/security/workflow-dependency-lockfiles) holds the commit of each action, and the runner refuses an action that it does not name. Install the command once: `gh extension install github/gh-actions-lock`. Never edit the lockfile by hand.
- Read the diff of `actions.lock` as you read code: a changed `commit` is what runs next, and a changed `owner_id` or `repo_id` means that another repository answers to the name.
- Dependabot opens a pull request with new versions and their lock entries once a week, a week after their release.
- A tool is a line in [`install-tool.sh`](../../.github/scripts/install-tool.sh) with its address and checksum.
- Raise the number in the name of the vanilla data (step *Name the data* of `check.yml`) when a change to `test-data.sh` or to a recorder needs new data for the same Minecraft version. Nothing overwrites a cache. Run *Check* by hand on the branch to test the change with new recordings before the merge.
- Call the standard actions directly: this repository has no actions of its own.
- Give a job `permissions` of its own, and check out with `persist-credentials: false`.
- Pass a title, a branch name or any other text of a pull request through `env`, never inside `run`.
- Put no Mojang data and no secret in an artifact or a log: both are public.
- Run `actionlint` and `zizmor --persona pedantic .github` before you push.
