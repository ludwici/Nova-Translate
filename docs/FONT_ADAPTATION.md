# Power Green Cyrillic — first pass
Originals: Nova V3.1, three specific TTFs, source and output SHA-256 in `crates/nova-core/src/power_green_recipes.json`. No full fonts are included. Each delta is zlib-compressed copy/literal operations (0 + LE u32 source offset + LE u32 count; 1 + LE u32 count + literal bytes), Base64 encoded. Source hash and output hash checked, never apply to arbitrary variants.

Design: 64 font units per pixel, original normal/Narrow capital height 9 pixels, x-height 6; Small cap 7, x-height 5. Exact matching Latin glyphs are aliased to Cyrillic АВЕКМНОРСТХаеорсхуЁё (including existing diaeresis); 46 remaining glyphs per face are authored as pixel contours. Wide Ж/Ш/Щ/Ы/Ю remain wider where needed. All original cmap entries, hmtx and glyph coordinates compared with FontTools after generation; original glyf byte records retained, new records appended; checksum validated, local FreeType visual sample rendered. No game test yet. Editable matrices and a developer-only regeneration tool are in `tools/font-authoring`. Run `python tools/font-authoring/generate.py <Nova/Fonts>` with fontTools 4.63.0. The tool reads original game files locally, checks source SHA-256 and verifies original cmap/metrics/coordinates. Check original licensing before redistributing any full font.

## Power Red — 0.4.1
Three additional reference recipes: Power Red and Green, Power Red and Blue, Power Red and Blue Intl. Editable matrices in `tools/font-authoring/power_red_pixels.txt`; regenerate with `python tools/font-authoring/generate_power_red.py <Nova/Fonts>`. The previous Green generator now preserves other recipes.

- Red and Green: 64 font units/pixel, cap 8, x-height 5, source advance correction -2 units.
- Red and Blue: 157 units/pixel, cap 11, x-height 7; Intl uses cap 10 with separately shortened ascender patterns.
- 46 authored Cyrillic glyphs and 20 exact Latin aliases per face. All 66 letters, original cmap, glyph coordinates, horizontal metrics, vertical line metrics and units-per-em verified by the generator. Original glyf records remain in place.
- Reference files came from Pokémon Essentials commit `44bb2d253f4129f9fe57c39555d38f83b8e74863`. The three Green reference SHA-256 hashes match the Nova V3.1 originals exactly; the three Red hashes have NOT yet been compared with the user's Nova V3.1 files. Unknown hashes remain on the existing fallback path. No game or WebView2 visual test for Red yet.
- Candidate generation and core tests succeeded in [run 47036663623](https://github.com/ludwici/Nova-Translate/actions/runs/47036663623).

Next: verify Red in Nova V3.1, adapt Power Clear and Power Clear Bold, then Blok and Forced Square. Keep a fallback for non-adapted fonts.
