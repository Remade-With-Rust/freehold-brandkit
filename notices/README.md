# Third-party notices

`make-notices.ps1` writes `THIRD-PARTY-NOTICES.txt` for one Freehold tool: every crate its installer
ships, each with its licence text. It reads the tool's `Cargo.lock`, so a new dependency is covered
the next time it runs, and it **fails** when a crate's licence text can't be found, so a build never
ships without it (Tim, 2026-11-18). `build-freehold.ps1` runs it after the binary guard and installs
the file beside the exes, with `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE` and `ATTRIBUTION.md`.

| File | What it is |
|---|---|
| `make-notices.ps1` | The script. Self-contained: nothing in it is specific to one PC. |
| `about.toml` | The cargo-about config, shared by all 17 tools: accepted licences and clarifications. |
| `texts.toml` | Licence texts the script adds itself where a clarification can't work (see below). |
| `licenses/` | Licence texts kept here for `texts.toml` `file` entries (the Apache-2.0 text from apache.org). |

## Running it

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File notices\make-notices.ps1 `
  -Tree <tool source tree> -Out <folder>\THIRD-PARTY-NOTICES.txt [-Packages gridcraft,gridcraft-cli] [-Target x86_64-pc-windows-msvc]
```

- `-Tree`: the folder with the tool's `Cargo.lock` (a checkout of the tag being packaged).
- `-Packages`: the packages the installer ships. Default: the workspace's one pair `<name>` and
  `<name>-cli`. Pass one name to cover one program (`build-freehold.ps1 -Part gui` does).
- `-Target`: the target triple whose dependencies count. Default `x86_64-pc-windows-msvc`.
- `-Config`, `-Texts`: other copies of `about.toml` and `texts.toml`. Default: the ones beside the script.

Exit code 0 means the file is written and checked; 1 means it isn't, and the message says why. The
last line of a good run gives the crate count and the licences, for a build log.

It needs:

- cargo, and **cargo-about 0.9.x** (0.9.3 or later):
  `cargo install cargo-about --locked --version 0.9.3 --features cli`
  (0.9.3's binary is behind the `cli` feature: without it, `cargo install` builds nothing.)
- the tree's crate sources: run `cargo fetch --locked` in the tree first if they may be missing,
  with `CARGO_NET_GIT_FETCH_WITH_CLI=true` for the private git dependencies.
- network access: some licence texts come from the crates' repositories (raw.githubusercontent.com).

### MATA, packaging a tag

Check out the tag (and the sibling `craft-libs-*` worktrees its path dependencies point at, as for a
build), then, from a checkout of this brandkit repo:

```powershell
cargo fetch --locked                      # in the tag's tree; CARGO_NET_GIT_FETCH_WITH_CLI=true
powershell -NoProfile -ExecutionPolicy Bypass -File <brandkit>\notices\make-notices.ps1 -Tree <tree> -Out <staging>\THIRD-PARTY-NOTICES.txt
if ($LASTEXITCODE -ne 0) { throw 'third-party notices failed' }
```

Ship the file beside the exe. Use the brandkit commit that is current when you package: the config
grows as tools take new dependencies.

## What it covers

The normal and build dependencies of the shipped packages, not dev-dependencies, xtask or the web
app, for one target. The app and the CLI are resolved one at a time, as `build-freehold.ps1` builds
them (built together, cargo would unify their features), and the two lists are merged. The tree's
own workspace members are left out: the tool's own licence is the `LICENSE-*` and `NOTICE` beside
the exe. Everything else needs its text: registry crates, git dependencies, vendored copies, and
ArtCraft's own `craft-libs` and `freehold-film` crates (their copyright line names their own
contributors).

## How a text is found, and the check

1. cargo-about (once per package, `--format json --fail`) finds each crate's licence files, applies
   the clarifications in `about.toml`, and picks the licence each crate is used under. `--fail`
   makes a crate whose licence it can't work out an error.
2. cargo-about quietly falls back to the SPDX template text when a crate has no licence file. The
   script counts that as **missing**: the template has no copyright line, and MIT and BSD require it.
3. `texts.toml` fills what is still missing, where it applies (below).
4. Anything still missing fails the run, listing each crate, where its package is, and the licence
   files it does have with their checksums, ready for a clarification.
5. The file is written, then read back: every crate must be listed under a licence section that
   has text, and every MPL-2.0 crate must have its source line, or the run fails.

### Fixing a failure

- **Registry or git crate** (`-> about.toml [<crate>.clarify]`): add a clarification. If the package
  has the text under a name cargo-about doesn't recognise, use `[[<crate>.clarify.files]]` with the
  file's path in the package. If the package leaves the text out, use `[[<crate>.clarify.git]]` with
  the file's path in the crate's repository: cargo-about fetches it at the commit in the package's
  `.cargo_vcs_info.json`, the published version. `checksum` is SHA-256 of the file. Set `license` to
  what the crate is used under: for `A OR B`, the alternative whose text it has.
