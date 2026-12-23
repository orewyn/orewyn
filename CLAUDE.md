@AGENTS.md

Claude Code specifics: the ponytail and caveman plugins are configured in `.claude/settings.json`. If they are not installed, run `/plugin marketplace add DietrichGebert/ponytail`, `/plugin install ponytail@ponytail`, `/plugin marketplace add JuliusBrussee/caveman` and `/plugin install caveman@caveman`. A hook runs `cargo fmt` after each edit.

The skills for building orewyn plugins are in `skills/`, linked from `.claude/skills/`.
