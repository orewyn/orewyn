# GitHub Actions

[`ci.yml`](../../.github/workflows/ci.yml) checks a pull request. [`full-sweep.yml`](../../.github/workflows/full-sweep.yml) runs every test: for each change in the merge queue, once a night on main, and by hand. [`main.yml`](../../.github/workflows/main.yml) builds each commit of main and keeps the build, for the other two to start from. Their steps are [composite actions](../../.github/actions), one for each job ([ADR-2742](../adr/ADR-2742-ci-and-the-full-sweep-share-composite-actions.md)). [`advisories.yml`](../../.github/workflows/advisories.yml) looks each day for a security advisory among the dependencies. [`codeql.yml`](../../.github/workflows/codeql.yml) looks each day for security flaws in the code of main ([ADR-0618](../adr/ADR-0618-codeql-scans-main-once-a-day.md)). [`recordings.yml`](../../.github/workflows/recordings.yml) records the vanilla server for the tests. [`website.yml`](../../.github/workflows/website.yml) rebuilds the website when a push to main changes [`roadmap.json`](../../.orewyn/roadmap.json): it calls the Cloudflare Pages deploy hook in the secret `CLOUDFLARE_PAGES_DEPLOYMENT_HOOK`. Why they are built this way: [ADR-0603](../adr/ADR-0603-github-actions-check-pull-requests.md).

## The code scan

The findings of `codeql.yml` are under **Security**, **Code scanning**. [`codeql-config.yml`](../../.github/codeql/codeql-config.yml) leaves test code out of the scan ([ADR-0832](../adr/ADR-0832-the-code-scan-leaves-out-test-code.md)). Put unit tests that hold a fixed key or password in a `tests.rs` file. When a finding in shipped code is false, reword the code so that it says what it does, or dismiss the finding with its reason.

## The merge queue

The ruleset of main requires the merge queue ([ADR-0775](../adr/ADR-0775-pull-requests-merge-through-a-merge-queue.md)). A pull request enters the queue when `Result` passed on it. Run `cargo xtask merge <number>` right after you open one: before the checks passed, it turns on auto-merge, and GitHub queues the pull request once they do.

The queue puts each pull request on top of main and the ones ahead of it, and `full-sweep.yml` runs on that commit. It has every test, and the run of the pull request only those that its change can break. A change without code runs neither Lint nor a test there, because its pull request ran what reads it: only `*.md` files, `docs/`, the issue templates and the licence ([`needed-jobs.sh`](../../.github/scripts/needed-jobs.sh)). The pull request merges when `Result` passes there. When it fails, GitHub takes the pull request out of the queue and builds the ones behind it again. The pull request shows that it was removed, and `gh api repos/orewyn/orewyn/issues/<number>/timeline` lists the event `removed_from_merge_queue`.

The settings of the queue are in the ruleset:

| Setting | Value | Why |
|---|---|---|
| Merge method | Squash | One commit for each pull request |
| Build concurrency | 2 | Each build takes up to 25 of the 60 runners, and pull requests need some too |
| Only merge non-failing pull requests | On | Each commit on main passed |
| Minimum group size | 1 | Nothing waits for company |
| Status check timeout | 180 minutes | The build and the shards may take an hour each, after they wait for runners |

## The jobs

