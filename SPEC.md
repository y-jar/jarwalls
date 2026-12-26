# jarwalls Specification

## 1. Purpose

jarwalls is a native desktop browser for wallhaven.cc. It searches and browses
public SFW wallpapers without an API key, shows a large preview, and provides
downloads, copyable share commands, and image statistics.

The deliverable is one Rust binary named `jarwalls`.

## 2. Scope

In scope:

- Public Wallhaven search and wallpaper pages fetched as HTML.
- Tag filters, wildcard filters, exclusions, and one resolution filter applied
  through the site search.
- Responsive grid with infinite loading.
- Full-frame detail view with right-hand widgets.
- Original-file downloads with deterministic names and progress.
- Copy page link, image link, `wget`, and `curl` commands.
- Statistics from the wallpaper page.
- Persistent download directory setting.
- Release artifacts for Linux, Windows, and macOS built by GitHub Actions.
- A Nix flake providing source and prebuilt binary packages, a dev shell, and
  NixOS/home-manager modules.

Out of scope:

- Wallhaven API use or an API key.
- Login, accounts, favorites, uploads, or user settings on Wallhaven.
- NSFW content. Public guest sessions are limited to SFW.
- Bypassing Cloudflare or any other access control.
- Full-resolution image display at the exact original pixel size. The detail
  preview decodes the original transiently and downscales it to a
  display-appropriate cap before upload.
- Filtering by ratio, color, category, or purity.
- Choosing a custom sort order.
- Setting a wallpaper on the desktop.
- Editing artist data or reading image metadata from originals.
- Disk caches for thumbnails, previews, or HTML.
- Windows and macOS are supported release targets with CI builds, but Linux
  remains the reference platform and receives the most manual testing. The
  code should avoid unnecessary platform assumptions.

Wallhaven's HTML can change. The app must report parse failures clearly and
must not present them as empty results.

## 3. Definitions

- **Card**: one wallpaper listing from a search page.
- **Exact filter**: a tag name searched as an exact tag.
- **Wildcard filter**: a single token containing `*`, passed to Wallhaven
  without quotes.
- **Exclusion**: a filter prefixed with `-` so the site removes matches.
- **Artist tag**: a wallpaper tag whose category path (from the tag `title`
  attribute, for example `People > Artists`) ends in a segment starting with
  `artist`, case-insensitive. The `artist:` name prefix convention is also
  accepted. The artist is the tag name normalized to lowercase underscore form
  for filenames and stats. Artist tags are excluded from the tag portion of
  filenames.
- **Preview**: the original file hosted on `w.wallhaven.cc`, fetched once per
  wallpaper, stored in the on-disk cache, and decoded transiently for display.
- **Original**: the full file hosted on `w.wallhaven.cc`.

## 4. Application shell

The window starts at 1440x900 and has a minimum size of 1040x720. The title is
`jarwalls`.

The grid view contains, from top to bottom:

1. A 56 px top bar with the `jarwalls` logo (clicking it opens Settings), a search
   input, and a `Resolution` button. The search input takes the remaining width.
   Immediately right of the search input sits a small request-budget gauge: a
   monochrome pip bar showing the courtesy requests used this minute, the
   remaining count, and a reset countdown. Hovering it opens a formatted panel
   explaining which requests count, which do not, the 7-day tag-count cache,
   and the 429 behavior.
2. A filter strip of tag chips and at most one resolution chip directly below
   the top bar. It is empty and collapsed when there are no filters.
3. A slim status row showing result count and search state.
4. The wallpaper grid.

The detail view replaces the top bar, filter strip, status row, and grid. It
fills the app frame below the window decorations. A back arrow is in the
detail header. The settings button is not available in the detail view.

A small overlay region at the bottom right carries download progress and
toasts. It must not intercept clicks outside its own rectangles.

### 4.1 Keyboard controls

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

Every Ctrl binding accepts Shift as an alias: `Shift+K` and `Shift+J` zoom,
and `Shift+?` toggles the keybinds panel. `q` or `Escape` closes the keybinds
panel. Grid shortcuts are ignored while
the search input, the settings dialog, or a popover has focus. The selection
outline follows the selected tile and keeps it scrolled into view; clicking a
tile also sets the selection so `q` returns to the same spot.

## 5. Search and filters

### 5.1 Input

The search input accepts one filter at a time. After text is accepted, the
input clears and a chip appears in the filter strip.

- Typing two or more characters schedules a tag lookup after 250 ms of
  inactivity. Lookups use Wallhaven's public tag search page
  (`/tag/search?q=...`) and show at most eight suggestions below the input.
- Up and Down move through suggestions. Enter accepts the highlighted
  suggestion as an exact filter. Escape closes the suggestion list.
- With no highlighted suggestion, Enter applies:
  - A wildcard filter if the trimmed text is one token containing `*` and no
    whitespace.
  - An exact filter otherwise. This permits tags that the suggestion lookup
    does not return.
- A leading `-` marks the new filter as excluded. The `-` is not part of the
  tag name or wildcard.
- Wildcard tokens must not contain whitespace, quotes, or control characters.
  Invalid wildcard input shows an inline message and is not added.
