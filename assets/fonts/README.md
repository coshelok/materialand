# Shell fonts

Android layout defaults to Google Sans, Google Sans Flex display figures
and Material Symbols Rounded. Smart Dock keeps Roboto and Material Icons.
Use `[fonts]` with `family = "auto"`, `"google_sans"` or `"roboto"` and
`symbols = "auto"`, `"rounded"` or `"classic"` to choose independently.
The directory option (startup default from `MATERIALAND_FONT_DIR`) accepts
a custom Regular.ttf with optional Medium.ttf and Bold.ttf in the same
folder. Matching icon fonts and their codepoint files must be kept together.

`packaging/install.sh` includes the fonts, maps and licenses in
`share/materialand/fonts`. Search order after the custom folder is
`$XDG_DATA_HOME/materialand/fonts` (default `~/.local/share/materialand/fonts`),
the installation prefix, each `$XDG_DATA_DIRS/materialand/fonts` (default
under `/usr/local/share` and `/usr/share`), development assets, then system
fonts. Roboto, Noto Sans, DejaVu Sans and Liberation Sans can supply missing
installations. The classic icon font uses `codepoints`. A small Unicode
fallback is available if neither icon font is present.

## Sources and regeneration

The following open typefaces have been modified for this distribution.
The Google Sans Project Authors (2025) and Google Sans Flex Authors (2015)
license their fonts under the SIL OFL 1.1. See OFL-GoogleSans.txt and
OFL-GoogleSansFlex.txt. Material Symbols, Material Icons and Roboto use
Apache 2.0. See LICENSE-MaterialSymbols.txt. The codepoint map for
Material Symbols Rounded is copied from the version of the font used.

| Input basename for the tool | Upstream variable font or map | Git blob |
|---|---|---|
| GoogleSans.ttf | [GoogleSans[GRAD,opsz,wght].ttf](https://github.com/google/fonts/tree/main/ofl/googlesans) | a5e76cc713206f1cfe9a7fc31cc1b6f035034d81 |
| GoogleSansFlex.ttf | [GoogleSansFlex[ROND,opsz,slnt,wdth,wght].ttf](https://github.com/google/fonts/tree/main/ofl/googlesansflex) | 1d8d8ae5a7c6d0e48312d2a0a478bad92caee73a |
| MaterialSymbolsRounded.ttf | [MaterialSymbolsRounded[FILL,GRAD,opsz,wght].ttf](https://github.com/google/material-design-icons/tree/master/variablefont) | ff99804f914a1db645bcf066dafa9449d9196f8d |
| symbols.codepoints | [corresponding .codepoints](https://github.com/google/material-design-icons/tree/master/variablefont) | 00d0111f220582144a76a352fd62d62b7e421e70 |

With these four upstream files under a separate SOURCE_DIR, run
`python3 tools/build_shell_fonts.py SOURCE_DIR assets/fonts` at the
repository root. SHA-256 checks precede any writes. The generation tool
uses libharfbuzz-subset.so.0 (15.2.0 here). Builds and the runtime do not
invoke the tool. The new files are static glyph subsets with hinting removed.
The text weights use 400/530/680 and optical sizes 16/18/26. The numeric
face uses 590 weight, 103 width, 75 roundness and optical size 96.
Symbols use 470 weight, optical size 24 and zero fill and grade.
