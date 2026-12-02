#!/usr/bin/env python3
"""Re-apply the mechanical part of the BoldPDF rebrand after merging upstream PdfCraft.

Run from the repository root after `git merge upstream/main` and resolving conflicts by taking
upstream's side (`git checkout --theirs`):

    python3 packaging/rebrand/rebrand.py          # apply
    python3 packaging/rebrand/rebrand.py --check  # report what would change, exit 1 if anything

It is idempotent. It does:
  1. App identity: ai.storyteller.pdfcraft -> nyc.boldmechanical.boldpdf, in file names and text.
  2. Windows installer GUIDs: upstream's -> BoldPDF's own (stable across releases, so BoldPDF
     upgrades itself and never replaces a PdfCraft install).
  3. "PdfCraft" -> "BoldPDF" inside Rust string literals only (not identifiers, not comments).
     The UI translation catalogs get the same swap as they are embedded (crates/ui-egui/build.rs).
  4. Packaging and release metadata: display name, publisher, maintainer, copyright.

What it does NOT do (hand edits, see packaging/rebrand/README.md): removing the ArtCraft marks
and community links from the UI, the update-channel override (UPDATE_APP), the icons
(packaging/icons.py), ATTRIBUTION.toml entries, README/NOTICE/AGENTS.md.
"""
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]

APP_ID_OLD, APP_ID_NEW = "ai.storyteller.pdfcraft", "nyc.boldmechanical.boldpdf"

# Upstream installer GUID -> BoldPDF's. Never change the right-hand side: the UpgradeCode
# (first entry) is what lets one BoldPDF version upgrade the previous one.
GUIDS = {
    "EA00C367-7270-4C50-9D8B-A7A5C88AD27F": "52F7EC36-92B4-43F4-A89C-69AF25E432DF",  # UpgradeCode
    "E724C1C6-091F-4E21-A685-80D089FDBE21": "9E019963-72A6-41D8-8495-6446EC5C5580",
    "DC028192-C233-4F99-9A77-ED458C60DF26": "A1C7050F-6D75-4E50-A0A3-0058E3E91DBD",
    "F6948627-32AB-4D78-8865-0FDF417CE442": "AB3591DE-B696-429E-9D71-12FEBE5763A4",
    "439F084F-657D-4AC2-A4CC-F099C518D71F": "53319807-BFA6-4671-9708-59E249450588",
    "1B783BF3-12DF-4588-AF80-E2CEA8BC1E5A": "5455B9E0-E383-4D24-89B8-34590908D435",
}

PUBLISHER = "Bold Mechanical & Controls Enterprise, Inc."
COPYRIGHT = (
    "Copyright (c) 2026 Bold Mechanical & Controls Enterprise, Inc. Based on PdfCraft, "
    "copyright (c) 2026 ArtCraft Team and the PdfCraft contributors (MIT OR Apache-2.0)."
)

# Upstream history and records, not shipped: left as upstream wrote them.
SKIP_DIRS = ("vendor/", "parity/", "contributors/", "docs/", "plan/", "fuzz-out/", "target/")
SKIP_FILES = {"ROADMAP.md", "Cargo.lock", "packaging/rebrand/rebrand.py", "packaging/rebrand/README.md"}

# Rust literals that must keep "PdfCraft": the plain-text upstream credit, and the sRGB profile
# description baked into craft-cms (preflight's byte-for-byte test fixture).
PROTECT = ["Based on PdfCraft", "PdfCraft by the ArtCraft", "PdfCraft contributors", "sRGB (PdfCraft)"]

# Kept as upstream's: craft-nightly derives the nightly package id from the app id itself and the
# app checks they match. BoldPDF publishes no nightlies (those workflows run only upstream).
APP_ID_KEEP = "ai.storyteller.pdfcraft.nightly"


def tracked() -> list[str]:
    out = subprocess.run(["git", "ls-files"], cwd=ROOT, capture_output=True, text=True, check=True).stdout
    return [f for f in out.splitlines() if not f.startswith(SKIP_DIRS) and f not in SKIP_FILES]


def read(path: pathlib.Path) -> str | None:
    try:
        return path.read_text(encoding="utf-8")
    except (UnicodeDecodeError, FileNotFoundError, IsADirectoryError):
        return None


# ---- 3. Rust string literals -------------------------------------------------------------

WORD = re.compile(r"(?<![A-Za-z0-9_])PdfCraft(?![A-Za-z0-9_])")


def _sub_literal(text: str) -> str:
    holders = {}
    for k, p in enumerate(PROTECT):
        if p in text:
            key = f"\x00{k}\x00"
            holders[key] = p
            text = text.replace(p, key)
    text = WORD.sub("BoldPDF", text)
    for key, p in holders.items():
        text = text.replace(key, p)
    return text