- Empty input does nothing.

Examples:

| Input | Result |
| --- | --- |
| `old car` | Exact filter `old car` |
| `-old car` | Exact exclusion `old car` |
| `cyber*` | Wildcard filter `cyber*` |
| `-cyber*` | Wildcard exclusion `cyber*` |
| `artist:Rella` | Exact filter `artist:Rella` |

### 5.2 Chips

Each chip shows exclusion state, label, and a remove control. Clicking the chip
body toggles between included and excluded. Clicking the remove control deletes
it.

Adding a filter that already exists with the same state does nothing and
focuses the existing chip. Adding the same filter with the opposite state flips
the existing chip. Tags are compared after trimming whitespace and Unicode
normalization.

The filter strip also holds at most one resolution chip. Its body opens the
resolution popover, and its remove control clears only the resolution filter.
The chip does not toggle an exclusion.

Removing, adding, or toggling a tag filter, or changing the resolution filter,
starts a new search. The filter strip wraps as needed.

### 5.3 Query construction

Filters are combined with AND. Tokens are joined with a single space and the
whole value is URL-encoded.

- Included exact tag: `"name"`.
- Excluded exact tag: `-"name"`.
- Included wildcard: the raw token, for example `cyber*`.
- Excluded wildcard: `-` followed by the raw token.
- Embedded `"` and `\` in exact tag names are escaped with a backslash.

Exact names are used instead of `id:` terms because Wallhaven does not combine
multiple `id:` terms. Wildcards remain unquoted because quoting disables
wildcard matching.

The search URL uses:

- `q`: constructed tag query.
- `categories=111`.
- `purity=100`.
- `sorting=relevance` when `q` is non-empty, `sorting=date_added` otherwise.
- `order=desc`.
- `atleast=<width>x<height>` for an At least resolution filter, or
  `resolutions=<width>x<height>` for an Exactly resolution filter. Send
  neither when no resolution filter is active, and never send both.
- `page`: one-based page number.

No API key, cookies, or account credentials are sent.

### 5.4 Search lifecycle

- The initial view is an empty query and shows the latest SFW wallpapers.
- Each filter change increments a search generation, resets to page 1, and
  scrolls the grid to the top after the new page arrives.
- The previous grid stays visible and visually subdued while the first page of
  a new query loads. If the new query fails, the old grid is replaced by an
  error state with Retry; old results are never shown under new chips.
- Results from an older generation are discarded.
- The next page is requested when the last visible row is within one row of the
  loaded end. Only one search HTML request may be in flight.
- Loading stops when there is no next page. A failure while loading more keeps
  loaded cards visible and shows a retry row at the bottom.
- Zero results from a successful parse show an empty state. A missing expected
  page structure is a parse error, not an empty state.

### 5.5 Resolution filter

A compact `Resolution` button in the top bar opens a popover with these
choices:

- `Any`: clears the resolution filter.
- `Fits my display`: at least the pixel dimensions of the monitor containing the
  window. Disable this choice when the monitor size is unavailable.
- `1080p`: at least 1920x1080.
- `1440p`: at least 2560x1440.
- `4K`: at least 3840x2160.
- `Custom`: width and height fields plus an `At least` or `Exactly` mode.
  Width and height are required positive integers no larger than 30000. Invalid
  input shows an inline message and leaves the active filter unchanged.

Only one resolution filter may be active. Choosing a new one replaces the
existing one. `Fits my display` resolves to numeric at-least dimensions when
chosen and does not follow later monitor changes. Selecting `Any`, or removing
the chip, clears the filter without changing tag filters.

The active filter appears as one chip labelled `res >= <width>x<height>` or
`res = <width>x<height>`. Changing it keeps the current tags, resets to page 1,
and scrolls the grid to the top. The filter is preserved when tags change and
when returning from detail.

Resolution filtering is done by Wallhaven through `atleast` or `resolutions` as
specified in section 5.3. It combines with the tag query by AND. It never
filters only the already loaded cards.

## 6. Grid

- Columns are 5 when the content width is at least 1412 px, otherwise 4.
  Four columns are guaranteed at the 1040 px minimum window width.
- Cells have a 3:2 aspect ratio and use the full cell width. Gutters are 16 px
  and outer padding is 24 px.
- Wallpapers use cover fit within the cell.
- At the default window size, three to four rows are fully visible. The grid
  scrolls for more.
- Only visible rows plus one overscan row are laid out and painted.
- A card shows a static warm-grey placeholder while its thumbnail loads. A
  failed thumbnail shows an error marker and can be clicked to retry fetching
  the image. Clicking the tile while its image has failed still opens detail.
- Hover and keyboard focus draw a 1 px accent outline. A compact overlay may
  show resolution and format. There is no zoom animation.
- Cards are reachable with Tab and opened with Enter or click.
- Opening a card gives it keyboard focus when returning from detail. Returning
  restores the grid scroll position, loaded pages, and filters.

### 6.1 Showcase view

The Showcase shows the downloaded wallpapers at original quality. It opens
from the Showcase button in the top bar or with `s` from the grid.

- It scans the download directory root for `jpg`/`png` files whose name
  contains `-by-`, skipping `wallhavenCache` and hidden files, sorted newest
  first. `r` rescans.
- Images render in a horizontal filmstrip at full height, decoded from the
  original file and capped at twice the larger monitor dimension (clamped
  2048..4096). Textures live in a 256 MiB LRU that pins only the visible
  images.
- Drag with the mouse to pan; in filmstrip `h`/`k` and `l`/`j` target the
  previous or next image relative to the anchored one and animate the pan to
  center it (about 150 ms, ease-out). `g`/`G` jump to the start/end, `q` or
  `Escape` returns to the grid (`q` first closes the context menu if it is
  open).
- `Tab` toggles between the filmstrip and a viewport-fitted grid (about two
  rows visible, cells sized so images fit, wrapping to the viewport width).
  The images animate from their current rects to their target rects over
  about 300 ms with a smoothstep ease. In grid mode `hjkl` moves the tile
  selection with centered scroll-follow, drag scrolls vertically, and `Tab`
  switches back; the selection and anchor carry over between layouts.
- Right-clicking an image opens a menu: View source (opens the Wallhaven page
  in the browser when a metadata record exists), Open in editor (OS default
  image application), Open folder, Copy path, and Remove with a confirm step.
  Removing deletes the file and its metadata record.
- Each image's `by <artist>` subtext always derives the artist from the
  filename (text after `-by-`, minus collision suffixes and the extension).
  When the file has a metadata record the subtext is accent-colored and
  underlined, signalling that View source will work; without a record it is
  grey and not underlined.
- Downloads record metadata in `wallhavenCache/index.json` on completion:
  wallpaper id, page URL, artist, tags, uploaded date, and save time. The index
  tolerates missing or malformed files; files without a record simply have no
  View source action.

## 7. Detail view

The detail view starts immediately on click. It shows the cached small
thumbnail, scaled to the preview area, until the large preview arrives.

- Header: back button and a short identifier for the wallpaper.
- Preview: fills the space left of the sidebar, contained without cropping or
  upscaling beyond available pixels, letterboxed on a warm near-black surface.
- Sidebar: 320 px wide, with scrolling if content exceeds the height. Widgets
  are stacked with 1 px borders and no corner radius.
- Back arrow, Escape, and Backspace return to the grid.
- The large preview and detail metadata are requested together. A detail or
  preview failure shows an inline retry. Download and Share stay disabled until
  metadata is available. A preview failure still allows downloading.
- Closing detail discards the large preview texture. An in-flight preview
  result for a closed detail view is discarded.
- Downloads keep running when detail is closed.

### 7.1 Download widget

- Shows the planned filename, updated from the parsed tags and artist.
- Shows the active download directory with a link to open Settings when the
  directory is unusable.
- Primary Download button. It is disabled while metadata is loading and while
  that wallpaper is queued or downloading.
- Shows state: Queued, Downloading with bytes and percentage when known, Done,
  Failed, or Cancelled. Active and queued tasks can be cancelled.
- Downloads use one FIFO worker. Other wallpapers may be queued.
- The final collision-safe name is resolved when the file is committed. It can
  differ from the preview name by a numeric suffix.
- If the original is already in `wallhavenCache`, the download copies it
  instead of re-downloading. A Refresh control deletes the cached file for the
  current wallpaper and re-fetches the preview, so a later download starts
  from the network again.

### 7.2 Share widget

Each action is an explicit button. There is no single Share button that
silently copies a link.

- Copy page link: `https://wallhaven.cc/w/<id>`.
- Copy image link: the original image URL.
- Copy `wget` command.
- Copy `curl` command.
- If Wallhaven lists an original source, show it as a secondary link and allow
  copying it. Source links are never fetched by the app.

