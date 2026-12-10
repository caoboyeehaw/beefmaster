// World map for the News tab: Natural Earth country shapes (world-atlas, 1:50m), an
// equirectangular projection, and a generic "satellite" look painted procedurally from theme
// colors (ocean depth, vegetation, desert and ice bands, noise). No tiles, no network.
import topo from "world-atlas/countries-50m.json";

type Ring = [number, number][];
export interface Country {
  id: string;
  name: string;
  /** Polygons, each a list of rings (lon/lat), outer ring first. */
  polys: Ring[][];
  /** Label/pin position (lon, lat): centre of the largest polygon's outer ring. */
  center: [number, number];
}

interface Topo {
  transform: { scale: [number, number]; translate: [number, number] };
  arcs: [number, number][][];
  objects: { countries: { geometries: { id?: string; type: string; arcs: unknown; properties: { name: string } }[] } };
}

/** The visible band: Antarctica and the far Arctic are cropped. */
export const LAT_TOP = 84;
export const LAT_BOTTOM = -58;

let cache: Country[] | null = null;

/** Decode the TopoJSON once (delta-encoded quantized arcs). */
export function countries(): Country[] {
  if (cache) return cache;
  const t = topo as unknown as Topo;
  const [sx, sy] = t.transform.scale;
  const [tx, ty] = t.transform.translate;
  const arcs: Ring[] = t.arcs.map((a) => {
    let x = 0, y = 0;
    return a.map(([dx, dy]) => { x += dx; y += dy; return [x * sx + tx, y * sy + ty] as [number, number]; });
  });
  const ring = (ids: number[]): Ring => {
    const out: Ring = [];
    for (const i of ids) {
      const a = i < 0 ? [...arcs[~i]].reverse() : arcs[i];
      out.push(...(out.length ? a.slice(1) : a));
    }
    return out;
  };
  cache = t.objects.countries.geometries
    .filter((g) => g.id && g.properties.name !== "Antarctica")
    .map((g) => {
      const polys: Ring[][] =
        g.type === "Polygon" ? [(g.arcs as number[][]).map(ring)]
        : g.type === "MultiPolygon" ? (g.arcs as number[][][]).map((p) => p.map(ring))
        : [];
      let best = polys[0]?.[0] ?? [[0, 0]];
      let bestArea = -1;
      for (const p of polys) {
        const a = Math.abs(area(p[0]));
        if (a > bestArea) { bestArea = a; best = p[0]; }
      }
      return { id: g.id!, name: g.properties.name, polys, center: centroid(best) };
    });
  return cache;
}

function area(r: Ring): number {
  let s = 0;
  for (let i = 0, j = r.length - 1; i < r.length; j = i++) s += (r[j][0] - r[i][0]) * (r[j][1] + r[i][1]);
  return s / 2;
}

function centroid(r: Ring): [number, number] {
  let a = 0, cx = 0, cy = 0;
  for (let i = 0, j = r.length - 1; i < r.length; j = i++) {
    const f = r[j][0] * r[i][1] - r[i][0] * r[j][1];
    a += f; cx += (r[j][0] + r[i][0]) * f; cy += (r[j][1] + r[i][1]) * f;
  }
  if (Math.abs(a) < 1e-9) return r[0];
  return [cx / (3 * a), cy / (3 * a)];
}

