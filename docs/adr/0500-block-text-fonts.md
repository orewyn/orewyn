# 0500. Block text fonts

Status: accepted

## Context

`orewyn::kit::blocktext` drew with one font, the 8×8 of `font8x8`. The owner asked for custom fonts and a library of five fonts as standard. A plugin has no files, so a custom font must come from bytes in the plugin's package.

## Decision

- Drawing is a method of a `Font` value (`pixels`, `width`, `render`). The free functions are gone; the API is a preview.
- The five fonts are `classic` (the `font8x8` tables, as before), `tiny`, `pixel`, `serif` and `banner`. The last four are drawn for orewyn, so they carry the repository's licence.
- A font has a text form, one glyph a line with `#` and `.` for the pixels. The four orewyn fonts are written in it (`crates/orewyn-kit/fonts/`) and read by the same `Font::parse` that plugins use.
- Glyphs may differ in width, all share a height, and both are at most 32 pixels, so a row is one `u32`. A font holds at most 1024 glyphs.
- A character a font lacks draws as its capital, else `?`, else nothing.

BDF was the other candidate for custom fonts. It is what font editors export, but a plugin author cannot read or edit a glyph in it, and it needs baselines and offsets that block text has no use for. A converter can be added when someone wants to bring a BDF font.

## Consequences

A font is a readable file that a plugin embeds with `include_str!`. The built-in text fonts are parsed on each call to their function, so a plugin that draws often keeps the `Font`.
