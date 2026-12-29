# Security policy

Orewyn is a Minecraft server platform.

## Supported versions

| Version | Security fixes |
|---|---|
| The latest release | Yes, in a new release |
| An older release | No: upgrade to the latest release |
| A build of `main` | Only on the latest commit |

Orewyn has no release yet. Until the first one, use the latest commit of `main`.

## Report a flaw

Do not open a public issue for a flaw that an attacker could use. Report it in private:

1. On GitHub, open the repository's **Security** tab and choose **Report a vulnerability**.
2. Say what an attacker can do, how to reproduce it (a config, a packet capture, a plugin or a world file helps), and which release or commit you tested.

If you cannot use GitHub, write to [hello@orewyn.com](mailto:hello@orewyn.com). Do not put the details of the flaw in that first message: ask for a private way to send them.

You get an answer within 7 days. A confirmed flaw gets a regression test and a fix ([ADR-0016](docs/adr/ADR-0016-regression-test-before-fix.md)), and the report is credited unless you ask otherwise. Public text does not describe a flaw before its fix is in a release, or on `main` while there is no release.

## What counts

- A network client that crashes the instance, makes it use memory or CPU without a bound, reads or changes another player's state, or logs in as another player while `online-mode` is on.
- A plugin that leaves its sandbox, uses a host import that was not approved, or goes past its time and memory limits.
- A world file, plugin package, replay or config that makes the instance panic, read outside its folders or use memory without a bound.
- A dependency with a known advisory that Orewyn's use of it reaches.

Not a flaw in Orewyn: what an admin can do with the config or the files of the instance, what a native plugin does (it is not sandboxed), and `online-mode = false` (players are not checked).

## How Orewyn is built to be safe

The threat model, the rules, the check behind each rule and the secure defaults are in [docs/design/security.md](docs/design/security.md).
