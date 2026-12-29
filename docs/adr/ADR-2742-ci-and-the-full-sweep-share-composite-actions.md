# ADR-2742. CI and the full sweep are two workflows on shared composite actions

## Context

`check.yml` held the checks of a pull request, of the merge queue, of main, of the night and of a run by hand. Most jobs asked for the event several times, and the steps that prepare a job stood in five of them. In the merge queue every change ran Lint, and a change to a README or a guide ran every test, although its pull request had run what reads it.

## Decision

There is one workflow for each question:

- `ci.yml`: can this pull request enter the queue? Lint, and the tests that the change can break.
- `full-sweep.yml`: does everything work? Lint and every test, in the merge queue, once a night on main, and by hand.
- `main.yml`: builds each commit of main and keeps the build that the other two start from. It checks nothing, so it is not part of either.

The steps of a job are a composite action in `.github/actions/`, and the workflows name it as `$/.github/actions/<name>`, which GitHub reads at the commit of the workflow. Reusable workflows would nest the names of the jobs, and the ruleset requires the plain name `Result`. This replaces the rule of the guide that the repository has no actions of its own.

A change without code runs nothing in the merge queue and on main but Gate and `Result`. Code is every file but `*.md`, `docs/`, the issue templates and the licence. The pull request still runs Lint, and the tests and examples that read the documents. This changes [ADR-2654](ADR-2654-a-pull-request-runs-what-it-can-break-and-the-queue-every-test.md).

`actions.lock` holds the commit of the actions that a composite action uses, under each workflow that reaches it ([ADR-0606](ADR-0606-actions-are-locked-in-a-lockfile.md)). zizmor does not read it for composite actions, so `.github/zizmor.yml` lets them name an action of GitHub by its version.

## Consequences

- A document passes the queue in the time that two small jobs take.
- A document can break main when the change ahead of it in the queue breaks an example that it shows. The next change of code in the queue fails then, or the nightly run.
- The two workflows both list their jobs, because a composite action holds only steps. A new job goes into both, and into what `Result` waits for.
- actionlint does not know `$/` yet, so `.github/actionlint.yaml` ignores that one message, and nothing checks the inputs of these actions before a run.