/** Projection fitted ("contain") into a w x h box; the rest is open ocean. */
export interface Proj { k: number; ox: number; oy: number; w: number; h: number }
export function fit(w: number, h: number): Proj {
  const k = Math.min(w / 360, h / (LAT_TOP - LAT_BOTTOM));
  return { k, ox: (w - 360 * k) / 2, oy: (h - (LAT_TOP - LAT_BOTTOM) * k) / 2, w, h };
}
/** Most zoom the map allows, as a multiple of the whole-world fit. */
export const MAX_ZOOM = 16;
/** Keep a zoomed map covering the box (or centered when smaller). */
export function clampProj(p: Proj, world: Proj): Proj {
  const k = Math.min(world.k * MAX_ZOOM, Math.max(world.k, p.k));
  const W = 360 * k, H = (LAT_TOP - LAT_BOTTOM) * k;
  const fitAxis = (o: number, size: number, box: number) => (size <= box ? (box - size) / 2 : Math.min(0, Math.max(box - size, o)));
  return { ...p, k, ox: fitAxis(p.ox, W, p.w), oy: fitAxis(p.oy, H, p.h) };
}
/** Zoom by `f` about the box point (x, y). */
export function zoomAt(p: Proj, world: Proj, x: number, y: number, f: number): Proj {
  const k = Math.min(world.k * MAX_ZOOM, Math.max(world.k, p.k * f));
  const g = k / p.k;
  return clampProj({ ...p, k, ox: x - (x - p.ox) * g, oy: y - (y - p.oy) * g }, world);
}
export const project = (p: Proj, lon: number, lat: number): [number, number] => [p.ox + (lon + 180) * p.k, p.oy + (LAT_TOP - lat) * p.k];
export const unproject = (p: Proj, x: number, y: number): [number, number] => [(x - p.ox) / p.k - 180, LAT_TOP - (y - p.oy) / p.k];

function trace(ctx: CanvasRenderingContext2D, p: Proj, c: Country) {
  for (const poly of c.polys) {
    for (const r of poly) {
      // Rings that cross the antimeridian (Russia, Fiji) would draw a line across the map:
      // break the path where a step jumps more than half the world.
      let prev: number | null = null;
      for (const [lon, lat] of r) {
        const [x, y] = project(p, lon, lat);
        if (prev === null || Math.abs(lon - prev) > 180) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
        prev = lon;
      }
      ctx.closePath();
    }
  }
}

/** Point-in-country test (even-odd over all rings), in lon/lat. */
export function countryAt(lon: number, lat: number): Country | undefined {
  for (const c of countries()) {
    for (const poly of c.polys) {
      let inside = false;
      for (const r of poly) {
        for (let i = 0, j = r.length - 1; i < r.length; j = i++) {
          const [xi, yi] = r[i], [xj, yj] = r[j];
          if (Math.abs(xi - xj) > 180) continue;
          if ((yi > lat) !== (yj > lat) && lon < ((xj - xi) * (lat - yi)) / (yj - yi) + xi) inside = !inside;
        }
      }
      if (inside) return c;
    }
  }
  return undefined;
}

export interface MapColors {
  oceanDeep: string; ocean: string; land: string; landDry: string; ice: string; border: string;
}

/** CSS variables to colors (so dark and light themes both work). */
export function mapColors(el: Element): MapColors {
  const cs = getComputedStyle(el);
  const v = (n: string, d: string) => cs.getPropertyValue(n).trim() || d;
  return {
    oceanDeep: v("--map-ocean-deep", "#07131f"),
    ocean: v("--map-ocean", "#0e2a40"),
    land: v("--map-land", "#2f4a2a"),
    landDry: v("--map-land-dry", "#8a7550"),
    ice: v("--map-ice", "#d8e0e6"),
    border: v("--map-border", "#e8e4d8"),
  };
}

/** Any CSS color to RGB (via a canvas, so names and rgb() work). */
export function rgb(c: string): [number, number, number] {
  const ctx = document.createElement("canvas").getContext("2d")!;
  ctx.fillStyle = c;
  const s = ctx.fillStyle as string;
  if (s.startsWith("#")) return [parseInt(s.slice(1, 3), 16), parseInt(s.slice(3, 5), 16), parseInt(s.slice(5, 7), 16)];
  const m = s.match(/\d+(\.\d+)?/g) ?? ["0", "0", "0"];
  return [Number(m[0]), Number(m[1]), Number(m[2])];
}

