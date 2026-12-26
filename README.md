# jarwalls

A native browser for [wallhaven.cc](https://wallhaven.cc) built in Rust. It
searches public SFW wallpapers without an API key, filters by tags with
wildcards and exclusions, and downloads originals with deterministic names.

- Hard-cornered warm grey interface with an accent drawn from the wallpaper
  you are looking at.
- Tag chips that narrow results sequentially; one resolution filter
  (at least or exactly).
- Full-frame preview with Download, Share (`wget`/`curl` commands included),
  and Stats panels.
- Bounded memory usage: thumbnails are loaded only when visible and released
  when they leave view; originals are cached once on disk under
  `wallhavenCache` and decoded transiently for the preview.

## Install with Nix

Add the flake:

```nix
{
  inputs.jarwalls.url = "github:y-jar/jarwalls";
}
```

Build from source (default, works on `x86_64-linux` and `aarch64-linux`):

```nix
{ config, pkgs, inputs, ... }: {
  environment.systemPackages = [ inputs.jarwalls.packages.${pkgs.system}.jarwalls ];
}
```

Or use the prebuilt AppImage (`x86_64-linux` only):

```nix
{ config, pkgs, inputs, ... }: {
  environment.systemPackages = [ inputs.jarwalls.packages.x86_64-linux.jarwalls-bin ];
}
```

### NixOS module

```nix
{ inputs, ... }: {
  imports = [ inputs.jarwalls.nixosModules.jarwalls ];
  programs.jarwalls.enable = true;
  programs.jarwalls.variant = "source"; # or "binary" on x86_64-linux
}
```

### home-manager module

```nix
{ inputs, ... }: {
  imports = [ inputs.jarwalls.homeManagerModules.jarwalls ];
  programs.jarwalls.enable = true;
  programs.jarwalls.variant = "source"; # or "binary" on x86_64-linux
}
```

Choosing `variant = "binary"` on anything other than `x86_64-linux` fails
evaluation with an explicit assertion.

### Releasing and binary package hashes

Two commands cover a release. Both only edit files; they never commit, tag or
push. `nix run .#help` prints the whole guide. Flags go after the `--`.

```sh
nix run .#update -- tag patch   # bump the version in every file
                                # (or: tag minor | tag major | tag 0.2.0)
```

then, as that command prints:

1. Check and commit: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`,
   then `git commit -am "release: v<version>"`.
2. `git push origin main`.
3. `git tag v<version> && git push origin v<version>`. The tag must equal the
   `Cargo.toml` version, or the Release workflow stops.
4. Wait for the Release workflow. It builds every platform and publishes the
   release itself.
5. Refresh the hash the flake pins, then commit and push it:

```sh
nix run .#update -- hash        # latest published release (or: hash 0.2.0)
git commit -am "nix: release hash v<version>" && git push origin main
```

`jarwalls-bin` downloads the release AppImage using the version and hash in
`nix/release.nix`. The file ships with a placeholder hash; building the binary
package before the first release fails with instructions. `update hash`
downloads the tagged AppImage, computes its SRI hash, and rewrites
`nix/release.nix` in place. A release tag's own `-bin` package is not
self-consistent; `-bin` follows the latest `release.nix` on the main branch.

## Release artifacts

Tags named `vX.Y.Z` trigger GitHub Actions builds:

- Linux x86_64: AppImage, deb, rpm, tar.gz
- Windows x86_64: portable zip and NSIS installer `.exe`
- macOS arm64 and Intel: zipped `.app` and dmg

Unsigned builds carry known first-run friction:

- macOS: Gatekeeper shows the unidentified developer prompt. Right-click the
  app and choose Open, or run `xattr -dr com.apple.quarantine <app path>`.
- Windows: SmartScreen warns on first run.

## Run from source

```text
nix develop
cargo run --release
```

Or via the flake:

```text
nix run .#jarwalls
```

The binary is `target/release/jarwalls`. Checks: `cargo fmt --check`,
`cargo clippy --all-targets -- -D warnings`, `cargo test`.

## Controls

| Key | Grid | Detail | Showcase |
| --- | --- | --- | --- |
| `h` `j` `k` `l` | move the tile selection | pan the zoomed preview | prev/next image or move selection |
| `Enter` / `/` | focus the search input | no action | no action |
| `Space` | open the selected tile | no action | no action |
| `g` / `G` | jump to top / bottom | no action | jump to start / end |
| `s` | open the showcase | no action | no action |
| `d` | no action | download | no action |
| `r` | toggle random order | refresh the preview | rescan the folder |
| `c` | copy the page link of the selection | copy the page link | no action |
| `q` | close the app | back to the grid | back to the grid |
| `Tab` | no action | no action | toggle filmstrip / grid |
| `Ctrl+K` / `Shift+K` / `+` | no action | zoom in | no action |
| `Ctrl+J` / `Shift+J` / `-` | no action | zoom out | no action |
| `0` | no action | reset zoom | no action |
| `Esc` / `Backspace` | no action | back to the grid | back to the grid |
| `Ctrl+/` / `Shift+?` | toggle the keybinds panel | toggle the keybinds panel | toggle the keybinds panel |

The mouse wheel zooms the detail preview from 1x to 8x while the pointer is
over the image; drag to pan while zoomed. `Ctrl+/` or `Shift+?` shows the full
keybind list; `q` or `Escape` closes it.

## Showcase

Open from the Showcase button in the top bar or with `s`. It lists every
downloaded wallpaper whose filename contains `-by-` in a horizontal filmstrip
at original quality (decoded from the original file, capped to twice the
monitor size). Drag to pan; `h`/`k` and `l`/`j` target the previous or next
image and animate to center it, `g`/`G` for the ends, `r` to rescan, `q` to
go back. `Tab` toggles between the filmstrip and a viewport-fitted grid with
an animated transition; in grid mode `hjkl` moves the tile selection. Right-
click an image for: View source, Open in editor, Open folder, Copy path, and
Remove (with confirmation). The `by <artist>` line under each image comes from
the filename; it is accent-colored and underlined when a metadata record
exists (View source will work) and grey otherwise.

View source needs a metadata record. Downloads write one to
`wallhavenCache/index.json` when they finish (wallpaper id, page URL, artist,
tags, uploaded date). Files downloaded before this feature existed have no
record and simply skip the View source action.

## Data layer

jarwalls talks to Wallhaven's public JSON API without an API key: search,
wallpaper detail, and per-tag usage counts. Tag suggestions (the typing
dropdown) come from the HTML tag search, since the API has no suggestion
route. If the API endpoint 404s or changes shape, the app falls back to the
HTML parsers automatically.

Wallhaven documents 45 requests per minute. The app keeps itself at a
40-per-minute courtesy cap and honors Retry-After on the rare 429. The small
pip gauge next to the search bar shows the requests used this minute and a
reset countdown; hover it for the full rules. Tag usage counts are cached in
`wallhavenCache/tag_counts.json` and reused for 7 days, so browsing repeats is
nearly free. Thumbnails, previews, and downloads come from other hosts and do
not count against the cap.

## Settings

Click the logo in the top left to open Settings (`q` or Escape closes it). It
holds the download directory and the preview cache controls:
a Size/Count toggle with editable caps (default 1 GiB or 200 files), usage
readout, and a Clear cache button. Settings are stored per user in the
platform config directory. Original previews live in `wallhavenCache/` inside
the download directory.

## License

MIT. The bundled Monocraft font is under the SIL Open Font License
(`assets/fonts/OFL.txt`).
