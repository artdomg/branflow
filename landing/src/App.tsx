import React, { useEffect, useState } from "react";
import { Download } from "lucide-react";
import { AcousticCanvas } from "./components/AcousticCanvas";
import { HeroWorkbench } from "./components/HeroWorkbench";
import {
  AiCliSelectorStage,
  CalendarPromptPreview,
  DialogueSplitStage,
  RoomVoiceStage,
} from "./components/InteractiveStages";

const REPO_URL = "https://github.com/artdomg/branflow";
const DOWNLOAD_URL = "https://github.com/artdomg/branflow/releases/latest";

const GitHubIcon: React.FC<{ className?: string }> = ({ className = "h-4 w-4" }) => (
  <svg
    viewBox="0 0 24 24"
    fill="currentColor"
    aria-hidden="true"
    className={`shrink-0 ${className}`}
  >
    <path d="M12 .5C5.649.5.5 5.649.5 12c0 5.084 3.292 9.397 7.861 10.919.575.106.785-.25.785-.555 0-.273-.01-1-.015-1.962-3.197.694-3.872-1.541-3.872-1.541-.523-1.328-1.277-1.682-1.277-1.682-1.044-.714.079-.699.079-.699 1.154.081 1.762 1.185 1.762 1.185 1.026 1.758 2.692 1.25 3.348.956.104-.743.402-1.25.73-1.538-2.552-.29-5.236-1.276-5.236-5.679 0-1.254.448-2.28 1.184-3.084-.119-.29-.513-1.459.112-3.042 0 0 .966-.309 3.164 1.178a11.01 11.01 0 0 1 2.88-.387c.977.005 1.961.132 2.88.387 2.196-1.487 3.161-1.178 3.161-1.178.627 1.583.233 2.752.114 3.042.738.804 1.182 1.83 1.182 3.084 0 4.414-2.688 5.386-5.249 5.67.413.356.781 1.057.781 2.13 0 1.538-.014 2.779-.014 3.157 0 .308.207.667.791.554C20.213 21.392 23.5 17.082 23.5 12 23.5 5.649 18.351.5 12 .5Z" />
  </svg>
);

const BrandMark: React.FC<{ tone?: "dark" | "light"; className?: string }> = ({
  tone = "dark",
  className = "h-7 w-7",
}) => {
  const primary = tone === "dark" ? "#F8FAFC" : "#0B1120";
  return (
    <svg
      viewBox="0 0 64 64"
      fill="none"
      aria-hidden="true"
      className={`shrink-0 ${className}`}
    >
      <path
        d="M30.05 5.13L30.05 21.6L7.82 41.05Q4.5 43.96 4.5 39.55L4.5 22.99Q4.5 20 7.08 18.5Z"
        fill={primary}
      />
      <path
        d="M30.05 58.87L8.03 46.05L21.13 34.59L30.05 42.4Z"
        fill={primary}
      />
      <path
        d="M33.95 58.87L33.95 42.4L56.18 22.95Q59.5 20.04 59.5 24.45L59.5 41.01Q59.5 44 56.92 45.5Z"
        fill={primary}
      />
      <path
        d="M33.95 5.13L55.97 17.95L42.87 29.41L33.95 21.6Z"
        fill="#2563EB"
      />
    </svg>
  );
};

