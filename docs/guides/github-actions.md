# GitHub Actions

[`ci.yml`](../../.github/workflows/ci.yml) checks a pull request. [`full-sweep.yml`](../../.github/workflows/full-sweep.yml) runs every test on main: after each push of code, once a night, and by hand. [`main.yml`](../../.github/workflows/main.yml) builds each commit of main and keeps the build, for the other two to start from. Their steps are [composite actions](../../.github/actions), one for each job ([ADR-2742](../adr/ADR-2742-ci-and-the-full-sweep-share-composite-actions.md)). [`advisories.yml`](../../.github/workflows/advisories.yml) looks each day for a security advisory among the dependencies. [`codeql.yml`](../../.github/workflows/codeql.yml) looks each day for security flaws in the code of main ([ADR-0618](../adr/ADR-0618-codeql-scans-main-once-a-day.md)). [`audit.yml`](../../.github/workflows/audit.yml) looks each day for a row of the [vanilla audit](../reference/vanilla-audit.md) that names a closed issue ([ADR-3621](../adr/ADR-3621-a-scheduled-check-asks-for-the-issues-of-the-audit.md)). [`recordings.yml`](../../.github/workflows/recordings.yml) records the vanilla server for the tests. [`release.yml`](../../.github/workflows/release.yml) makes a [release](#releases) once a week. [`website.yml`](../../.github/workflows/website.yml) rebuilds the website when a push to main changes [`roadmap.json`](../../.orewyn/roadmap.json): it calls the Cloudflare Pages deploy hook in the secret `CLOUDFLARE_PAGES_DEPLOYMENT_HOOK`. Why they are built this way: [ADR-0603](../adr/ADR-0603-github-actions-check-pull-requests.md).

## The code scan

The findings of `codeql.yml` are under **Security**, **Code scanning**. [`codeql-config.yml`](../../.github/codeql/codeql-config.yml) leaves test code out of the scan ([ADR-0832](../adr/ADR-0832-the-code-scan-leaves-out-test-code.md)). Put unit tests that hold a fixed key or password in a `tests.rs` file. When a finding in shipped code is false, reword the code so that it says what it does, or dismiss the finding with its reason.

## Merging

A pull request merges when `Result` passed on its last commit. There is no merge queue ([ADR-3057](../adr/ADR-3057-pull-requests-merge-without-a-queue-and-main-runs-every-test.md)). Run `cargo xtask merge <number>` right after you open one: before the checks passed, it turns on auto-merge, and GitHub merges the pull request once they do.

The run of a pull request has the tests that its change can break. `full-sweep.yml` runs every test on main after each push of code, one run at a time: the running one ends first, and of those that wait only the latest runs. A push without code, only `*.md` files, `docs/`, the issue templates and the licence, starts none.

A pull request need not be up to date with main, so two that pass alone can break main together, as can a test that the pull request did not run. The run on main then fails. Open a Bug issue for it, and fix it before other work.

## The jobs

| Job | What it does |
|---|---|
| Gate | Refuses a pull request from a fork, a draft, or one with a conflict, and decides which jobs the change needs ([`needed-jobs.sh`](../../.github/scripts/needed-jobs.sh)): a change to documents that no test reads needs no tests, and a change without code needs nothing on main |
| Lint | `actions.lock` against the workflows, `actionlint` and `zizmor` on them, `cargo deny` without the advisories over each lock file, `cargo xtask check --fast` (in a pull request with `--changed`), and the title of the pull request, which becomes the commit |
| Vanilla data | Extracts Mojang's data when no cache has it, once for each version of Minecraft and of the extraction |
| Build the tests | Builds the tests and [splits them](#the-shards) over runners: in a pull request those that the change can break, in the full sweep every test. In `main.yml` it builds the tests and the test plugins and runs the tests that run cargo, for the other runs to start from |
| Build the test plugins | Builds the plugins that the tests load, on a runner of its own beside *Build the tests* ([ADR-2793](../adr/ADR-2793-the-test-plugins-build-in-a-job-of-their-own.md)). Not in `main.yml` |
| Tests | One job for each shard. In a pull request the first failure ends the others. When the recordings are there, a missing one fails |
| Tests that run cargo | The tests of `cargo orewyn` and the guest build of `orewyn-shared`, which no shard runs, from what the build of main compiled for them ([ADR-2715](../adr/ADR-2715-the-tests-that-run-cargo-have-a-job-of-their-own.md)). Whenever the tests run. A new test that runs cargo goes into the filter in [`shards.rs`](../../crates/orewyn/src/bin/xtask/check/shards.rs) |
| Doc tests, Compile errors of the SDK | What a change can break beside the tests. In a pull request that is not only tests or documents ([`needed-jobs.sh`](../../.github/scripts/needed-jobs.sh)), and in the full sweep |
| Result | In `ci.yml` and in `full-sweep.yml`: passes when every job that the change needs has passed. The ruleset of main requires it, and no other job ([ADR-0728](../adr/ADR-0728-a-merge-waits-for-the-result-check.md)) |
| Stop a run that cannot merge | In a pull request, when Lint failed: cancels the run, so that `Result` fails without waiting for the tests ([ADR-2653](../adr/ADR-2653-a-run-that-cannot-merge-ends.md)) |

A merge without code starts no job on main but Gate of *Build of main*.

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

Each shard fetches the [published test vectors](../design/testing.md#published-test-vectors) before its tests.

The rules of the split are the constants in [`plan.rs`](../../crates/orewyn/src/bin/xtask/check/shards/plan.rs): eight tests at once on each runner ([ADR-2713](../adr/ADR-2713-a-runner-runs-two-tests-for-each-processor.md)), about two minutes of tests for each shard, at most 20 shards, four in a pull request ([ADR-2670](../adr/ADR-2670-a-pull-request-gets-at-most-four-shards.md)), and none when all tests take less than two minutes. The log of *Build the tests* shows what each shard got. When the shards of a run of every test end far apart, bring the times up to date and commit the file:

```sh
cargo xtask test-times <run id>
```

The number is in the address of the run. The run must have run every test: one of *Full sweep*.

[`recordings.yml`](../../.github/workflows/recordings.yml) makes the recordings of the vanilla server with [`test-data.sh`](../../.github/scripts/test-data.sh), which takes hours, and keeps them in a cache named by the Minecraft version, a number and a hash of the data extraction. Until it has, the tests that read a recording skip themselves. GitHub can also drop either data cache while a run goes on. A job that then finds no data extracts it itself, and requires the recordings only when it restored them.

CI runs only on a pull request that is ready. On a draft every job is skipped but `Result`, which fails: a skipped job counts as passed, and it would stay the answer for that commit while the run of the ready pull request starts. Marking a draft ready starts the run, and turning a pull request into a draft ends the one that goes on.

A pull request of a stack, whose base is another branch, runs the same checks, and they judge only its own change ([ADR-2683](../adr/ADR-2683-stacked-pull-requests-are-checked.md)). When the one below it has merged, GitHub points it at main, and its `Result` stays. The full sweep then runs every test on main.

A new push to a pull request ends its older run, and so does its merge. On main a job waits only for the same job of an earlier commit, and of those that wait only the latest runs. `Result` runs in pull requests and in the full sweep, and the ruleset asks only for that of the pull request.

A job fetches the one commit that it checks. Lint and, in a pull request, *Build the tests* also fetch the history, to ask what changed.

Every job that builds or tests takes the compiler of `rust-toolchain.toml` from a cache, which is faster than to download it ([ADR-2828](../adr/ADR-2828-the-pinned-toolchain-is-cached.md)).

Lint, Build the tests, Build the test plugins, the tests that run cargo and the examples start from the build of main, which main keeps in a cache named by its commit. [`keep-built.sh`](../../.github/scripts/keep-built.sh) gives each file and folder that did not change the time it had at that build, so cargo compiles only what the others touch. Folders count because a build script can name one, as that of `orewyn-model` names `schema/java`. They are slow after a change that everything depends on. The test plugins are built without link-time optimisation, so that they compile again in seconds. Main starts from nothing when its build has grown past 10 GB. It keeps a build only from a job that passed. Build the tests and the examples optimise every crate but `orewyn` ([ADR-2704](../adr/ADR-2704-the-tests-on-github-run-on-optimised-libraries.md)): a change to a library takes longer to build, and its tests need a third of the processor time. No job keeps the compiler's incremental state, and the test programs hold no symbols, because every job that starts from the build downloads all of it ([ADR-2675](../adr/ADR-2675-the-build-of-main-holds-no-incremental-state.md)). A crash in a test on GitHub therefore shows no function names: run the test locally to see them. The nightly run restores no build.

GitHub keeps 10 GB of caches for a repository and deletes the others by last use. So main keeps only its newest build: `Delete older builds` deletes the rest. It and `Stop a run that cannot merge` are the only jobs of the check that may write, and none runs code of the repository. The old and the new builds are over 10 GB together until then, so a job downloads the recordings right before it saves a build, and GitHub drops an older build first ([ADR-0695](../adr/ADR-0695-a-build-is-saved-after-the-recordings-are-used.md)).

## The seeds

The shards run on seed 0. *Full sweep* also has one job for each of the seeds 1, 2 and 3, which runs the tests of the nextest profile `seeds` from the same build ([ADR-3262](../adr/ADR-3262-tests-run-on-a-fixed-seed-and-print-how-to-run-again.md)). The name of the job is its seed, and each failed test prints [how to run it again](../design/testing.md#a-failed-test).

## Releases

[`release.yml`](../../.github/workflows/release.yml) makes a GitHub release each Friday at 01:00 in London, in winter and summer time. GitHub can start it some minutes late. A week without a change has no release.

**The commit.** It takes the newest commit of main whose tests passed in [`full-sweep.yml`](../../.github/workflows/full-sweep.yml). When main is broken, that is an older one, and what came after waits for the next release.

**The version.** [`release.sh`](../../.github/scripts/release.sh) reads the labels of the pull requests merged since the last release, as they are at that moment. The biggest change decides:

| Change | In v0 | After v1 |
|---|---|---|
| Label `breaking` | Minor | Major |
| Label `feature` | Patch | Minor |
| Any other label, or none | Patch | Patch |

No label takes v0 to v1. To make the first v1 release, add a file `VERSION` to the root of the repository that holds `1`. The next release is then v1.0.0, whatever changed. After it the file means nothing, so delete it.

**The notes.** One line for each commit: its title, and a link to its pull request. A commit without a pull request links to itself.

**The files.** `SHA256SUMS`, and an archive with `orewyn` and `cargo-orewyn` for each platform:

| Platform | Targets | Built on | Started before the release |
|---|---|---|---|
| Linux with glibc 2.28 or newer | `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu` | Linux | Yes |
| Windows | `x86_64-pc-windows-msvc`, `aarch64-pc-windows-msvc` | Windows | Yes |
| macOS 11 or newer | `x86_64-apple-darwin`, `aarch64-apple-darwin` | Linux | No |

[`build-release.sh`](../../.github/scripts/build-release.sh) builds them. Zig is the linker for Linux and macOS ([`release-tools.txt`](../../.github/scripts/release-tools.txt)), so no job needs a macOS runner. Zig has no Apple frameworks, and Apple's may not be copied, so [`macos-frameworks`](../../.github/scripts/macos-frameworks) names the functions that the programs call. When the link for macOS fails with an undefined symbol of a framework, add its name there. The programs carry the version of the release; `Cargo.toml` on main does not change. Each week the full suite has run on x86-64 Linux only ([ADR-3469](../adr/ADR-3469-a-release-each-week-for-linux-windows-and-macos.md)).

**By hand.** **Actions**, **Release**, **Run workflow** makes a release of main at once. With *dry run* it builds everything and publishes nothing: the version and the notes are in the summary of the run, and the files are its artifacts. A run on another branch is always a dry run.

When a run fails, nothing is published. Start it again by hand after the fix. GitHub can refuse a release of an older commit when a workflow changed after it: start it again once the tests of the newest commit have passed.

## Before the repository is public

These settings are what keeps others from starting a run. A pull request can change a workflow file, so the check in the workflow alone is not enough.

1. **Settings, Actions, General, Approval for running fork pull request workflows from contributors**: *Require approval for all external contributors*. GitHub's default asks only for a person's first contribution.
2. **Settings, Actions, General, Actions permissions**: allow the actions of the owner and of GitHub, and `Swatinem/rust-cache@*`. Turn on *Require actions to be pinned to a full-length commit SHA*: the lockfile meets it.
3. **Settings, Actions, General, Workflow permissions**: read only. Turn off *Allow GitHub Actions to create and approve pull requests*.
4. **Settings, Actions, Policies**: add an active policy whose actors are the role Write and above and `dependabot[bot]`, and whose events are `pull_request`, `push`, `schedule` and `workflow_dispatch`.
5. **Settings, Advanced Security**: turn on private vulnerability reporting ([SECURITY.md](../../SECURITY.md) sends people there), secret scanning with push protection, and Dependabot alerts. Turn off the default setup of CodeQL: it scans every pull request, and GitHub refuses the findings of `codeql.yml` while it is on.

GitHub offers some of these only once the repository is public. Set the rest first, and those straight after.

6. Start *Recordings* and *Build of main* on main once (**Actions**, the workflow, **Run workflow**). They fill the caches that every pull request reads. The recordings take two hours or more, and nothing waits for them.
7. **Settings, Rules, Rulesets**: for `main`, block deletions and force pushes and require a pull request. Require the status check `Result` from the source GitHub Actions, so that a merge waits for the checks. Do not require a merge queue, and do not require the branch to be up to date ([merging](#merging)). Under **Settings, General**, allow auto-merge.

## A merge that GitHub refuses

GitHub merges a pull request only after `Result` passed on its last commit. When the run fails, fix what failed and push. A pull request with a merge conflict gets no run: merge main into its branch first. When a failure of main fails the check, the pull request waits for the fix. The pull request that fixes main passes, because it is checked as merged into main.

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