- **Path or git dependency still missing** (`-> texts.toml [[text]] path`): add a `path` entry.
- **Registry crate cargo-about can't fetch for** (no `repository` in its metadata, or one it can't
  turn into a raw-file URL, such as one ending in `.git`; the run's warnings say so): add a `url`
  entry to `texts.toml` with the raw URL of the file at the commit in its `.cargo_vcs_info.json`.
- **No licence text anywhere** (not in the package, not in the repository at the published commit):
  that's a real gap, for Tim to decide. The two answers he has given (2026-11-18), both explicit and
  commented where they are made:
  - an `A OR Apache-2.0` crate ships under Apache-2.0 with its full text (`licenses/Apache-2.0.txt`, a
    `file` entry in `texts.toml`, listed under "Licence choices" in `about.toml`): Apache-2.0 needs no
    per-author copyright line, so the standard text is complete;
  - an MIT crate takes the LICENSE its project added upstream after the release: a clarification with
    `override-git-commit` pinned to the first commit that has it, the comment naming both.
  Two more on 2026-11-25, for macOS crates: the newer objc2 crates take the MIT text their project
  added later (a pinned `url` entry per version), and dispatch 0.2.0 and block 0.1.6 take the standard MIT text
  under their author's copyright line, marked in `texts.toml` as supplied by us.

The comment above each clarification says which versions it was checked on and where the text
comes from.

### Why texts.toml

A clarification's checksum covers the file's exact bytes. That fails for local sources: git writes a
worktree's files with CRLF when `core.autocrlf` is on, and cargo's own git checkouts keep LF, so the
same `craft-libs/LICENSE-MIT` has two checksums, and a clarification applies to every crate of that
name, wherever it comes from. `texts.toml` checks SHA-256 of the text with CRLF turned into LF, and
only for crates from local source. Its `url` entries cover registry crates whose text is in their
repository at the published commit but which cargo-about can't fetch: no `repository` field, or one
ending in `.git`.

### Why no handlebars template

cargo-about's templates render one dependency graph. The installer ships two programs that are built
separately, and cargo-about takes several root packages only with `--workspace`, which would also
pull in xtask, the web app and tools. So the script takes cargo-about's JSON for each package, merges
them and writes the plain text itself.

## The accepted list

`accepted` in `about.toml` is the licences found in the shipped graphs of the 17 tools, in order of
preference (for `A OR B` cargo-about uses the first listed). A new dependency under a licence not in
the list fails the run (`failed to satisfy license requirements`): check the licence is one we can
ship under before adding it.

## Source code lines (MPL-2.0)

MPL-2.0 requires telling users where the source of the covered files can be had. For every crate
used under MPL-2.0 (symphonia, in Sound, CAD, Deck and Fig, until it is replaced) the notices get a
`SOURCE CODE` section with a line per crate: its crates.io page and download, and its repository at
the version's commit (from `.cargo_vcs_info.json`). The run fails if such a crate has no line.
`$SourceOffer` at the top of the script lists the licences this applies to.

## Crates without a licence text anywhere (2026-11-18)

Resolved by Tim's decisions above, so they don't fail the run; worth fixing at the source:

| Crate | Licence | Used by | Resolution |
|---|---|---|---|
| cms 0.2.3 | Apache-2.0 OR MIT | Grid, PDF, Docs, Design, Vector, Photo | Apache-2.0 text (RustCrypto added `cms/LICENSE-*` later) |
| fmt-derive 0.1.2, fmt-derive-proc 0.1.2 | MIT OR Apache-2.0 | Grid, PDF, Docs, Design, Vector, Photo | Apache-2.0 text (no licence file upstream at all) |
| rustls-cng 0.7.1 | MIT OR Apache-2.0 | PDF | Apache-2.0 text (no licence file upstream at all) |
| ffai-core 0.9.0, ffai-models 0.7.0, ffai-carmenta 0.13.0 | MIT OR Apache-2.0 | PDF | Apache-2.0 text; our FFai crates should be republished with licence files |
| fax 0.2.6, fax_derive 0.2.0 | MIT | Photo | pdf-rs/fax `LICENSE` at 5d70a161 (2025-09-15) |
| convert_case 0.4.0 | MIT | Solid | rutrum/convert-case `LICENSE` at f72ca63c (2020-05-25) |
| simd_helpers 0.1.0 | MIT | Light | lu-zero/simd_helpers `LICENSE` at 82040194 (2019-12-06) |