A successful copy shows a short confirmation toast. Clipboard failure shows an
error toast. Commands use the planned filename and the original URL, not the
page URL or preview URL.

POSIX shell quoting is required. Single quotes inside a value become `'\''`.
Control characters are removed before a command is offered.

```sh
wget -O 'cyberpunk_2077_cyberpunk_old_car_retrowave-by-unknown.jpg' 'https://w.wallhaven.cc/full/v9/wallhaven-v927xp.jpg'
curl -fL --output 'cyberpunk_2077_cyberpunk_old_car_retrowave-by-unknown.jpg' 'https://w.wallhaven.cc/full/v9/wallhaven-v927xp.jpg'
```

### 7.3 Stats widget

Show the following values from the wallpaper page:

- Resolution and computed aspect ratio.
- Format (`JPG`, `PNG`, and so on).
- File size, with an exact byte count available as secondary text.
- Category and purity.
- Uploaded timestamp in UTC, formatted as `YYYY-MM-DD HH:MM UTC`.
- Uploader, labelled separately from Artist.
- Views and favorites.
- Derived artist name in filename form or `unknown`.
- Tags in Wallhaven's order, wrapping as chips.

Wallhaven does not expose a made or created date. The spec does not invent one.
The wallpaper page's upload timestamp is the only date shown.

