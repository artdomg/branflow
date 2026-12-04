import React, { useMemo } from "react";
import {
  Calendar,
  Folder,
  Mic,
  Moon,
  Plus,
  Radio,
  Search,
  Settings,
  Sun,
  X,
} from "lucide-react";
import type {
  ActiveCallApp,
  CalendarEvent,
  CalendarStatus,
  MeetingSummary,
} from "../types";
import {
  dateGroupKey,
  formatDurationShort,
  platformLabel,
  type DateGroupKey,
} from "../lib/format";
import { isTauriRuntime } from "../lib/api";
import { useI18n } from "../lib/i18n";

interface SidebarProps {
  meetings: MeetingSummary[];
  folders: string[];
  selectedMeetingId: string | null;
  activeFolder: string;
  searchQuery: string;
  recordingMeetingId: string | null;
  activeCallApps: ActiveCallApp[];
  upcomingEvents: CalendarEvent[];
  calendarStatus: CalendarStatus | null;
  whisperReady: boolean;
  theme: string;
  searchInputRef: React.RefObject<HTMLInputElement | null>;
  onSelectMeeting: (id: string) => void;
  onCreateMeeting: () => void;
  onRecordDetectedCall: (app: ActiveCallApp) => void;
  onRecordCalendarEvent: (ev: CalendarEvent) => void;
  onConnectCalendar: () => void;
  onChangeFolder: (folder: string) => void;
  onChangeSearch: (q: string) => void;
  onOpenSettings: () => void;
  onToggleTheme: () => void;
  onCloseMobile?: () => void;
}

const GROUP_ORDER: DateGroupKey[] = ["today", "yesterday", "thisWeek", "earlier"];

