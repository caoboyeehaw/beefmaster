// System: how Beefmaster is wired (paper broker, database, Claude CLI, agents, market data,
// Alpaca paper) and what is connected right now, plus the swappable UI sounds.
import { ConnectionsWeb } from "../components/ConnectionsWeb";
import { SoundsPanel } from "../components/SoundsPanel";

export function System() {
  return (
    <div class="tab system" data-testid="view-system">
      <ConnectionsWeb />
      <SoundsPanel />
    </div>
  );
}
