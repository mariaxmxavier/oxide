/** Cross-platform desktop notification construction and detached delivery. */
import { spawn } from "node:child_process";

export function notificationForClaude(event) {
  if (event?.hook_event_name !== "Notification" || typeof event.message !== "string" || !event.message.trim()) return null;
  return { title: typeof event.title === "string" && event.title.trim() ? event.title : "Claude Code", body: event.message };
}

export function notificationForCodex(event) {
  if (event?.type !== "agent-turn-complete") return null;
  const body = typeof event["last-assistant-message"] === "string" ? event["last-assistant-message"] : "Turn completed";
  return { title: "Codex", body: body.trim() || "Turn completed" };
}

const WINDOWS_SCRIPT = `$ErrorActionPreference = 'Stop'
[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] > $null
$template = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02)
$text = $template.GetElementsByTagName('text')
$text.Item(0).AppendChild($template.CreateTextNode($env:DOTFILES_NOTIFY_TITLE)) > $null
$text.Item(1).AppendChild($template.CreateTextNode($env:DOTFILES_NOTIFY_BODY)) > $null
$toast = [Windows.UI.Notifications.ToastNotification]::new($template)
[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('Dotfiles').Show($toast)`;

export function notificationCommand(notification, platform = process.platform) {
  const { title, body } = notification;
  if (platform === "win32") return { command: "powershell.exe", args: ["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", WINDOWS_SCRIPT], env: { DOTFILES_NOTIFY_TITLE: title, DOTFILES_NOTIFY_BODY: body } };
  if (platform === "darwin") return { command: "osascript", args: ["-e", "on run argv", "-e", "display notification (item 2 of argv) with title (item 1 of argv)", "-e", "end run", title, body] };
  if (platform === "linux") return { command: "notify-send", args: ["--", title, body] };
  return null;
}

export function sendNotification(notification, { platform = process.platform, spawnProcess = spawn } = {}) {
  if (!notification) return false;
  const spec = notificationCommand(notification, platform);
  if (!spec) return false;
  try {
    const child = spawnProcess(spec.command, spec.args, { detached: true, stdio: "ignore", windowsHide: true, env: { ...process.env, ...spec.env } });
    child.on("error", () => {});
    child.unref();
    return true;
  } catch { return false; }
}
