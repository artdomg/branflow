import React, { useState } from "react";
import {
  Check,
  FolderGit2,
  GitMerge,
  Mic,
  Quote,
  RotateCcw,
  Scissors,
  Sparkles,
  Ticket,
  Volume2,
} from "lucide-react";

type WorkbenchTab = "enhanced" | "actions" | "diff";

interface DemoTurn {
  id: string;
  speaker: string;
  initials: string;
  color: string;
  time: string;
  source: "mic" | "system";
  cleaned: string;
  original: string;
  edited?: boolean;
}

const DEMO_TURNS: DemoTurn[] = [
  {
    id: "t1",
    speaker: "You",
    initials: "YO",
    color: "#2563EB",
    time: "00:14",
    source: "mic",
    cleaned:
      "Let's lock the release checklist today. I'll patch the webhook retry queue before noon.",
    original:
      "Lets lock the release check list today. I'll patch the web hook re-try cue before noon.",
    edited: true,
  },
  {
    id: "t2",
    speaker: "Sofia",
    initials: "SO",
    color: "#0EA5E9",
    time: "00:31",
    source: "system",
    cleaned:
      "Sounds good. I'll review the onboarding copy and open the release PR in BranFlow right after lunch.",
    original:
      "Sounds good. I'll review the onboarding copy and open the release PR in BranFlow right after lunch.",
  },
  {
    id: "t3",
    speaker: "Mateo",
    initials: "MA",
    color: "#D97706",
    time: "00:49",
    source: "system",
    cleaned:
      "I can wire the Linear MCP defaults and test calendar reminders on macOS 15 before Thursday's demo.",
    original:
      "I can wire the linear mcp defaults and test calendar reminders on mac os 15 before thursdays demo.",
    edited: true,
  },
];

interface DemoAction {
  id: string;
  title: string;
  assignee: string;
  priority: string;
  turnId: string;
  quote: string;
  ticket?: string;
}

const INITIAL_ACTIONS: DemoAction[] = [
  {
    id: "a1",
    title: "Patch webhook retry queue before release",
    assignee: "You",
    priority: "High",
    turnId: "t1",
    quote: "[00:14] You: I'll patch the webhook retry queue before noon.",
  },
  {
    id: "a2",
    title: "Review onboarding copy and open release PR",
    assignee: "Sofia",
    priority: "Medium",
    turnId: "t2",
    quote: "[00:31] Sofia: I'll review the onboarding copy and open the release PR.",
  },
  {
    id: "a3",
    title: "Verify Linear MCP defaults and macOS 15 calendar prompts",
    assignee: "Mateo",
    priority: "Medium",
    turnId: "t3",
    quote: "[00:49] Mateo: I can wire the Linear MCP defaults and test calendar reminders.",
  },
];

