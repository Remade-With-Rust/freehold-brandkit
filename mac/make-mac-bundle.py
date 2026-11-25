"""Source bundle for building one Freehold tool on a Mac, from its tagged worktree.

  python -I mac/make-mac-bundle.py <tool> --out <folder> [--no-notices]

Exports the tag and its sibling libraries with `git archive`, then patches the export's
packaging/macos/package.sh (tags are never changed):
  - no DMG artwork: the brand layer removes packaging/macos/dmg (upstream's marks)
  - the DMG is named after the Freehold program and round
  - app and CLI are built one at a time, as build-freehold.ps1 does, so the app doesn't take the
    CLI's `secure` allocator feature
  - build paths are remapped, and packaging stops if a program still contains the home folder
  - default features and no embedded fonts, as the Windows builds and the notices
  - THIRD-PARTY-NOTICES.txt (made for aarch64-apple-darwin) ships in the app and beside the CLI
Every patch must match, or the script stops. Writes <out>/<program>-<version>-<round>-mac-src.tar.gz.
"""
import argparse, hashlib, io, os, re, shutil, subprocess, sys, tarfile

HERE = os.path.dirname(os.path.abspath(__file__))
TREES = os.path.normpath(os.path.join(HERE, "..", "..", "worktrees"))
ap = argparse.ArgumentParser()
ap.add_argument("tool")
ap.add_argument("--out", required=True)
ap.add_argument("--no-notices", action="store_true")
a = ap.parse_args()


def git(tree, *args, text=True):
    r = subprocess.run(["git", "-c", "safe.directory=*", "-c", "core.autocrlf=false", "-c", "core.eol=lf", "-C", os.path.join(TREES, tree), *args],
                       capture_output=True)
    if r.returncode:
        sys.exit(f"git {args} in {tree}: {r.stderr.decode(errors='replace')}")
    return r.stdout.decode().strip() if text else r.stdout


executables = set()


def export(tree, dest):
    # Plain git: with autocrlf off, a CRLF worktree looks modified.
    if subprocess.run(["git", "-c", "safe.directory=*", "-C", os.path.join(TREES, tree), "status", "--porcelain"],
                      capture_output=True, check=True).stdout.strip():
        sys.exit(f"{tree} has uncommitted changes")
    for line in git(tree, "ls-tree", "-r", "HEAD").splitlines():
        if line.startswith("100755"):
            executables.add(tree + "/" + line.split("\t", 1)[1])
    with tarfile.open(fileobj=io.BytesIO(git(tree, "archive", "--prefix=" + tree + "/", "HEAD", text=False))) as t:
        t.extractall(dest, filter="tar")
    return git(tree, "rev-parse", "HEAD")


tags = [t for t in git(a.tool, "tag", "--points-at", "HEAD").split() if t.startswith("freehold-")]
if len(tags) != 1:
    sys.exit(f"{a.tool}: HEAD must carry one freehold tag, has {tags}")
tag = tags[0]
m = re.fullmatch(r"(freehold-[a-z]+)-v([0-9.]+)-(\d+)", tag)
if not m:
    sys.exit(f"unexpected tag {tag}")
program, version, round_ = m.groups()
src = os.path.join(a.out, "src")
if os.path.exists(src):
    shutil.rmtree(src)
os.makedirs(src)
heads = {a.tool: export(a.tool, src)}
todo = [a.tool]
while todo:
    t = todo.pop()
    for p, _, fs in os.walk(os.path.join(src, t)):
        if "Cargo.toml" not in fs:
            continue
        text = open(os.path.join(p, "Cargo.toml"), encoding="utf-8").read()
        for lib in re.findall(r'"(?:\.\./)+(craft-libs[a-z0-9-]*)/', text):
            if lib not in heads and os.path.isdir(os.path.join(TREES, lib)):
                heads[lib] = export(lib, src)
                todo.append(lib)
if a.tool == "wordcraft":  # Docs embeds its spelling and hyphenation data (build-freehold.ps1)
    heads["craft-i18n"] = export("craft-i18n", src)

