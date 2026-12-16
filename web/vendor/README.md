# Vendored browser libraries

Copied by hand from the npm registry (`registry.npmjs.org`) with `npm pack`, which
checks each package against the registry's published integrity hash. The page
loads these copies only: visitors never contact a third-party CDN.

| File | Package | Version | Published | License |
|---|---|---|---|---|
| `maplibre-gl.mjs`, `maplibre-gl-worker.mjs`, `maplibre-gl.css` | `maplibre-gl` | 6.16.0 | 2026-10-25 | BSD-3-Clause (`maplibre-gl.LICENSE.txt`) |
| `pmtiles.js` (the `dist/pmtiles.js` build, which bundles `fflate`) | `pmtiles` | 4.5.0 | 2026-08-10 | BSD-3-Clause (Protomaps); `fflate` is MIT |
| `echarts.esm.min.mjs` (the `dist/echarts.esm.min.mjs` build, which bundles `zrender`; loaded only when the graph view opens) | `echarts` | 6.1.0 | 2026-05-19 | Apache-2.0 (`echarts.LICENSE.txt`, `echarts.NOTICE.txt`); its d3 parts BSD-3-Clause (`echarts.LICENSE-d3.txt`) |

npm integrity (sha512 of the package tarball), downloaded 2026-11-18 (ECharts 2026-12-15):
- `maplibre-gl@6.16.0`: `sha512-gApO66EMtoDZuio680RUBvskR7ahFd/NNhLN4tBAs+Y7FeT4gQV8zVFgYVMRmFxQznOEzecW19w6xOd9XjZjiA==`
- `pmtiles@4.5.0`: `sha512-CBeD4SoUluFziGdy/8k7FOjQxQy486n+929W/tWophauvMICpkZ26vGBWhDt/6b1FZQWNaf4jFdT/5+q0Wii5w==`
- `echarts@6.1.0`: `sha512-q0yaFPggC9FUdsWH4blavRWFmxdrIodbkoKNAjJudAI6CA9gNPxHtV2RcZNEepZVlk4yvBYkOkbk6HIVpIyHZA==`

ECharts' weight (measured 2026-12-15): 1,121,654 bytes, 367,815 gzipped. Its only `new Function` is a fallback for
browsers without `JSON.parse` (never reached), so it runs under the page's CSP without `'unsafe-eval'`.

`SHA256SUMS` holds the hash of each file. `build-site` refuses to copy a file
whose hash doesn't match, so a changed file can't reach the site unnoticed.

To upgrade: pick a version published at least two weeks earlier, `npm pack` it
into an empty folder, copy the same files, update this table and `SHA256SUMS`
(`sha256sum <files> > SHA256SUMS`), and check the page still works.
