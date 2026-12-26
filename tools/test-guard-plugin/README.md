<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-test-guard

A project's cloud threads do not run the hooks of a repository's `.claude/settings.json`. They do load the plugins of the owner's claude.ai account, so this plugin runs [`.claude/test-guard.sh`](../../.claude/test-guard.sh) from the checkout ([ADR-0602](../../docs/adr/ADR-0602-threads-run-only-the-tests-they-wrote.md)).

Install once: zip this folder, upload the zip at <https://claude.ai/customize/plugins>, then start a new thread. A change to the guard needs no new upload.