path = os.path.join(src, a.tool, "packaging", "macos", "package.sh")
s = open(path, encoding="utf-8", newline="").read()
assert "\r" not in s


def sub(pattern, repl, what, flags=re.M):
    global s
    s, n = re.subn(pattern, repl, s, flags=flags)
    if n != 1:
        sys.exit(f"{a.tool}: {what}: {n} matches, want 1")


# DMG artwork.
if "$HERE/dmg/" in s:
    if "RESVG_VERSION=" in s:
        sub(r'^RESVG_VERSION=.*?^cp "\$HERE/dmg/dmg-layout\.DS_Store" "\$STAGE/\.DS_Store"\n', "", "resvg artwork", re.M | re.S)
    else:
        sub(r'^mkdir -p "\$STAGE/\.background"\n', "", "background folder")
        s = re.sub(r'^cp "\$HERE/dmg/[^\n]*\n', "", s, flags=re.M)
if "$HERE/dmg/" in s:
    sys.exit(f"{a.tool}: still copies from packaging/macos/dmg")
sub(r'^(DMG="\$DIST/)' + a.tool + r"-\$VERSION-", lambda x: f"{x[1]}{program}-$VERSION-{round_}-", "DMG name")
sub(r'^(CLI_ZIP="\$DIST/' + program + r"-cli-\$VERSION-)", lambda x: f"{x[1]}{round_}-", "CLI zip name")

if a.tool == "solidcraft":
    # Upstream's DMG step needs dmgbuild and its artwork, and its checks break on the space in the
    # Freehold name. A plain image instead, built as CAD's is.
    sub(r'^DMG_ART=.*?(?=^if \[ -n "\$SIGN_IDENTITY" \]; then\n  sign_code "\$DMG")', lambda x: """STAGE="$WORK/dmg"
mkdir -p "$STAGE"
ditto "$APP" "$STAGE/Freehold Solid.app"
ln -s /Applications "$STAGE/Applications"
rm -f "$DMG" "$WORK/raw.dmg"
hdiutil makehybrid -hfs -hfs-volume-name "Freehold Solid" -hfs-openfolder "$STAGE" -o "$WORK/raw.dmg" "$STAGE"
hdiutil convert "$WORK/raw.dmg" -format UDZO -imagekey zlib-level=9 -o "$DMG"
rm -f "$WORK/raw.dmg"

""", "Solid DMG", re.M | re.S)
    # The house build has no solvecraft-cli program.
    sub(r"^for bin in freehold-solid freehold-solid-cli solvecraft-cli; do", "for bin in freehold-solid freehold-solid-cli; do", "Solid lipo loop")
    sub(r'^[^\n]*Compatibility shim[^\n]*\ncp "\$WORK/bin/solvecraft-cli"[^\n]*\nsign_code "\$CLI_DIR/solvecraft-cli"[^\n]*\n', "", "Solid shim")
if a.tool == "lightcraft":  # fonts aren't embedded by default (FH-9), as in build-freehold.ps1
    sub(r'^ *# shellcheck source=\.\./fonts\.sh\n *\. "\$ROOT/packaging/fonts\.sh"\n *prepare_fonts\n', "", "Light fonts")

# Remaps.
REMAP = """
# Freehold Mac bundle: keep build paths out of the programs.
FREEHOLD_SRC="$(cd "$ROOT/.." && pwd)"
export RUSTFLAGS="--remap-path-prefix=$FREEHOLD_SRC=/freehold --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=${RUSTUP_HOME:-$HOME/.rustup}=/rustup --remap-path-prefix=$CARGO_TARGET_DIR=/target${RUSTFLAGS:+ $RUSTFLAGS}"
export CFLAGS="-ffile-prefix-map=$HOME=/home${CFLAGS:+ $CFLAGS}" CXXFLAGS="-ffile-prefix-map=$HOME=/home${CXXFLAGS:+ $CXXFLAGS}"
"""
if a.tool in ("lightcraft", "solidcraft"):  # debug = "line-tables-only": the macOS linker records object file paths, which remaps miss
    REMAP += "export CARGO_PROFILE_RELEASE_STRIP=debuginfo\n"
