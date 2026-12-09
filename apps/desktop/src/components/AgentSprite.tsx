// An agent's 8-bit animal portrait as crisp inline SVG (no images, so nothing for the CSP).
// The look comes from the roster (species and colors) unless given explicitly (previews).
import { For } from "solid-js";
import { SPRITE_SIZE, lookOf, spriteRuns } from "../lib/animals";
import { agents } from "../lib/store";

const hash = (s: string) => [...s].reduce((h, c) => (h * 31 + c.charCodeAt(0)) >>> 0, 7);

export function AgentSprite(props: { id: string; size?: number; title?: string; animal?: string; colors?: string[] }) {
  const look = () => {
    const a = agents().find((x) => x.id === props.id);
    return lookOf(props.id, props.animal ?? a?.animal, props.colors ?? a?.colors);
  };
  const runs = () => spriteRuns(look().rows);
  const px = () => props.size ?? 48;
  return (
    <svg class="sprite" data-testid={`sprite-${props.id}`} width={px()} height={px()} viewBox={`0 0 ${SPRITE_SIZE} ${SPRITE_SIZE}`} shape-rendering="crispEdges" role="img" aria-label={props.title ?? look().name}>
      <title>{props.title ?? look().name}</title>
      <g class="sprite-anim" style={{ "animation-delay": `${-(hash(props.id) % 1600)}ms` }}>
        <For each={runs()}>{(r) => <rect x={r.x} y={r.y} width={r.w} height={1} fill={look().pal[r.k]} />}</For>
      </g>
    </svg>
  );
}