### 7.4 Preview zoom and pan

- The mouse wheel zooms the preview from 1x to 8x, centered on the viewport,
  when the pointer is over the preview area.
- While zoomed, dragging with the mouse or pressing `hjkl` pans the image. Pan
  is clamped so the image never leaves the viewport by more than a small
  margin, and zooming back to 1x resets the pan.
- `0` resets the zoom, `+` and `-` step the zoom, `Ctrl+K` and `Ctrl+J` zoom in
  and out (Command works the same on macOS).
- The header shows the zoom percentage while zoomed.

## 8. Artist rule

Wallhaven has no artist field. jarwalls reads the artist from a tag whose
category path, taken from the tag's `title` attribute, ends in a segment that
starts with `artist` (case-insensitive), covering `Artist` and `Artists`. The
`artist:` name prefix convention is also accepted.

- For a category match, the artist is the tag name itself, for example the tag
  `ulup` with category `People > Artists` produces `ulup`.
- For a prefix match, the artist is the trimmed text after the colon.
- Convert the artist with the filename normalization in section 9: Unicode
  lowercase, then underscores for whitespace and illegal filename characters.
  `Rella Art` becomes `rella_art`.
- If several artist tags exist, use the first in Wallhaven's tag order. Every
  artist tag is excluded from the tag portion of filenames.
- If the value is empty after normalization, or no artist tag exists, the
  artist is `unknown`.
- The uploader is never used as the artist.

## 9. Filename rules

Filenames use lowercase underscore form. The format is:

```text
<top 4 tags joined by _>-by-<artist or unknown>.<ext>
```

The app gathers per-tag usage counts from Wallhaven's public tag search pages
(`/tag/search?q=<name>`, no API key), one request per tag through the existing
throttled HTML worker, cached in memory by tag id. The four most used tags are
used in page order for ties. While counts are still unknown, or when lookups
fail, the first four tags in Wallhaven's order are used, and the filename
updates live as counts arrive. Wallpapers with fewer than four tags use all of
them. Artist tags never count toward the four.

Rules:

1. Take the four selected tags. Exclude every artist tag.
2. Normalize each tag and the artist value as follows. Apply Unicode NFC,
   convert to Unicode lowercase, then apply NFC again. Replace every run of
   whitespace and every control character with `_`. Replace `/`, `\`, `:`, `*`,
   `?`, `"`, `<`, `>`, and `|` with `_`. Collapse runs of `_` to one. Trim
   leading and trailing `_` and leading dots. An empty part is omitted.
3. Use the normalized artist. Use `unknown` if it is empty or no artist exists.
4. Join the non-empty tags with `_`. Join that portion to the artist with
   `-by-`. If there are no usable tags, use `wallhaven_<id>` as the tag portion.
5. Take the extension from the path of the original image URL, lowercased and
   limited to alphanumeric characters. If absent, map the response content type
   to a normal extension. If still unknown, use `jpg`.
6. Keep the full filename at or below 200 UTF-8 bytes. Drop trailing whole tags
   until the name fits. If the artist or a single remaining tag is too long,
   truncate that part at a UTF-8 character boundary. The `-by-` marker and
   extension are kept whenever possible.
7. If the target exists, append `_2`, `_3`, and so on before the extension
   until a free name is found. Try through `_999`. If none is free, fail the
   download with a clear error. Never overwrite a file.

A download started while counts are still loading uses the name available at
that moment and does not change mid-transfer.

Example:

```text
Tags with counts: car (900), rain (800), cityscape (700), night (600),
                  road (10), artist tag ulup (People > Artists)
car_rain_cityscape_night-by-ulup.png
```

## 10. Download behavior

- Resolve the download directory when the task starts. Active tasks keep their
  original directory if the setting changes later.
- Create the default directory if it is missing. For a custom directory, fail
  with an actionable error if it is missing, is not a directory, or is not
  writable.
- Stream the original response to a hidden temporary file in the target
  directory, using a 64 KiB buffer. Never hold the original in memory.
- Send progress events at most every 100 ms. Use Content-Length when present for
  percentage; otherwise show transferred bytes.
- Success requires a successful HTTP status and a complete body. If
  Content-Length is present, reject a short body.
- On success, resolve the collision-safe final name, atomically rename the
  temporary file into place, and report the final path. Do not fsync by
  default.
- On failure or cancellation, remove the temporary file and report the reason.
  Retry starts the download from zero. Resuming partial downloads is not part of
  v1.
- Error messages must be actionable: offline, HTTP status, rate limited,
  blocked by Cloudflare, missing directory, permission denied, disk full, or
  cancelled.

## 11. Settings

Settings open from the logo in the top-left corner as an in-app modal over the
grid, not as a separate window. Escape, `q` (while no text field has focus),
the close control, and Cancel dismiss
it without changing values.

The only setting in v1 is **Download directory**:

- Shows the current absolute path in an editable field.
- Offers a Browse button using the platform folder picker. On Linux it uses
  `zenity` or `kdialog` when available, and the text field remains usable when
  neither exists. Windows and macOS use their native folder dialogs.
