/** Render the existing subagent layout through Claude Code's AgentRow mod API. */
import { renderParts, truncateParts } from "./ansi.mjs";
import { taskParts } from "./subagent-rows.mjs";

export function register(on) {
  on("ui.render", { component: "AgentRow" }, async ($, event, next) => {
    let body;
    try {
      const now = await $.clock.now();
      // The mod API calls the agent type `type`; the legacy input called it `agentType`.
      const task = { ...event.props, agentType: event.props.type };
      body = renderParts(truncateParts(taskParts(task, { now }), event.props.columns));
    } catch {
      return next(event);
    }
    return next({ ...event, props: { ...event.props, body } });
  });
}
