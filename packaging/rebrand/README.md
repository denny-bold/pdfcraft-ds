# Keeping BoldPDF in step with upstream PdfCraft

BoldPDF is a fork of [storytold/pdfcraft](https://github.com/storytold/pdfcraft). Internal crate and
executable names stay `pdfcraft*`, so most upstream changes merge as they are. The rebrand is redone
after each merge in two parts: a script for the mechanical edits, and a short list of hand edits.

## 1. Merge

```sh
git remote add upstream https://github.com/storytold/pdfcraft   # once
git fetch upstream main
git checkout -b chore/merge-upstream main
git merge upstream/main
```

Resolve every conflict by taking upstream's side, then let the script and the hand edits put the
branding back:

```sh
git diff --name-only --diff-filter=U | xargs git checkout --theirs --
git status --porcelain | awk '/^(UD|DU) /{print $2}' | xargs git rm -q   # deleted on one side
```

Before you `git rm` anything under `assets/app-icon/` or `docs/brand/`, check that it isn't one of
BoldPDF's own files.

## 2. Script

```sh
python3 packaging/rebrand/rebrand.py           # apply (idempotent)
python3 packaging/rebrand/rebrand.py --check   # must report 0 changes afterwards
```

It renames the app identity (`ai.storyteller.pdfcraft` → `nyc.boldmechanical.boldpdf`), maps the
Windows installer GUIDs to BoldPDF's own, renames "PdfCraft" → "BoldPDF" in Rust string literals,
and fixes the packaging metadata and the Windows install folder (`ArtCraft` → `BMCE`).

Deliberately left as upstream's, because the framework checks them: the MCP server's machine
name (`pdfcraft`; its title says BoldPDF), the nightly package id `ai.storyteller.pdfcraft.nightly`
(craft-nightly derives it; BoldPDF publishes no nightlies), and the `sRGB (PdfCraft)` description
inside craft-cms's colour profile.

## 3. Hand edits to re-check after each merge

Search for `ArtCraft`, `discord`, `getartcraft`, `storytold/pdfcraft` and `suite::PDFCRAFT`:

```sh
git grep -n -i -E "artcraft|discord|getartcraft|storytold/pdfcraft" -- ':!vendor' ':!parity' ':!contributors' ':!docs' ':!ROADMAP.md'
```

| Where | What BoldPDF does |
|---|---|
| `crates/ui-egui/src/lib.rs` `UPDATE_APP` | Updates come only from `denny-bold/pdfcraft-ds`, with BMCE as developer and BoldPDF's bundle id. **Never** let it fall back to `suite::PDFCRAFT`'s repo. |
| `crates/ui-egui/src/platform/updates.rs` | `RELEASES_PAGE` points at BoldPDF's releases. |
| `crates/engine/src/links.rs`, `commands.rs`, `crates/ui-egui/src/menus.rs` | No Discord, ArtCraft website or upstream GitHub links (`LINKS` is empty). |
| `crates/ui-egui/src/chrome.rs` | No Discord button in the title bar. |
| `crates/ui-egui/src/home.rs`, `brand.rs` | No community card. The BOLD mark is beside the welcome text. |
| `crates/ui-egui/src/dialogs/about.rs` | Name BoldPDF, the plain-text upstream credit, no ArtCraft images. |
| `crates/ui-egui/build.rs` `rebranded()` | Embeds the craft-i18n catalogs with PdfCraft → BoldPDF. |
| `apps/pdfcraft-cli/src/main.rs` | No Discord line in `--help`; `--version` shows the upstream credit. |
| `apps/pdfcraft/src/profile_root.rs` | Windows install folder `BMCE\BoldPDF`. |
| `xtask/src/assets.rs` | `BRAND_LICENCE` is `LicenseRef-BMCE-Trademark`, for `docs/brand/` and `assets/app-icon/`. |
| `ATTRIBUTION.toml` | No `docs/brand/artcraft-*` or upstream screenshots. App icons are BMCE trademark. OCR models come from the `ocr-models-v1` release. Then run `cargo xtask assets --write`. |
| `assets/app-icon/` | `python3 packaging/icons.py` after upstream touches the icons, then update their hashes. |
| `.github/workflows/notify-services.yml` | Deleted. It reports releases to upstream's services. |
| `README.md`, `NOTICE`, `AGENTS.md` (`## This repository`) | Keep BoldPDF's text. |
| `LICENSES.toml` | After changing `LICENSE-MIT`, `NOTICE` or the two BMCE trademark notices, re-read them and update their `sha256` (`cargo xtask license-check`). |

## 4. Check

The quality gates in `AGENTS.md`, plus:

```sh
cargo xtask assets
python3 packaging/rebrand/rebrand.py --check
```

## OCR models

`cargo xtask models` downloads them from this repository's `ocr-models-v1` pre-release. If upstream
switches models, update the pins in `.github/workflows/mirror-ocr-models.yml` to match upstream's
`ATTRIBUTION.toml`. Run that workflow by hand (Actions → Mirror OCR models), then point
`ATTRIBUTION.toml` at the new release. Keep the release a pre-release: the update checker reads
`releases/latest`.
