// System: how Beefmaster is wired (paper broker, database, Claude CLI, agents, market data,
// Alpaca paper) and what is connected right now.
import { ConnectionsWeb } from "../components/ConnectionsWeb";

export function System() {
  return (
    <div class="tab system" data-testid="view-system">
      <ConnectionsWeb />
    </div>
  );
}
