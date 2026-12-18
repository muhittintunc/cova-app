import {
  BatteryWarning,
  Bluetooth,
  BluetoothOff,
  Coffee,
  Sparkles,
  Timer,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import type { Notification } from "../../ipc/bindings/Notification";
import { formatUsagePct } from "../../lib/format";

/** Geçici bildirim: kapsülü birkaç saniyeliğine kaplar. Süreyi Rust hakemi yönetir. */
export function NotificationCapsule({ n }: { n: Notification }) {
  const { t } = useTranslation();
  const k = n.kind;
  let icon;
  let text: string;
  let detail: string | null = null;
  switch (k.type) {
    case "bluetooth_connected":
      icon = <Bluetooth size={16} className="text-accent" />;
      text = t("notification.btConnected", { name: k.name });
      detail =
        k.battery === null
          ? null
          : t("notification.btBattery", { pct: k.battery });
      break;
    case "bluetooth_disconnected":
      icon = <BluetoothOff size={16} className="text-muted" />;
      text = t("notification.btDisconnected", { name: k.name });
      break;
    case "battery_low":
      icon = <BatteryWarning size={16} className="text-[#f43f5e]" />;
      text = t("notification.batteryLow", { pct: k.percent });
      break;
    case "focus_finished":
      icon =
        k.phase === "focus" ? (
          <Coffee size={16} className="text-accent" />
        ) : (
          <Timer size={16} className="text-accent" />
        );
      text =
        k.phase === "focus"
          ? t("notification.focusDone")
          : t("notification.breakDone");
      break;
    case "ai_limit":
      icon = (
        <Sparkles
          size={16}
          className={k.level === "red" ? "text-[#f43f5e]" : "text-[#f5a524]"}
        />
      );
      text =
        k.level === "red"
          ? t("notification.aiCritical")
          : t("notification.aiWarning");
      detail = formatUsagePct(k.usedPct, k.estimated);
      break;
    case "ai_reset":
      icon = <Sparkles size={16} className="text-accent" />;
      text = t("notification.aiReset");
      break;
  }
  return (
    <div
      role="status"
      className="flex w-full items-center gap-2.5 px-4 text-sm"
    >
      {icon}
      <span className="min-w-0 flex-1 truncate font-medium">{text}</span>
      {detail !== null && (
        <span className="text-muted text-xs tabular-nums">{detail}</span>
      )}
    </div>
  );
}