- Expands a leading `~/` against the user's home directory.
- Save requires an absolute path. A missing path may be created after an
  explicit confirmation in the dialog. An existing non-directory or unwritable
  path is rejected with a message.
- Save applies the setting to future download tasks. Cancel and closing the
  dialog discard edits.
- Reset restores the default directory.
- The default is the XDG download directory. If that cannot be resolved, use
  `$HOME/Downloads`.

The dialog also manages the preview cache:

- A Size/Count segmented toggle picks the eviction rule. Size mode uses a max
  byte cap, default 1 GiB, entered in MiB. Count mode uses a max file count,
  default 200.
- A readout shows current cache usage and file count.
- A Clear cache button with a trash icon empties `wallhavenCache` immediately.
- Cache limits apply on Save together with the download directory.

Settings are stored at `$XDG_CONFIG_HOME/jarwalls/settings.toml` on Linux,
falling back to `~/.config/jarwalls/settings.toml`. Windows and macOS use their
standard per-user config directories via the `directories` crate. The default
download directory is the platform download directory, falling back to
`$HOME/Downloads` on Linux. Writes use a temporary file and rename. A missing
file means defaults. A malformed or unreadable file falls back to defaults and
shows a warning in the dialog; it is not overwritten until the user saves.

## 12. Visual system

### 12.1 Surfaces and type

Hard corners everywhere. No border radius, shadows, glass effects, or blurred
backdrops. Borders are 1 px. The visual language borrows the dark panel
hierarchy, amber accent, and terminal typography of `webideas-jar`; its rounded
corners, glows, background gradients, particles, and blur are intentionally not
used.

| Token | Value | Use |
| --- | --- | --- |
| `bg` | `#1A1817` | App background |
| `surface_sunken` | `#1F1C1A` | Bars, wells, controls |
| `surface` | `#24211F` | Cards, sidebar |
| `surface_raised` | `#2B2724` | Menus, modal, hover fill |
| `line` | `#36302B` | Borders and dividers |
| `line_strong` | `#4A423B` | Hover and strong borders |
| `text` | `#E6E0D8` | Primary text |
| `text_muted` | `#9D958B` | Secondary text |
| `text_faint` | `#716A62` | Disabled text |
| `preview_bg` | `#11100F` | Letterbox around previews |
| `accent_fallback` | `#D79921` | Neutral-image highlight and amber reference |
| `accent_fallback_bright` | `#E8AD3A` | Hover variant of the fallback accent |

These are warm greys with a brown undertone. The neutral hierarchy and amber
come from `webideas-jar`; the values are warmed slightly. Accent color never
replaces the neutral surfaces or tints images.

Embed Monocraft under its SIL Open Font License and bundle the license file.
Use a format egui can load; the repository's WOFF2 files are not loadable
directly. Use Monocraft for all UI text: labels, filters, metadata, filenames,
commands, and stats. Do not fetch fonts or icons at runtime. Icons are inline
monochrome vectors; colorful emoji are never used in the interface. The trash
and refresh glyphs are drawn in the same single-color style.

The top bar shows the app logo (`assets/logo/iler_RETRIEVE_dark.png`), swapping
to the bright variant on hover. The dark variant is also the window and
packaging icon. The wordmark text is replaced by the logo.

Spacing follows an 8 px scale. Grid gutters are 16 px. Default corner radius is
always zero.

### 12.1.1 Open transition

Opening a wallpaper covers the app frame with the background color, then
reveals the detail view through a staggered block dither over about 280 ms. The
cover holds for the full duration of the preview download, showing the
pixelated nearest-neighbor thumbnail as a placeholder, and then a hard-edged
sweep with an accent leading edge wipes the cover away over about 200 ms when
the image is ready. If the preview fails, the cover wipes away to the error
state. Panels are visible during the hold. Repaints happen only while the
transition runs.

### 12.2 Accent extraction

- Grid accent source: the hovered or keyboard-focused card's thumbnail.
- Detail accent source: the large preview. Use the cached thumbnail accent
  immediately and move to the large-preview accent when it arrives.
- Extract on a worker from an area-averaged sample of at most 64x64 pixels.
  Ignore near-black, near-white, and very low-chroma pixels where possible.
- Use deterministic clustering (four candidates are sufficient) in a
  perceptually uniform color space. Pick the cluster with the best combination
  of population and chroma, not the plain most common color.
- Clamp the result so it is visible against all app surfaces. Any accent used
  as text or as a filled button with dark text must reach 4.5:1 contrast.
  Outlines and focus rings must reach 3:1.
- If no usable color exists, use `accent_fallback`.
- Cache results by wallpaper id. The accent cache is bounded and may be cleared
  when full.

Accent changes ease over 160 ms. Hover changes ease over 120 ms. Nothing else
animates continuously. Request repaints only while an animation or loading
state needs them.

### 12.3 Accent use

Apply accent only to:

- Focused search outline.
- Active or hovered filter chip.
- Hovered or focused grid tile outline.
- Primary actions and download progress.
- Selected states and focus rings in detail and settings.
- The detail back button on hover or focus.