| Job | What it does |
|---|---|
| Gate | Refuses a pull request from a fork, a draft, or one with a conflict, and decides which jobs the change needs ([`needed-jobs.sh`](../../.github/scripts/needed-jobs.sh)): a change to documents that no test reads needs no tests, and a change without code needs nothing in the merge queue and on main |
| Lint | `actions.lock` against the workflows, `actionlint` and `zizmor` on them, `cargo deny` without the advisories over each lock file, `cargo xtask check --fast` (in a pull request and in the merge queue with `--changed`), and the title of the pull request, which becomes the commit |
| End replaced queue runs | In the merge queue and on main: cancels every `merge_group` run whose queue branch is gone. GitHub leaves such a run going when the queue replaces its group, and it holds runners that pull requests wait for ([ADR-2632](../adr/ADR-2632-the-check-ends-replaced-queue-runs.md)) |
| Vanilla data | Extracts Mojang's data when no cache has it, once for each version of Minecraft and of the extraction |
| Build the tests | Builds the tests and [splits them](#the-shards) over runners: in a pull request those that the change can break, in the merge queue and the nightly run every test. In `main.yml` it builds the tests and the test plugins and runs the tests that run cargo, for the other runs to start from |
| Build the test plugins | Builds the plugins that the tests load, on a runner of its own beside *Build the tests* ([ADR-2793](../adr/ADR-2793-the-test-plugins-build-in-a-job-of-their-own.md)). Not in `main.yml` |
| Tests | One job for each shard. In a pull request and in the merge queue the first failure ends the others. When the recordings are there, a missing one fails |
| Tests that run cargo | The tests of `cargo orewyn` and the guest build of `orewyn-shared`, which no shard runs, from what the build of main compiled for them ([ADR-2715](../adr/ADR-2715-the-tests-that-run-cargo-have-a-job-of-their-own.md)). Whenever the tests run. A new test that runs cargo goes into the filter in [`shards.rs`](../../crates/orewyn/src/bin/xtask/check/shards.rs) |
| Doc tests, Compile errors of the SDK | What a change can break beside the tests. In a pull request that is not only tests or documents ([`needed-jobs.sh`](../../.github/scripts/needed-jobs.sh)), in the merge queue and in the nightly run |
| Result | In `ci.yml` and in `full-sweep.yml`: passes when every job that the change needs has passed. The ruleset of main requires it, and no other job ([ADR-0728](../adr/ADR-0728-a-merge-waits-for-the-result-check.md)) |
| Stop a run that cannot merge | In a pull request and in the merge queue, when Lint failed: cancels the run, so that `Result` fails without waiting for the tests ([ADR-2653](../adr/ADR-2653-a-run-that-cannot-merge-ends.md)) |

A merge without code starts no job on main but Gate and *End replaced queue runs*.

Every test runs in the merge queue, once a night on main, and when someone starts the workflow by hand.

## The shards

`cargo xtask shards --changed --out <folder>` picks the tests that a change can break and splits them ([ADR-2654](../adr/ADR-2654-a-pull-request-runs-what-it-can-break-and-the-queue-every-test.md)). `cargo xtask check --changed` picks the same tests.

| Changed | Tests |
|---|---|
| Code of a crate, or its manifest | The whole suite of the crate and of every crate that depends on it |
| A file under `src/bin/<name>/` | The unit tests of that binary, and the test modules that start it |
| `tests.rs`, or a file under `src/**/tests/` | The unit tests of its crate |
| A file under `tests/it/` | The test modules that reach it, also over other helpers. A changed `main.rs` or a file that defines a macro: the whole binary |
| A test plugin | The test modules that name its package. When none does, every suite that loads plugins |
| `wit/`, `schema/`, `.github/`, `docs/guides/` | What names the file or its folder, as if that had changed |
| Any other document | None |
| Anything else, such as `Cargo.lock` | Every test |

The rules of the split are the constants in [`plan.rs`](../../crates/orewyn/src/bin/xtask/check/shards/plan.rs): eight tests at once on each runner ([ADR-2713](../adr/ADR-2713-a-runner-runs-two-tests-for-each-processor.md)), about two minutes of tests for each shard, at most 20 shards, four in a pull request ([ADR-2670](../adr/ADR-2670-a-pull-request-gets-at-most-four-shards.md)), and none when all tests take less than two minutes. The log of *Build the tests* shows what each shard got. When the shards of a run of every test end far apart, bring the times up to date and commit the file:

```sh
cargo xtask test-times <run id>
```

The number is in the address of the run. The run must have run every test: one of the merge queue, a nightly one, or one that was started by hand.

[`recordings.yml`](../../.github/workflows/recordings.yml) makes the recordings of the vanilla server with [`test-data.sh`](../../.github/scripts/test-data.sh), which takes hours, and keeps them in a cache named by the Minecraft version, a number and a hash of the data extraction. Until it has, the tests that read a recording skip themselves. GitHub can also drop either data cache while a run goes on. A job that then finds no data extracts it itself, and requires the recordings only when it restored them.

CI runs only on a pull request that is ready. On a draft every job is skipped but `Result`, which fails: a skipped job counts as passed, and it would stay the answer for that commit while the run of the ready pull request starts. Marking a draft ready starts the run, and turning a pull request into a draft ends the one that goes on. The merge queue is not affected, as a draft cannot enter it.

A pull request of a stack, whose base is another branch, runs the same checks, and they judge only its own change ([ADR-2683](../adr/ADR-2683-stacked-pull-requests-are-checked.md)). When the one below it has merged, GitHub points it at main, and its `Result` stays. The merge queue then runs every test.

A new push to a pull request ends its older run, and so does its merge. On main a job waits only for the same job of an earlier commit, and of those that wait only the latest runs. `Result` runs in pull requests and in the merge queue, not after a merge.

A job fetches the one commit that it checks. Lint and, in a pull request, *Build the tests* also fetch the history, to ask what changed.

Every job that builds or tests takes the compiler of `rust-toolchain.toml` from a cache, which is faster than to download it ([ADR-2828](../adr/ADR-2828-the-pinned-toolchain-is-cached.md)).

Lint, Build the tests, Build the test plugins, the tests that run cargo and the examples start from the build of main, which main keeps in a cache named by its commit. [`keep-built.sh`](../../.github/scripts/keep-built.sh) gives each file and folder that did not change the time it had at that build, so cargo compiles only what the others touch. Folders count because a build script can name one, as that of `orewyn-model` names `schema/java`. They are slow after a change that everything depends on. The test plugins are built without link-time optimisation, so that they compile again in seconds. Main starts from nothing when its build has grown past 10 GB. It keeps a build only from a job that passed. Build the tests and the examples optimise every crate but `orewyn` ([ADR-2704](../adr/ADR-2704-the-tests-on-github-run-on-optimised-libraries.md)): a change to a library takes longer to build, and its tests need a third of the processor time. No job keeps the compiler's incremental state, and the test programs hold no symbols, because every job that starts from the build downloads all of it ([ADR-2675](../adr/ADR-2675-the-build-of-main-holds-no-incremental-state.md)). A crash in a test on GitHub therefore shows no function names: run the test locally to see them. The nightly run restores no build.

GitHub keeps 10 GB of caches for a repository and deletes the others by last use. So main keeps only its newest build: `Delete older builds` deletes the rest. It, `End replaced queue runs` and `Stop a run that cannot merge` are the only jobs of the check that may write, and none runs code of the repository. The old and the new builds are over 10 GB together until then, so a job downloads the recordings right before it saves a build, and GitHub drops an older build first ([ADR-0695](../adr/ADR-0695-a-build-is-saved-after-the-recordings-are-used.md)).

## Before the repository is public

These settings are what keeps others from starting a run. A pull request can change a workflow file, so the check in the workflow alone is not enough.

1. **Settings, Actions, General, Approval for running fork pull request workflows from contributors**: *Require approval for all external contributors*. GitHub's default asks only for a person's first contribution.
2. **Settings, Actions, General, Actions permissions**: allow the actions of the owner and of GitHub, and `Swatinem/rust-cache@*`. Turn on *Require actions to be pinned to a full-length commit SHA*: the lockfile meets it.
3. **Settings, Actions, General, Workflow permissions**: read only. Turn off *Allow GitHub Actions to create and approve pull requests*.
4. **Settings, Actions, Policies**: add an active policy whose actors are the role Write and above and `dependabot[bot]`, and whose events are `pull_request`, `merge_group`, `push`, `schedule` and `workflow_dispatch`. The policy must also let the merge queue start runs.
5. **Settings, Advanced Security**: turn on private vulnerability reporting ([SECURITY.md](../../SECURITY.md) sends people there), secret scanning with push protection, and Dependabot alerts. Turn off the default setup of CodeQL: it scans every pull request, and GitHub refuses the findings of `codeql.yml` while it is on.

GitHub offers some of these only once the repository is public. Set the rest first, and those straight after.

6. Start *Recordings* and *Build of main* on main once (**Actions**, the workflow, **Run workflow**). They fill the caches that every pull request reads. The recordings take two hours or more, and nothing waits for them.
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
- Raise the number in [`data-key.sh`](../../.github/scripts/data-key.sh) when a change to `test-data.sh` or to a recorder needs new data for the same Minecraft version. Nothing overwrites a cache. A change to the data extraction needs no raise: the name of the cache holds its hash ([ADR-2664](../adr/ADR-2664-the-data-cache-is-named-by-the-extraction.md)). Run *Recordings* and then *Full sweep* by hand on the branch to test the change with new recordings before the merge.
- Put the steps of a job in a composite action under [`.github/actions/`](../../.github/actions), and name it `$/.github/actions/<name>`, which GitHub reads at the commit of the workflow. A workflow holds the events, the jobs, their conditions and their permissions. [`prepare`](../../.github/actions/prepare/action.yml) checks out the code and brings the tools, the data and the build, so no other action does.
- Lock the actions that a composite action uses too: `gh actions-lock` finds them, and lists them under each workflow that reaches them.
- Give a job `permissions` of its own, and check out with `persist-credentials: false`.
- Pass a title, a branch name or any other text of a pull request through `env`, never inside `run`.
- Put no Mojang data and no secret in an artifact or a log: both are public.
- Run `actionlint` and `zizmor --persona pedantic .github` before you push.