export const HeroWorkbench: React.FC = () => {
  const [tab, setTab] = useState<WorkbenchTab>("actions");
  const [selectedIds, setSelectedIds] = useState<string[]>(["a1", "a2"]);
  const [highlightedTurnId, setHighlightedTurnId] = useState<string | null>("t1");
  const [shippedIds, setShippedIds] = useState<Record<string, string>>({});
  const [destination, setDestination] = useState<"github" | "linear">("github");
  const [diffMode, setDiffMode] = useState<"compare" | "cleaned" | "original">("compare");

  const toggleSelect = (id: string) => {
    setSelectedIds((prev) =>
      prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]
    );
  };

  const handleShipSelected = () => {
    const next = { ...shippedIds };
    selectedIds.forEach((id, idx) => {
      if (!next[id]) {
        next[id] =
          destination === "github"
            ? `#${142 + idx}`
            : `ENG-${84 + idx}`;
      }
    });
    setShippedIds(next);
    setSelectedIds([]);
  };

  return (
    <div
      className="mx-auto w-full max-w-[1120px] overflow-hidden rounded-2xl border border-[var(--border-dark-strong)] bg-[var(--bg-dark-surface)] text-left"
      style={{
        boxShadow:
          "0 28px 80px rgba(0, 0, 0, 0.55), 0 0 0 1px rgba(255, 255, 255, 0.04)",
      }}
    >
      {/* macOS Window Bar + Interactive View Switcher */}
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-[var(--border-dark)] bg-[var(--bg-dark)]/80 px-4 py-3">
        <div className="flex items-center gap-3">
          <div className="flex items-center gap-1.5" aria-hidden="true">
            <span className="h-2.5 w-2.5 rounded-full bg-[#334155]" />
            <span className="h-2.5 w-2.5 rounded-full bg-[#334155]" />
            <span className="h-2.5 w-2.5 rounded-full bg-[#334155]" />
          </div>
          <span className="type-sm font-medium text-[var(--dark-secondary)]">
            Product Launch Sync
          </span>
        </div>

        <div
          role="tablist"
          aria-label="Workspace preview tabs"
          className="inline-flex w-full sm:w-auto justify-between sm:justify-start rounded-lg bg-[var(--bg-dark-elevated)] p-0.5 type-sm"
        >
          {(
            [
              ["enhanced", "Enhanced notes", "Notes"],
              ["actions", "Action items (3)", "Actions (3)"],
              ["diff", "Transcript compare", "Compare"],
            ] as [WorkbenchTab, string, string][]
          ).map(([id, fullLabel, compactLabel]) => (
            <button
              key={id}
              type="button"
              role="tab"
              aria-selected={tab === id}
              onClick={() => setTab(id)}
              className={`bf-transition flex-1 sm:flex-none whitespace-nowrap rounded-md px-2.5 sm:px-3 py-1 font-medium cursor-pointer ${
                tab === id
                  ? "bg-[var(--accent)] text-white"
                  : "text-[var(--dark-secondary)] hover:text-[var(--dark-primary)]"
              }`}
            >
              <span className="hidden sm:inline">{fullLabel}</span>
              <span className="sm:hidden">{compactLabel}</span>
            </button>
          ))}
        </div>

        <div className="hidden sm:flex items-center gap-2 type-sm text-[var(--dark-muted)]">
          <FolderGit2 className="h-4 w-4 text-[var(--accent-bright)]" />
          <span>
            {destination === "github"
              ? "GitHub · artdomg/branflow"
              : "Linear · Engineering"}
          </span>
        </div>
      </div>

      {/* Main Split Preview: Center Document / Triage + Right Attributed Transcript */}
      <div className="grid grid-cols-1 lg:grid-cols-12">
        {/* Left/Center Interactive Panel */}
        <div className="lg:col-span-7 p-5 sm:p-6 border-b lg:border-b-0 lg:border-r border-[var(--border-dark)]">
          {tab === "enhanced" && (
            <div className="space-y-4">
              <div>
                <h3 className="type-heading font-semibold text-[var(--dark-primary)]">
                  Product Launch Sync
                </h3>
                <p className="mt-1 type-sm text-[var(--dark-muted)] tabular-nums">
                  Today, 14:00 · Google Meet · 18 min · You, Sofia, Mateo
                </p>
              </div>

              <div className="space-y-3 border-t border-[var(--border-dark)] pt-4 type-body text-[var(--dark-secondary)]">
                <p>
                  The team aligned on shipping the macOS release checklist ahead of
                  Thursday's demo, prioritizing webhook retry reliability and
                  onboarding clarity.
                </p>
                <ul className="space-y-2 pl-5 list-disc">
                  <li>
                    <strong className="font-medium text-[var(--dark-primary)]">
                      Webhook retries:
                    </strong>{" "}
                    You will patch the queue retry backoff before noon.
                  </li>
                  <li>
                    <strong className="font-medium text-[var(--dark-primary)]">
                      Release PR:
                    </strong>{" "}
                    Sofia will finalize onboarding copy and open the PR after lunch.
                  </li>
                  <li>
                    <strong className="font-medium text-[var(--dark-primary)]">
                      Calendar prompts:
                    </strong>{" "}
                    Mateo will verify Linear MCP defaults and macOS 15 alerts.
                  </li>
                </ul>
              </div>
            </div>
          )}

          {tab === "actions" && (
            <div className="space-y-4">
              {/* Destination Switch + Bulk Bar */}
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="inline-flex rounded-lg bg-[var(--bg-dark-elevated)] p-0.5 type-sm">
                  {(
                    [
                      ["github", "GitHub CLI"],
                      ["linear", "Linear MCP"],
                    ] as const
                  ).map(([dest, label]) => (
                    <button
                      key={dest}
                      type="button"
                      onClick={() => setDestination(dest)}
                      className={`bf-transition rounded-md px-2.5 py-1 font-medium cursor-pointer ${
                        destination === dest
                          ? "bg-[var(--bg-dark-surface)] text-[var(--dark-primary)]"
                          : "text-[var(--dark-muted)] hover:text-[var(--dark-primary)]"
                      }`}
                    >
                      {label}
                    </button>
                  ))}
                </div>

                {selectedIds.length > 0 && (
                  <div className="flex items-center gap-2">
                    <span className="type-sm font-medium text-[var(--accent-bright)] tabular-nums">
                      {selectedIds.length} selected
                    </span>
                    <button
                      type="button"
                      onClick={handleShipSelected}
                      className="bf-transition inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 type-sm font-medium text-white hover:bg-[var(--accent-hover)] cursor-pointer"
                    >
                      <Ticket className="h-3.5 w-3.5" />
                      <span>
                        Create {selectedIds.length}{" "}
                        {selectedIds.length === 1 ? "ticket" : "tickets"}
                      </span>
                    </button>
                  </div>
                )}
              </div>

              {/* Action Item Rows */}
              <div className="space-y-1.5 border-t border-[var(--border-dark)] pt-3">
                {INITIAL_ACTIONS.map((item) => {
                  const checked = selectedIds.includes(item.id);
                  const shipped = shippedIds[item.id];
                  return (
                    <div
                      key={item.id}
                      className={`bf-transition rounded-xl border px-3 py-3 space-y-2 ${
                        checked
                          ? "border-[var(--accent)]/35 bg-[var(--accent-dark-soft)]"
                          : "border-transparent hover:bg-[var(--bg-dark-elevated)]/50"
                      }`}
                    >
                      <div className="flex items-start gap-3">
                        <button
                          type="button"
                          disabled={Boolean(shipped)}
                          onClick={() => toggleSelect(item.id)}
                          aria-label={`Select ${item.title}`}
                          className="bf-transition mt-1 flex h-[18px] w-[18px] shrink-0 items-center justify-center rounded border cursor-pointer disabled:opacity-50"
                          style={{
                            borderColor:
                              checked || shipped
                                ? "var(--accent-bright)"
                                : "var(--border-dark-strong)",
                            backgroundColor:
                              checked || shipped ? "var(--accent)" : "transparent",
                            color: checked || shipped ? "#ffffff" : "transparent",
                          }}
                        >
                          <Check className="h-3 w-3 stroke-[2.5]" />
                        </button>

                        <div className="min-w-0 flex-1">
                          <div className="flex flex-wrap items-center justify-between gap-2">
                            <span className="type-body font-medium text-[var(--dark-primary)]">
                              {item.title}
                            </span>
                            {shipped && (
                              <span className="type-sm font-medium text-[var(--ok-bright)] tabular-nums">
                                {destination === "github" ? "GitHub" : "Linear"}{" "}
                                {shipped}
                              </span>
                            )}
                          </div>

                          <button
                            type="button"
                            onClick={() => setHighlightedTurnId(item.turnId)}
                            className="bf-transition mt-1 flex w-full min-w-0 max-w-full items-center gap-1.5 overflow-hidden text-left type-sm text-[var(--dark-muted)] hover:text-[var(--accent-bright)] cursor-pointer"
                          >
                            <Quote className="h-3.5 w-3.5 shrink-0" />
                            <span className="min-w-0 truncate">{item.quote}</span>
                          </button>

                          <div className="mt-2 flex flex-wrap items-center gap-x-2.5 gap-y-1 type-sm text-[var(--dark-secondary)]">
                            <span>{item.assignee}</span>
                            <span className="text-[var(--dark-muted)]/60">·</span>
                            <span>{item.priority}</span>
                            <span className="text-[var(--dark-muted)]/60">·</span>
                            <span className="inline-flex items-center gap-1 text-[var(--dark-muted)]">
                              <Scissors className="h-3 w-3" /> Split
                            </span>
                            <span className="inline-flex items-center gap-1 text-[var(--dark-muted)]">
                              <GitMerge className="h-3 w-3" /> Merge
                            </span>
                          </div>
                        </div>
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>
          )}

          {tab === "diff" && (
            <div className="space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="inline-flex rounded-lg bg-[var(--bg-dark-elevated)] p-0.5 type-sm">
                  {(
                    [
                      ["cleaned", "Cleaned"],
                      ["compare", "Compare"],
                      ["original", "Original"],
                    ] as const
                  ).map(([m, label]) => (
                    <button
                      key={m}
                      type="button"
                      onClick={() => setDiffMode(m)}
                      className={`bf-transition rounded-md px-2.5 py-1 font-medium cursor-pointer ${
                        diffMode === m
                          ? "bg-[var(--bg-dark-surface)] text-[var(--dark-primary)]"
                          : "text-[var(--dark-muted)] hover:text-[var(--dark-primary)]"
                      }`}
                    >
                      {label}
                    </button>
                  ))}
                </div>
                <span className="inline-flex items-center gap-1.5 type-sm text-[var(--dark-muted)]">
                  <Sparkles className="h-3.5 w-3.5 text-[var(--accent-bright)]" />
                  Original text preserved
                </span>
              </div>

              <div className="space-y-3 border-t border-[var(--border-dark)] pt-4">
                {DEMO_TURNS.filter((t) => t.edited).map((turn) => (
                  <div key={turn.id} className="space-y-1.5">
                    <div className="flex items-center justify-between type-sm">
                      <span className="font-medium text-[var(--dark-primary)]">
                        {turn.speaker}{" "}
                        <span className="font-normal text-[var(--dark-muted)] tabular-nums">
                          {turn.time}
                        </span>
                      </span>
                      <span className="inline-flex items-center gap-1 text-[var(--accent-bright)]">
                        <RotateCcw className="h-3 w-3" />
                        Restore turn
                      </span>
                    </div>
                    {diffMode === "compare" && (
                      <div className="space-y-1.5 type-sm">
                        <p className="rounded-lg bg-[var(--danger-soft)] px-3 py-1.5 text-[var(--dark-secondary)] line-through">
                          {turn.original}
                        </p>
                        <p className="rounded-lg bg-[var(--ok-soft)] px-3 py-1.5 text-[var(--dark-primary)]">
                          {turn.cleaned}
                        </p>
                      </div>
                    )}
                    {diffMode === "cleaned" && (
                      <p className="type-body text-[var(--dark-primary)]">
                        {turn.cleaned}
                      </p>
                    )}
                    {diffMode === "original" && (
                      <p className="type-body text-[var(--dark-secondary)]">
                        {turn.original}
                      </p>
                    )}
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>

        {/* Right Panel: Attributed Dual-Channel Transcript */}
        <div className="lg:col-span-5 bg-[var(--bg-dark)]/45 p-5 sm:p-6">
          <div className="flex items-center justify-between border-b border-[var(--border-dark)] pb-3">
            <span className="type-sm font-semibold text-[var(--dark-primary)]">
              Transcript
            </span>
            <span className="type-sm text-[var(--dark-muted)] tabular-nums">
              3 speakers · Local
            </span>
          </div>

          <div className="mt-4 space-y-4">
            {DEMO_TURNS.map((turn) => {
              const isHighlighted = highlightedTurnId === turn.id;
              return (
                <div
                  key={turn.id}
                  onClick={() => setHighlightedTurnId(turn.id)}
                  className={`bf-transition -mx-2.5 rounded-xl px-2.5 py-2 cursor-pointer ${
                    isHighlighted
                      ? "bg-[var(--accent-dark-soft)]"
                      : "hover:bg-[var(--bg-dark-elevated)]/60"
                  }`}
                >
                  <div className="flex items-center gap-2 type-sm">
                    <span
                      className="flex h-7 w-7 shrink-0 items-center justify-center rounded-full text-[13px] font-semibold text-white"
                      style={{ backgroundColor: turn.color }}
                    >
                      {turn.initials}
                    </span>
                    <span className="font-semibold text-[var(--dark-primary)]">
                      {turn.speaker}
                    </span>
                    <span className="inline-flex items-center gap-1 text-[var(--dark-muted)] tabular-nums">
                      {turn.source === "mic" ? (
                        <Mic className="h-3 w-3" />
                      ) : (
                        <Volume2 className="h-3 w-3" />
                      )}
                      {turn.time}
                    </span>
                  </div>
                  <p className="mt-1.5 pl-9 type-sm text-[var(--dark-secondary)]">
                    {turn.cleaned}
                  </p>
                </div>
              );
            })}
          </div>
        </div>
      </div>
    </div>
  );
};
