"""Build every Freehold tool's replacement icon files from the J set (gen4.py).

For each tool, walk the icon files the worktree has today and write a replacement with the same
name and size under brandkit/icons/<repo>/<same relative path>:
  PNG  -> rendered by Freehold Vector at the file's own size (small cut at 32 px and below; Apple
          margin for names with "macos" or "padded")
  SVG  -> the J master ("document" files get the document variant)
  ICO  -> the sizes the old ICO held, PNG-compressed entries
  ICNS -> the standard PNG set, 16 to 1024, with the Apple margin
  README / LICENSE / .attribution -> rewritten for the new artwork
Anything else (old art sources) is listed as stale for the tool's remove_paths.

python pack.py [repo ...]
"""
import concurrent.futures as cf, os, shutil, struct, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import gen4  # noqa: E402  writes out/J

WT = r"F:\coding\artcraft\freehold\worktrees"
BK = r"F:\coding\artcraft\freehold\brandkit\icons"
VEC = r"C:\Users\talmo\Apps\Freehold\Freehold Vector\freehold-vector-cli.exe"
CACHE = os.path.join(HERE, "out", "png-cache")
os.makedirs(CACHE, exist_ok=True)

# repo -> (J key, display, icon dir relative to the repo)
REPOS = {
    "anicraft": ("ani", "Ani", "assets/app-icon"),
    "cadcraft": ("cad", "CAD", "assets/app-icon"),
    "deckcraft": ("deck", "Deck", "assets/app-icon"),
    "designcraft": ("design", "Design", "assets/app-icon"),
    "effectcraft": ("effect", "Effect", "assets/app-icon"),
    "figcraft": ("fig", "Fig", "assets/app-icon"),
    "filmcraft": ("film", "Film", "assets/app-icon"),
    "gridcraft": ("grid", "Grid", "assets/app-icon"),
    "lightcraft": ("light", "Light", "assets/app-icon"),
    "materialcraft": ("material", "Material", "assets/app-icon"),
    "pdfcraft": ("pdf", "PDF", "assets/app-icon"),
    "photocraft": ("photo", "Photo", "assets/app-icon"),
    "soundcraft": ("sound", "Sound", "assets/app-icon"),
    "texturecraft": ("texture", "Texture", "assets/app-icon"),
    "vectorcraft": ("vector", "Vector", "assets/app-icon"),
    "wordcraft": ("docs", "Docs", "assets/app-icon"),
    "solidcraft": ("solid", "Solid", "assets/icons/app"),
}
TOOL = {t[0]: t for t in gen4.TOOLS}
MARGIN_VB = 'viewBox="-62.136 -62.136 636.272 636.272"'


def svg_text(key, variant):
    """variant: 'full' | 'small' | 'doc' (document icon), with optional '+margin'."""
    k, _, c1, c2, rot = TOOL[key]
    base, margin = variant.split("+")[0], variant.endswith("+margin")
    if base == "doc":
        inner = gen4.icon("d", key, c1, c2, rot)
        body = ('<path fill="#ffffff" stroke="#0b0b0c" stroke-width="10" d="M104 24H340L432 116V488H104Z"/>'
                '<path fill="#d9d4c8" stroke="#0b0b0c" stroke-width="10" stroke-linejoin="round" d="M340 24V116H432Z"/>'
                f'<g transform="translate(150 196) scale(0.4296875)">{inner}</g>')
    else:
        body = gen4.icon("i", key, c1, c2, rot, small=(base == "small"))
    vb = MARGIN_VB if margin else 'viewBox="0 0 512 512"'
    return f'<svg xmlns="http://www.w3.org/2000/svg" {vb}>{body}</svg>\n'