Do not use accent for body text, large background fills, or decorative
borders. A grayscale or muted wallpaper must still produce a coherent warm
neutral interface.

## 13. Technical architecture

### 13.1 Stack

- Rust stable, one crate producing the `jarwalls` binary.
- `eframe`/`egui` with the glow backend for UI and textures.
- No Tauri or Svelte. A webview and JavaScript heap work against the memory
  goal. `webideas-jar` is a visual reference only.
- Blocking HTTP with `ureq` and rustls. No Tokio, async runtime, webview, or
  JavaScript engine.
- `scraper` or an equivalent HTML parser for Wallhaven pages.
- `image` for JPEG and PNG thumbnail and preview decoding. Originals are never
  decoded.
- JPEG and PNG decoding only. No image encoding.
- A native folder dialog for the settings picker, with the text field as
  fallback.

### 13.2 Modules

Separation of concerns:

- `main`: startup, logging, window creation.
- `app`: view state, selection, commands, event handling.
- `ui`: top bar, chips, grid, detail widgets, settings, toasts.
- `wallhaven`: URL builder, HTTP calls, HTML parsers, and page models.
- `jobs`: worker threads, bounded channels, scheduling, retries, cancellation.
- `cache`: texture budget and eviction policy.
- `theme`: tokens, accent extraction, contrast, animation.
- `filename`: artist extraction, sanitization, extension, collisions.
- `shell`: POSIX quoting and command construction.
- `settings`: defaults, load, validate, save.

Parsers and filename logic must not depend on the UI or HTTP layer.

### 13.3 Page data

The data layer uses Wallhaven's public JSON API without an API key:

- Search: `GET /api/v1/search` returns cards, resolution, format, category,
  and a `meta.total` count, about 2 KB per page.
- Detail: `GET /api/v1/w/<id>` returns all metadata, including each tag's
  category leaf (for example `Artists`), which drives the artist rule.
- Tag counts: `GET /api/v1/search?q=id:<tag id>&page=1` and its `meta.total`.
- Tag suggestions have no API route, so the typing dropdown still scrapes the
  `/tag/search` HTML page.
- If the API 400s, 404s, 410s, or its shape changes, the app falls back to
  the HTML parsers. Other errors (429, 5xx, network) are surfaced after the
  usual retries, never silently converted.

Search parsing produces:

- Total result count.
- Whether a next page exists.
- For each card: id, canonical page URL, small thumbnail URL, resolution, and
  format hint.

Detail parsing produces:

- Id, canonical page URL, original image URL, source URL if present.
- Resolution, format, file size, category, purity.
- Uploaded timestamp, uploader, views, favorites.
- Tags in display order.

Tag suggestion parsing produces tag names only. Tag ids are not used in queries.

Tag counts are persisted in `wallhavenCache/tag_counts.json` with a fetch
timestamp. Counts younger than 7 days are reused without any request, so
repeated wallpapers and shared tags cost nothing.

Only HTTPS URLs on `w.wallhaven.cc` (originals) and `th.wallhaven.cc`
(thumbnails) may be fetched. Page URLs are constructed from the wallpaper id.
Links to external source sites are shown or copied only.

### 13.4 Threads and scheduling

The UI thread never waits on network, HTML parsing, image decoding, or file
streaming. It draws, handles input, uploads completed images, and mutates app
state.

Workers:

- One HTML worker handles search pages, detail pages, tag suggestions, and tag
  counts with a single in-flight request. wallhaven.cc access runs through a
  courtesy token bucket of 40 requests per sliding minute (the site documents
  45), so the app effectively never hits the server limit; HTTP 429 handling
  with Retry-After stays as the backstop. Thumbnails, previews, and downloads
  use other hosts and are not counted against the bucket.
- Four thumbnail workers fetch and decode visible thumbnails only.
- One preview worker fetches and decodes the large preview so it is not queued
  behind thumbnails.
- One download worker streams originals to disk.

Rules:

- Channels are bounded. Thumbnail jobs are dispatched only for visible or
  overscan tiles and only when a worker can take one. Do not enqueue the whole
  page of thumbnails.
- Search and detail work carry generation numbers. Results from stale
  generations are dropped before decoding, parsing, or uploading where
  possible.
- Suggestions are debounced. Only the newest query is dispatched after an
  in-flight lookup finishes.
- Thumbnail work is skipped if the tile has left the visible and overscan set
  before the job starts. Results for tiles that left are discarded.
- Downloads have a cancel flag checked between read chunks.
- Blocking requests already in flight are not aborted. Bounded concurrency and
  generation checks prevent stale work from accumulating.
- Progress and completion events are rate-limited. The UI drains events each
  frame and requests a repaint only when needed.
- An idle window is not redrawn continuously.

Wallhaven access is limited to one HTML request at a time, four thumbnail
connections, one preview connection, and one download connection.

### 13.5 Timeouts and retries

- HTML request timeout: 15 seconds.
- Thumbnail timeout: 20 seconds.
- Preview timeout: 30 seconds.
- Download: 15 second connect timeout and 30 second idle read timeout. A total
  timeout is not applied to active downloads.
