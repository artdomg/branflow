import { MESSAGES, type UiLocale } from "./i18n";

export const SPEAKER_SWATCHES = [
  "#1F6F54",
  "#2563EB",
  "#C2410C",
  "#7C3AED",
  "#B45309",
  "#0F766E",
  "#BE185D",
  "#4338CA",
];

export function getPlatforms(locale: UiLocale): { id: string; label: string }[] {
  return [
    { id: "google_meet", label: "Google Meet" },
    { id: "zoom", label: "Zoom" },
    { id: "teams", label: "Microsoft Teams" },
    { id: "slack", label: "Slack Huddle" },
    { id: "other", label: MESSAGES[locale].otherCall },
  ];
}

export function platformLabel(id: string, locale: UiLocale = "es"): string {
  return (
    getPlatforms(locale).find((p) => p.id === id)?.label ??
    MESSAGES[locale].callFallback
  );
}

export function languageShortLabel(id: string, locale: UiLocale = "es"): string {
  const list = MESSAGES[locale].languages;
  return list.find((l) => l.id === id)?.shortLabel ?? list[0].shortLabel;
}

export function formatDuration(secs: number): string {
  const total = Math.max(0, Math.round(secs));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  if (h > 0) {
    return `${h}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
  }
  return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

export function formatDurationShort(secs: number): string {
  const total = Math.max(0, Math.round(secs));
  if (total < 60) return `${total} s`;
  const m = Math.floor(total / 60);
  if (m < 60) return `${m} min`;
  const h = Math.floor(m / 60);
  const rem = m % 60;
  return rem > 0 ? `${h} h ${rem} min` : `${h} h`;
}

export function formatTimestampMs(ms: number): string {
  const totalSecs = Math.max(0, Math.floor(ms / 1000));
  const m = Math.floor(totalSecs / 60);
  const s = totalSecs % 60;
  return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

export function formatMeetingDate(iso: string, locale: UiLocale = "es"): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  return new Intl.DateTimeFormat(locale === "en" ? "en-US" : "es-ES", {
    day: "numeric",
    month: "short",
    hour: "2-digit",
    minute: "2-digit",
  }).format(d);
}

export type DateGroupKey = "today" | "yesterday" | "thisWeek" | "earlier";

export function dateGroupKey(iso: string): DateGroupKey {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "earlier";
  const now = new Date();
  const startOfToday = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  const startOfItem = new Date(d.getFullYear(), d.getMonth(), d.getDate());
  const diffDays = Math.round(
    (startOfToday.getTime() - startOfItem.getTime()) / (1000 * 60 * 60 * 24)
  );
  if (diffDays <= 0) return "today";
  if (diffDays === 1) return "yesterday";
  if (diffDays <= 7) return "thisWeek";
  return "earlier";
}

export function getInitials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (parts.length === 0) return "?";
  if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
  return (parts[0][0] + parts[1][0]).toUpperCase();
}