def render(key, variant, size):
    out = os.path.join(CACHE, f"{key}-{variant.replace('+', '_')}-{size}.png")
    if os.path.exists(out):
        return out
    src = out[:-4] + ".svg"
    with open(src, "w", encoding="utf-8") as f:
        f.write(svg_text(key, variant))
    width = 636.272 if variant.endswith("+margin") else 512
    r = subprocess.run([VEC, "run", "--in", src, "--export", out, "--scale", f"{size / width:.8f}"],
                       capture_output=True, text=True)
    if r.returncode or not os.path.exists(out):
        raise RuntimeError(f"render {key} {variant} {size}: {r.stdout[-400:]} {r.stderr[-400:]}")
    w, h = png_size(out)
    if (w, h) != (size, size):
        raise RuntimeError(f"render {key} {variant} {size}: got {w}x{h}")
    return out


def png_size(path):
    with open(path, "rb") as f:
        d = f.read(24)
    return struct.unpack(">II", d[16:24])


def ico_sizes(path):
    with open(path, "rb") as f:
        d = f.read()
    n = struct.unpack("<HHH", d[:6])[2]
    sizes = []
    for i in range(n):
        w = d[6 + 16 * i] or 256
        sizes.append(w)
    return sorted(set(sizes))


def cut(size):
    return "small" if size <= 32 else "full"


def write_ico(path, key, sizes, doc=False):
    imgs = [open(render(key, "doc" if doc else cut(s), s), "rb").read() for s in sizes]
    head = struct.pack("<HHH", 0, 1, len(imgs))
    off = 6 + 16 * len(imgs)
    dirs, blobs = b"", b""
    for s, data in zip(sizes, imgs):
        b = 0 if s >= 256 else s
        dirs += struct.pack("<BBBBHHII", b, b, 0, 0, 1, 32, len(data), off + len(blobs))
        blobs += data
    with open(path, "wb") as f:
        f.write(head + dirs + blobs)


ICNS = [("icp4", 16), ("icp5", 32), ("icp6", 64), ("ic07", 128), ("ic08", 256), ("ic09", 512),
        ("ic10", 1024), ("ic11", 32), ("ic12", 64), ("ic13", 256), ("ic14", 512)]


def write_icns(path, key):
    body = b""
    for typ, s in ICNS:
        data = open(render(key, cut(s) + "+margin", s), "rb").read()
        body += typ.encode() + struct.pack(">I", 8 + len(data)) + data
    with open(path, "wb") as f:
        f.write(b"icns" + struct.pack(">I", 8 + len(body)) + body)


def readme(display, key):
    _, _, c1, c2, rot = TOOL[key]
    return f"""# Freehold {display} app icon

**Direction:** J, quadrant grid. Every Freehold tool shares one construction: a 2x2 grid of
Bauhaus primitives (quarter disc, half disc, triangle, circle) in the tool's two colours, a darker
shade of the main colour and ink, turned per tool so neighbours differ; a paper disc in the
centre carries the tool's glyph in ink.

| Colour | Hex | Used for |
|---|---|---|
| Main | `{c1}` | grid cells |
| Partner | `{c2}` | grid cells |
| Shade | main darkened 35% | grid cells |
| Ink | `#0b0b0c` | glyph, one cell |
| Paper | `#efe9dc` | centre disc |

Grid rotation: {rot} degrees.

**Tile:** `viewBox="0 0 512 512"`, a rounded square (corner radius 112), full bleed on Windows and
Linux. The macOS files add Apple's transparent margin (tile = 824/1024 of the canvas).

**Small cut:** at 32 px and below the disc grows (radius 196 of 512) and the glyph with it, so the
glyph survives the taskbar and title bar.

**Provenance:** designed for Freehold in Freehold Vector (2026-12). Generated by
`icons/_source/gen4.py` and `icons/_source/pack.py` in freehold-brandkit; every PNG is rendered by
Freehold Vector, and the ICO and ICNS files are packed from those PNGs. Licence: see `LICENSE.txt`.
"""