# Effect takes Film's crates from the private freehold-film; the bundle carries that commit as a local mirror.
lock = open(os.path.join(src, a.tool, "Cargo.lock"), encoding="utf-8").read()
film = set(re.findall(r"github\.com/Remade-With-Rust/freehold-film\?rev=([0-9a-f]{40})#", lock))
if "Remade-With-Rust/freehold-" in lock:
    if len(film) != 1 or set(re.findall(r"Remade-With-Rust/(freehold-[a-z]+)", lock)) != {"freehold-film"}:
        sys.exit(f"{a.tool}: expected one freehold-film commit in Cargo.lock: {film}")
    rev = film.pop()
    mirror = os.path.join(src, "freehold-film.git")
    tmp = "refs/heads/mac-bundle"
    git("filmcraft", "init", "-q", "--bare", os.path.abspath(mirror))
    git("filmcraft", "push", "-q", os.path.abspath(mirror), f"{rev}:{tmp}")
    for args in (["symbolic-ref", "HEAD", tmp], ["config", "uploadpack.allowAnySHA1InWant", "true"], ["fsck", "--connectivity-only"]):
        subprocess.run(["git", "-C", mirror, *args], check=True, capture_output=True)
    shutil.rmtree(os.path.join(mirror, "hooks"), ignore_errors=True)
    heads["freehold-film.git"] = rev
    REMAP += """export CARGO_NET_GIT_FETCH_WITH_CLI=true GIT_CONFIG_COUNT=1
export GIT_CONFIG_KEY_0="url.$FREEHOLD_SRC/freehold-film.git.insteadOf" GIT_CONFIG_VALUE_0="https://github.com/Remade-With-Rust/freehold-film"
"""
if a.tool == "wordcraft":
    REMAP += 'export CRAFT_I18N_DIR="$FREEHOLD_SRC/craft-i18n"\n'
sub(r'^(\. "\$\(dirname "\$\{BASH_SOURCE\[0\]\}"\)/\.\./(?:env|common)\.sh"\n)', lambda x: x[1] + REMAP, "env.sh line")


# One cargo call per program.
def split(x):
    ind, rest = x[1], x[2]
    flags = re.sub(r"-p \S+ ?", "", rest).strip()
    flags = re.sub(r"--features \S+ ?", "", flags)  # as the Windows builds and the notices: default features
    out = ""
    for p in re.findall(r"-p (\S+)", rest):
        out += f'{ind}(cd "$ROOT" && cargo build --release --locked -p {p} {flags.strip()})\n'
    return out


s, n = re.subn(r'^( *)\(cd "\$ROOT" && cargo build --release --locked ((?:-p \S+ ){2}.*)\)\n', split, s, flags=re.M)

if a.tool == "figcraft":  # its package list is in env.sh, with crate names where lipo needs the programs
    sub(r'^( *)\(cd "\$ROOT" && cargo build --release --locked "\$\{CARGO_PKGS\[@\]\}" "\$\{args\[@\]\}"\)\n',
        lambda x: "".join(f'{x[1]}(cd "$ROOT" && cargo build --release --locked -p {q} "${{args[@]}}")\n' for q in ("figcraft", "figcraft-cli")), "cargo line")
    sub(r'^ls -lh "\$DIST"/figcraft\*[^\n]*\n', 'ls -lh "$DIST"/freehold-fig*\n', "Fig final listing")
    sub(r'^for bin in "\$\{BINS\[@\]\}"; do\n', "for bin in freehold-fig freehold-fig-cli; do\n", "lipo loop")
elif n == 0:
    sys.exit(f"{a.tool}: cargo build line not split: " + str([l.strip() for l in s.splitlines() if "cargo build" in l]))
if not re.search(r"^for bin in " + program + " " + program + r"-cli", s, re.M):
    print("NOTE lipo loop:", [l for l in s.splitlines() if l.startswith("for bin in")])