- Retry network errors, HTTP 5xx, and HTTP 429 up to two times with exponential
  backoff and jitter. For 429, respect Retry-After up to 60 seconds and pause
  other HTML requests for that interval.
- Do not retry other 4xx responses, Cloudflare challenges, parse failures, or
  filesystem errors. Surface them.
- Parse failures and blocked responses are explicit error kinds.

### 13.6 Memory model

Hard rules:

- Originals are decoded transiently, one at a time on the preview worker, and
  never retained. The decoded result is downscaled to an adaptive cap of twice
  the larger monitor dimension, clamped to 2048..4096 px, before upload.
- Retain at most one preview texture. Drop it when detail closes.
- Thumbnail texture cache has a 24 MiB budget. It is LRU by last use, and only
  textures not currently visible or in the overscan row may be evicted.
  Eviction drops the texture handle so the GPU allocation can be released.
  Thumbnails use nearest-neighbor sampling so the detail placeholder is
  genuinely pixelated; previews use linear sampling.
- Do not retain encoded image bytes after decode or RGBA pixels after texture
  upload.
- At most one decoded thumbnail per thumbnail worker and one decoded preview
  can be waiting for the UI.
- Limit decoded thumbnail concurrency so pending pixel buffers stay small.
- Loaded card metadata is small and stays for scroll restoration. It is capped
  by the site's page limit.
- Accent results are a few bytes per id and use a bounded cache.
- No unbounded event queues, page prefetches, or thumbnail queues.
- Disk caching is limited to the original preview files in
  `<downloads dir>/wallhavenCache`, capped by the size or count rule from
  Settings (defaults: 1 GiB or 200 files). Thumbnails and HTML are never cached
  on disk. Downloads reuse the cached original when present.
- The Showcase keeps its own 256 MiB texture LRU, pinning only the visible
  images, and decodes local files one at a time on the shared workers.
- Settings and logs contain no credentials.

The memory target is a plateau, not a fixed RSS number: scrolling through many
pages and repeatedly opening and closing details must not grow retained texture
memory, pending jobs, or event queues without bound.

## 14. Failure handling summary

| Condition | Behavior |
| --- | --- |
| No network | Error state with Retry, or tile error for images |
| HTTP 429 | Pause and retry with backoff; show rate-limit status |
| Cloudflare challenge | Explain that the site blocked the request; no bypass |
| Site markup changed | Parse error naming the missing page part |
| Zero search results | Empty state with current filters |
| Thumbnail failure | Error tile; click retries |
| Preview failure | Inline retry; Download remains available |
| Detail failure | Inline retry; Download and Share disabled |
| Tag lookup failure | No suggestions; typed exact filters still work |
| Invalid resolution input | Inline message; active filter unchanged |
| Clipboard failure | Error toast; commands stay visible |
| Download path invalid | Error with a path to Settings |
| Existing file | Numeric suffix before extension; never overwrite |
| Invalid settings file | Defaults plus warning; file not overwritten |

Errors must be visible in the interface, not only logged. Logs are for
diagnostics and must not contain downloaded file contents.

## 15. Testing and acceptance

### 15.1 Automated tests

Unit tests cover:

- Query construction for exact, spaced, wildcard, excluded, duplicate, mixed,
  and resolution filters, including URL encoding, escaping, at-least versus
  exactly parameters, and never sending both resolution parameters.
- Resolution validation, presets, monitor-size resolution, chip replacement and
  removal, and cleared query parameters.
- Tag suggestion parsing, search parsing, detail parsing, next-page detection,
  zero-result detection, and parse errors from fixtures.
- Artist extraction: absent, first of several, empty value, prefix case
  variants, lowercasing, whitespace-to-underscore conversion, multiple artist
  tags, non-artist tags, and exclusion from the tag portion.
- Filename sanitization, Unicode, lowercasing, long tag lists, long single tags,
  extension fallback, `-by-unknown`, and collision suffixes.
- POSIX quoting for apostrophes and unusual characters.
- Accent selection for saturated, muted, and grayscale inputs, plus contrast
  enforcement and fallback.
- Texture cache eviction: budget, LRU order, pinned visible entries.
- Settings defaults, round trip, invalid path, malformed file, and atomic save.

Fixtures are small frozen HTML samples derived from public pages. Tests never
call the live site.

### 15.2 Manual verification

- Search, add tags one at a time, use a wildcard, and exclude a tag. Confirm
  narrowing, chip states, keyboard use, and stale-result handling.
- Add a resolution filter from a preset and from Custom in both modes. Confirm
  at-least and exactly query parameters, chip replacement and removal, tag
  interaction, and page reset. Confirm `Fits my display` uses the current
  monitor and is disabled when unavailable.
- Resize from 1040 px upward and confirm 4 or 5 columns and three to four rows
  visible at normal heights.
- Open and close detail repeatedly, including with slow or failed previews.
- Download with an artist tag, without one, with long tags, and with a name
  collision. Verify bytes, name, progress, cancellation, and cleanup.