LICENSE = """Freehold app icons

Copyright (c) 2026 The Freehold authors

Licensed under either of the MIT licence or the Apache License, Version 2.0, at your option, the
same terms as the source code of this repository (see LICENSE-MIT and LICENSE-APACHE at the
repository root).

These icons replace the creature artwork the upstream project shipped.
"""


def attribution(rel, display):
    name = os.path.basename(rel)[: -len(".attribution")]
    return (f"asset:        {name}\n"
            f"title:        Freehold {display} app icon (direction J, quadrant grid)\n"
            f"author:       The Freehold authors\n"
            f"source:       original work, designed in Freehold Vector; generated by freehold-brandkit icons/_source\n"
            f"license:      MIT OR Apache-2.0\n"
            f"license-file: assets/app-icon/LICENSE.txt\n"
            f"added:        2026-12-03\n"
            f"notes:        Replaces the upstream creature artwork. See assets/app-icon/README.md.\n")


# Copies of the old icon outside the icon folder (web favicons), with their attribution sidecars.
EXTRAS = {
    "effectcraft": ["apps/effectcraft-web/web/favicon.svg", "apps/effectcraft-web/web/favicon.svg.attribution"],
    "filmcraft": ["apps/filmcraft-web/web/favicon.png", "apps/filmcraft-web/web/favicon.png.attribution"],
}


def one(key, display, src_path, rel_in_repo, out):
    """Write the replacement for one file; False when it is not an icon file."""
    low = os.path.basename(src_path).lower()
    doc = "document" in low
    os.makedirs(os.path.dirname(out), exist_ok=True)
    if low.endswith(".attribution"):
        open(out, "w", encoding="utf-8", newline="\n").write(attribution(rel_in_repo, display))
    elif low.endswith(".png"):
        s, _ = png_size(src_path)
        v = cut(s) + ("+margin" if ("macos" in low or "padded" in low) else "")
        shutil.copyfile(render(key, "doc" if doc else v, s), out)
    elif low.endswith(".svg") and "/source/" not in rel_in_repo:
        open(out, "w", encoding="utf-8", newline="\n").write(svg_text(key, "doc" if doc else "full"))
    elif low.endswith(".ico"):
        write_ico(out, key, ico_sizes(src_path), doc)
    elif low.endswith(".icns"):
        write_icns(out, key)
    elif low == "readme.md":
        open(out, "w", encoding="utf-8", newline="\n").write(readme(display, key))
    elif low.startswith("license") and low.endswith(".txt"):
        open(out, "w", encoding="utf-8", newline="\n").write(LICENSE)
    else:
        return False
    return True


def build(repo):
    """Mirror repo-relative paths under brandkit/icons/<repo>."""
    key, display, rel = REPOS[repo]
    src_root, dst_root = os.path.join(WT, repo), os.path.join(BK, repo)
    if os.path.isdir(dst_root):
        shutil.rmtree(dst_root)
    paths = []
    for root, _, files in os.walk(os.path.join(src_root, rel.replace("/", os.sep))):
        paths += [os.path.relpath(os.path.join(root, f), src_root).replace(os.sep, "/") for f in files]
    paths += EXTRAS.get(repo, [])
    written, stale = [], []
    for r in sorted(paths):
        out = os.path.join(dst_root, r.replace("/", os.sep))
        if one(key, display, os.path.join(src_root, r.replace("/", os.sep)), r, out):
            written.append(r)
        else:
            stale.append(r)
    # every tool gets the README and licence, even if it had none
    for extra, text in [("README.md", readme(display, key)), ("LICENSE.txt", LICENSE)]:
        p = os.path.join(dst_root, rel.replace("/", os.sep), extra)
        if not os.path.exists(p):
            open(p, "w", encoding="utf-8", newline="\n").write(text)
            written.append(f"{rel}/{extra} (new)")
    return repo, written, stale


