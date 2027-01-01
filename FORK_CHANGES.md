# GPUI Fork — Patches & Changes

**Fork:** `stefan-siebert/zed`, branch `gpui-mcp-patches-v2`
**Built from:** local checkout `../gpui-fork` (overrides the git dep via Cargo `[patch]` in Elane's `Cargo.toml`).
**Baseline:** upstream Zed merged at commit `d2a4fb6d` = `gpui-pre 0.3.12` (merge commit `abdd6f00`, 2026-11-17; previous: `5adae449` / `77cfef62`, 2026-10-21).

This file inventories the **custom commits on top of upstream**. Everything else on the branch is upstream PRs pulled in by merges.

## How to regenerate this list

```bash
cd ../gpui-fork
# Custom (non-PR-numbered) commits vs the fork mirror:
git log --oneline --no-merges $(git merge-base HEAD upstream/main)..gpui-mcp-patches-v2
# Net diff of all custom patches vs the upstream merge point:
git diff --stat $(git merge-base HEAD upstream/main)..gpui-mcp-patches-v2
```

Upstream PRs are tagged `(#NNNNN)`; custom patches use conventional-commit style without a PR number.

## Which upstream commit to merge (decided 2026-10-22)

**Not Zed's `main` — the Zed commit gpui-component builds against.** Upstream
gpui-component (longbridge) does not follow Zed's `main`: it depends on
`gpui-pre` from crates.io, a weekly snapshot of Zed published by its
maintainers, and moves to the next one within days. Merging Zed's `main`
put this fork 125 Zed commits ahead of that (2026-10-21, `5adae449` against
`gpui-pre 0.3.9` = `zed@93d7456`): gpui-component then used APIs Zed had
already renamed (`ScrollWheelEvent` → `ScrollEvent`, #65805; 118 deprecation
warnings), and longbridge had nothing to fix — for them the rename did not
exist yet. On the same commit, a gpui-component merge compiles against
exactly the gpui its upstream compiled against.

Find the commit:

```bash
git -C ../gpui-component fetch upstream
VERSION=$(git -C ../gpui-component show upstream/main:Cargo.toml \
  | sed -n 's/^gpui = { package = "gpui-pre", version = "=\([^"]*\)".*/\1/p')
curl -s -A elane https://crates.io/api/v1/crates/gpui-pre/$VERSION \
  | python3 -c 'import sys,json; print(json.load(sys.stdin)["version"]["description"])'
# → "… (gpui-pre snapshot of zed@93d7456)": merge that commit, not upstream/main
```

Rules:

- **Both forks in one pass, gpui-fork first** (gpui-component tracks the
  gpui it is built with): gpui-fork merges `zed@<snapshot>`, gpui-component
  merges `upstream/main`, then Elane raises both floors in `siblings.toml`.
- **Never move backwards** to reach a snapshot: if the fork is already
  past it, wait until gpui-component's `gpui-pre` overtakes the fork.
- **An upstream fix that cannot wait** is cherry-picked onto the fork on its
  own, with its PR number kept in the subject, not pulled in by merging
  `main`.
- **A merge made on a Mac is not done until Linux and Windows compile** —
  the Mac builds neither `gpui_wgpu` nor `gpui_linux`, and the 2026-10-21
  merge broke Linux that way (§15, Linux follow-up). Windows: Elane's
  `cargo xtask check-windows` runs on the Mac too. Linux: only on a Linux
  machine (or WSL) — Elane's `cargo clippy --workspace --all-targets` there
  before Elane's floor in `siblings.toml` is raised; `cargo xtask linux-ci`
  does not run on macOS.

---

## Summary

**134 custom commits**, net **+10,424 / −580 lines across 97 files** (this file left out) vs the upstream merge point (`d2a4fb6d`, measured 2026-11-17 on the merge commit).

Both figures come straight from the commands above; re-run them after every
upstream merge, and move the baseline commit with them. Counting against
`origin/main` (the fork mirror) instead of the merge base silently folds in
upstream commits that carry no PR number.

⚠️ These forks are load-bearing (see Elane `CLAUDE.md`). `cargo update` against upstream will break the shader, inspector, drag, and clipboard work.

---

## 0. Licensing and dependency pins

| Commit | Change |
|---|---|
| `9e2509d7` | **`sum_tree` without `ztracing`/`zlog`** — both are GPL-3.0 and would make every gpui consumer GPL (Elane's plan `2026-05-13-gpui-fork-gpl-isolation.md`). `tracing::instrument` instead; the test logger init is gone. Re-check on every merge: upstream keeps adding `ztracing` to crates gpui pulls in (from Elane: `cargo tree --workspace -i ztracing` and `-i zlog` must find no package). |
| `09fdc7c3` | `gpui_web`: `unicode-properties = "0.1.3"` instead of upstream's unexplained `=0.1.3` pin, which cannot coexist with rustybuzz 0.20 (typst, Elane's PDF plugin). |

## 1. MCP / UI Inspector APIs (original purpose of the fork)

| Commit | Change |
|---|---|
| `d8b7b8b3` | Public APIs for MCP UI inspection and event dispatch (dispatch wrappers, inspector entry points) |
| `541898a1` | Capture painted text content for the MCP inspector |
| `78866100` | Deduplicate inspector text content — assign to smallest container |
| `7cced4e9d1` | **Inspector text is what is seen.** `record_painted_text` keeps only the part of a text the content mask lets through (a table column scrolled out of view painted its header into the next one's name), and `inspector_elements` gives text to the smallest element whose *visible* part holds it (a tab's close button scrolled out of its strip was named after the folder painted on that spot). Test: `inspector_tests::clipped_away_elements_get_no_text`. |
| `2fc800e7e9` | **Inspector text belongs to what it was painted inside.** `record_painted_text` keeps the path hash of every element on the id stack, and `inspector_elements` gives a text only to an element among them — an element painted later over the spot covers the text, it does not show it (a conflict dialog's title was named after the size and date of the file row painted under it, and the row lost them). Test: `inspector_tests::covering_elements_get_no_text_painted_under_them`. |
| `48d68301` | **`Window::set_a11y_force_active`.** Upstream builds the AccessKit tree only while assistive technology is attached, which leaves it unreadable to anything that wants to *check* accessibility rather than consume it — a test, the MCP inspector, a CI run. Adds `force_enabled` to the per-window `A11y` and ORs it into `sync_active_flag`, so `Application::new_inaccessible` still wins and the default is unchanged. Takes effect from the next frame: the flag for the frame being painted is latched before the first node is pushed, and the builder late to that stack would push and pop unevenly. |
| `d869efe7` | **`InspectorElementInfo::accesskit_node_id`.** The only exact join between the inspector and the accessibility tree. A node records the leaf of its element id and its source location, and four title-bar buttons of the same widget share both — matching on that pair picks one at random. gpui already derives a node’s AccessKit id from the whole `GlobalElementId`, so the inspector now reports that id and the two sides join by identity. Computed inside gpui and only read outside it, so nothing downstream depends on `DefaultHasher` being stable. |
| `1dd7db18` | **`App::request_inspector_ids`.** Upstream (zed #64309, merged here 2026-09) builds inspector element ids only while a window's own inspector is open, and every hitbox the MCP inspector reads hangs off those ids — so after the merge `ui_snapshot` & co. saw an empty tree in every window. The flag makes every window build them; `Window::inspector_enabled` ORs it in. gpui-component's MCP server sets it on the first request, so an app no tool talks to keeps upstream's saving. Test: `inspector_tests::requested_inspector_ids_reach_every_window`. |
| `64e4e8315a` | **`App::hot_reload_status`.** Upstream's hot reloading (Subsecond, `670a779a5e`) logs what it does and nothing else, so a tool that drives the app could only tail `dx`'s output to learn whether an edit had landed. A `HotReloadStatus` global — connected, patches received and applied, last applied time, last error — filled by the client as the socket connects, patches arrive and the connection ends. Exists in every build, set only where hot reloading is compiled in. gpui-component's MCP inspector reports it under `/gpui/hot_reload` in `get_app_state`. Tests: `hot_reload_status::tests`, `hot_reload::tests::receives_only_matching_patches_over_the_websocket`. |
| `619565e4` | **(Windows) `get_title`.** Upstream implements `PlatformWindow::get_title` on macOS only, so `Window::window_title` was empty on Windows and the MCP inspector listed every window untitled. Reads it back with `GetWindowTextW`. |

## 2. Per-element backdrop blur (macOS, Windows)

| Commit | Change |
|---|---|
| `e23cb9bd` | **`BackdropBlur` primitive + Metal implementation.** GPUI had no backdrop-filter primitive at all: both shader paths (Metal's `quad_fragment` `effect_type` branches and the WGSL `CustomShader` contract) bind no texture, so neither can read what is already painted behind an element. Adds `BackdropBlur` to `Scene` (`bounds`, `content_mask`, `corner_radii`, `blur_radius`, `tint`), `Window::paint_backdrop_blur`, and `PlatformWindow::supports_backdrop_blur` (default `false`). `PrimitiveKind::BackdropBlur` sits **between `Shadow` and `Quad`** so a backdrop at the same draw order paints under the quad that requested it, while every existing kind keeps its relative order. macOS implements it: a dual-Kawase chain (Bjorge, ARM, SIGGRAPH 2015) on a half-resolution ping-pong pair, composited through `quad_sdf` for rounded corners. wgpu and DirectX get a no-op arm and keep reporting `false`. |
| `4b0157e7fb` | **Lens along the edge: `Window::paint_backdrop_lens`.** `BackdropBlur` gains `refraction` and `bevel` (device pixels, appended — the Metal header is generated from the struct). Within `bevel` of the shape's edge the composite samples the backdrop displaced inwards along the distance field's normal by up to `refraction` (smoothstep), red and blue 10 % less/more for dispersion. `paint_backdrop_blur` passes zero for both and takes the old single-sample path. With `blur_radius` 0 the chain is the half-size copy only — what Elane's glass capsule uses, since a lens over a blurred backdrop shows nothing. macOS only, like the blur. |
| *(this commit, 2026-11-20)* | **DirectX implementation.** `DirectXRenderer::draw_backdrop_blurs` replaces the no-op arm and `WindowsWindow::supports_backdrop_blur` reports `true`. A swap chain buffer cannot be a shader input, so the region the batch reads is copied into a scratch texture (`BackdropScratch`, made on first use, dropped on resize and device loss) and sampled from there; the Kawase chain and the composite are ports of the Metal shaders (`kawase_down`, `kawase_up`, `backdrop_blur` in `shaders.hlsl` — keep the two in step). One difference on purpose: a batch without a radius reads the full-resolution copy, not the half-resolution texture, which at 100 % scaling would be a visible blur under a lens that asked for none. Measured on Elane's capsule (2026-11-19): a 47 % tint over `#003366` came out `#092542`, as computed. wgpu still has the no-op arm and reports `false`. |
| *(this commit, 2026-11-20)* | **Luminance ceiling: `Window::paint_backdrop`, `BackdropBlur::luminance_ceiling`.** A surface with text on it needs its backdrop no brighter than the text allows; a tint of fixed density buys that by darkening everything, a dark picture included — Elane's capsule read as an opaque black chip over one. The composite now can hold what it shows under a relative luminance (WCAG): `L' = L·C / (C + L·(1 − C))`, the linear colour scaled as a whole (`backdrop_under_ceiling` in `shaders.metal` and `shaders.hlsl`, on the exact sRGB curve, not the 2.2 power of `srgb_to_linear`; `BackdropBlur::luminance_under_ceiling` is the same curve in Rust for contrast tests). White comes out at the ceiling, black stays, a dark colour barely moves. Applied after the tint. `0` is no ceiling, so `paint_backdrop_blur` and `paint_backdrop_lens` are unchanged; both now go through `paint_backdrop(bounds, corner_radii, Backdrop { .. })`. The field is appended: the Metal header is generated, the HLSL struct is by hand and its stride (84 bytes) is held by `the_instance_is_as_long_as_the_shader_reads_it`. **The Metal half was written on Windows and has not been compiled**: the first build on a Mac after this commit is its first test, and nobody has looked at the result there. |
| *(this commit, 2026-11-20)* | **Colour matrix and switchable dispersion: `BackdropBlur::color_matrix`, `::dispersion`.** For Elane's capsule to carry the "Clear" material of gpui-liquid-glass, whose look is two fitted colour matrices over the sampled backdrop and a lens without fringes. `color_matrix` is three rows over `(r, g, b, 1)` of the sRGB-encoded sample, clamped, applied **before** the tint and the ceiling (premultiplied: the constant counts by the alpha, the result stays within it); `BackdropBlur::color_through` is the same in Rust for tests. `BackdropBlur` has a hand-written `Default` now — the identity matrix, not zeros, which would show black. `dispersion` replaces the fixed 10 %: `paint_backdrop_lens` passes `0.1` and is unchanged, `Backdrop::default()` has none. Both appended; the HLSL struct reads the matrix as three `float4` rows and its stride (136 bytes) is held by `the_instance_is_as_long_as_the_shader_reads_it`; the Metal shader reads it as `float color_matrix[12]` from the generated header. **The Metal half was written on Windows and has not been compiled**, like the ceiling's. |

Two things this required that are easy to regress:

1. **`layer.set_framebuffer_only(false)` is now unconditional** (`metal_renderer.rs`),
   previously only under `test-support`. The blur samples the drawable it is
   rendering into, so the drawable must be readable. Apple defaults this the
   other way because it forgoes display-path optimisations.
2. **The composite pipeline must not blend** in the usual source-over sense
   (`One` / `1-SrcAlpha`). The fragment shader has already composited the
   blurred destination itself; source-over would count the sharp original
   twice. It used `build_path_sprite_pipeline_state`, which *is* source-over
   with the blurred copy's alpha as coverage — harmless over an opaque
   window, but where the desktop shows through (Liquid Glass) the alphas
   added up: a surface at 0.951 came out at 0.998, a dark box with a hard
   edge where the blur ended (2026-11-13, Elane's sidebar scroll edge). Since
   then `build_backdrop_composite_pipeline_state` blends dual-source:
   `out = src0 + dst * (1 - src1.a)`, the shader's second output carrying
   only the shape's coverage — inside the shape the blurred copy replaces
   the target, alpha included; only the anti-aliased edge mixes.

Mechanically it mirrors the existing path rendering: the batch loop ends the
encoder, runs the blur into scratch textures, and reopens the encoder on the
same target with `MTLLoadAction::Load`.

**Cost (measured 2026-07-29, GPU wall time from `GPUStartTime`/`GPUEndTime`):**
the chain adds ~0.35 ms per frame on a 900x600 window and ~0.52 ms on
1800x1200, roughly doubling GPU frame time while a blurred surface is on
screen. It originally ran over the whole viewport, which made the cost a
function of window size rather than of how much was being blurred (+0.99 ms at
1800x1200 for a dialog covering 2.6% of it); `blur_region` now restricts every
pass to the union of the frame's blur rects, grown by the blur's reach. That
halves the cost on large windows and barely moves it on small ones, where the
rect is most of the viewport anyway. What remains is fixed pass overhead — the
splits and the full-size render-target load/store — which the region cannot
touch.

**Scope:** the blur reads the window's render target, so it frosts sibling GPUI
elements — not the desktop, which is never in that target and stays the
WindowServer's job (see the colorless-blur patch below). The two compose because
the shader preserves the target's alpha.

## 3. Custom shaders / visual effects (largest feature area)

| Commit | Change |
|---|---|
| `a9093714` | Per-element quad effects + glyph-based text glow |
| `d479e826` | **Windows `shaders.hlsl` `Quad` gains `effect_type`/`effect_pad`/`effect_params`.** `a9093714` grew `gpui::Quad` by 24 bytes and left the HLSL struct as it was, so the StructuredBuffer's stride and the shader's disagreed: DXVK (Wine) reads with the shader's stride and every quad after the first came out shifted and miscoloured; native drivers mostly read with the buffer's, which is why the glitch showed only on some screens (a settings page of small theme cards). Unused on Windows, there for the stride. **Any field added to a `scene.rs` primitive goes into every platform's shader struct.** |
| `cd841350` | Declarative `text_glow()` style property |
| `ac6e965d` | Noise, vignette, and shimmer quad effects |
| `e3fdf01f` | Custom shader primitives (Phase 5) |
| `bb228f48` | Custom shader support for Windows and Web platforms |
| `c31d1826` | DirectX runtime for custom shaders (Windows) |
| `f4828a22` | Restore `CustomShaders` arm in macOS metal renderer match |
| `7b4ffb22` | Fix Point/Size field access in vignette & shimmer effects |
| `ec534b9e` | Custom-shader instances: clear per frame + 16-byte instance stride |
| `f462812b` | **Metal runtime for custom shaders (macOS).** The last backend without one: `register_custom_shader` returned `None` on macOS, so no `PrimitiveBatch::CustomShaders` was ever produced and the match arm was an empty `{}`. Elane's treemap cushions and its About-dialog backdrop therefore ran on the flat-fill fallback on the fork's own development platform. New `gpui_macos/src/metal_custom_shader.rs` mirrors `directx_custom_shader.rs`: the caller's `custom_effect` fragment is wrapped in the same WGSL module the other two backends use, translated to MSL with `naga` (new dependency, `wgsl-in` + `msl-out`), compiled through `newLibraryWithSource:`, and cached per `CustomShaderId`. Instances ride the existing per-frame instance buffer; a batch binds the whole array and passes `range.start` as the base instance, since Metal's `[[instance_id]]` counts from it. Blending is premultiplied, matching wgpu/DirectX rather than gpui's own straight-alpha pipelines. Three things to preserve across merges: naga demands a `sizes_buffer` for *any* runtime-sized array whatever the bounds-check policy says, so `_mslBufferSizes` is bound at `buffer(3)`; the quad is a four-vertex triangle strip derived from `[[vertex_id]]`, so this is the one pipeline here that binds no vertex buffer; and the module carries three headless pixel tests, one of which fails if the base instance is dropped. |
| `0f18336c` | **Text glow on macOS.** `gpui_macos`'s CoreGraphics rasterizer ignored `RenderGlyphParams::embolden`, so glow glyphs rasterized as plain sharp glyphs painted underneath the foreground pass — fully occluded, i.e. `text_glow()` silently did nothing on macOS (Elane titlebar wordmark). The mask-space glow post-processing (`glow_padding_pixels` / `embolden_alpha_mask` / `blur_alpha_mask`), previously duplicated across `gpui_windows/direct_write.rs` and `gpui_wgpu/cosmic_text_system.rs`, moved to shared `gpui/src/text_system/glow_mask.rs` (+ unit tests); both backends now import it and `gpui_macos/text_system.rs` applies it (padded `raster_bounds`, dilate + blur on the CG alpha mask, emoji path skipped). Also: `gpui`'s dev-dependency on `gpui_platform` now enables `runtime_shaders` so `cargo test -p gpui` builds on macOS without the Xcode Metal Toolchain component. |
| `d71bd32f` | **Shader clocks: present the last scene with a new time.** GPUI has no partial redraw — every animation frame rebuilds, lays out and paints the whole window (Elane measured 5.7–8.4 ms per frame with full file panels). `Window::register_custom_shader_clock(shader, slot, epoch)` declares `params[slot]` of that shader's instances to be seconds since `epoch`; `request_shader_frame()` (or `advance_shader_clocks()` from an `on_next_frame` callback) sets those slots in `rendered_frame.scene` and sets `needs_present`, so a window that is not dirty takes the existing present-only branch of the frame callback — no element is touched. Decorative motion that is a pure function of time then costs a present: Elane's title-bar snow, 1.04 % of a core at 30 fps against 15.1 % for full frames (Windows, release). **The frame loop is unchanged** — it relies on next-frame callbacks running before the loop chooses between `draw()` and `present()`; a merge that reorders those breaks it (`test_shader_frame_presents_without_rendering`). Nothing reaches a backend: `CustomShaderInstance` keeps its 112-byte layout. A view that calls `request_animation_frame` from `render` turns every shader frame back into a full one. |

New/large files: `gpui_windows/src/directx_custom_shader.rs` (+419), `gpui_macos/src/metal_custom_shader.rs` (+500), `gpui_wgpu/src/wgpu_renderer.rs` (+464), `shaders.wgsl`, `shaders.metal`.

Since the 2026-09-25 merge the wgpu side sits on upstream's `WgpuRendererCore`
(shared with the headless renderer): compiled custom-shader pipelines live in the
core, the WGSL sources on `WgpuRenderer` (`custom_shaders`), so `recover()` after
a lost device recompiles them for the new one. `render_to_image` renders through
`core.render_frame` into an offscreen texture and reads it back (`read_texture`).

**`ec534b9e` — two bugs surfaced by the first heavy real use of custom shaders**
(Elane's disk-usage treemap, which emits hundreds of custom-shader quads per
frame). Both must survive upstream merges:
1. `Scene::clear()` cleared every primitive vec except `custom_shaders`, so
   instances accumulated every frame until the instance buffer overflowed
   (`E_INVALIDARG`, "scene too large", custom count growing without bound).
2. The DirectX backend exposes each per-batch sub-range of the instance buffer
   as a raw `ByteAddressBuffer` SRV whose `FirstElement` must be 4-word/16-byte
   aligned. `CustomShaderInstance` was 104 bytes (26 words), so a batch starting
   at an odd instance offset (draw-order interleaving with text splits one run
   into sub-batches at arbitrary offsets) made `FirstElement` unaligned and
   `CreateShaderResourceView` failed. Padded the instance to 112 bytes (28
   words); matching `pad: vec2<f32>` added to the DirectX + wgpu WGSL templates.
   `custom_effect` still receives `params: array<f32,16>` unchanged.

## 3. Screenshot / render-to-image (inspector & screenshots)

| Commit | Change |
|---|---|
| `a820fc97` | `render_to_image` for Windows DirectX renderer |
| `d8d06683` | `render_to_image` for wgpu renderer (Linux screenshot support) |
| `c4724161` | Ungate `render_to_image` on macOS + clean stale `NSBeep` unsafe |
| `655b9091` | wgpu `render_to_image`: derive `premultiplied_alpha` from the surface alpha mode like `draw()` — the hardcoded 0 fed straight-alpha shader output into premultiplied-blending pipelines and bleached the whole offscreen frame toward white on PreMultiplied surfaces (inspector screenshots looked washed out while the live window was correct) |

## 4. Outbound file drag (Windows)

**Since 2026-11-03 the fork carries only the Windows platform half of
upstream's outbound drag.** Upstream's API — `Interactivity::external_drag_payload`,
promoted by `Window::promote_external_drag_to_platform` when the pointer leaves
the viewport, `PlatformWindow::{can_start_external_drag, start_external_drag}`,
`FileDropEvent::Ended` — came with the 2026-08-04 merge (`f52fd9ac4` macOS,
`c7aea6cbb` Wayland); Windows and X11 have no upstream implementation.

| Commit | Change |
|---|---|
| 2026-11-03 | `gpui_windows`: `can_start_external_drag` / `start_external_drag`. The paths are posted to the window (`WM_GPUI_EXTERNAL_DRAG`, `WM_USER + 100`) so `SHDoDragDrop` runs outside GPUI's borrows; afterwards `FileDropEvent::Ended` goes to the input callback. The drag image is the Shell's generic one (`hwnd` none, none in the data object); only `DROPEFFECT_COPY` is offered — with move, Explorer moves on the same volume by default. |
| 2026-11-03, removed | Our own `Window::start_native_drag` (`c9833333` Wayland, Windows `DoDragDrop` with `0d9e0d0c` DPI-scaled drag image), `NativeDragIcon` / `NativeDragMode` / `NativeDragResult`, `AnyDrag::is_external` / `DragMoveEvent::is_external` and the Wayland `DataSourceKind::NativeDrag`. They predated upstream's API (2026-03) and were kept beside it only for the caller-rendered drag image (`0998e6f5`). macOS never had them — Elane's file table called `start_native_drag` there and got "native drag not supported" from 2026-03 on. Elane gave up the image and uses `external_drag_payload` everywhere. |

`gpui_windows/src/native_drag.rs`: `IDropSource`, a `CF_HDROP` `IDataObject`
whose `SetData` keeps what the Shell's drag-image manager stores, and
`do_external_drag`. Untested on Windows itself at the time of writing — only
`cargo xtask check-windows` from macOS compiled it.

## 5. Clipboard

| Commit | Change |
|---|---|
| `992c6958` | Write `ExternalPaths` as native file references on all platforms (macOS/Windows/Wayland/X11) |
| `c9191be9d5` | `ClipboardEntry::FileOperation` (`Copy`/`Move`): a file manager's cut or copy beside `ExternalPaths`. Windows writes and reads it as "Preferred DropEffect"; macOS writes the files and leaves it out (the Finder cannot cut). Linux: next row. The one exhaustive match outside the platform crates, `agent_ui`'s `message_editor`, ignores it. |
| (2026-12-28) | `App::try_read_from_clipboard`: a clipboard that could not be read (`Err`) is not one that holds nothing (`Ok(None)`). Windows only: another program has it open. `OpenClipboard` is tried ten times, 5 ms apart, for reading and writing. A failed write is still only logged. Tests: `TestAppContext::set_clipboard_unreadable`. |
| (2026-12-29) | Linux, Wayland and X11: files another program copied or cut are read as `ExternalPaths` + `FileOperation`, and ours are offered the same way. `gpui_linux/src/linux/file_clipboard.rs` owns the formats: `text/uri-list` + `application/x-kde-cutselection` (Dolphin) and `x-special/gnome-copied-files` (Nautilus). Files are asked for before text, as every file manager offers both. Paths are encoded byte for byte, so a name that is not UTF-8 survives. Wayland: until the compositor has reported our own new offer, `read()` answers from what we put there, not from the offer before it; an item without entries unsets the selection. Tests: `file_clipboard::tests` for the formats; Wayland against another program in Elane's `cargo xtask ui-test --gui --filter system`. X11: next row. |
| (2027-01-01) | Linux, X11 (`x11/clipboard.rs`, from arboard), found against real file managers and a second X11 client. **Contents over a quarter of the largest request (16 MB, so 4 MB) go out in parts** (`INCR`); before, more than one request's worth was an error that ended the serving thread, and nothing copied afterwards reached anybody until a restart. **A part another program sends may be 4 s late, not 10 ms**: a list of some 3000 files from a GTK program comes in parts, and on a busy computer it read as an empty clipboard. **A program that does not answer is asked once** (`Error::TimedOut`), not once per format, on the UI thread. **Who asks the moment the clipboard changes hands gets the new data**: it is locked before the ownership changes, and an old `SelectionClear` no longer wipes it. Wayland and X11: MATE's `x-special/mate-copied-files` (Caja reads nothing else, and its cut read as a copy). Tests: `x11/clipboard/live_tests.rs`, ignored, each needs an X server; Elane's `cargo xtask ui-test --x11 --filter system`. |

## 6. Windows keyboard handling

| Commit | Change |
|---|---|
| `6d13b23a` | Keep unshifted key + shift modifier in `get_keystroke_key` |
| `01ff34dd` | ~~Drop shift modifier on keybinding side after shifted-key substitution~~ — taken back 2026-11-18: `6d13b23a` superseded it on the runtime side, and what stayed behind only made `map_key_equivalent` show `ctrl-shift-4` as Ctrl+4. The mapper is upstream's again; `keyboard::tests::test_keyboard_mapper` is green. |
| (2026-11-17) | **`KeyBinding::load_with_mapper(…, keyboard_mapper, os)`** — `load` without an `App`. Upstream's `load` took the mapper until this merge and takes `cx` since, which always means the platform's own mapper and its own OS. Elane binds its registry through `DummyKeyboardMapper` on purpose (its keystrokes are key labels, the two rows above) and builds keymaps in tests that have no `App`. Same body as `load`, the two inputs handed over. |

## 6a. Auto-repeat reaches keystroke interceptors

| Commit | Change |
|---|---|
| `7e5be29d` | **`KeystrokeEvent::is_held`.** `KeyDownEvent::is_held` is set by every platform but was dropped before `intercept_keystrokes` / `observe_keystrokes`, so an interceptor could not tell a held key's auto-repeat from fresh presses. Elane's F-key prefix (an interceptor that arms on Esc and flips switches on the arrows) flickered on a held key. Test: `key_dispatch::test_interceptors_see_auto_repeat`. |
| `1a9a042ff7` | **`Window::dispatch_keystroke_repeat`.** The same key-down as `dispatch_keystroke`, with `is_held: true` — what a tool simulating a held key sends per repeat (gpui-mcp's `send_key` with `repeat`, answered in gpui-component's `mcp.rs`). Test: `key_dispatch::test_dispatch_keystroke_repeat_is_held`. |

## 6b. Keypad key names (Windows + macOS)

| Commit | Change |
|---|---|
| `0d75da42` | Name the keypad's arithmetic keys apart from the main row, as the Linux backend already does |

`gpui_windows`' `parse_immutable` maps `VK_MULTIPLY` / `VK_ADD` / `VK_SUBTRACT`
/ `VK_DIVIDE` / `VK_DECIMAL` to `"multiply"` / `"add"` / `"subtract"` /
`"divide"` / `"decimal"`, and `gpui_macos`' `keypad_key_name` does the same by
hardware key code (`kVK_ANSI_Keypad*`). Both used to fall through to a plain
`"*"` / `"+"` / `"-"` — `MapVirtualKeyW(MAPVK_VK_TO_CHAR)` on Windows,
`charactersIgnoringModifiers` on macOS — which made the two keys
indistinguishable to a keymap. Linux has named them all along
(`is_keypad_key()` in `gpui_linux`'s `platform.rs`), so this closes a
platform gap rather than inventing a convention.

`key_char` is untouched on both platforms: the keypad's `*` still types `"*"`
into a text field, it just no longer *matches* the main row's `*` in a keymap.
The keypad's digits keep the main row's names and its Enter stays `"enter"` —
both deliberate, both what Linux does.

Elane needs this: a file manager binds the numpad's `*` to "invert selection"
while `*` typed on the main row starts a wildcard search. Under the old naming
the binding swallowed the wildcard.

## 7. Windows text rendering (DirectWrite)

| Commit | Change |
|---|---|
| `3926b72b` | Apply embolden + blur to glow glyphs in DirectWrite |
| `1e745ba1` | Preserve weight/style when falling back to alternative fonts |
| `d479e826` | **Font lookup falls back to `FindFamilyName` → `GetFirstMatchingFont`** when `IDWriteFontSet::GetMatchingFonts` fails — Wine 11's answers `E_NOTIMPL`, and without the fallback no font resolved at all. Windows keeps the font-set path. |

## 8. Window / hover / resize behavior

| Commit | Change |
|---|---|
| `df5caa72` | Add `suspend_hovers` to suppress hover states during drag/resize |
| `9436b547` | Suspend hovers during window resize |
| `e76d60ed41` | Suspension hides hover styling and nothing more: a press or release hit-tests normally in `dispatch_mouse_event`, moves and paints stay suspended. Clicks and drags start only on a hovered hitbox, so before this a press during the suspension was dropped — Elane suspends for 200 ms after every resize, and on macOS its ui-test drag scenarios (viewport set, then drag at once) failed every time. Test: `test_suspended_hovers_still_take_clicks_and_drags` |
| `5b2df28f` | (Wayland) defer surface state changes to `draw()` to fix 1px resize "wabbern" on Mutter |
| `71ea59bb` / `0f4c1776` | (Wayland/Windows) suppress "window not found" error on window close |
| `047e0ae0` | (Wayland) complete the above for the path GPUI itself closes a window on. `Window::remove_window` takes the entry out of `App`'s map and drops the `Rc<WaylandWindow>`; `WaylandWindow::drop` destroys the surface immediately but defers `close()` — which is what set `Callbacks::closed` — to a spawned task, leaving the window in the client's surface map in between. The pending `wl_callback` (one is essentially always in flight) is still routed there, and `frame()` was never guarded, so its `thermal_state` / `present` / `complete_frame` updates produced three `window not found` backtraces per close. Sets `closed` synchronously in `Drop` and guards `frame()` plus the remaining dispatch sites via `take_callback`. X11 already does this with its `destroyed` flag |
| `c94d338b` | Propagate `map_window` error instead of `unwrap` |
| `1a88f2c2` | (macOS) `WindowBackgroundAppearance::Blurred`: drop upstream's `NSVisualEffectView` path entirely and use the WindowServer blur (`CGSSetWindowBackgroundBlurRadius(80)`, upstream's pre-Monterey-only path) on all macOS versions. On macOS 26 the materials are unusable for a colorless backdrop: the reworked layer tree renders BLACK under upstream's `updateLayer` tint-stripping, and an untinted `UnderWindowBackground` material fogs the desktop almost completely (~4% transmission measured under Elane's Liquid-Glass chrome vs ~20% with the colorless CGS blur, 2026-07-27). The CGS API still works on macOS 26 (verified visually, same API iTerm2 uses) and leaves tinting to the app's translucent fills |
| (2026-11-18) | **Windows: a window the system destroyed is not torn down a second time.** A window the user closes goes WM_CLOSE → `DefWindowProc` → WM_DESTROY, whose close callback drops `WindowsWindow`; its `Drop` then hid, revoked and destroyed a handle that was already gone, and the vsync thread redrew it until `WM_GPUI_CLOSE_ONE_WINDOW` took it off the list — three to four “invalid window handle” errors per closed window, and the drop target was never released (`DRAGDROP_E_INVALIDHWND`). Now WM_DESTROY revokes the drop target while the handle is valid, `Drop` returns early when `closed` is set (and no longer revokes: its own `DestroyWindow` reaches WM_DESTROY), and the vsync loop skips handles that fail `IsWindow`. `events.rs`, `window.rs`, `platform.rs`. |

## 8a. Quit requests the platform makes (macOS)

| Commit | Change |
|---|---|
| `6efe33cb` | **`App::on_should_quit(handler)`**, answered by `applicationShouldTerminate:`. macOS ends an app on its own on the Dock's Quit, at logout and at shutdown; upstream does not implement the delegate method, so AppKit's default `NSTerminateNow` applied and an app could not refuse. `Platform::on_should_quit` (default: ignore — Windows/Linux have no such question) registers the callback; `gpui_macos` returns `NSTerminateCancel` when it says no. One handler returning `false` keeps the app running. `App::quit` sets `quit_requested` first: on macOS it ends in the same `terminate:`, and the quit the app asked for itself must not be refused. A borrowed `AppCell` when AppKit asks lets the quit through, as before. Test: `app::test::should_quit_asks_the_handlers_until_the_app_quits`. Elane refuses while file operations run and asks as on Cmd+Q (`MainWindow::allow_platform_quit`). |

## 8a*. A Dock click is told with windows open too (macOS)

| Commit | Change |
|---|---|
| (2026-12-27) | `applicationShouldHandleReopen:` calls `on_reopen` whether or not a window is visible (`gpui_macos/src/platform.rs`); upstream only without one. Elane started for a preview link shows the previewer alone, and the Dock icon has to bring the main window then. An app that wants the old rule asks `cx.windows()`. |

## 8a⁰. The desktop's text size (Linux)

| Commit | Change |
|---|---|
| (2026-12-22) | **`App::system_text_size()` and `App::on_system_text_size_change(handler)`**: the interface font's size in logical pixels and the factor for larger text (`SystemTextSize`). `gpui_linux` reads GNOME's `font-name` and `text-scaling-factor` through the settings portal and follows changes, on Wayland and X11 (`xdg_desktop_portal.rs`, `update_system_text_size`). The portal is asked asynchronously: the first answer comes as a change. Windows (Settings → Accessibility → Text size) and macOS are **not** read; they report the default (what is missing: Elane's `docs/superpowers/plans/2026-10-23-ui-density-and-sizing.md` §6). Test: `test_system_text_size_parse_pango_size`. Elane sizes its interface by it (`src/ui/scale.rs`). |

## 8a'. Path prompt: start folder and message (macOS)

| Commit | Change |
|---|---|
| `171f6a8e13` | **`App::prompt_for_paths_placed(options, PathPromptPlacement { directory, message })`**: the path prompt opens in a folder of the caller's choice and shows a sentence above the file list (`NSOpenPanel` `directoryURL` / `message`). A struct beside `PathPromptOptions` rather than two new fields in it, because upstream builds that struct literally in sixteen places. `Platform::prompt_for_paths_placed` defaults to `prompt_for_paths` (placement ignored); only `gpui_macos` overrides it, and its `prompt_for_paths` is the placed one with an empty placement. Elane opens the panel in a folder the user refused it in macOS's privacy settings, with what to click; picking it there undoes the refusal. Verified in Elane in a macOS 27.2 VM on 2026-10-31: the panel started in the refused Desktop with the message, "Allow Access" without a selection returned the Desktop. |

## 8a''. Momentum scrolling marked (macOS)

| Commit | Change |
|---|---|
| `64704d122f` | **`ScrollSource::Momentum`**: a scroll event whose `NSEvent.momentumPhase` is set — the coasting macOS sends after a trackpad swipe ends — is reported with this source instead of `Pointer`. Containers scroll with it as before (nothing reads `source` to decide whether to scroll); a consumer that turns scrolling into discrete steps leaves it out. A new variant rather than a field because upstream builds `ScrollEvent` literally in about twenty places and nothing matches on `ScrollSource`. Elane's Cmd+wheel zoom (`file_panel/zoom_hud.rs`) drops these events. Note: a Logitech mouse under Options+ (smooth scrolling) sets neither phase nor momentum phase (measured 2026-11-03), so this helps trackpads and the Magic Mouse only. |

## 8b. Window-control insets (iPadOS)

| Commit | Change |
|---|---|
| `8271d403` | **`WindowInsets::window_controls`** (`WindowControlsInsets { beside, below }`). A windowed iPadOS 26+ app shows close/minimize/full-screen over its top-leading corner, and `safeAreaInsets` does not cover them, so content drew underneath. `gpui_ios` now asks `edgeInsetsForLayoutRegion:` of `safeAreaLayoutRegionWithCornerAdaptation:` once per axis on every layout and reports what each adds to the safe area: `beside` (horizontal: content on the controls' line starts after them), `below` (vertical: content starts under them). The app picks per region; `effective()` leaves both out. Zero before iOS 26 (no `UIViewLayoutRegion` class — guarded by `respondsToSelector`), full screen, on an iPhone and on every other platform. Measured 2026-10-22, iPad Pro 11″ simulator, iPadOS 27.0: `beside.left` 66 pt (and `beside.right` 9.5), `below.top` 43 pt, on top of a 32 pt safe area; the very first frame still reports zero, the first layout pass corrects it. Needs objc2-ui-kit's `UIViewLayoutRegion` feature. |

## 8c. Hardware keyboard (iOS)

| Commit | Change |
|---|---|
| `c0799e8c2b` | **Hardware-keyboard presses become `KeyDown`/`KeyUp`/`ModifiersChanged`** (`gpui_ios/src/ios/keyboard.rs`). Upstream's backend had no `pressesBegan` at all, so a keymap never saw a key; the closed upstream attempt #63547 passed on only Ctrl/Cmd chords and navigation keys, which leaves out what a keyboard-driven app binds to bare keys. Now the Metal view hands every press to GPUI, and the text input view — first responder while an input has the soft keyboard — does too, passing a key on to UIKit's text system (`super`) only when GPUI left it unhandled: bindings first, typing after, as on macOS; without that a backspace would delete twice. While the text view is first responder the Metal view ignores presses, which then reach it only through that `super`. Names follow `gpui_macos` (by HID usage for keys that type nothing; keypad arithmetic as `divide`/`multiply`/`subtract`/`add`/`decimal`; shift with a non-letter names the shifted character, `shift-1` → `!`), the rest from `charactersIgnoringModifiers`. **UIKit never repeats a held key** (measured, iPadOS 27.0 simulator: ↓ held 2 s = one `began`, one `ended`), so held keys repeat here as `is_held` key-downs after 500 ms, every 33 ms — except a key that went to the text system, which keeps UIKit's own behaviour (repeat or the accent menu). Modifier presses (HID 0xE0–0xE7) are tracked per key, so releasing one Shift while the other is held keeps Shift. `capslock()` reports `AlphaShift`. **`keystroke.rs`**: Apple keyboard conventions apply on iOS too — `secondary` is Cmd, `unparse` writes `cmd-` (it wrote nothing for the platform modifier on iOS, so `cmd-c` read back as `c`), the display uses ⌘⌥⇧ symbols. Not changed: `KeyContext` still reports `os = unknown` on iOS. Not verified on a device: UIKit's repeat/accent behaviour for typed text. |

## 8d. File picker (iOS)

| Commit | Change |
|---|---|
| `6d4cd2d06e` | **`prompt_for_paths` through `UIDocumentPickerViewController`** (`gpui_ios/src/ios/document_picker.rs`; upstream answers an error). `initForOpeningContentTypes:asCopy: false`, so the app gets the original files and folders, not inbox copies: `directories` → `public.folder`, `files` → `public.item` (both when both are asked), `multiple` → `allowsMultipleSelection`; `prompt` has no counterpart. Presented from a foreground task, never inside a GPUI update, on the topmost presented view controller. Cancel answers `Ok(None)`; a second prompt while one is open answers the first with `Ok(None)`. UIKit holds the delegate weakly, so the platform keeps the last one. **Security scope:** GPUI returns paths, not URLs, so every picked URL gets `startAccessingSecurityScopedResource` here and keeps it for the process's lifetime; access after a relaunch needs a bookmark kept by the app. Measured in the iPad simulator (iPadOS 27.0): a folder under "On My iPad" comes back as its path, lists, and Cancel answers `Ok(None)`; files are greyed out in folder mode. **The simulator does not enforce the sandbox** — a fresh process read the same foreign folder without any picker — so whether the scope is needed and sufficient is not verified there; that needs a device. Not done: `prompt_for_new_path` (still an error; the picker can only export existing files); bookmarks are the next row. New dependency `objc2-uniform-type-identifiers` (`UTType`). |
| `e1b4d485ad` | **Security-scoped bookmarks** (`gpui_ios/src/ios/security_scope.rs`, public as `gpui_ios::security_scope`; fork-only API, nothing in `gpui` itself). Access to a picked URL is started and kept per path in one main-thread registry, which the picker now uses too. `bookmark(path)` makes `minimalBookmark` data from the URL the picker returned (Apple's "Providing access to directories" does exactly that; a plain file URL is the fallback for a path this process never picked); the app stores the bytes. `resolve_bookmark(bytes)` resolves with `WithoutUI`, starts access for the process, and returns the current path plus renewed bytes when the stored ones were stale. Measured in the iPad simulator with the mini app: a folder under "On My iPad" picked, bookmark 1268 bytes, resolved after a relaunch; after a rename on disk it resolved to the new name (not stale); a deleted folder fails with "The file doesn’t exist.", and a new folder of the same name is not taken for it. Stale data never occurred, so `renewed` is untested, and as with the picker the simulator does not enforce the sandbox — whether the resolved scope really opens the folder needs a device. |

## 8e. Menu bar (iOS)

| Commit | Change |
|---|---|
| `8aac7fae92` | **`set_menus` builds the iPad menu bar** (`gpui_ios/src/ios/menus.rs`; upstream did nothing). iPadOS 26's `UIMainMenuSystem` with a build handler; before iPadOS 26 the menus are only recorded (`get_menus`). The system's File/Edit/Format/View menus are removed; the first GPUI menu fills the application menu, as on macOS; Window and Help stay — the system fills Window and keeps Help (with the menu search) even when asked to remove it (measured) — and a GPUI menu that names either (`"Window"`/`"Help"`, or the system menu's localized title) goes into it instead of beside it. Separators become inline submenus (UIKit has no separator item); `disabled` → `UIMenuElementAttributes::Disabled`, `checked` → state on, `SystemMenu` skipped. Each item is a `UICommand`, or a `UIKeyCommand` when the action has a one-keystroke binding (chosen as `gpui_macos` chooses it); selector `gpuiMenuCommand:` on `GPUIViewController`, the property list is the action's index; `validateCommand:` asks `on_validate_app_menu_command`. **UIKit throws `NSInvalidArgumentException` ("Inserted elements contain duplicates") at the next key press when two commands in one menu share a shortcut** (measured: one action in a menu and its submenu), which GPUI allows: a shortcut goes to the first item only, across all menus. A shortcut a remaining system menu binds (⌘? for Help's search) is left off the GPUI item too; that clash did not throw (measured), but UIKit asks for unique shortcuts. `on_will_open_app_menu` is stored but never called — UIKit reports no menu opening. **Keys and the menu (`keyboard.rs`):** measured, `pressesBegan` reaches GPUI before UIKit matches a key command, and the key command runs only for a press passed on to `super` — so the Metal view now passes on what GPUI leaves unhandled, as the text input view already did. Result, as with AppKit's `performKeyEquivalent:`: a bound key runs through the keymap once; a shortcut whose binding does not apply in the focused context falls back to the menu command. Unhandled keys still repeat in the Metal view (UIKit repeats only in the text system). Measured in the iPad simulator (iPadOS 27.0) with the mini app: menus, shortcuts (⌘K, ⇧⌘P) and separators show, a tap on an item runs its action, an item without a handler is greyed out, a GPUI "Help" menu lands in the system Help under the search field, `set_menus` again at runtime rebuilds the bar, a held unhandled key repeats. Also fixed here: the `text_input` test target had not compiled since `c0799e8c2b` (its fixture lacked the `keyboard` module `text_input.rs` imports); it has a stub now, and the test passes in the simulator (`simctl spawn`). |
| `2f209fc450` | **⌘⇧ on keys that make no letter (`gpui_ios/src/ios/shifted_keys.rs`, `keyboard.rs`).** With Command held, `UIKey.characters` ignores Shift (measured, iPadOS 27.0 simulator, German layout: ⌘⇧1 → "1", ⌘⇧7 → "7", ⌘⇧ß → "/"; under Control the characters were right), so a binding like `cmd-!` or `cmd-?` could not match and ⌘⇧7 fired `cmd-7`. iOS has no `UCKeyTranslate`. Such a press now goes to UIKit before GPUI: `GPUIViewController.keyCommands` offers a hidden `UIKeyCommand` (no title, `gpuiShiftedKey:`) for every ASCII non-letter with ⌘ and ⌘⌃, performable only while a press waits (`canPerformAction:withSender:`); the matched input becomes the keystroke (key-up and repeat use it too). Measured: ⌘⇧1 → `cmd-!`, ⌘⇧9 → `cmd-)`, ⌘⇧+ → `cmd-*`; ⌘⇧ß → `cmd-/` and ⌘⇧7 unmatched, whatever the command order or automatic localization. Without a match the keystroke keeps its shift (`cmd-shift-7`). Since the hidden command took the press from the menu bar, a keystroke GPUI leaves runs the menu command with that shortcut (`AppMenus::perform_shortcut`) — verified with a binding in an inactive context; the system's own commands (Help's ⌘? search) no longer get such a press. |

## 8f. Pointer: trackpad and mouse (iOS)

| Commit | Change |
|---|---|
| `b7fcf1bc26` | **The iPad pointer as GPUI mouse events** (`gpui_ios/src/ios/pointer.rs`; upstream turned every pointer click into a finger tap and had no hover, `is_hovered` always false, `set_cursor_style` a no-op). Needs `UIApplicationSupportsIndirectInputEvents` in the app's Info.plist — without it UIKit hands pointer clicks over as finger touches and the old path applies. A touch of type `indirectPointer` skips GPUI's touch recognizer and becomes `MouseDown`/`MouseMove` (with `pressed_button`)/`MouseUp`: the button from `UIEvent.buttonMask` (secondary → `Right`), `click_count` from `tapCount`, modifiers from the event **or'd with the hardware keyboard's** — measured, `UIEvent.modifierFlags` stayed empty while XCUITest held ⌘/⇧. A `UIHoverGestureRecognizer` makes `MouseMove` without a button, hover status and, on `Ended`, `MouseExited`; `Cancelled` (each click begins with it, at (0, 0) — measured) sends nothing. `UIPointerInteraction` on the Metal view: `IBeam` → vertical beam, `IBeamCursorForVerticalLayout` → horizontal, `hide_cursor_until_mouse_moves` → hidden until the next hover; everything else the system pointer (iPadOS has no resize/hand pointers); `set_cursor_style` invalidates it on change. Measured in the iPadOS 27.0 simulator with XCUITest's pointer (`click`, `doubleClick`, `rightClick`, `perform(withKeyModifiers:)`, `click(forDuration:thenDragTo:)`): left/right click, click_count 2, ⌘-/⇧-click, drag with the button held, hover in/out of an element, the beam requested over `cursor_text`. **Not covered:** XCUITest's `hover()` reached no recognizer in the simulator, so a move with no button down is only seen around clicks; the pointer's look itself is not in a screenshot. Test rig: an XCUITest target generated with xcodegen, coordinates from springboard's origin — a GPUI app has no accessibility tree, and `app.windows` picked other windows (events landed beside the app). |

## 8g. Long press as a right click (touch)

| Commit | Change |
|---|---|
| `38cf2c2254` | **`App::set_long_press_as_secondary_click`** (`app.rs`, `window.rs`; off by default, upstream has no such option). A touch long press no element claims (no `prevent_default` on its `Started`) is delivered as `MouseDown` + `MouseUp` with `MouseButton::Right` at the start position and claimed, so lifting the finger taps nothing — without the claim the release became a tap that would hit the first item of the menu just opened (the test fails that way when the claim is removed). An element that claims the press keeps it: gpui-component's context menus (`ContextMenuExt`, upstream #3393) and text selection. Elane turns it on, because its context menus are its own `on_mouse_down(MouseButton::Right)` handlers in a dozen places (file table and grid, tabs, path bar, favourites, hex view, plugin dialog), and a per-element long-press listener would break the grid's chain, where the tile only notes itself and the panel opens the menu. Test `unclaimed_long_press_can_be_a_secondary_click`; measured in the iPadOS 27.0 simulator: a tap is a left click, a 1.2 s press a right click and nothing else. An element-level `on_long_press` was built first and dropped as unused. |

## 8h. Files dropped from other apps (iOS)

| Commit | Change |
|---|---|
| `011ea00b70` | **`UIDropInteraction` on the Metal view → `FileDropEvent`** (`gpui_ios/src/ios/drop.rs`; upstream took no drops). Drags from other apps only (`localDragSession` none). UIKit hands out no paths while a drag hovers, so it enters with an empty `ExternalPaths` (drop targets still highlight) and moves as `Pending`; on `performDrop` every item loads asynchronously, and once all have, the drag exits and enters again with the paths, is submitted at the drop position and exits — as AppKit's conclude. An item loads **in place** where its provider registered a type for that (`registeredTypeIdentifiersWithFileOptions(OpenInPlace)`, tried first — measured, the Files app lists a private `com.apple.DocumentManager.FINode.Location` before `public.folder`, and that first type yields only a copy), and `security_scope::start_accessing` keeps its scope; otherwise the provider's copy, which UIKit deletes when the handler returns, is moved to `tmp/GPUIDrops/<stamp>-<n>/` on the provider's queue. Measured in the iPadOS 27.0 simulator with XCUITest dragging between two windows: a photo from Photos arrives as a copy (5.3 MB, readable), the folder "Picker-Test" from the Files app in place (`…/File Provider Storage/Picker-Test`, readable). **Not built: dragging out of a GPUI app** — UIKit starts a drag only from a `UIDragInteraction` it drives by gesture, so there was no iOS equivalent of a drag started on request; it needs a new GPUI concept. |

## 8i. Dragging files out to other apps (iOS)

| Commit | Change |
|---|---|
| `5c82a078a2` | **Platform-started drags in GPUI** (`gpui/src/window.rs`, `elements/div.rs`, `platform.rs`): a platform that starts drags by its own gesture asks the window through `PlatformWindow::on_platform_drag_request(position)`. A drag GPUI is already running hands over its `external_drag_payload`; otherwise every element with an `external_drag_payload` registers itself while painting (`PlatformDragSource`: hitbox + a closure that runs its `on_drag` constructor), the topmost one under the position starts its drag, and it goes to the platform through upstream's `hand_active_drag_to_platform` — upstream's `restore_platform_drag` then gives it back over the source window, so a drop there is the element's own drop. Two tests. Default `on_platform_drag_request` is a no-op; macOS and Wayland keep starting drags themselves. **`UIDragInteraction` on the Metal view** (`gpui_ios/src/ios/drag.rs`): items as file representations opened in place, a lift preview with the file name (GPUI draws into one Metal layer, there is no view to lift), `sessionAllowsMoveOperation` false (another app copies). Pointer drags wait for the lift delay (`allowsPointerDragBeforeLiftDelay = NO`, iPadOS 27) and the lift uses `liftBehavior = Extended` (iPadOS 27): with the default delay the lift cancelled the touches before GPUI's 500 ms long-press timer ran, so a long press never opened the context menu. A lift let go without moving ends only in the lift animation's completion (`.start`), not in `didEndWithOperation`, so that sends `FileDropEvent::Ended` too. **Drop side** (`drop.rs`): the window's own drag is accepted again and dropped by GPUI without loading; its proposal is `Copy` — a `Move` proposal for a drag that allows no move never reached `performDrop` (measured). **Upstream bug fixed on the way:** `MetalView`'s `gestureRecognizerShouldBegin:` is also `UIView`'s own selector, which UIKit asks for every recognizer on the view, so every foreign recognizer (the lift among them) became a back gesture and was refused; it now answers only for the screen-edge pan. Measured in the iPadOS 27.0 simulator with XCUITest: pointer held 1 s → lift → drop on a folder in the same window is the element's drop (5 of 6, the miss right after a reinstall unexplained); pointer held 0.6 s / 0.1 s stays GPUI's drag; finger held 0.8–2 s → context menu (long press as secondary click), lift, drop; finger held 1.5 s without moving → menu, lift, `Ended`. **Not measured:** a drop into another app — arranging two windows side by side crashed the simulator's `backboardd` (Metal texture validation in a CoreAnimation flatten node, also without this app), and a window behind another got no touches at all. |
| `7ee6663a3d` | **⌘. arrives as Escape** (`gpui_ios/src/ios/keyboard.rs`). Apple's keyboards for the iPad have no Escape key, and iPadOS makes ⌘. one: UIKit reports the press as the "." key (HID 0x37) with the Command taken off and the characters `UIKeyInputEscape` (measured, iPadOS 27.0 simulator, ⌘. typed through XCUITest's `typeKey(".", modifierFlags: .command)`). That fell into the branch for unnamed `UIKeyInput…` constants and was dropped; it is `escape` now. A matching guard on Command would never fire — the flags are empty. Verified in Elane: ⌘. arms the F-key prefix in a panel and closes a dialog whose text input has focus. A binding on `cmd-.` cannot be reached on iOS. |
| `fddb1dd844` | **`open_with_system` presents the share sheet** (`gpui_ios/src/ios/share_sheet.rs`, `platform.rs`, `window.rs`). iOS has no default app for a file — handing one to another app is `UIActivityViewController`, whose app row is "Open in …", next to AirDrop and "Save to Files". On an iPad the sheet is a popover and UIKit raises without an anchor: it points at the window's last pointer or touch position (`pointer_position_of`), and sits centred without an arrow while the position is still the origin (no pointer seen yet) or something else is presented. Presented from a foreground task like the document picker, never inside an update; a sheet already open stays the only one (a second would stack). Verified in Elane on the iPadOS 27 simulator: Enter on a file shows the sheet with name, type and size, a second Enter adds none. |
| `2379190800` | **Custom shaders on iOS** (`gpui_ios/src/ios/window.rs`). The iOS window draws with `gpui_apple`'s `MetalRenderer`, which compiles WGSL custom shaders through naga on macOS, but `IosWindow` did not forward `register_custom_shader`, so the trait default answered `None` and every caller fell back to plain primitives. Forwarded now; the layer and the custom-shader pipelines are both `BGRA8Unorm`. Verified in Elane on the iPadOS 27 simulator: the title's wordmark shader registers (the "custom shaders unavailable" warning is gone) and its glow paints behind the wordmark. |

## 9. Image handling

| Commit | Change |
|---|---|
| `6c686147` | Respect animated WebP loop count instead of looping forever |

## 10. Text system performance

| Commit | Change |
|---|---|
| `93a1d339` | Cache font-resolution failures as `Arc<anyhow::Error>` — cache hits for a missing family no longer construct a fresh anyhow error (= backtrace capture when `RUST_BACKTRACE` is set) per text line per frame |
| `7e751f5d` | `WhiteSpace::Nowrap` text collapses line breaks (`\n`, `\r`, NEL, U+2028/2029) into spaces, byte for byte, as CSS `nowrap` does — `shape_text` otherwise broke a single-line label at a `\n` in a file name. Tabs and `Normal` text untouched |

## 11. Layout engine (taffy)

| Commit | Change |
|---|---|
| `1ff7083f` | **taffy `=0.10.1` → `=0.12.1`.** Taffy 0.10/0.11 has a layout bug: inside a `Display::Block` container that is itself an auto-sized flex item (gpui's plain `div()` default), a flex-column's percent-width child collapses to width 0 whenever a sibling subtree contains flex items with a pixel `flex_basis`. Real-world symptom: Elane's embedded terminal (`h(300).w_full()` next to resizable panels with measured `flex_basis`) rendered 1 column wide. Fixed upstream in taffy 0.12. Regression test: `taffy::tests::percent_width_child_in_block_wrapped_flex_column` (a downgrade also fails to build: `style.rs` uses taffy 0.12's `AlignItems::START` keyword consts). **When re-merging upstream zed (still pins `=0.10.1`), keep the 0.12 pin.** |
| `1ff7083f` | `GPUI_LAYOUT_DEBUG=1` dumps every solved taffy tree (per-node style + computed layout) to stderr — replay against a standalone taffy crate to bisect engine-level layout bugs. See `TaffyLayoutEngine::compute_layout`. |

## 12. Zero-copy DMABuf video surfaces (Linux)

| Commit | Change |
|---|---|
| `463b39d6` | **Linux zero-copy video presentation.** New `gpui::DmabufFrame`/`DmabufPlane`/`DmabufFormat` types (`gpui/src/dmabuf.rs`) + `SurfaceSource::Dmabuf` arm and a Linux `surface()`/`Window::paint_surface`, resurrecting the previously macOS-only surface primitive. wgpu device creation routes through wgpu-hal `open_with_callback` to enable `VK_EXT_image_drm_format_modifier` (`external_memory_fd`/`_dma_buf` auto-added), falling back to `request_device`; `wgpu_context.rs` queries the device's importable NV12 DRM modifiers (`DrmFormatModifierPropertiesListEXT`, 2-memory-plane + SAMPLED) exposed as `Window::supported_dmabuf_formats()` for Wayland-compositor-style format negotiation with producers. New `gpui_wgpu/src/dmabuf_texture.rs` imports a frame as ONE multiplanar `VkImage` (DRM-modifier tiling, explicit plane layouts, dedicated fd import via ash) wrapped as `wgpu::TextureFormat::NV12`; the previously stubbed `PrimitiveBatch::Surfaces` draw arm samples `TextureAspect::Plane0/Plane1` views through the existing `fs_surface` pipeline. The YCbCr→RGB matrix moved from a shader constant (BT.601 full — wrong for HD) into `SurfaceParams`, supplied per frame (BT.601 full/limited, BT.709/BT.2020 limited presets). New dep: `ash 0.38` (matching wgpu-hal) on Linux. Consumer: Elane's video preview (elane-media). |
| `9f48a03eb3` | **`Window::dmabuf_render_node()`** → `Option<gpui::DmabufDevice>` (`render_major`, `render_minor`): the DRM render node the renderer draws on, from `VK_EXT_physical_device_drm` (`PhysicalDeviceDrmPropertiesEXT`, queried only when the device offers the extension; `None` without DMABuf import). `PlatformWindow::dmabuf_render_node` (default `None`), Wayland and X11 through the renderer. Why: Elane decodes video in a confined process of its own, which must decode on the GPU the window draws on — on a hybrid machine the other GPU's DMABuf layouts do not import (Elane plan 2026-11-09, §6a 0.2). |

## 12b. Zero-copy shared-D3D11-texture video surfaces (Windows)

| Commit | Change |
|---|---|
| `ff0a013d78` + `1619958422` | **Windows zero-copy video presentation** (counterpart of §12). New `gpui::D3d11Frame` type (`gpui/src/d3d11_surface.rs`: NT shared handle + keyed-mutex keys + owner keepalive) + `SurfaceSource::D3d11` arm, Windows `surface()`/`Window::paint_surface`, platform-neutral `Window::supports_video_surfaces()` (macOS true / Linux dmabuf check / Windows `PlatformWindow::supports_d3d11_surfaces`). `gpui_windows`: the previously stubbed `draw_surfaces` now opens producer textures via `ID3D11Device1::OpenSharedResource1` (cached by handle value, cleared on device loss), synchronizes through `IDXGIKeyedMutex` (AcquireSync via **vtable** — windows-rs folds WAIT_TIMEOUT into `Ok(())`; timeout = skip frame, never stall), and draws through a new `surface` HLSL module (unit quad sampling the BGRA texture, content-mask clipped; `SurfaceSprite` instance pipeline; module added to build.rs fxc list). Producer protocol: acquire 0-first-then-1, release to 1; consumers acquire/release 1 so paused frames stay re-acquirable across redraws. Consumer: Elane's video preview (elane-media `windows_mf.rs`). |

## 12c. Re-entrant window-message diagnostics (Windows)

| Commit | Change |
|---|---|
| `7e069b19` | **`on_hit_test_window_control`: answer re-entrant hit tests from a cache instead of erroring.** WM_NCHITTEST arrives synchronously while the App RefCell may already be borrowed (input dispatch, draw — easy to hit with continuously-animating content like video). The cursor cannot have moved within the re-entrant call, so the last successful answer is exact; previously this logged "RefCell already borrowed" and degraded the hit test to `None`. Additionally the `request_frame` callback's updates now use `log_err_with_backtrace()` — when the frame message is delivered re-entrantly, the failure stack names whoever pumped the message queue. `ResultExt::log_err_with_backtrace` appends a `Backtrace::force_capture()` at the log site whenever the error carries no captured backtrace (anyhow only captures at *construction*, gated on `RUST_[LIB_]BACKTRACE`, and std caches that env lookup on first use — so env arming is fragile); sync-result log sites share the error's construction stack, so the fallback stack is the real one. This is what identified Elane's `IMFMediaEngine::Shutdown`-in-`Player::drop` as the message-queue pumper. |

## 12d. Running under Wine (Windows)

| Commit | Change |
|---|---|
| `ab9f82ab` | **Under Wine (`ntdll!wine_get_version`): no DirectComposition, no frame.** Wine's `dcomp` is three `E_NOTIMPL` stubs and DXVK's `CreateSwapChainForComposition` is unimplemented (Proton and GE-Proton the same, checked 2026-10-19), so the window renders without it unasked. Nothing hides the resize frame `DefWindowProc` leaves left/right/bottom there — it was drawn white — so the whole window is client area and the resize edges are hit-tested inside it. |
| `ab9f82ab` | **`WM_ERASEBKGND` is not erased.** Upstream too: the class brush is black and erasing showed as a black flash on every resize wherever the window has a GDI surface — without DirectComposition (Wine, `GPUI_DISABLE_DIRECT_COMPOSITION=1`). With it the window has none (`WS_EX_NOREDIRECTIONBITMAP`) and nothing changes. |
| `d479e826` | **Direct Manipulation is optional**: a window whose `DirectManipulationHandler` cannot be created (Wine has none) logs it and goes on; touchpad gestures then arrive as wheel messages. With the rows above and the font/quad fixes, a debug build runs under Wine 11 + DXVK (Elane, 2026-10-19). |

## 13. Docs

| Commit | Change |
|---|---|
| `dd6bf383` | Doc comment for `Window::paint_glyph` |
| (in diff) | `ACCESSIBILITY_PLAN.md` (+34) |


## 14. What the 2026-09-01 upstream merge moved

Not new patches — the same ones, re-seated. Recorded because the next merge
will land on this shape, not the one the sections above describe.

| Was | Is |
|---|---|
| `gpui_macos/src/{metal_renderer,metal_atlas,shaders.metal}` | `gpui_apple/src/…` — upstream extracted the crate. The fork's own `metal_custom_shader.rs` moved with them (its only caller is `metal_renderer.rs`), and the `naga` dependency moved from `gpui_macos` to `gpui_apple`. |
| `PlatformWindow::completed_frame` | `PlatformWindow::schedule_frame`. Upstream removed the former with the demand-driven Wayland loop (#60690). The Wayland backend's fork patches sit on the new loop: the `closed` guard and the `pending_drawable_size` / `pending_viewport_dest` deferral are unchanged, `force_render_after_recovery` became upstream's `redraw_requested` (the field itself is gone; **X11 still has its own**), and the wlroots empty-commit workaround is dropped — `complete_frame`'s presentation state machine commits on the `RetryAfterPresent` path instead. |
| `WM_GPUI_NATIVE_DRAG = WM_USER + 9` | `WM_USER + 100` (renamed `WM_GPUI_EXTERNAL_DRAG` on 2026-11-03). Upstream's new `WM_GPUI_END_SESSION` took `+9`. Fork window messages start at `+100` from now on, so upstream can keep growing its block one at a time. |
| Two `DirectXRenderer::render_to_image` | One. Upstream grew its own — device-lost guard, `background_appearance`, and it goes through `render` rather than duplicating the batch loop — so the fork's copy is gone and upstream's is ungated instead, which is all the fork ever wanted from it. |

One thing to watch on the next merge: the throttled-configure early return in
`wayland/window.rs` (the 1px Mutter "wabbern" fix) now calls `request_redraw()`
before returning. Nothing ticks on its own any more, and `resize_throttle` is
cleared at the top of `frame()` — parking with the flag still set would skip
every further resizing configure and freeze the window for the rest of the drag.
## 15. What the 2026-10-21 upstream merge moved

368 upstream commits (`933d8d93..5adae449`). Merge commit `77cfef62`; the full resolution list is in
its message. The ones the next merge lands on:

| Was | Is |
|---|---|
| `gpui_macos/src/text_system.rs` | `gpui_apple/src/text_system.rs` (shared with iOS, #65058). The glow mask post-processing (`0f18336c`) moved with it; `Hsla`/`Rgba` are imported macOS-only there. |
| `SurfaceSource::Surface(core_video::CVPixelBuffer)` | `SurfaceSource::Surface(CFRetained<objc2_core_video::CVPixelBuffer>)` (objc2, also iOS). The fork's `Dmabuf` / `D3d11` variants sit next to it with the cfg widened to linux/windows. **Consumers change too**: Elane wraps elane-media's raw `CVPixelBufferRef` with `CFRetained::retain`. |
| `gpui_apple` on `cocoa`/`objc` | objc2 only. Nothing of the fork used the old crates any more; `naga` (custom shaders) and `collections` stay fork deps. |
| `layer.set_framebuffer_only(false)` unconditional | Upstream now gates it on `test-support` + debug. **Kept unconditional** — backdrop blur (§2) samples the drawable. |
| `TextLayout::paint(text)` | Upstream split it into `paint_lines(pass)` with public `paint_background` / `paint_foreground`. Glow paints in the foreground pass. `record_painted_text` (§1) moved into `paint(text)`, the only path that knows the text — the split passes record nothing for the inspector. |
| `KeystrokeEvent { is_held }` | Now next to upstream's `input_preference` (#64859); observer/interceptor calls pass both. |
| macOS `Blurred` | Upstream fixed it for macOS 27 with an `UnderWindowBackground` `NSVisualEffectView` (#65361). **Not taken**: the fork measured exactly that material fogging the desktop on macOS 26 (`1a88f2c2`); the WindowServer blur stays, `BlurredView` stays unregistered. Re-measure on macOS 27 before ever switching. |
| Wayland `state.renderer` | An `Option` upstream now. `draw()` returns before the fork's deferred drawable size / viewport are applied when there is no renderer, so they wait for the first one. `frame()` grew `(signal_at, signal_source)`; the fork's `closed` guard stays at its top. |
| `ScrollWheelEvent` / `PlatformInput::ScrollWheel` / `on_scroll_wheel` | `ScrollEvent` (new field `source: ScrollSource`) / `PlatformInput::Scroll` / `on_scroll` (#65805). The old type names stay as deprecated aliases; the enum variant does **not** — code that constructs input events (gpui-component's `mcp.rs`, tests) must say `Scroll` and set `source`. |

Verified 2026-10-21 on macOS (`runtime_shaders`, no Metal toolchain on the Mac mini): `cargo test -p gpui --lib`
392 passed, `cargo test -p gpui_apple --features runtime_shaders` 12 passed (custom-shader pixel tests included).
Windows and Linux backends are compiled by Elane's `cargo xtask check-windows` / the Linux CI lane, not here.

**Linux follow-up (2026-10-22).** The merge did not compile on Linux — the Mac never builds `gpui_wgpu`
or `gpui_linux` — because the fork's own code there had not moved with upstream:

| Was | Is |
|---|---|
| `DeviceDescriptor { … }` (the dmabuf device from `create_device_from_hal`) | Needs `default_queue: wgpu::QueueDescriptor::default()`, as upstream's own descriptor. |
| `create_texture_from_hal(hal, &desc)` (dmabuf import) | `(hal, &desc, initial_state, cleared)` (wgpu #9496). `TextureUses::UNINITIALIZED` — what wgpu hard-coded before, the image is created in `ImageLayout::UNDEFINED` — and `cleared: true`: the decoder wrote the frame, the texture has no clear mode. |
| `get_mapped_range{,_mut}()` → view | → `Result<_, MapRangeError>`. `read_texture` propagates it; `draw_surfaces` logs and skips that frame, as for a failed import. |
| `state.renderer.register_custom_shader` / `render_to_image` / `supports_dmabuf_surfaces` / `supported_dmabuf_formats` (Wayland and X11) | Through the `Option`: it is `None` only after the window closed — no shader, an error, no dmabuf. |

Verified on Linux (Fedora, Wayland, `cage` headless): Elane's workspace clippy clean, 4646 tests pass, an H.264
preview plays and the inspector's screenshot (`render_to_image`) works.

## 16. What the 2026-11-17 upstream merge moved

234 upstream commits (`5adae449a3..d2a4fb6ded`, the snapshot behind `gpui-pre 0.3.12`). Merge commit
`abdd6f009c`; the full resolution list is in its message. The ones the next merge lands on:

| Was | Is |
|---|---|
| `gpui_macos` on `cocoa` / `objc` (`id`, `nil`, `&mut Object`, `extern "C"`) | objc2 only (#65713–#65715, #65932, #65933): `*mut AnyObject`, `&AnyObject`, `extern "C-unwind"`, `ClassBuilder`. Every fork patch there was translated: `should_terminate` (returns `usize`), `write_files` (`NSArray::from_retained_slice`), the CGS blur declarations, `keypad_key_name` on the rewritten keystroke parser. `NSEventPhase::NSEventPhaseNone` is `NSEventPhase::None`. |
| `gpui_apple` on the `metal` crate (`metal::Texture`, `set_*` methods) | `objc2_metal` (#65942): `Retained<ProtocolObject<dyn MTL…>>`, selector-named methods, `usize` indices. `metal_custom_shader.rs` and all fork code in `metal_renderer.rs` (backdrop blur, custom shaders) moved with it; the dependency on `metal` is gone, `naga` stays. |
| Fork pipeline builders `.expect(…)`; `blur_backdrop` → `Option<&metal::Texture>` | Return `Result`, as upstream's builders do (`MetalRenderer::new*` is fallible); `blur_backdrop` → `Result<Option<Retained<…MTLTexture>>>`. |
| `render_to_image` reads the drawable | Upstream renders into an offscreen texture (`render_offscreen`, #66344) because `CAMetalDisplayLink` owns the drawable. The fork ungates `render_offscreen` and `read_texture_to_image` with it. `setFramebufferOnly(false)` stays unconditional — backdrop blur still samples the drawable. |
| Backdrop-blur scratch textures reallocated on every `update_path_intermediate_textures` | Only when the size changes: they share upstream's "size unchanged" early return. |
| Upstream `BlurredView` (`NSVisualEffectView`) | Still not taken (§15); its class, field and three functions are removed from the objc2 file again. |
| `cfg(target_os = "macos")` in `keystroke.rs`, widened by the fork to `any(macos, ios)` | Upstream asks at run time: `PlatformInfo` / `OperatingSystem` (`platform_info.rs`). The fork adds `OperatingSystem::is_apple()` / `PlatformInfo::is_apple()` and uses them where upstream asks for `Mac` alone, so an iPad keeps cmd as `secondary` and the Mac's glyphs. **Consumers change too:** `Modifiers::secondary(cx)` and `Modifiers::secondary_key(cx)` take `&App`; `Keystroke::parse` takes `&'static str` and rejects `secondary-` — dynamic input goes through `Keystroke::parse_with_os(source, os)`; `KeyContext::new_with_defaults(os)`. |
| Fork: `font_ids_by_font: … Result<FontId, Arc<anyhow::Error>>` (`dbdbbc6b84`) | Upstream's `CachedFont::{Direct, Fallback, Missing(Arc<…>)}` (#65852) does that job; the fork's cache is gone. The weight/style-preserving fallback (`1e745ba1f3`) lives in `resolve_font_uncached`, and upstream's test `caches_resolved_font_fallbacks` asks for the styled fallback. |
| `quit_observers` etc. as `SubscriberSet<(), …>` | `SingleSubscriberSet<…>` (no key, `insert` returns the `Subscription`). The fork's `should_quit_handlers` follows. |
| GIF / WebP decoding inline in `img.rs` | `decode_gif_image` / `decode_webp_image` in `platform.rs`. The fork's WebP loop count (`parse_webp_loop_count`) is applied after decoding, for a WebP with more than one frame. |
| DirectWrite `raster_bounds` of one glyph analysis | The union over the colour layers' analyses. The fork's glow padding dilates that union. `ShaderModule::EmojiRasterization` is gone upstream; the fork's `Surface` stays. |
| Wayland `set_size_and_scale` sets the viewport destination | Upstream now ends it with `update_window(state)` (opaque region); the fork's deferred `pending_viewport_dest` is set first, on the same borrow. New upstream field `client_corner_radii`. |
| Frame loop `.log_err()` | Upstream added `.with_context(…)` to each update; the fork's `.log_err_with_backtrace()` (§12c) follows it on all six. |

Verified 2026-11-17 on Windows: `cargo test -p gpui --lib` 441 passed; `gpui_windows`, `gpui_platform` check clean.
Linux (WSL): `cargo check -p gpui_linux -p gpui_wgpu -p gpui_platform --all-targets` clean — types only, nothing run.
`gpui_apple` + `gpui_macos` (`aarch64-apple-darwin`, `runtime_shaders`) and `gpui_ios` (`aarch64-apple-ios`)
type-check with `--tests` **from Windows** — new with this merge:

```bash
rustup target add aarch64-apple-darwin aarch64-apple-ios   # inside the fork (its own toolchain)
CARGO_TARGET_DIR=target/xcheck-macos cargo check -p gpui_apple -p gpui_macos --tests \
  --target aarch64-apple-darwin --features gpui_apple/runtime_shaders
# gpui_apple's build.rs only runs on a macOS host: the first run fails on
# include_str!(…/stitched_shaders.metal). Create that file empty in the OUT_DIR
# the error names (iOS: an empty shaders.metallib too) and run again.
```

That checks types, not Metal shader source, linking or behaviour.

Verified 2026-11-17 on the Mac (macOS 27.2, debug build, Elane at `merge/upstream-2026-11-17`):

- `cargo test -p gpui_apple --features runtime_shaders`: 19 passed, the custom-shader pixel tests among them;
  `cargo test -p gpui --lib`: 443 passed (with the test below).
- Backdrop blur: command palette, then path dropdown with its flyout (two glass surfaces overlapping), each
  across four window resizes, with `MTL_DEBUG_LAYER=1 MTL_SHADER_VALIDATION=1` — no validation message, the
  blur stays right (peekaboo captures of the real composite).
- Inspector screenshot with the palette's blur on screen (`render_offscreen`): blur in the image, no error.
- Title glow, marquee (`shader_frames` counting) and the seasonal snow drawn.
- Quit Apple Event (what the Dock's Quit sends) during a 4 GB copy: refused (`-128`), Elane asks "1 Vorgang
  läuft noch"; without an operation it quits.
- Files copied in Elane: the pasteboard carries `public.file-url` and the path as text; Finder's "Paste
  Item" pasted the file.
- `Blurred` main window: the blurred desktop shows through the panels.
- Keypad as real `CGEvent`s (key codes 0x43/0x45/0x4e/0x4b/0x41, numeric-pad flag): `*` inverts the
  selection, `+`/`-` open select/deselect by pattern, `/` and `.` reach no binding and type nothing.
- Editor with 10 MiB in one line (800×600): 1.3 GB opened; Alt+Z 1.4 GB, 220 frames in 3 s with Elane in
  front (30 fps while it was in the background — upstream's inactive-window frame limit).

Found only by running, not by the line audit: `suspend_hovers` swallowed presses (§8, `e76d60ed41`).
Not checked here: trackpad momentum (needs a hand on the trackpad).

Older than this merge, fixed 2026-11-18: `gpui_windows` `keyboard::tests::test_keyboard_mapper` failed — it
asserts upstream's shift handling, which the leftover half of `01ff34dde3` contradicted (§6). The test module
did not compile before this merge, so it never showed.

---


## Platform coverage of the diff

- **`gpui` core**: `window.rs` (+310), `text_system*` (+210), `img.rs`, `scene.rs`, `platform.rs`, `style.rs`/`styled.rs`/`div.rs` (effects + glow plumbing)
- **Windows** (`gpui_windows`): drag, custom shaders, DirectWrite, keyboard, clipboard, events — the heaviest-patched backend
- **Linux** (`gpui_linux`): Wayland client/window/clipboard, X11 — drag-and-drop and resize fixes
- **wgpu** (`gpui_wgpu`): renderer + shaders + cosmic text — Linux shader/screenshot support
- **macOS** (`gpui_macos`): metal renderer, pasteboard, shaders, custom-shader runtime
- **Web** (`gpui_web`): custom shader support

---

## Full file-level diff stat (vs `d2a4fb6d`)
```
 ACCESSIBILITY_PLAN.md                            |   49 +++++
 Cargo.lock                                       |   65 ++++++-
 Cargo.toml                                       |    8 +
 crates/agent_ui/src/message_editor.rs            |    2 +-
 crates/gpui/Cargo.toml                           |    4 +-
 crates/gpui/src/app.rs                           |  144 +++++++++++++-
 crates/gpui/src/assets.rs                        |   23 +++
 crates/gpui/src/d3d11_surface.rs                 |   64 +++++++
 crates/gpui/src/debug_overlay.rs                 |    4 +
 crates/gpui/src/dmabuf.rs                        |  148 ++++++++++++++
 crates/gpui/src/element.rs                       |    2 +-
 crates/gpui/src/elements/div.rs                  |   34 +++-
 crates/gpui/src/elements/img.rs                  |   86 +++++++--
 crates/gpui/src/elements/surface.rs              |   48 ++++-
 crates/gpui/src/elements/text.rs                 |  149 +++++++++++++-
 crates/gpui/src/gpui.rs                          |   10 +
 crates/gpui/src/hot_reload.rs                    |   64 +++++--
 crates/gpui/src/hot_reload_status.rs             |   94 +++++++++
 crates/gpui/src/interactive.rs                   |    7 +
 crates/gpui/src/key_dispatch.rs                  |   52 +++++
 crates/gpui/src/platform.rs                      |  123 +++++++++++-
 crates/gpui/src/platform/keystroke.rs            |   41 ++--
 crates/gpui/src/platform/platform_info.rs        |   17 ++
 crates/gpui/src/scene.rs                         |  163 ++++++++++++++++
 crates/gpui/src/style.rs                         |   18 ++
 crates/gpui/src/styled.rs                        |   12 +-
 crates/gpui/src/taffy.rs                         |  155 +++++++++++++++
 crates/gpui/src/text_system.rs                   |  105 +++++++++-
 crates/gpui/src/text_system/glow_mask.rs         |  182 ++++++++++++++++++
 crates/gpui/src/text_system/line.rs              |  120 +++++++++++-
 crates/gpui/src/window.rs                        | 1075 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++----
 crates/gpui/src/window/a11y.rs                   |   18 +-
 crates/gpui_apple/Cargo.toml                     |    7 +
 crates/gpui_apple/build.rs                       |    4 +
 crates/gpui_apple/src/gpui_apple.rs              |    5 +
 crates/gpui_apple/src/metal_custom_shader.rs     |  535 +++++++++++++++++++++++++++++++++++++++++++++++++++
 crates/gpui_apple/src/metal_renderer.rs          |  641 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++--
 crates/gpui_apple/src/shaders.metal              |  192 ++++++++++++++++++-
 crates/gpui_apple/src/text_system.rs             |   27 ++-
 crates/gpui_ios/Cargo.toml                       |    6 +-
 crates/gpui_ios/src/gpui_ios.rs                  |    2 +-
 crates/gpui_ios/src/ios.rs                       |    9 +
 crates/gpui_ios/src/ios/document_picker.rs       |  132 +++++++++++++
 crates/gpui_ios/src/ios/drag.rs                  |  222 +++++++++++++++++++++
 crates/gpui_ios/src/ios/drop.rs                  |  267 ++++++++++++++++++++++++++
 crates/gpui_ios/src/ios/events.rs                |   19 +-
 crates/gpui_ios/src/ios/keyboard.rs              |  438 ++++++++++++++++++++++++++++++++++++++++++
 crates/gpui_ios/src/ios/menus.rs                 |  565 ++++++++++++++++++++++++++++++++++++++++++++++++++++++
 crates/gpui_ios/src/ios/platform.rs              |  133 ++++++++++---
 crates/gpui_ios/src/ios/pointer.rs               |  223 +++++++++++++++++++++
 crates/gpui_ios/src/ios/security_scope.rs        |  122 ++++++++++++
 crates/gpui_ios/src/ios/share_sheet.rs           |   79 ++++++++
 crates/gpui_ios/src/ios/shifted_keys.rs          |   73 +++++++
 crates/gpui_ios/src/ios/text_input.rs            |   32 +++-
 crates/gpui_ios/src/ios/window.rs                |  435 +++++++++++++++++++++++++++++++++++++++--
 crates/gpui_ios/tests/text_input.rs              |   27 +++
 crates/gpui_linux/Cargo.toml                     |    1 +
 crates/gpui_linux/src/linux/platform.rs          |   47 ++++-
 crates/gpui_linux/src/linux/wayland.rs           |    2 +-
 crates/gpui_linux/src/linux/wayland/client.rs    |    3 +
 crates/gpui_linux/src/linux/wayland/clipboard.rs |   78 +++++++-
 crates/gpui_linux/src/linux/wayland/window.rs    |  252 ++++++++++++++++++++----
 crates/gpui_linux/src/linux/x11/client.rs        |   42 +++-
 crates/gpui_linux/src/linux/x11/clipboard.rs     |   16 +-
 crates/gpui_linux/src/linux/x11/window.rs        |   60 +++++-
 crates/gpui_macos/src/events.rs                  |   37 +++-
 crates/gpui_macos/src/pasteboard.rs              |   53 ++++-
 crates/gpui_macos/src/platform.rs                |   57 +++++-
 crates/gpui_macos/src/window.rs                  |  175 +++++------------
 crates/gpui_util/src/lib.rs                      |   18 +-
 crates/gpui_web/Cargo.toml                       |    5 +-
 crates/gpui_web/src/window.rs                    |   12 +-
 crates/gpui_wgpu/Cargo.toml                      |   10 +-
 crates/gpui_wgpu/src/cosmic_text_system.rs       |   78 +++++++-
 crates/gpui_wgpu/src/dmabuf_texture.rs           |  216 +++++++++++++++++++++
 crates/gpui_wgpu/src/gpui_wgpu.rs                |    2 +
 crates/gpui_wgpu/src/shaders.wgsl                |   96 +++++++++-
 crates/gpui_wgpu/src/shaders_webgl.wgsl          |   82 ++++----
 crates/gpui_wgpu/src/wgpu_context.rs             |  226 ++++++++++++++++++++++
 crates/gpui_wgpu/src/wgpu_renderer.rs            |  542 ++++++++++++++++++++++++++++++++++++++++++++++++++-
 crates/gpui_windows/Cargo.toml                   |    1 +
 crates/gpui_windows/build.rs                     |    1 +
 crates/gpui_windows/src/clipboard.rs             |   73 ++++++-
 crates/gpui_windows/src/direct_write.rs          |   96 ++++++++--
 crates/gpui_windows/src/directx_custom_shader.rs |  420 ++++++++++++++++++++++++++++++++++++++++
 crates/gpui_windows/src/directx_renderer.rs      |  270 ++++++++++++++++++++++++--
 crates/gpui_windows/src/events.rs                |  122 +++++++++++-
 crates/gpui_windows/src/gpui_windows.rs          |    2 +
 crates/gpui_windows/src/keyboard.rs              |   71 +++----
 crates/gpui_windows/src/native_drag.rs           |  409 +++++++++++++++++++++++++++++++++++++++
 crates/gpui_windows/src/platform.rs              |    5 +-
 crates/gpui_windows/src/shaders.hlsl             |   44 +++++
 crates/gpui_windows/src/util.rs                  |   14 ++
 crates/gpui_windows/src/window.rs                |   73 ++++++-
 crates/sum_tree/Cargo.toml                       |    3 +-
 crates/sum_tree/src/cursor.rs                    |    2 +-
 crates/sum_tree/src/sum_tree.rs                  |    7 +-
 97 files changed, 10424 insertions(+), 580 deletions(-)
```

_Last generated: 2026-11-17 (on merge commit `abdd6f00`, this file left out)._
