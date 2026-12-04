/** Codex notify receives one JSON argument, independently of lifecycle hooks. */
import { notificationForCodex, sendNotification } from "../../../shared/hooks/notification.mjs";
try { sendNotification(notificationForCodex(JSON.parse(process.argv.at(-1)))); } catch { /* notifications must not interrupt Codex */ }