# --- brandkit rules the new files need ---------------------------------------------------------
TOOLS_DIR = os.path.join(os.path.dirname(BK), "tools")
BEGIN, END = "# BEGIN icons (generated by icons/_source/pack.py)", "# END icons"


def sha(path):
    import hashlib
    return hashlib.sha256(open(path, "rb").read()).hexdigest()


def toml_str(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n") + '"'


def rules_for(repo):
    key, display, rel = REPOS[repo]
    out = []
    if os.path.exists(os.path.join(WT, repo, "ATTRIBUTION.md")):
        out.append("[[append]]\npath = \"ATTRIBUTION.md\"\ntext = " + toml_str(
            f"\n## Freehold app icon\n\nIn Freehold {display}, every file under `{rel}/` that the rows above list as the app icon "
            f"(same file names), and the web favicon where there is one, is Freehold's own icon: direction J (quadrant grid), "
            f"by the Freehold authors, MIT OR Apache-2.0 (`{rel}/LICENSE.txt`). It supersedes those rows; the upstream artwork they "
            f"describe is not shipped. See `{rel}/README.md`.\n"))
    toml_path = os.path.join(WT, repo, "ATTRIBUTION.toml")
    if os.path.exists(toml_path):  # pdfcraft: per-asset sha256 that xtask assets verifies
        import tomllib
        m = tomllib.load(open(toml_path, "rb"))
        for a in m.get("asset", []):
            p = a.get("path", "")
            new = os.path.join(BK, repo, p.replace("/", os.sep))
            if a.get("sha256") and os.path.exists(new) and p.startswith(rel + "/"):
                out.append(f'[[replace]]\nfiles = ["ATTRIBUTION.toml"]\nfrom = "{a["sha256"]}"\nto = "{sha(new)}"\nmode = "text"')
        for old in sorted({a["author"] for a in m.get("asset", []) if a.get("path", "").startswith(rel + "/") and "author" in a}):
            out.append(f'[[replace]]\nfiles = ["ATTRIBUTION.toml"]\nfrom = {toml_str(old)}\nto = "The Freehold authors (Freehold app icon, direction J)"\nmode = "text"')
    return out


def write_rules(repo):
    path = os.path.join(TOOLS_DIR, f"{repo}.toml")
    raw = open(path, encoding="utf-8", newline="").read()
    eol = "\r\n" if "\r\n" in raw else "\n"
    text = raw.replace("\r\n", "\n")
    before = text
    if BEGIN in text:
        text = text[: text.index(BEGIN)].rstrip("\n") + "\n" + text[text.index(END) + len(END):].lstrip("\n")
    rules = rules_for(repo)
    if rules:
        text = text.rstrip("\n") + "\n\n" + BEGIN + "\n" + "\n\n".join(rules) + "\n" + END + "\n"
    if text != before:
        open(path, "w", encoding="utf-8", newline="").write(text.replace("\n", eol))
    return len(rules)


if __name__ == "__main__":
    repos = sys.argv[1:] or list(REPOS)
    # warm the cache in parallel: every size any tool needs, both cuts and the margin set
    jobs = set()
    for repo in repos:
        key = REPOS[repo][0]
        for s in (16, 20, 24, 32, 40, 48, 64, 128, 256, 512, 1024):
            jobs.add((key, cut(s), s))
            jobs.add((key, cut(s) + "+margin", s))
    with cf.ThreadPoolExecutor(4) as ex:
        list(ex.map(lambda j: render(*j), sorted(jobs)))
    for repo in repos:
        repo, written, stale = build(repo)
        n = write_rules(repo)
        print(f"{repo}: {len(written)} files, {n} rules" + (f"; not icons, left as they are: {', '.join(stale)}" if stale else ""))
    src_dir = os.path.join(BK, "_source")
    os.makedirs(src_dir, exist_ok=True)
    for f in ("gen.py", "gen4.py", "pack.py"):
        shutil.copyfile(os.path.join(HERE, f), os.path.join(src_dir, f))