export const Sidebar: React.FC<SidebarProps> = ({
  meetings,
  folders,
  selectedMeetingId,
  activeFolder,
  searchQuery,
  recordingMeetingId,
  activeCallApps,
  upcomingEvents,
  calendarStatus,
  whisperReady,
  theme,
  searchInputRef,
  onSelectMeeting,
  onCreateMeeting,
  onRecordDetectedCall,
  onRecordCalendarEvent,
  onConnectCalendar,
  onChangeFolder,
  onChangeSearch,
  onOpenSettings,
  onToggleTheme,
  onCloseMobile,
}) => {
  const { locale, t } = useI18n();

  const groupLabels: Record<DateGroupKey, string> = {
    today: t.groupToday,
    yesterday: t.groupYesterday,
    thisWeek: t.groupThisWeek,
    earlier: t.groupEarlier,
  };

  const grouped = useMemo(() => {
    const map = new Map<DateGroupKey, MeetingSummary[]>();
    for (const m of meetings) {
      const group = dateGroupKey(m.updatedAt || m.createdAt);
      const list = map.get(group) ?? [];
      list.push(m);
      map.set(group, list);
    }
    return GROUP_ORDER.filter((g) => map.has(g)).map((g) => ({
      key: g,
      label: groupLabels[g],
      items: map.get(g)!,
    }));
  }, [meetings, locale]);

  const primaryDetectedCall = activeCallApps[0] ?? null;
  const nextCalendarEvent = upcomingEvents[0] ?? null;
  const showCalendarConnect =
    !nextCalendarEvent &&
    calendarStatus?.enabled &&
    calendarStatus?.permission === "not_determined";

  const nextEventTime = nextCalendarEvent
    ? new Intl.DateTimeFormat(locale === "en" ? "en-US" : "es-ES", {
        hour: "2-digit",
        minute: "2-digit",
      }).format(new Date(nextCalendarEvent.startEpoch * 1000))
    : "";

  return (
    <aside className="flex h-full w-full flex-col border-r border-[var(--border)] bg-[var(--bg-sidebar)] select-none">
      {/* Top macOS titlebar drag area + Brand */}
      <div
        data-tauri-drag-region
        className={`flex items-center justify-between px-4 pb-3 ${
          isTauriRuntime() ? "pt-10" : "pt-4"
        }`}
      >
        <div className="flex items-center gap-2.5" data-tauri-drag-region>
          <span
            className="flex h-6 w-6 items-center justify-center rounded-md bg-[var(--accent)] text-[var(--accent-ink)]"
            aria-hidden="true"
          >
            <svg width="14" height="14" viewBox="0 0 16 16" fill="none">
              <rect x="2.5" y="5" width="2.2" height="6" rx="1.1" fill="currentColor" />
              <rect x="6.9" y="2.5" width="2.2" height="11" rx="1.1" fill="currentColor" />
              <rect x="11.3" y="4.2" width="2.2" height="7.6" rx="1.1" fill="currentColor" />
            </svg>
          </span>
          <span className="font-editorial text-[1.25rem] font-semibold tracking-[-0.02em] text-[var(--text-primary)]">
            BranFlow
          </span>
        </div>

        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={onCreateMeeting}
            title={t.newNoteShortcut}
            className="cn-transition flex items-center gap-1.5 rounded-lg bg-[var(--bg-surface)] px-2.5 py-1.5 text-scale-sm font-medium text-[var(--text-primary)] border border-[var(--border)] hover:border-[var(--border-strong)] hover:bg-[var(--bg-subtle)] cursor-pointer"
          >
            <Plus className="h-3.5 w-3.5" />
            <span>{t.newNote}</span>
          </button>
          {onCloseMobile && (
            <button
              type="button"
              onClick={onCloseMobile}
              aria-label={t.closeSidebar}
              className="cn-transition rounded-lg p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] lg:hidden cursor-pointer"
            >
              <X className="h-4 w-4" />
            </button>
          )}
        </div>
      </div>

      {/* Live Detected Call Banner (Zoom / Google Meet / Teams / Slack) */}
      {primaryDetectedCall && !recordingMeetingId && (
        <div className="mx-3 mb-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg-surface)] p-2.5">
          <div className="flex items-center justify-between gap-2">
            <div className="min-w-0">
              <div className="flex items-center gap-1.5 text-scale-sm font-medium text-[var(--text-primary)] truncate">
                <Radio className="h-3.5 w-3.5 shrink-0 text-[var(--accent)]" />
                <span className="truncate">{primaryDetectedCall.displayName}</span>
              </div>
              <p className="text-scale-sm text-[var(--text-muted)]">
                {t.audioDetected}
              </p>
            </div>
            <button
              type="button"
              onClick={() => onRecordDetectedCall(primaryDetectedCall)}
              className="cn-transition shrink-0 rounded-md bg-[var(--accent)] px-2.5 py-1 text-scale-sm font-medium text-[var(--accent-ink)] hover:bg-[var(--accent-hover)] cursor-pointer"
            >
              {t.record}
            </button>
          </div>
        </div>
      )}

      {/* Next Calendar Meeting / One-Click Calendar Connect */}
      {nextCalendarEvent && !recordingMeetingId && (
        <div className="mx-3 mb-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg-surface)] p-2.5">
          <div className="flex items-center justify-between gap-2">
            <div className="min-w-0">
              <div className="flex items-center gap-1.5 text-[0.75rem] font-medium text-[var(--text-muted)] tabular-nums">
                <Calendar className="h-3 w-3 shrink-0 text-[var(--accent)]" />
                <span className="truncate">
                  {nextEventTime} · {t.sidebarUpcomingHeading}
                </span>
              </div>
              <div className="mt-0.5 truncate text-scale-sm font-medium text-[var(--text-primary)]">
                {nextCalendarEvent.title}
              </div>
            </div>
            <button
              type="button"
              onClick={() => onRecordCalendarEvent(nextCalendarEvent)}
              className="cn-transition shrink-0 rounded-md border border-[var(--border)] bg-[var(--bg-canvas)] px-2 py-1 text-scale-sm font-medium text-[var(--text-primary)] hover:border-[var(--accent)] hover:text-[var(--accent)] cursor-pointer"
            >
              {t.record}
            </button>
          </div>
        </div>
      )}

      {showCalendarConnect && !recordingMeetingId && (
        <button
          type="button"
          onClick={onConnectCalendar}
          className="cn-transition mx-3 mb-2.5 flex items-center gap-2 rounded-lg border border-dashed border-[var(--border-strong)] bg-[var(--bg-surface)] px-2.5 py-2 text-left hover:border-[var(--accent)] cursor-pointer"
        >
          <Calendar className="h-3.5 w-3.5 shrink-0 text-[var(--accent)]" />
          <div className="min-w-0">
            <div className="truncate text-scale-sm font-medium text-[var(--text-primary)]">
              {t.sidebarConnectCalendar}
            </div>
            <div className="truncate text-[0.75rem] text-[var(--text-muted)]">
              {t.sidebarConnectCalendarHint}
            </div>
          </div>
        </button>
      )}

      {/* Search & Folder filter */}
      <div className="space-y-2 px-3 pb-3">
        <div className="relative flex items-center">
          <Search className="pointer-events-none absolute left-2.5 h-3.5 w-3.5 text-[var(--text-muted)]" />
          <input
            ref={searchInputRef}
            type="text"
            value={searchQuery}
            onChange={(e) => onChangeSearch(e.target.value)}
            placeholder={t.searchPlaceholder}
            className="cn-transition w-full rounded-lg border border-[var(--border)] bg-[var(--bg-surface)] py-1.5 pl-8 pr-7 text-scale-sm text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:border-[var(--accent)] focus:outline-none"
          />
          {searchQuery && (
            <button
              type="button"
              onClick={() => onChangeSearch("")}
              aria-label={t.clearSearch}
              className="absolute right-2 text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          )}
        </div>

        <div className="flex items-center gap-1.5">
          <Folder className="h-3.5 w-3.5 shrink-0 text-[var(--text-muted)]" />
          <select
            aria-label={t.filterByFolder}
            value={activeFolder}
            onChange={(e) => onChangeFolder(e.target.value)}
            className="cn-transition cn-select-compact w-full rounded-md border border-transparent bg-transparent text-scale-sm font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] focus:border-[var(--border)] focus:bg-[var(--bg-surface)] focus:outline-none cursor-pointer"
          >
            <option value="Todas">{t.allFolders}</option>
            {folders.map((f) => (
              <option key={f} value={f}>
                {f}
              </option>
            ))}
          </select>
        </div>
      </div>

      {/* Meetings List */}
      <div className="flex-1 overflow-y-auto px-2 pb-3">
        {grouped.length === 0 ? (
          <div className="px-3 py-8 text-center">
            <p className="text-scale-sm text-[var(--text-muted)]">
              {searchQuery ? t.emptySearch : t.emptyMeetings}
            </p>
          </div>
        ) : (
          <div className="space-y-4">
            {grouped.map((group) => (
              <div key={group.key}>
                <div className="px-2.5 pb-1 text-scale-sm font-medium text-[var(--text-muted)]">
                  {group.label}
                </div>
                <div className="space-y-0.5">
                  {group.items.map((item) => {
                    const isSelected = item.id === selectedMeetingId;
                    const isRec = item.id === recordingMeetingId;
                    return (
                      <button
                        key={item.id}
                        type="button"
                        onClick={() => {
                          onSelectMeeting(item.id);
                          onCloseMobile?.();
                        }}
                        className={`cn-transition block w-full rounded-lg px-2.5 py-2 text-left cursor-pointer ${
                          isSelected
                            ? "bg-[var(--bg-surface)] text-[var(--text-primary)] shadow-[0_1px_2px_rgba(0,0,0,0.04)] ring-1 ring-[var(--border)]"
                            : "text-[var(--text-primary)] hover:bg-[var(--bg-subtle)]"
                        }`}
                      >
                        <div className="flex items-center justify-between gap-2">
                          <span className="truncate text-scale-sm font-medium">
                            {item.title || t.untitled}
                          </span>
                          {isRec && (
                            <span
                              className="h-2 w-2 shrink-0 rounded-full bg-[var(--recording)]"
                              title={t.recordingNow}
                            />
                          )}
                        </div>
                        <div className="mt-0.5 flex items-center gap-1.5 text-scale-sm text-[var(--text-muted)] tabular-nums truncate">
                          <span>{platformLabel(item.platform, locale)}</span>
                          {item.durationSecs > 0 && (
                            <>
                              <span>·</span>
                              <span>{formatDurationShort(item.durationSecs)}</span>
                            </>
                          )}
                          {item.speakerCount > 1 && (
                            <>
                              <span>·</span>
                              <span>{t.voicesCount(item.speakerCount)}</span>
                            </>
                          )}
                        </div>
                      </button>
                    );
                  })}
                </div>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* Bottom local status bar */}
      <div className="flex items-center justify-between border-t border-[var(--border)] px-3 py-2.5">
        <button
          type="button"
          onClick={onOpenSettings}
          className="cn-transition flex items-center gap-2 rounded-md px-2 py-1 text-scale-sm text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)] cursor-pointer"
          title={t.settingsTooltip}
        >
          <span
            className="h-2 w-2 rounded-full"
            style={{
              backgroundColor: whisperReady ? "var(--accent)" : "#D97706",
            }}
          />
          <Mic className="h-3.5 w-3.5" />
          <span>{whisperReady ? t.localReady : t.missingWhisper}</span>
        </button>

        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={onToggleTheme}
            aria-label={t.toggleTheme}
            title={theme === "dark" ? t.switchToLight : t.switchToDark}
            className="cn-transition rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)] cursor-pointer"
          >
            {theme === "dark" ? (
              <Sun className="h-4 w-4" />
            ) : (
              <Moon className="h-4 w-4" />
            )}
          </button>
          <button
            type="button"
            onClick={onOpenSettings}
            aria-label={t.settings}
            title={t.settings}
            className="cn-transition rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)] cursor-pointer"
          >
            <Settings className="h-4 w-4" />
          </button>
        </div>
      </div>
    </aside>
  );
};