export function App() {
  const [scrolled, setScrolled] = useState(false);

  useEffect(() => {
    const onScroll = () => setScrolled(window.scrollY > 24);
    onScroll();
    window.addEventListener("scroll", onScroll, { passive: true });
    return () => window.removeEventListener("scroll", onScroll);
  }, []);

  return (
    <div className="min-h-screen w-full overflow-x-hidden">
      {/* Single-line header: borderless over hero at y = 0, crisp separation on scroll */}
      <header
        className={`bf-transition fixed inset-x-0 top-0 z-40 ${
          scrolled
            ? "border-b border-[var(--border-dark)] bg-[var(--bg-dark)]/90 backdrop-blur-md"
            : "border-b border-transparent bg-transparent"
        }`}
      >
        <div className="mx-auto flex max-w-[1200px] items-center justify-between gap-4 px-5 py-4 sm:px-8">
          <a
            href="#top"
            className="inline-flex items-center gap-2.5 text-[var(--dark-primary)] no-underline"
          >
            <BrandMark />
            <span className="font-display text-[1.375rem] font-bold tracking-[-0.03em]">
              BranFlow
            </span>
          </a>

          <nav
            aria-label="Primary navigation"
            className="flex items-center gap-5 sm:gap-7 type-sm"
          >
            <a
              href="#transcription"
              className="bf-transition hidden md:inline font-medium text-[var(--dark-secondary)] hover:text-[var(--dark-primary)] no-underline"
            >
              Transcription
            </a>
            <a
              href="#tickets"
              className="bf-transition hidden md:inline font-medium text-[var(--dark-secondary)] hover:text-[var(--dark-primary)] no-underline"
            >
              Tickets
            </a>
            <a
              href="#local-ai"
              className="bf-transition hidden sm:inline font-medium text-[var(--dark-secondary)] hover:text-[var(--dark-primary)] no-underline"
            >
              Local AI
            </a>
            <a
              href={REPO_URL}
              target="_blank"
              rel="noreferrer"
              className="bf-transition inline-flex items-center gap-2 whitespace-nowrap rounded-lg bg-[var(--accent)] px-3.5 py-1.5 font-medium text-white hover:bg-[var(--accent-hover)] no-underline"
            >
              <GitHubIcon className="h-4 w-4" />
              <span>GitHub</span>
            </a>
          </nav>
        </div>
      </header>

      <main id="top">
        {/* Opening Hero: Full-bleed Midnight Cobalt Studio Canvas + Monumental Type + Wide Interactive Workbench */}
        <section className="relative overflow-hidden bg-[var(--bg-dark)] pb-16 pt-28 sm:pb-24 sm:pt-32">
          <AcousticCanvas />

          <div className="relative z-10 mx-auto max-w-[1200px] px-5 sm:px-8">
            <div className="mx-auto max-w-[920px] text-center">
              <h1
                className="bf-enter font-display font-bold tracking-[-0.04em] text-[var(--dark-primary)]"
                style={{
                  fontSize: "clamp(2.75rem, 6.4vw, 5.25rem)",
                  lineHeight: 0.98,
                }}
              >
                Turn live calls into clear notes and shipped tickets.
              </h1>

              <p className="bf-enter-delay-1 mx-auto mt-6 max-w-[56ch] type-body text-[var(--dark-secondary)]">
                Capture meetings privately on your Mac, transcribe offline with
                speaker separation, and turn spoken commitments into GitHub and
                Linear issues.
              </p>

              <div className="bf-enter-delay-2 mt-8 flex flex-wrap items-center justify-center gap-3">
                <a
                  href={DOWNLOAD_URL}
                  target="_blank"
                  rel="noreferrer"
                  className="bf-transition inline-flex items-center gap-2.5 rounded-xl bg-[var(--accent)] px-6 py-3 type-body font-medium text-white hover:bg-[var(--accent-hover)] no-underline"
                >
                  <Download className="h-[18px] w-[18px]" />
                  <span>Download for macOS</span>
                </a>
                <a
                  href={REPO_URL}
                  target="_blank"
                  rel="noreferrer"
                  className="bf-transition inline-flex items-center gap-2.5 rounded-xl border border-[var(--border-dark-strong)] bg-[var(--bg-dark-surface)]/80 px-5 py-3 type-body font-medium text-[var(--dark-primary)] hover:border-[var(--accent-bright)] hover:bg-[var(--bg-dark-elevated)] no-underline"
                >
                  <GitHubIcon className="h-[18px] w-[18px]" />
                  <span>GitHub</span>
                </a>
              </div>
            </div>

            {/* Wide Interactive Product Workbench visible above the fold */}
            <div className="bf-enter-delay-2 mt-12 sm:mt-14">
              <HeroWorkbench />
            </div>
          </div>
        </section>

        {/* Chapter 2: Sunlit Daylight Gallery — Private Audio, Room Voice Filter & Lossless Cleanup */}
        <section
          id="transcription"
          className="bg-[var(--bg-light)] py-20 sm:py-28"
        >
          <div className="mx-auto grid max-w-[1200px] grid-cols-1 items-center gap-12 px-5 sm:px-8 lg:grid-cols-12">
            <div className="lg:col-span-5 space-y-4">
              <h2 className="type-heading font-bold text-[var(--ink-primary)]">
                Only your voice, even in a noisy room.
              </h2>
              <p className="max-w-[54ch] type-body text-[var(--ink-secondary)]">
                BranFlow listens directly to your microphone and call audio on
                macOS, transcribes offline on Apple Silicon, and separates
                speakers automatically without extra audio drivers.
              </p>
              <ul className="space-y-2.5 pt-2 type-body text-[var(--ink-secondary)]">
                <li>
                  <strong className="font-semibold text-[var(--ink-primary)]">
                    Personal voiceprint filter:
                  </strong>{" "}
                  Calibrate your voice in six seconds so nearby conversations in
                  the room are ignored while you are muted on Zoom or Meet.
                </li>
                <li>
                  <strong className="font-semibold text-[var(--ink-primary)]">
                    Lossless AI cleanup:
                  </strong>{" "}
                  Repair phonetic errors and jargon with your custom glossary,
                  compare changes inline, and restore any original turn.
                </li>
                <li>
                  <strong className="font-semibold text-[var(--ink-primary)]">
                    Independent mic mute:
                  </strong>{" "}
                  Silence your microphone with a shortcut while remote call
                  audio keeps transcribing.
                </li>
              </ul>
            </div>

            <div className="lg:col-span-7">
              <RoomVoiceStage />
            </div>
          </div>
        </section>

        {/* Chapter 3: Cool Architectural Slate — Conversation Splitting, Bulk Actions & Per-Call Project Binding */}
        <section
          id="tickets"
          className="border-y border-[var(--border-light)] bg-[var(--bg-light-alt)] py-20 sm:py-28"
        >
          <div className="mx-auto grid max-w-[1200px] grid-cols-1 items-center gap-12 px-5 sm:px-8 lg:grid-cols-12">
            <div className="order-2 lg:order-1 lg:col-span-7">
              <DialogueSplitStage />
            </div>

            <div className="order-1 lg:order-2 lg:col-span-5 space-y-4">
              <h2 className="type-heading font-bold text-[var(--ink-primary)]">
                Split messy discussions into atomic tickets.
              </h2>
              <p className="max-w-[54ch] type-body text-[var(--ink-secondary)]">
                When a call ends, BranFlow surfaces clean next steps immediately.
                It reads the full conversation to separate multi-task turns into
                individual action items and merge related chatter into one clear
                deliverable.
              </p>
              <ul className="space-y-2.5 pt-2 type-body text-[var(--ink-secondary)]">
                <li>
                  <strong className="font-semibold text-[var(--ink-primary)]">
                    Bulk triage in seconds:
                  </strong>{" "}
                  Select multiple items to approve, assign speakers, set
                  priority, tag, merge, delete, or publish a batch of tickets at
                  once.
                </li>
                <li>
                  <strong className="font-semibold text-[var(--ink-primary)]">
                    Per-conversation destinations:
                  </strong>{" "}
                  Link every call to any GitHub repository or Linear team using
                  your local CLIs and MCP servers with zero manual tokens.
                </li>
              </ul>
            </div>
          </div>
        </section>

        {/* Chapter 4: Midnight Studio — Local AI CLIs + Menu Bar Calendar Companion */}
        <section
          id="local-ai"
          className="bg-[var(--bg-dark)] py-20 sm:py-28 text-[var(--dark-primary)]"
        >
          <div className="mx-auto grid max-w-[1200px] grid-cols-1 gap-14 px-5 sm:px-8 lg:grid-cols-2 lg:gap-0 lg:divide-x lg:divide-[var(--border-dark)]">
            <div className="lg:pr-12">
              <h2 className="type-heading font-bold text-[var(--dark-primary)]">
                Powered by the AI CLIs already on your Mac.
              </h2>
              <p className="mt-3 max-w-[54ch] type-body text-[var(--dark-secondary)]">
                Configure custom paths, models, and flags, then run a live
                health check directly inside Settings. Prefer pure offline
                inference? Switch to Ollama or the built-in local engine anytime.
              </p>
              <AiCliSelectorStage />
            </div>

            <div className="lg:pl-12">
              <h2 className="type-heading font-bold text-[var(--dark-primary)]">
                Quiet in your menu bar until your next meeting.
              </h2>
              <p className="mt-3 max-w-[54ch] type-body text-[var(--dark-secondary)]">
                Closing the window hides BranFlow to the macOS menu bar while
                calendar monitoring stays active. Right before a scheduled call,
                a compact floating prompt appears and dismisses itself if
                unanswered.
              </p>
              <CalendarPromptPreview />
            </div>
          </div>
        </section>

        {/* Chapter 5: Focused Typographic Privacy Closing & Primary CTA */}
        <section className="bg-[var(--bg-light)] py-24 sm:py-32">
          <div className="mx-auto max-w-[780px] px-5 text-center sm:px-8">
            <h2 className="type-heading font-bold text-[var(--ink-primary)]">
              Private by architecture. Open source on GitHub.
            </h2>
            <p className="mx-auto mt-4 max-w-[56ch] type-body text-[var(--ink-secondary)]">
              Your audio, transcripts, voiceprints, and notes stay locally on
              your Mac with instant search, light and dark themes, and full
              English and Spanish localization.
            </p>
            <div className="mt-8 flex flex-wrap items-center justify-center gap-3">
              <a
                href={DOWNLOAD_URL}
                target="_blank"
                rel="noreferrer"
                className="bf-transition inline-flex items-center gap-2.5 rounded-xl bg-[var(--ink-primary)] px-6 py-3 type-body font-medium text-white hover:bg-[var(--accent)] no-underline"
              >
                <Download className="h-[18px] w-[18px]" />
                <span>Download for macOS</span>
              </a>
              <a
                href={REPO_URL}
                target="_blank"
                rel="noreferrer"
                className="bf-transition inline-flex items-center gap-2.5 rounded-xl border border-[var(--border-light-strong)] bg-[var(--bg-light)] px-5 py-3 type-body font-medium text-[var(--ink-primary)] hover:border-[var(--ink-primary)] no-underline"
              >
                <GitHubIcon className="h-[18px] w-[18px]" />
                <span>GitHub</span>
              </a>
            </div>
          </div>
        </section>
      </main>

      {/* Clean Single-Row Footer */}
      <footer className="border-t border-[var(--border-light)] bg-[var(--bg-light)]">
        <div className="mx-auto flex max-w-[1200px] flex-wrap items-center justify-between gap-4 px-5 py-7 sm:px-8 type-sm text-[var(--ink-secondary)]">
          <div className="flex items-center gap-2.5">
            <BrandMark tone="light" className="h-6 w-6" />
            <span className="font-display font-bold text-[var(--ink-primary)]">
              BranFlow
            </span>
            <span className="text-[var(--border-light-strong)]">·</span>
            <span>macOS 14.2+ for Apple Silicon</span>
          </div>

          <div className="flex items-center gap-6">
            <a
              href={REPO_URL}
              target="_blank"
              rel="noreferrer"
              className="bf-transition hover:text-[var(--ink-primary)] no-underline"
            >
              GitHub Repository
            </a>
            <a
              href={`${REPO_URL}/blob/main/SPECS.md`}
              target="_blank"
              rel="noreferrer"
              className="bf-transition hover:text-[var(--ink-primary)] no-underline"
            >
              Specifications
            </a>
            <a
              href={`${REPO_URL}/blob/main/README.md`}
              target="_blank"
              rel="noreferrer"
              className="bf-transition hover:text-[var(--ink-primary)] no-underline"
            >
              Documentation
            </a>
          </div>
        </div>
      </footer>
    </div>
  );
}

export default App;
