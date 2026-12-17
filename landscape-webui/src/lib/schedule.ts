import type {
  ScheduleWindow,
  Weekday,
} from "@landscape-router/types/api/schemas";

export const WEEKDAYS: { value: Weekday; label: string }[] = [
  { value: "mon", label: "周一" },
  { value: "tue", label: "周二" },
  { value: "wed", label: "周三" },
  { value: "thu", label: "周四" },
  { value: "fri", label: "周五" },
  { value: "sat", label: "周六" },
  { value: "sun", label: "周日" },
];

export function weekdayLabel(day: Weekday): string {
  return WEEKDAYS.find((item) => item.value === day)?.label ?? day;
}

export function minute_to_hhmm(minute: number): string {
  const m = Math.max(0, Math.min(1440, Math.round(minute)));
  return `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;
}

export function hhmm_to_minute(text: string): number | null {
  const match = /^(\d{1,2}):(\d{2})$/.exec(text.trim());
  if (!match) return null;
  const hour = Number(match[1]);
  const minute = Number(match[2]);
  if (hour > 23 || minute > 59) return null;
  return hour * 60 + minute;
}

export function format_schedule(windows?: ScheduleWindow[]): string {
  if (!windows || windows.length === 0) {
    return "全天";
  }
  return windows
    .map(
      (window) =>
        `${(window.days ?? []).map(weekdayLabel).join("、")} ${minute_to_hhmm(window.start_minute)}-${minute_to_hhmm(window.end_minute)}`,
    )
    .join("；");
}
