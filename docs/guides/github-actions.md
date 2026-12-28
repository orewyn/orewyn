# GitHub Actions

Pull requests, the merge queue and main are checked by [`check.yml`](../../.github/workflows/check.yml). [`advisories.yml`](../../.github/workflows/advisories.yml) looks each day for a security advisory among the dependencies. [`codeql.yml`](../../.github/workflows/codeql.yml) looks each day for security flaws in the code of main ([ADR-0618](../adr/ADR-0618-codeql-scans-main-once-a-day.md)). [`recordings.yml`](../../.github/workflows/recordings.yml) records the vanilla server for the tests. [`benchmark.yml`](../../.github/workflows/benchmark.yml) runs a benchmark that you pick ([guide](benchmarks.md#run-a-benchmark-on-github)). Why they are built this way: [ADR-0603](../adr/ADR-0603-github-actions-check-pull-requests.md).

## The code scan

The findings of `codeql.yml` are under **Security**, **Code scanning**. [`codeql-config.yml`](../../.github/codeql/codeql-config.yml) leaves test code out of the scan ([ADR-0832](../adr/ADR-0832-the-code-scan-leaves-out-test-code.md)). Put unit tests that hold a fixed key or password in a `tests.rs` file. When a finding in shipped code is false, reword the code so that it says what it does, or dismiss the finding with its reason.

## The merge queue

The ruleset of main requires the merge queue ([ADR-0775](../adr/ADR-0775-pull-requests-merge-through-a-merge-queue.md)). A pull request enters the queue when `Result` passed on it. Run `cargo xtask merge <number>` right after you open one: before the checks passed, it turns on auto-merge, and GitHub queues the pull request once they do.

The queue puts each pull request on top of main and the ones ahead of it, and `check.yml` runs on that commit, for the event `merge_group`. Only this run has the tests of the change, so a failing test shows here and not on the pull request. The pull request merges when `Result` passes there. When it fails, GitHub takes the pull request out of the queue and builds the ones behind it again. The pull request shows that it was removed, and `gh api repos/orewyn/orewyn/issues/<number>/timeline` lists the event `removed_from_merge_queue`.

The settings of the queue are in the ruleset:

| Setting | Value | Why |
|---|---|---|
| Merge method | Squash | One commit for each pull request |
| Build concurrency | 5 | Each build takes runners that pull requests need too |
| Only merge non-failing pull requests | On | Each commit on main passed |
| Minimum group size | 1 | Nothing waits for company |
| Status check timeout | 180 minutes | Tests of the change alone may take 100, after it waits for a runner |

## The jobs

| Job | What it does |
|---|---|
| Gate | Refuses a pull request from a fork, a draft, or one that conflicts with main, and decides whether the change needs tests: a change to documents that no test reads does not |
| Lint | `actions.lock` against the workflows, `actionlint` and `zizmor` on them, `cargo deny` without the advisories over each lock file, `cargo xtask check --fast` (in a pull request with `--changed`), and the title of the pull request, which becomes the commit |
| End replaced queue runs | In the merge queue and on main: cancels every `merge_group` run whose queue branch is gone. GitHub leaves such a run going when the queue replaces its group, and it holds runners that pull requests wait for ([ADR-2632](../adr/ADR-2632-the-check-ends-replaced-queue-runs.md)) |
| Vanilla data | Extracts Mojang's data when no cache has it, once for each version of Minecraft and of the extraction |
| Tests of the change | In the merge queue, not in pull requests: `cargo xtask check --changed --tests`, the whole suite of each changed crate, and for `orewyn` the tests beside each changed file. A changed helper under `tests/` selects the module whose folder it is in and the test files that name it with its parent, such as `common::building`; a file that only declares modules selects nothing. When the recordings are there, a missing one fails. On main it only builds the tests and the test plugins, for the queue to start from |
| Result | Passes when Lint passed and, outside pull requests, Tests of the change. The ruleset of main requires it, and no other job ([ADR-0728](../adr/ADR-0728-a-merge-waits-for-the-result-check.md)) |
| Stop a run that cannot merge | In the merge queue, when Lint failed: cancels the run, so that `Result` fails without waiting for the tests ([ADR-2653](../adr/ADR-2653-a-run-that-cannot-merge-ends.md)) |
| Build the tests | Builds the test plugins and every test once, in the nightly run |
| Full suite | Runs what was built, in shards, in the nightly run. When the recordings are there, a missing one fails |
| Doc tests, Compile errors of the SDK, Templates, Skill examples | The rest of the full check, in the nightly run |

A merge of documents that no test reads starts no job on main but Gate.

Every test runs once a night on main, and when someone starts the workflow by hand, and not after a change ([ADR-0732](../adr/ADR-0732-the-full-suite-runs-nightly.md)). So a change that breaks a test of a crate that it did not touch shows in the next nightly run.

[`recordings.yml`](../../.github/workflows/recordings.yml) makes the recordings of the vanilla server with [`test-data.sh`](../../.github/scripts/test-data.sh), which takes hours, and keeps them in a cache named by the Minecraft version, a number and a hash of the data extraction. Until it has, the tests that read a recording skip themselves. GitHub can also drop either data cache while a run goes on. A job that then finds no data extracts it itself, and requires the recordings only when it restored them.

CI runs only on a pull request that is ready. On a draft every job is skipped but `Result`, which fails: a skipped job counts as passed, and it would stay the answer for that commit while the run of the ready pull request starts. Marking a draft ready starts the run, and turning a pull request into a draft ends the one that goes on. The merge queue is not affected, as a draft cannot enter it.

A new push to a pull request ends its older run, and so does its merge. On main a job waits only for the same job of an earlier commit, and of those that wait only the latest runs. `Result` runs in pull requests and in the merge queue, not after a merge.

Lint and Tests of the change start from the build of main, which main keeps in a cache named by its commit. [`keep-built.sh`](../../.github/scripts/keep-built.sh) gives each file that did not change the time it had at that build, so cargo compiles only the others again. They are slow after a change that everything depends on. [`trim-built.sh`](../../.github/scripts/trim-built.sh) first drops the compiler's state that nothing reads: of the build before the last, and of crates whose dependencies have changed since. Tests of the change builds the test plugins without link-time optimisation, so that they compile again in seconds. Main starts from nothing when its build has grown past 16 GB. It keeps a build only from a job that passed. Lint builds without the compiler's incremental state, so that both builds fit in the cache. The nightly run restores no build.

GitHub keeps 10 GB of caches for a repository and deletes the others by last use. So main keeps only its newest build: `Delete older builds` deletes the rest. It, `End replaced queue runs` and `Stop a run that cannot merge` are the only jobs of the check that may write, and none runs code of the repository. The old and the new builds are over 10 GB together until then, so a job downloads the recordings right before it saves a build, and GitHub drops an older build first ([ADR-0695](../adr/ADR-0695-a-build-is-saved-after-the-recordings-are-used.md)).

## Before the repository is public

These settings are what keeps others from starting a run. A pull request can change a workflow file, so the check in the workflow alone is not enough.

1. **Settings, Actions, General, Approval for running fork pull request workflows from contributors**: *Require approval for all external contributors*. GitHub's default asks only for a person's first contribution.
2. **Settings, Actions, General, Actions permissions**: allow the actions of the owner and of GitHub, and `Swatinem/rust-cache@*`. Turn on *Require actions to be pinned to a full-length commit SHA*: the lockfile meets it.
3. **Settings, Actions, General, Workflow permissions**: read only. Turn off *Allow GitHub Actions to create and approve pull requests*.
4. **Settings, Actions, Policies**: add an active policy whose actors are the role Write and above and `dependabot[bot]`, and whose events are `pull_request`, `merge_group`, `push`, `schedule` and `workflow_dispatch`. The policy must also let the merge queue start runs.
5. **Settings, Advanced Security**: turn on private vulnerability reporting ([SECURITY.md](../../SECURITY.md) sends people there), secret scanning with push protection, and Dependabot alerts. Turn off the default setup of CodeQL: it scans every pull request, and GitHub refuses the findings of `codeql.yml` while it is on.

GitHub offers some of these only once the repository is public. Set the rest first, and those straight after.

6. Start *Recordings* and *Check* on main once (**Actions**, the workflow, **Run workflow**). They fill the caches that every pull request reads. The recordings take two hours or more, and nothing waits for them.
7. **Settings, Rules, Rulesets**: for `main`, block deletions and force pushes and require a pull request. Require the status check `Result` from the source GitHub Actions, so that a merge waits for the checks. Require the [merge queue](#the-merge-queue). Do not require the branch to be up to date. Under **Settings, General**, allow auto-merge.

## A merge that GitHub refuses

GitHub queues a pull request only after `Result` passed on its last commit. When the run fails, fix what failed and push. When the queue removed it, fix the cause and run `cargo xtask merge` again. A pull request with a merge conflict gets no run: merge main into its branch first. When a failure of main fails the check, the pull request waits for the fix. The pull request that fixes main passes, because it is checked as merged into main.

## A pull request from a fork

`Gate` is skipped and `Result` fails, whoever approves the run. Read the change, the build scripts and the workflows first of all, then push it to a branch of this repository, where it is checked:

```sh
git fetch origin pull/<number>/head
git push origin FETCH_HEAD:refs/heads/fork-<number>
```

## Check the dependencies

[`deny.sh`](../../.github/scripts/deny.sh) runs `cargo deny` with [`deny.toml`](../../deny.toml) over each `Cargo.lock` that git holds. Lint runs it without the advisories, and `advisories.yml` runs the advisories. To run all checks by hand, install [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) and run:

```sh
.github/scripts/deny.sh
```

If it says that a lock file needs an update, run `cargo xtask sync-locks` and commit the result.

## Change a workflow

- Name an action by its full version, such as `actions/checkout@v7.0.1`, then run `gh actions-lock` and commit the change to [`actions.lock`](../../.github/workflows/actions.lock) with it. The [lockfile](https://docs.github.com/en/actions/concepts/security/workflow-dependency-lockfiles) holds the commit of each action, and the runner refuses an action that it does not name. Install the command once: `gh extension install github/gh-actions-lock`. Never edit the lockfile by hand.
- Read the diff of `actions.lock` as you read code: a changed `commit` is what runs next, and a changed `owner_id` or `repo_id` means that another repository answers to the name.
- Dependabot opens a pull request with new versions and their lock entries once a week, a week after their release.
- A tool is a line in [`install-tool.sh`](../../.github/scripts/install-tool.sh) with its address and checksum.
- Raise the number in [`data-key.sh`](../../.github/scripts/data-key.sh) when a change to `test-data.sh` or to a recorder needs new data for the same Minecraft version. Nothing overwrites a cache. A change to the data extraction needs no raise: the name of the cache holds its hash ([ADR-2664](../adr/ADR-2664-the-data-cache-is-named-by-the-extraction.md)). Run *Recordings* and then *Check* by hand on the branch to test the change with new recordings before the merge.
- Call the standard actions directly: this repository has no actions of its own.
- Give a job `permissions` of its own, and check out with `persist-credentials: false`.
- Pass a title, a branch name or any other text of a pull request through `env`, never inside `run`.
- Put no Mojang data and no secret in an artifact or a log: both are public.
- Run `actionlint` and `zizmor --persona pedantic .github` before you push.
