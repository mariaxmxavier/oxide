/** Send a desktop notification for Claude Notification events. */
import { notificationForClaude, sendNotification } from "../notification.mjs";

export const PASS = "desktop-notify: notification handled";
export function check(event) {
  sendNotification(notificationForClaude(event));
  return null;
}
