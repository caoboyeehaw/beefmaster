# Icon credits

## Tab icons: Lucide

- Source: the `lucide-static` npm package, version 1.89.0 (https://www.npmjs.com/package/lucide-static,
  repository https://github.com/lucide-icons/lucide). Downloaded with `npm pack lucide-static@1.89.0`.
- License: ISC (full text below). None of the icons used here are in the Feather-derived (MIT) list.
- Vendored: only the 15 icons below, as inline SVG markup in `src/components/TabBar.tsx`, copied
  verbatim from `icons/<name>.svg`. No icon package, web font or runtime fetch.
- Rendering: the original `viewBox="0 0 24 24"`, `fill="none"`, `stroke="currentColor"` and round
  caps and joins; the stroke width (1.75 instead of 2) is set in `styles.css` (`.tab-icon`) to match the 16 px UI text.

| Tab | Lucide icon |
| --- | --- |
| News | `newspaper` |
| Monitor | `activity` |
| Trade | `arrow-right-left` |
| Analyze | `chart-spline` |
| Watchlist | `eye` |
| Charts | `chart-candlestick` |
| Backtest | `history` |
| Research | `book-search` |
| Blend | `workflow` |
| Agents | `bot` |
| Lab | `flask-conical` |
| Profiles | `id-card` |
| Education | `graduation-cap` |
| System | `network` |
| Code | `code-xml` |

To add or change one: `npm pack lucide-static` into a scratch folder, copy the inner elements of
`package/icons/<name>.svg` into `ICONS` in `TabBar.tsx`, and update this table and the version.

### Lucide license

```
ISC License

Copyright (c) 2026 Lucide Icons and Contributors

Permission to use, copy, modify, and/or distribute this software for any
purpose with or without fee is hereby granted, provided that the above
copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.
```