// Value noise: smooth, deterministic, a few octaves for a terrain-like texture.
function hash(x: number, y: number): number {
  let h = (x * 374761393 + y * 668265263) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967295;
}
function vnoise(x: number, y: number): number {
  const xi = Math.floor(x), yi = Math.floor(y), xf = x - xi, yf = y - yi;
  const u = xf * xf * (3 - 2 * xf), v = yf * yf * (3 - 2 * yf);
  const a = hash(xi, yi), b = hash(xi + 1, yi), c = hash(xi, yi + 1), d = hash(xi + 1, yi + 1);
  return a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v;
}
function fbm(x: number, y: number): number {
  return 0.5 * vnoise(x, y) + 0.25 * vnoise(x * 2.1, y * 2.1) + 0.15 * vnoise(x * 4.3, y * 4.3) + 0.1 * vnoise(x * 9.7, y * 9.7);
}

/** Paint the base map (ocean, textured land, borders) into a canvas of device size w x h. */
export function paintBase(canvas: HTMLCanvasElement, p: Proj, col: MapColors, dpr: number) {
  const ctx = canvas.getContext("2d")!;
  const { w, h } = { w: canvas.width, h: canvas.height };
  // Land mask.
  const mask = document.createElement("canvas");
  mask.width = w; mask.height = h;
  const m = mask.getContext("2d")!;
  m.scale(dpr, dpr);
  m.fillStyle = "#fff";
  m.beginPath();
  for (const c of countries()) trace(m, p, c);
  m.fill("evenodd");
  const md = m.getImageData(0, 0, w, h).data;

  const img = ctx.createImageData(w, h);
  const d = img.data;
  const [deep, ocean, land, dry, ice] = [col.oceanDeep, col.ocean, col.land, col.landDry, col.ice].map(rgb);
  const scale = 360 / (p.k * dpr * 360) * 0.18; // noise frequency in map degrees
  for (let y = 0; y < h; y++) {
    const lat = LAT_TOP - (y / dpr - p.oy) / p.k;
    const alat = Math.abs(lat);
    // Deserts near the tropics (~15-32 deg), ice past ~62 deg.
    const desert = Math.exp(-((alat - 24) ** 2) / 90);
    const polar = Math.min(1, Math.max(0, (alat - 60) / 10));
    for (let x = 0; x < w; x++) {
      const i = (y * w + x) * 4;
      const n = fbm(x * scale, y * scale);
      let r: number, g: number, b: number;
      if (md[i + 3] > 127) {
        const dryness = Math.min(1, Math.max(0, desert * 1.25 + (n - 0.5) * 0.9));
        r = land[0] + (dry[0] - land[0]) * dryness;
        g = land[1] + (dry[1] - land[1]) * dryness;
        b = land[2] + (dry[2] - land[2]) * dryness;
        const snow = Math.min(1, polar * (0.7 + n * 0.6));
        r += (ice[0] - r) * snow; g += (ice[1] - g) * snow; b += (ice[2] - b) * snow;
        const shade = 0.78 + n * 0.44;
        r *= shade; g *= shade; b *= shade;
      } else {
        // Ocean: deeper away from coasts is approximated by noise; lighter near the equator.
        const t = Math.min(1, Math.max(0, 0.35 + (1 - alat / 90) * 0.35 + (n - 0.5) * 0.5));
        r = deep[0] + (ocean[0] - deep[0]) * t;
        g = deep[1] + (ocean[1] - deep[1]) * t;
        b = deep[2] + (ocean[2] - deep[2]) * t;
      }
      d[i] = r; d[i + 1] = g; d[i + 2] = b; d[i + 3] = 255;
    }
  }
  ctx.putImageData(img, 0, 0);
  // Coastline glow and country borders.
  ctx.save();
  ctx.scale(dpr, dpr);
  ctx.beginPath();
  for (const c of countries()) trace(ctx, p, c);
  ctx.strokeStyle = col.border;
  ctx.globalAlpha = 0.55;
  ctx.lineWidth = 0.6;
  ctx.stroke();
  ctx.restore();
}

/** Outline (and tint) one country on an overlay canvas. */
export function paintHighlight(ctx: CanvasRenderingContext2D, p: Proj, c: Country, stroke: string, fill: string) {
  ctx.beginPath();
  trace(ctx, p, c);
  ctx.fillStyle = fill;
  ctx.fill("evenodd");
  ctx.strokeStyle = stroke;
  ctx.lineWidth = 1.4;
  ctx.stroke();
}
