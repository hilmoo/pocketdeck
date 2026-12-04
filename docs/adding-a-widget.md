# Adding a widget

## A display widget (like clock or date)

1. `server/src/widgets/<name>.rs`: export `SPEC` (name, formats, `text_scale`). Add `mod <name>;` and `&<name>::SPEC` to `WIDGETS` in `server/src/widgets/mod.rs`.
2. `web/widgets/<name>.js`: export `{ type, label, formatLabels, render(element, config, api) }`. Add it to `web/widgets/index.js`.

The editor reads the server's widget schema, so format and text-size fields appear on their own.

## A mirror of another app's window (like Metrolist)

1. `server/src/mirror/preset/<app>.rs`: export a `PresetSpec` (window match, media app id, aspect ratio, tap regions). Add `mod <app>;` and the spec to `PRESETS` in `server/src/mirror/preset/mod.rs`.
2. `server/src/widgets/<app>.rs`: a `WidgetSpec` with `mirrors: Some(Preset::of(&...))`. Register it in `WIDGETS`.
3. `web/widgets/<app>.js`: `export default mirrorWidget({ type, label, waitingText, previewImage })`. Add it to `web/widgets/index.js`.

`cargo test` fails if a preset has no widget or two widgets share a name.