# Stop if a program still contains the home folder.
CHECK = """{0}if grep -aqF "$HOME" "$WORK/bin/$bin"; then
{0}  echo "error: $bin contains the home folder path" >&2; exit 1
{0}fi
"""
sub(r"^( *)lipo -info [^\n]*\n", lambda x: x[0] + CHECK.format(x[1]), "lipo line")

# Notices.
LICENCES = """mkdir -p "$APP/Contents/Resources/Licenses"
for f in THIRD-PARTY-NOTICES.txt LICENSE-MIT LICENSE-APACHE NOTICE; do cp "$ROOT/$f" "$APP/Contents/Resources/Licenses/"; done
"""
sub(r'^plutil -lint "\$APP/Contents/Info\.plist"[^\n]*\n', lambda x: x[0] + LICENCES, "plist line")
sub(r'^( *)copy_docs "\$CLI_DIR"\n', lambda x: x[0] + x[1] + 'cp "$ROOT/THIRD-PARTY-NOTICES.txt" "$CLI_DIR/"\n', "CLI docs line")
bins = set()
for p, _, fs in os.walk(os.path.join(src, a.tool)):
    if "Cargo.toml" in fs:
        bins |= set(re.findall(r'\[\[bin\]\]\s+name = "([^"]+)"', open(os.path.join(p, "Cargo.toml"), encoding="utf-8").read()))
for b in re.findall(r'"\$WORK/bin/([A-Za-z0-9-]+)"', s):
    if b not in bins:
        sys.exit(f"{a.tool}: packages {b}, which the workspace doesn't build ({sorted(bins)})")
for base, rel in re.findall(r'"\$(ROOT|HERE)/([A-Za-z0-9_./-]+)"', s):
    full = os.path.join(src, a.tool, *([] if base == "ROOT" else ["packaging", "macos"]), rel)
    if not os.path.exists(full) and rel != "THIRD-PARTY-NOTICES.txt" and not rel.startswith(("target", "dist")):
        sys.exit(f"{a.tool}: needs {rel}, which is not in the tree")
for out in (path, os.path.join(a.out, "package.sh")):
    with open(out, "w", encoding="utf-8", newline="\n") as f:
        f.write(s)

if not a.no_notices:
    r = subprocess.run(["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File",
                        os.path.join(HERE, "..", "notices", "make-notices.ps1"), "-Tree", os.path.join(TREES, a.tool),
                        "-Out", os.path.join(src, a.tool, "THIRD-PARTY-NOTICES.txt"), "-Target", "aarch64-apple-darwin"])
    if r.returncode:
        sys.exit(f"{a.tool}: notices failed")
with open(os.path.join(src, "BUILD-ON-MAC.txt"), "w", newline="\n") as f:
    f.write(tag + "\n" + "".join(f"{k} {v}\n" for k, v in heads.items()) + f"""Keep the folders side by side. From {a.tool}/:
{a.tool.upper()}_BUILD_SHA={heads[a.tool]} CARGO_BUILD_JOBS=2 CARGO_NET_GIT_FETCH_WITH_CLI=true \\
  packaging/macos/package.sh --arch aarch64
Output: dist/release (DMG and CLI zip), ad-hoc signed unless MACOS_SIGN_IDENTITY is set.
""" + ("NO NOTICES: packaging will stop; not for sharing.\n" if a.no_notices else ""))
tar = os.path.join(a.out, f"{program}-{version}-{round_}-mac-src.tar.gz")


def fix(ti):
    if ti.isfile():
        ti.mode = 0o755 if ti.name in executables else 0o644
    ti.uid = ti.gid = 0
    ti.uname = ti.gname = ""
    return ti


with tarfile.open(tar, "w:gz") as t:
    for name in sorted(os.listdir(src)):
        t.add(os.path.join(src, name), name, filter=fix)
print(f"{tag}: {tar} {os.path.getsize(tar):,} bytes sha256 {hashlib.sha256(open(tar, 'rb').read()).hexdigest()}")
