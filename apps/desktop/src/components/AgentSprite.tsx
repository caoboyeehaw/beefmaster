// An agent's 8-bit animal portrait as crisp inline SVG (no images, so nothing for the CSP).
import { For } from "solid-js";
import { SPRITE_SIZE, SPRITE_VAR, animalOf, spriteRows, spriteRuns } from "../lib/animals";

export function AgentSprite(props: { id: string; size?: number; title?: string }) {
  const runs = () => spriteRuns(spriteRows(props.id));
  const px = () => props.size ?? 48;
  return (
    <svg class="sprite" data-testid={`sprite-${props.id}`} width={px()} height={px()} viewBox={`0 0 ${SPRITE_SIZE} ${SPRITE_SIZE}`} shape-rendering="crispEdges" role="img" aria-label={props.title ?? animalOf(props.id)}>
      <title>{props.title ?? animalOf(props.id)}</title>
      <For each={runs()}>{(r) => <rect x={r.x} y={r.y} width={r.w} height={1} fill={`var(${SPRITE_VAR[r.k]})`} />}</For>
    </svg>
  );
}
