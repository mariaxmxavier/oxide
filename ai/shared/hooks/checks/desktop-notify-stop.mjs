/** Notify on a completed main-agent response without exposing its text. */
import { sendNotification } from "../notification.mjs";

export const PASS = "desktop-notify-stop: response notification checked";

export function check(event, { send = sendNotification } = {}) {
  if (event?.hook_event_name !== "Stop" || typeof event.last_assistant_message !== "string" || !event.last_assistant_message.trim()) return null;
  send({ title: "Claude Code", body: "Claude responded." });
  return null;
}
