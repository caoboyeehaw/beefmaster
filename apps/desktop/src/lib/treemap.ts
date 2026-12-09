// Squarified treemap (Bruls, Huizing, van Wijk 2000): lays values out as rectangles whose
// areas are proportional to the values and whose aspect ratios stay close to 1.

export interface Box { x: number; y: number; w: number; h: number }

/** Worst aspect ratio of a row of areas laid along a side of length `side`. */
function worst(row: number[], side: number): number {
  const s = row.reduce((a, b) => a + b, 0);
  const max = Math.max(...row), min = Math.min(...row);
  return Math.max((side * side * max) / (s * s), (s * s) / (side * side * min));
}

/** Rectangles for `items` (any order; laid out largest first) filling `box`. */
export function squarify<T>(items: { value: number; item: T }[], box: Box): (Box & { item: T })[] {
  const total = items.reduce((a, b) => a + Math.max(0, b.value), 0);
  if (!total || box.w <= 0 || box.h <= 0) return [];
  const scale = (box.w * box.h) / total;
  const rest = items.filter((i) => i.value > 0).sort((a, b) => b.value - a.value).map((i) => ({ area: i.value * scale, item: i.item }));
  const out: (Box & { item: T })[] = [];
  const r = { ...box };
  while (rest.length) {
    const side = Math.min(r.w, r.h);
    const row = [rest.shift()!];
    while (rest.length && worst([...row.map((x) => x.area), rest[0].area], side) <= worst(row.map((x) => x.area), side)) row.push(rest.shift()!);
    const sum = row.reduce((a, b) => a + b.area, 0);
    if (r.w >= r.h) {
      // A column on the left.
      const w = sum / r.h;
      let y = r.y;
      for (const x of row) { const h = x.area / w; out.push({ x: r.x, y, w, h, item: x.item }); y += h; }
      r.x += w; r.w -= w;
    } else {
      // A row along the top.
      const h = sum / r.w;
      let x0 = r.x;
      for (const x of row) { const w = x.area / h; out.push({ x: x0, y: r.y, w, h, item: x.item }); x0 += w; }
      r.y += h; r.h -= h;
    }
  }
  return out;
}