def rust_literals(src: str) -> str:
    """Apply `_sub_literal` to the contents of every string literal; copy everything else."""
    out, i, n = [], 0, len(src)
    ident = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")
    raw = re.compile(r'(b|c)?r(#*)"')
    char = re.compile(r"'(\\.[^']*|[^'\\])'")
    while i < n:
        c = src[i]
        if src.startswith("//", i):
            j = src.find("\n", i)
            j = n if j < 0 else j
            out.append(src[i:j]); i = j; continue
        if src.startswith("/*", i):
            depth, j = 1, i + 2
            while j < n and depth:
                if src.startswith("/*", j): depth += 1; j += 2
                elif src.startswith("*/", j): depth -= 1; j += 2
                else: j += 1
            out.append(src[i:j]); i = j; continue
        prev_ident = i > 0 and (src[i - 1].isalnum() or src[i - 1] == "_")
        m = raw.match(src, i)
        if m and not prev_ident:
            hashes = m.group(2)
            start = m.end()
            end = src.find('"' + hashes, start)
            end = n if end < 0 else end
            close = min(n, end + 1 + len(hashes))
            out.append(src[i:start]); out.append(_sub_literal(src[start:end])); out.append(src[end:close])
            i = close; continue
        if c == "'":
            m = char.match(src, i)
            if m:
                out.append(m.group(0)); i = m.end(); continue
            out.append(c); i += 1; continue
        if c == '"' or (c in "bc" and i + 1 < n and src[i + 1] == '"' and not prev_ident):
            q = i if c == '"' else i + 1
            j = q + 1
            while j < n and src[j] != '"':
                j += 2 if src[j] == "\\" else 1
            out.append(src[i:q + 1]); out.append(_sub_literal(src[q + 1:j])); out.append('"' if j < n else "")
            i = j + 1; continue
        m = ident.match(src, i)
        if m:
            out.append(m.group(0)); i = m.end(); continue
        out.append(c); i += 1
    return "".join(out)


# ---- 4. Packaging -------------------------------------------------------------------------

PACKAGING = ("packaging/", ".github/workflows/release.yml", ".github/workflows/windows-arm64.yml", "apps/pdfcraft-web/index.html")

# Upstream installs Windows builds under an "ArtCraft" suite folder; BoldPDF uses "BMCE".
INSTALL_FOLDER = [
    ("\\ArtCraft\\", "\\BMCE\\"),
    ("\\ArtCraft\\$", "\\BMCE\\$"),
    ('Name="ArtCraft"', 'Name="BMCE"'),
    ("Programs/ArtCraft/", "Programs/BMCE/"),
    ('"ArtCraft\\$(', '"BMCE\\$('),
    ("-ne 'ArtCraft'", "-ne 'BMCE'"),
    ("New copies use the ArtCraft", "New copies use the BMCE"),
    ("under the per-user ArtCraft suite root", "under the per-user BMCE folder"),
    ("under the ArtCraft suite folder", "under the BMCE folder"),
]


def packaging_text(path: str, s: str) -> str:
    xml = path.endswith((".wxs", ".wxi", ".xml", ".in", ".plist"))
    pub = PUBLISHER.replace("&", "&amp;") if xml else PUBLISHER
    s = s.replace("Learning Machines LLC", pub)
    s = s.replace('<developer id="ai.storyteller">', '<developer id="nyc.boldmechanical">')
    s = s.replace("PdfCraft maintainers <pdfcraft@storyteller.ai>", "Bold Mechanical & Controls Enterprise <denny@boldmechanical.nyc>")
    s = s.replace("https://getartcraft.com/apps/pdfcraft", "https://boldmech.com")
    s = s.replace("https://discord.gg/artcraft", "https://boldmech.com")
    s = s.replace("PdfCraftData", "BoldPDFData")
    for a, b in INSTALL_FOLDER:
        s = s.replace(a, b)
    # Upstream ArtCraft Launcher integration (Flatpak read access to its install store).
    s = re.sub(r"^\s*- --filesystem=xdg-data/ArtCraft/versions:ro\n", "", s, flags=re.M)
    # PdfCraft -> BoldPDF, but not inside identifiers such as PdfCraftApp, nor in the upstream credit.
    holders = {}
    for k, p in enumerate(PROTECT):
        if p in s:
            holders[f"\x00{k}\x00"] = p
            s = s.replace(p, f"\x00{k}\x00")
    s = re.sub(r"(?<![A-Za-z0-9_])PdfCraft(?![a-z])", "BoldPDF", s)
    for key, p in holders.items():
        s = s.replace(key, p)
    return s


def build_rs(s: str) -> str:
    return re.sub(r'"Copyright \(c\) the (?:PdfCraft|BoldPDF) contributors\. MIT OR Apache-2\.0\."', '"' + COPYRIGHT + '"', s)


# ---- driver -------------------------------------------------------------------------------


def main() -> int:
    check = "--check" in sys.argv
    changes = []

    # 1a. file names
    for f in tracked():
        if APP_ID_OLD in f and APP_ID_KEEP not in f:
            dst = f.replace(APP_ID_OLD, APP_ID_NEW)
            changes.append(f"rename {f} -> {dst}")
            if not check:
                (ROOT / dst).parent.mkdir(parents=True, exist_ok=True)
                subprocess.run(["git", "mv", "-f", f, dst], cwd=ROOT, check=True)

    for f in tracked():
        p = ROOT / f
        s = read(p)
        if s is None:
            continue
        o = s
        s = s.replace(APP_ID_KEEP, "\x00NIGHTLY\x00").replace(APP_ID_OLD, APP_ID_NEW).replace("\x00NIGHTLY\x00", APP_ID_KEEP)  # 1b
        for a, b in GUIDS.items():  # 2
            s = s.replace(a, b).replace(a.lower(), b.lower())
        if f.endswith(".rs") and f.startswith(("crates/", "apps/", "xtask/")):  # 3
            s = rust_literals(s)
        if f in ("apps/pdfcraft/build.rs", "apps/pdfcraft-cli/build.rs") or f.endswith("version_resource.rs"):
            s = build_rs(s)
        if f.startswith(PACKAGING):  # 4
            s = packaging_text(f, s)
        if s != o:
            changes.append(f"edit   {f}")
            if not check:
                p.write_text(s, encoding="utf-8")

    for c in changes:
        print(c)
    print(f"{len(changes)} change(s){' needed' if check else ' applied'}", file=sys.stderr)
    return 1 if (check and changes) else 0


if __name__ == "__main__":
    sys.exit(main())
