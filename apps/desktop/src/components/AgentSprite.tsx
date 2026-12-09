// An agent's 8-bit animal portrait as crisp inline SVG (no images, so nothing for the CSP).
import { For } from "solid-js";
import { SPRITE_SIZE, SPRITE_VAR, animalOf, spriteRows, spriteRuns } from "../lib/animals";

const hash = (s: string) => [...s].reduce((h, c) => (h * 31 + c.charCodeAt(0)) >>> 0, 7);

export function AgentSprite(props: { id: string; size?: number; title?: string }) {
  const runs = () => spriteRuns(spriteRows(props.id));
  const px = () => props.size ?? 48;
  return (
    <svg class="sprite" data-testid={`sprite-${props.id}`} width={px()} height={px()} viewBox={`0 0 ${SPRITE_SIZE} ${SPRITE_SIZE}`} shape-rendering="crispEdges" role="img" aria-label={props.title ?? animalOf(props.id)}>
      <title>{props.title ?? animalOf(props.id)}</title>
      <g class="sprite-anim" style={{ "animation-delay": `${-(hash(props.id) % 1600)}ms` }}>
        <For each={runs()}>{(r) => <rect x={r.x} y={r.y} width={r.w} height={1} fill={`var(${SPRITE_VAR[r.k]})`} />}</For>
      </g>
    </svg>
  );
}
