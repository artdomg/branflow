import React from "react";
import { Check } from "lucide-react";
import { useI18n } from "../lib/i18n";

interface MarkdownViewProps {
  content: string;
  onToggleCheckbox?: (lineIndex: number) => void;
}

function renderInline(text: string): React.ReactNode[] {
  const parts: React.ReactNode[] = [];
  const regex = /(\*\*[^*]+\*\*|`[^`]+`)/g;
  let lastIndex = 0;
  let match: RegExpExecArray | null;
  let key = 0;

  while ((match = regex.exec(text)) !== null) {
    if (match.index > lastIndex) {
      parts.push(text.slice(lastIndex, match.index));
    }
    const token = match[0];
    if (token.startsWith("**") && token.endsWith("**")) {
      parts.push(
        <strong key={key++} className="font-semibold text-[var(--text-primary)]">
          {token.slice(2, -2)}
        </strong>
      );
    } else if (token.startsWith("`") && token.endsWith("`")) {
      parts.push(
        <span
          key={key++}
          className="rounded bg-[var(--bg-subtle)] px-1.5 py-0.5 text-scale-sm text-[var(--text-primary)]"
        >
          {token.slice(1, -1)}
        </span>
      );
    }
    lastIndex = match.index + token.length;
  }

  if (lastIndex < text.length) {
    parts.push(text.slice(lastIndex));
  }

  return parts;
}

export const MarkdownView: React.FC<MarkdownViewProps> = ({
  content,
  onToggleCheckbox,
}) => {
  const { t } = useI18n();
  const lines = content.split("\n");

  return (
    <div className="space-y-2.5 text-scale-body text-[var(--text-primary)]">
      {lines.map((rawLine, idx) => {
        const line = rawLine.trimEnd();
        const trimmed = line.trim();

        if (!trimmed) {
          return <div key={idx} className="h-2" />;
        }

        if (trimmed.startsWith("## ")) {
          return (
            <h2
              key={idx}
              className="pt-4 first:pt-0 text-scale-heading font-semibold tracking-[-0.015em] text-[var(--text-primary)]"
            >
              {trimmed.slice(3)}
            </h2>
          );
        }

        if (trimmed.startsWith("### ")) {
          return (
            <h3
              key={idx}
              className="pt-2 text-scale-body font-semibold text-[var(--text-primary)]"
            >
              {trimmed.slice(4)}
            </h3>
          );
        }

        // Interactive task checkbox: - [ ] or - [x]
        const taskMatch = line.match(/^(\s*)[-*•]\s+\[([ xX])\]\s+(.*)$/);
        if (taskMatch) {
          const checked = taskMatch[2].toLowerCase() === "x";
          const taskText = taskMatch[3];
          return (
            <div key={idx} className="flex items-start gap-2.5 pl-0.5">
              <button
                type="button"
                onClick={() => onToggleCheckbox?.(idx)}
                aria-label={checked ? t.markPending : t.markDone}
                className="cn-transition mt-1 flex h-[18px] w-[18px] shrink-0 items-center justify-center rounded border cursor-pointer"
                style={{
                  borderColor: checked ? "var(--accent)" : "var(--border-strong)",
                  backgroundColor: checked ? "var(--accent)" : "transparent",
                  color: checked ? "var(--accent-ink)" : "transparent",
                }}
              >
                <Check className="h-3 w-3 stroke-[2.5]" />
              </button>
              <span
                className={
                  checked
                    ? "line-through text-[var(--text-muted)]"
                    : "text-[var(--text-primary)]"
                }
              >
                {renderInline(taskText)}
              </span>
            </div>
          );
        }

        // Nested bullet
        const nestedBullet = line.match(/^\s{2,}[-*•]\s+(.*)$/);
        if (nestedBullet) {
          return (
            <div
              key={idx}
              className="flex items-start gap-2.5 pl-6 text-[var(--text-secondary)]"
            >
              <span className="mt-[10px] h-1.5 w-1.5 shrink-0 rounded-full bg-[var(--border-strong)]" />
              <span>{renderInline(nestedBullet[1])}</span>
            </div>
          );
        }

        // Top-level bullet
        const bulletMatch = trimmed.match(/^[-*•]\s+(.*)$/);
        if (bulletMatch) {
          return (
            <div key={idx} className="flex items-start gap-2.5 pl-1">
              <span className="mt-[10px] h-1.5 w-1.5 shrink-0 rounded-full bg-[var(--text-muted)]" />
              <span>{renderInline(bulletMatch[1])}</span>
            </div>
          );
        }

        // Blockquote
        if (trimmed.startsWith("> ")) {
          return (
            <blockquote
              key={idx}
              className="border-l-2 border-[var(--accent)] pl-3.5 text-[var(--text-secondary)] italic"
            >
              {renderInline(trimmed.slice(2))}
            </blockquote>
          );
        }

        return (
          <p key={idx} className="text-[var(--text-primary)]">
            {renderInline(trimmed)}
          </p>
        );
      })}
    </div>
  );
};