- Change the download directory in Settings, restart, and confirm persistence.
- Copy all share actions and run both commands from a POSIX shell.
- Scroll through at least 20 pages while monitoring memory. Loaded metadata may
  grow; textures, worker buffers, and queues must stay bounded. Open and close
  at least 20 details and confirm preview textures are released.
- Simulate offline, 429, a Cloudflare response, unreadable detail markup, and
  an unwritable download directory.

### 15.3 Build checks

- `cargo fmt --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test`
- `cargo build --release`

### 15.4 Acceptance

The spec is met when:

- `jarwalls` launches without an API key or account and shows a browsable grid.
- Tag, wildcard, exclusion, and resolution filters narrow results through the
  site.
- The grid shows four or five columns and three to four rows at normal sizes.
- Detail fills the frame, shows an accent drawn from the wallpaper, and exposes
  Download, Share, and Stats.
- Chrome has hard corners, the warm grey palette, Monocraft typography, and a
  wallpaper-derived accent with the amber fallback.
- Filenames use the four most used tags, the category-based artist rule, and
  `-by-unknown` when no artist tag exists.
- The detail preview shows the original file, cached under `wallhavenCache`,
  and downloads reuse the cache; Refresh forces a re-fetch.
- Opening a wallpaper runs the cover, hold, and wipe transition tied to the
  preview load.
- The preview zooms with the wheel and pans with drag or `hjkl`; grid tiles are
  navigable with `hjkl`, `Enter` focuses search, `Space` opens the selection,
  `d` downloads, and `q` backs out or closes the app.
- The Showcase lists downloaded `-by-` wallpapers at original quality with
  drag/hjkl panning, right-click actions including metadata-backed View
  source, and confirmed removal.
- Downloads stream to the chosen directory, report progress, and never
  overwrite.
- Share copies the page link, image link, and valid `wget`/`curl` commands.
- Stats never claim a made date.
- Settings persists the download directory and the cache mode and caps; the
  Clear cache button empties the cache.
- Memory stays bounded over long browsing and repeated detail views.
- The release workflow produces the Linux, Windows, and macOS artifacts listed
  in section 16.

## 16. Distribution and release

### 16.1 Release artifacts

GitHub Actions builds and uploads on tags matching `vX.Y.Z`:

- Linux x86_64: AppImage, deb, rpm, and tar.gz.
- Windows x86_64: portable zip and an NSIS installer `.exe`.
- macOS arm64 and Intel: a zipped `.app` and a dmg.

Linux packages are built on the oldest supported Ubuntu runner for glibc
compatibility. macOS artifacts are ad-hoc signed but not notarized. Windows
artifacts are unsigned. Package icons derive from the jarwalls logo in
`assets/logo`, rendered into PNG, ICO, and ICNS sets.

Unsigned artifacts carry known first-run friction that is documented in the
release notes, not treated as bugs: macOS Gatekeeper shows the unidentified
developer prompt, resolved with right-click > Open or
`xattr -dr com.apple.quarantine`; Windows SmartScreen warns on first run.

### 16.2 Nix flake

The flake provides:

- `packages.<system>.jarwalls`: source build, on x86_64-linux and
  aarch64-linux.
- `packages.x86_64-linux.jarwalls-bin`: the prebuilt AppImage wrapped for Nix.
  It is exported only on x86_64-linux and is not part of `checks` until a real
  release exists.
- `devShells.<system>.default`: Rust toolchain and GUI libraries.
- `apps.<system>.update`: release helpers, `nix run .#update -- tag <version|patch|minor|major>`
  (bumps the version files) and `-- hash [version]` (refreshes `nix/release.nix`).
- `apps.<system>.help`: prints the start and release guide (`nix run .#help`).
- `nixosModules.jarwalls` and `homeManagerModules.jarwalls`: install modules.

Both modules expose `programs.jarwalls.enable` and
`programs.jarwalls.variant`, an enum of `source` or `binary` defaulting to
`source`. The modules assert that `binary` requires x86_64-linux and fail with
an actionable message on other systems.

The project is licensed MIT.

### 16.3 Release hash maintenance

`nix/release.nix` holds the release version and the AppImage hash. It ships
with `lib.fakeHash` as a sentinel, and `jarwalls-bin` throws a clear error
pointing at the update helper while the sentinel is in place.

After a release publishes its artifacts, run from the repo root:

```text
nix run .#update -- hash 0.2.0
```

The helper downloads the tagged AppImage, computes its SRI hash, and rewrites
`nix/release.nix` in place. It does not commit, push, or open a pull request;
the resulting diff is reviewed and committed manually.

`nix run .#update -- tag <version|patch|minor|major>` is the step before the
tag: it sets the version in `Cargo.toml`, `Cargo.lock`, `Packager.toml` and
`packaging/nfpm.yaml`, refuses unless the tree is clean on `main`, the version
is higher and the tag is new (locally and on origin), and prints the remaining
steps. It never commits, tags or pushes, so the tag always matches the version
that the Release workflow checks.

Hash maintenance is intentionally manual-only. A release tag's own `-bin`
package is not self-consistent; `-bin` follows the latest `release.nix` on
main. Building `-bin` at a freshly cut tag may use a stale or placeholder hash.
This is intentional.
