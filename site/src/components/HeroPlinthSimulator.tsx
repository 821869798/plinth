"use client";

import {
  BoldIcon,
  BracesIcon,
  CalendarIcon,
  CheckIcon,
  CheckSquareIcon,
  ChevronDownIcon,
  ChevronLeftIcon,
  ChevronRightIcon,
  ChevronsUpDownIcon,
  Code2Icon,
  Columns2Icon,
  CopyIcon,
  EyeIcon,
  FileTextIcon,
  FilterIcon,
  FolderIcon,
  HighlighterIcon,
  InfoIcon,
  ItalicIcon,
  KeyboardIcon,
  Link2Icon,
  ListIcon,
  MinusIcon,
  MoonIcon,
  PaletteIcon,
  PanelLeftIcon,
  PlusIcon,
  SearchIcon,
  SettingsIcon,
  SparklesIcon,
  SunIcon,
  TerminalIcon,
  TypeIcon,
  XIcon,
} from "lucide-react";
import { Fragment, useEffect, useMemo, useRef, useState } from "react";
import type { AiSpan, Locale, SiteContent, VaultNote } from "@/lib/content";

interface HeroPlinthSimulatorProps {
  locale: Locale;
  ui: SiteContent["simulatorUi"];
}

const DEFAULT_W = 1096;
const DEFAULT_H = 664;
const MIN_W = 720;
const MIN_H = 500;
const MAX_H = 820;

type ViewLocation =
  | { kind: "home"; folder: string }
  | { kind: "note"; noteId: string };

type JsonViewMode = "graph" | "split" | "source";
type MdViewMode = "preview" | "split" | "source";
type SettingsTab = "appearance" | "editor" | "shortcuts" | "agent" | "about";

function cloneNotes(notes: VaultNote[]): VaultNote[] {
  return notes.map((n) => ({
    ...n,
    tags: [...n.tags],
    callout: n.callout ? { ...n.callout } : undefined,
    sections: n.sections.map((s) => ({
      ...s,
      aiSpans: s.aiSpans ? s.aiSpans.map((span) => ({ ...span })) : undefined,
    })),
    bullets: n.bullets ? [...n.bullets] : undefined,
    wikiLinks: n.wikiLinks.map((w) => ({ ...w })),
    mathFormula: n.mathFormula
      ? { equations: n.mathFormula.equations.map((e) => ({ ...e })) }
      : undefined,
    mermaidNodes: n.mermaidNodes ? [...n.mermaidNodes] : undefined,
    table: n.table
      ? { headers: [...n.table.headers], rows: n.table.rows.map((r) => [...r]) }
      : undefined,
    jsonHomeLines: n.jsonHomeLines ? n.jsonHomeLines.map((l) => ({ ...l })) : undefined,
    backlinks: n.backlinks.map((b) => ({ ...b })),
  }));
}

function sameLocation(a: ViewLocation, b: ViewLocation): boolean {
  if (a.kind !== b.kind) return false;
  if (a.kind === "home" && b.kind === "home") return a.folder === b.folder;
  if (a.kind === "note" && b.kind === "note") return a.noteId === b.noteId;
  return false;
}

/**
 * Mirrors Rust `AttributionMap::apply_edit`: finds the single edit range
 * `[prefix, oldEnd)` -> `[prefix, newEnd)` using UTF-16 code units matching JS string indices,
 * deleting/splitting any overlapped AI span so newly typed text becomes human-authored.
 */
function applyEditToAiSpans(
  oldText: string,
  newText: string,
  spans?: AiSpan[]
): AiSpan[] | undefined {
  if (!spans || spans.length === 0) return spans;
  let prefix = 0;
  const minLen = Math.min(oldText.length, newText.length);
  while (prefix < minLen && oldText[prefix] === newText[prefix]) {
    prefix += 1;
  }
  let oldEnd = oldText.length;
  let newEnd = newText.length;
  while (oldEnd > prefix && newEnd > prefix && oldText[oldEnd - 1] === newText[newEnd - 1]) {
    oldEnd -= 1;
    newEnd -= 1;
  }
  const delta = newText.length - oldText.length;
  const editStart = prefix;
  const next: AiSpan[] = [];

  for (const span of spans) {
    if (span.end <= editStart) {
      next.push({ ...span });
    } else if (span.start >= oldEnd) {
      next.push({ ...span, start: span.start + delta, end: span.end + delta });
    } else {
      if (span.start < editStart) {
        next.push({ ...span, start: span.start, end: editStart });
      }
      if (oldEnd < span.end) {
        const rightStart = newEnd;
        const rightEnd = span.end + delta;
        if (rightStart < rightEnd) {
          next.push({ ...span, start: rightStart, end: rightEnd });
        }
      }
    }
  }
  return next;
}

function buildPlainMarkdownSource(note: VaultNote): string {
  const parts: string[] = [];
  parts.push("---");
  if (note.topic) parts.push(`topic: ${note.topic}`);
  parts.push(`status: ${note.status}`);
  parts.push(`date: ${note.updatedAt}`);
  parts.push(`tags: [${note.tags.join(", ")}]`);
  parts.push(`reviewed: ${note.reviewed}`);
  parts.push("---");
  parts.push("");
  parts.push(`# ${note.title}`);

  if (note.callout) {
    parts.push("");
    parts.push(`> [!${note.callout.kind.toUpperCase()}]`);
    parts.push(
      `> ${note.callout.body}${note.callout.linkLabel ? `[[${note.callout.linkLabel}]].` : ""}`
    );
  }

  for (const sec of note.sections) {
    parts.push("");
    if (sec.heading) {
      parts.push(`## ${sec.heading}`);
      parts.push("");
    }
    parts.push(sec.body);
  }

  if (note.bullets && note.bullets.length > 0) {
    parts.push("");
    for (const b of note.bullets) {
      parts.push(`- ${b}`);
    }
  }

  if (note.table) {
    parts.push("");
    parts.push(`| ${note.table.headers.join(" | ")} |`);
    parts.push(`| ${note.table.headers.map(() => "---").join(" | ")} |`);
    for (const row of note.table.rows) {
      parts.push(`| ${row.join(" | ")} |`);
    }
  }

  if (note.wikiLinks.length > 0) {
    parts.push("");
    parts.push(note.wikiLinks.map((w) => `[[${w.label}]]`).join(" · "));
  }

  return parts.join("\n");
}

function renderFormattedInline(
  text: string,
  dark: boolean,
  onNavigateNote?: (label: string) => void
) {
  const tokenRegex = /(\*\*[^*]+\*\*|\*[^*]+\*|`[^`]+`|==[^=]+==|\[\[[^\]]+\]\])/g;
  const parts = text.split(tokenRegex);
  return parts.map((part, i) => {
    if (!part) return null;
    if (part.startsWith("**") && part.endsWith("**") && part.length > 4) {
      return (
        <strong key={i} className={dark ? "font-semibold text-[#F4F5F7]" : "font-semibold text-[#1C1C1E]"}>
          {part.slice(2, -2)}
        </strong>
      );
    }
    if (part.startsWith("*") && part.endsWith("*") && part.length > 2) {
      return (
        <em key={i} className="italic">
          {part.slice(1, -1)}
        </em>
      );
    }
    if (part.startsWith("`") && part.endsWith("`") && part.length > 2) {
      return (
        <code
          key={i}
          className={`rounded px-1.5 py-0.5 font-mono text-[12.5px] ${
            dark ? "bg-white/[0.08] text-[#93C5FD]" : "bg-black/[0.06] text-[#2F6FEB]"
          }`}
        >
          {part.slice(1, -1)}
        </code>
      );
    }
    if (part.startsWith("==") && part.endsWith("==") && part.length > 4) {
      return (
        <mark
          key={i}
          className={`rounded px-1 ${
            dark ? "bg-[#F59E0B]/25 text-[#FDE68A]" : "bg-[#FEF08A]/80 text-[#1C1C1E]"
          }`}
        >
          {part.slice(2, -2)}
        </mark>
      );
    }
    if (part.startsWith("[[") && part.endsWith("]]") && part.length > 4) {
      const target = part.slice(2, -2);
      return (
        <button
          key={i}
          type="button"
          onClick={(e) => {
            e.stopPropagation();
            onNavigateNote?.(target);
          }}
          className={`cursor-pointer rounded px-1 font-medium underline-offset-2 hover:underline ${
            dark ? "bg-[#3B82F6]/20 text-[#7CB7FF]" : "bg-[#DCE6F2] text-[#2F6FEB]"
          }`}
        >
          {part}
        </button>
      );
    }
    return <Fragment key={i}>{part}</Fragment>;
  });
}

function renderBodyWithAiSpans(
  body: string,
  spans: AiSpan[] | undefined,
  showHighlights: boolean,
  dark: boolean,
  onNavigateNote?: (label: string) => void
) {
  if (!showHighlights || !spans || spans.length === 0) {
    return renderFormattedInline(body, dark, onNavigateNote);
  }
  const sorted = [...spans]
    .filter((s) => s.end > s.start && s.start < body.length)
    .sort((a, b) => a.start - b.start);

  const nodes: React.ReactNode[] = [];
  let cursor = 0;
  for (let i = 0; i < sorted.length; i += 1) {
    const span = sorted[i];
    const s = Math.max(cursor, Math.min(span.start, body.length));
    const e = Math.max(s, Math.min(span.end, body.length));
    if (s > cursor) {
      nodes.push(
        <Fragment key={`h-${cursor}`}>
          {renderFormattedInline(body.slice(cursor, s), dark, onNavigateNote)}
        </Fragment>
      );
    }
    if (e > s) {
      nodes.push(
        <span
          key={`ai-${s}-${i}`}
          title={`${span.agent} · ${span.model}`}
          className={`transition-colors ${dark ? "text-[#7A7E89]" : "text-[#9A9EA7]"}`}
        >
          {renderFormattedInline(body.slice(s, e), dark, onNavigateNote)}
        </span>
      );
    }
    cursor = e;
  }
  if (cursor < body.length) {
    nodes.push(
      <Fragment key={`tail-${cursor}`}>
        {renderFormattedInline(body.slice(cursor), dark, onNavigateNote)}
      </Fragment>
    );
  }
  return nodes;
}

export function HeroPlinthSimulator({ locale, ui }: HeroPlinthSimulatorProps) {
  const [notes, setNotes] = useState<VaultNote[]>(() => cloneNotes(ui.notes));
  const [history, setHistory] = useState<ViewLocation[]>([{ kind: "home", folder: "" }]);
  const [historyIdx, setHistoryIdx] = useState(0);

  const [sidebarOpen, setSidebarOpen] = useState(true);
  const [sortDesc, setSortDesc] = useState(false);
  const [expandedFolders, setExpandedFolders] = useState<Record<string, boolean>>({});
  const [dark, setDark] = useState(false);
  const [focusMode, setFocusMode] = useState(false);
  const [mdViewMode, setMdViewMode] = useState<MdViewMode>("preview");
  const [editingSectionId, setEditingSectionId] = useState<string | null>(null);
  const [focusedSectionId, setFocusedSectionId] = useState<string | null>(null);

  const [attributionEnabled, setAttributionEnabled] = useState(true);
  const [showHighlights, setShowHighlights] = useState(true);
  const [cliInstalled, setCliInstalled] = useState(false);

  const [propsExpanded, setPropsExpanded] = useState(false);
  const [rawYamlView, setRawYamlView] = useState(false);
  const [newTagText, setNewTagText] = useState("");
  const [addingTag, setAddingTag] = useState(false);

  const [jsonViewMode, setJsonViewMode] = useState<JsonViewMode>("graph");
  const [jsonZoom, setJsonZoom] = useState(100);
  const [collapsedJsonBranches, setCollapsedJsonBranches] = useState<Record<string, boolean>>({});

  const [searchOpen, setSearchOpen] = useState(false);
  const [searchQuery, setSearchQuery] = useState("");
  const [titlesOnly, setTitlesOnly] = useState(false);
  const [searchPreview, setSearchPreview] = useState(true);
  const [searchSelected, setSearchSelected] = useState(0);

  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsTab, setSettingsTab] = useState<SettingsTab>("agent");
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [toast, setToast] = useState<string | null>(null);

  const [selectionBar, setSelectionBar] = useState<{
    sectionIdx: number;
    start: number;
    end: number;
  } | null>(null);

  // Interactive outer frame resize state (matching Quiet.md's tactile edge handles)
  const containerRef = useRef<HTMLDivElement>(null);
  const [customWidth, setCustomWidth] = useState<number | null>(null);
  const [customHeight, setCustomHeight] = useState<number>(DEFAULT_H);
  const [draggingEdge, setDraggingEdge] = useState<"left" | "right" | "bottom" | null>(null);

  const searchInputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    setNotes(cloneNotes(ui.notes));
    setHistory([{ kind: "home", folder: "" }]);
    setHistoryIdx(0);
    setRawYamlView(false);
    setJsonViewMode("graph");
    setMdViewMode("preview");
    setEditingSectionId(null);
    setJsonZoom(100);
    setCollapsedJsonBranches({});
    setSearchOpen(false);
    setSettingsOpen(false);
    setSearchQuery("");
    setSelectionBar(null);
  }, [locale, ui.notes]);

  useEffect(() => {
    if (searchOpen) {
      searchInputRef.current?.focus();
    }
  }, [searchOpen]);

  useEffect(() => {
    if (!toast) return;
    const t = window.setTimeout(() => setToast(null), 2000);
    return () => window.clearTimeout(t);
  }, [toast]);

  const showToast = (msg: string) => setToast(msg);

  const handleCopySnippet = async (id: string, text: string) => {
    try {
      await navigator.clipboard?.writeText(text);
    } catch {
      // Clipboard API may be unavailable in restricted contexts; still give visual feedback.
    }
    setCopiedId(id);
    showToast(ui.settingsModal.copiedLabel);
    window.setTimeout(() => {
      setCopiedId((prev) => (prev === id ? null : prev));
    }, 1500);
  };

  // Drag-to-resize handlers for macOS window frame
  const startResize = (edge: "left" | "right" | "bottom", startClientX: number, startClientY: number) => {
    const startW = customWidth ?? containerRef.current?.clientWidth ?? DEFAULT_W;
    const startH = customHeight;
    setDraggingEdge(edge);

    const onMove = (ev: PointerEvent) => {
      if (edge === "bottom") {
        const nextH = Math.max(MIN_H, Math.min(MAX_H, startH + (ev.clientY - startClientY)));
        setCustomHeight(Math.round(nextH));
        return;
      }
      const dx = edge === "right" ? ev.clientX - startClientX : startClientX - ev.clientX;
      const maxW = containerRef.current?.parentElement?.clientWidth ?? DEFAULT_W;
      const nextW = Math.max(MIN_W, Math.min(maxW, startW + dx * 2));
      setCustomWidth(Math.round(nextW));
    };

    const onUp = () => {
      setDraggingEdge(null);
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
    };

    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
  };

  const resetFrameSize = () => {
    setCustomWidth(null);
    setCustomHeight(DEFAULT_H);
  };

  const currentLoc = history[historyIdx] ?? { kind: "home", folder: "" };
  const canBack = historyIdx > 0;
  const canForward = historyIdx < history.length - 1;

  const navigateTo = (loc: ViewLocation) => {
    setSelectionBar(null);
    setAddingTag(false);
    setEditingSectionId(null);
    setFocusedSectionId(null);
    if (loc.kind === "note") {
      const target = notes.find((n) => n.id === loc.noteId);
      if (target && target.folder) {
        setExpandedFolders((prev) => ({ ...prev, [target.folder]: true }));
      }
    }
    if (sameLocation(currentLoc, loc)) {
      setSearchOpen(false);
      return;
    }
    const next = [...history.slice(0, historyIdx + 1), loc];
    setHistory(next);
    setHistoryIdx(next.length - 1);
    setSearchOpen(false);
    setSearchQuery("");
  };

  const navigateByTitle = (label: string) => {
    const target = notes.find(
      (n) =>
        n.title.toLowerCase() === label.toLowerCase() ||
        n.filename.toLowerCase() === `${label.toLowerCase()}.md`
    );
    if (target) navigateTo({ kind: "note", noteId: target.id });
  };

  const stepHistory = (delta: -1 | 1) => {
    const next = historyIdx + delta;
    if (next < 0 || next >= history.length) return;
    setHistoryIdx(next);
    setSelectionBar(null);
    setEditingSectionId(null);
  };

  const sortedFolders = useMemo(() => {
    const copy = [...ui.folders];
    copy.sort((a, b) => (sortDesc ? b.name.localeCompare(a.name) : a.name.localeCompare(b.name)));
    return copy;
  }, [ui.folders, sortDesc]);

  const sortedNotes = useMemo(() => {
    const copy = [...notes];
    copy.sort((a, b) =>
      sortDesc ? b.filename.localeCompare(a.filename) : a.filename.localeCompare(b.filename)
    );
    return copy;
  }, [notes, sortDesc]);

  const activeNote =
    currentLoc.kind === "note" ? notes.find((n) => n.id === currentLoc.noteId) ?? null : null;

  const handleCreateNote = (folder = "") => {
    const num = notes.filter((n) => n.filename.startsWith("Untitled")).length + 1;
    const id = `untitled-${Date.now()}`;
    const filename = num === 1 ? "Untitled.md" : `Untitled ${num}.md`;
    const newNote: VaultNote = {
      id,
      filename,
      folder,
      kind: "md",
      title: locale === "zh-CN" ? `无标题笔记 ${num}` : `Untitled ${num}`,
      topic: locale === "zh-CN" ? "随笔" : "Notes",
      updatedAt: "2026-12-02",
      status: locale === "zh-CN" ? "草稿" : "Draft",
      tags: ["Plinth"],
      reviewed: false,
      sections: [
        {
          id: "s1",
          heading: "",
          body:
            locale === "zh-CN"
              ? "在本地纯文本 .md 文件中直接开始写作……"
              : "Start writing directly inside this plain .md file…",
        },
      ],
      wikiLinks: [],
      backlinks: [],
    };
    setNotes((prev) => [...prev, newNote]);
    navigateTo({ kind: "note", noteId: id });
  };

  const handleTitleChange = (noteId: string, title: string) => {
    setNotes((prev) => prev.map((n) => (n.id === noteId ? { ...n, title } : n)));
  };

  const handleSectionBodyChange = (noteId: string, idx: number, body: string) => {
    setNotes((prev) =>
      prev.map((n) => {
        if (n.id !== noteId) return n;
        return {
          ...n,
          sections: n.sections.map((s, i) => {
            if (i !== idx) return s;
            const nextSpans = applyEditToAiSpans(s.body, body, s.aiSpans);
            return { ...s, body, aiSpans: nextSpans };
          }),
        };
      })
    );
  };

  const handleSimulateCliWrite = (noteId: string) => {
    setAttributionEnabled(true);
    setShowHighlights(true);
    setNotes((prev) =>
      prev.map((n) => {
        if (n.id !== noteId) return n;
        const already = n.sections.some((s) => s.id === "codex-cli-added");
        if (already) return n;
        return {
          ...n,
          sections: [
            ...n.sections,
            {
              id: "codex-cli-added",
              heading: ui.simulatedAgentHeading,
              body: ui.simulatedAgentBody,
              aiSpans: [
                {
                  start: 0,
                  end: ui.simulatedAgentBody.length,
                  agent: "codex",
                  model: "gpt-5",
                },
              ],
            },
          ],
        };
      })
    );
    showToast(
      locale === "zh-CN"
        ? "已通过 plinth-cli write 追加内容并更新 .plinth/attribution/"
        : "Appended via plinth-cli write and updated .plinth/attribution/"
    );
  };

  const handleToggleReviewed = (noteId: string) => {
    setNotes((prev) => prev.map((n) => (n.id === noteId ? { ...n, reviewed: !n.reviewed } : n)));
  };

  const handleCycleStatus = (noteId: string) => {
    const opts = ["Reviewed", "Active", "Draft", "Published"];
    setNotes((prev) =>
      prev.map((n) => {
        if (n.id !== noteId) return n;
        const idx = opts.indexOf(n.status);
        return { ...n, status: opts[(idx + 1) % opts.length] };
      })
    );
  };

  const handleRemoveTag = (noteId: string, tag: string) => {
    setNotes((prev) =>
      prev.map((n) => (n.id !== noteId ? n : { ...n, tags: n.tags.filter((t) => t !== tag) }))
    );
  };

  const handleAddTag = (noteId: string) => {
    const trimmed = newTagText.trim();
    if (!trimmed) {
      setAddingTag(false);
      return;
    }
    setNotes((prev) =>
      prev.map((n) =>
        n.id === noteId && !n.tags.includes(trimmed) ? { ...n, tags: [...n.tags, trimmed] } : n
      )
    );
    setNewTagText("");
    setAddingTag(false);
  };

  const applyInlineFormat = (wrap: [string, string]) => {
    if (!activeNote || !selectionBar) return;
    const sec = activeNote.sections[selectionBar.sectionIdx];
    if (!sec) return;
    const { start, end } = selectionBar;
    if (end <= start) return;
    const updated =
      sec.body.slice(0, start) +
      wrap[0] +
      sec.body.slice(start, end) +
      wrap[1] +
      sec.body.slice(end);
    handleSectionBodyChange(activeNote.id, selectionBar.sectionIdx, updated);
    setSelectionBar(null);
  };

  const searchHits = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    const mdNotes = sortedNotes.filter((n) => n.kind === "md");
    if (!q) return mdNotes;
    return mdNotes.filter((n) => {
      if (n.title.toLowerCase().includes(q) || n.filename.toLowerCase().includes(q)) return true;
      if (titlesOnly) return false;
      return (
        n.sections.some(
          (s) => s.heading.toLowerCase().includes(q) || s.body.toLowerCase().includes(q)
        ) || (n.callout?.body.toLowerCase().includes(q) ?? false)
      );
    });
  }, [sortedNotes, searchQuery, titlesOnly]);

  const previewNote = searchHits[searchSelected] ?? searchHits[0] ?? null;

  const handleWindowKeyDown = (e: React.KeyboardEvent) => {
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "p") {
      e.preventDefault();
      setSettingsOpen(false);
      setSearchOpen((v) => !v);
      setSearchSelected(0);
    } else if ((e.metaKey || e.ctrlKey) && e.key === ",") {
      e.preventDefault();
      setSearchOpen(false);
      setSettingsOpen((v) => !v);
    } else if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "b") {
      e.preventDefault();
      setSidebarOpen((v) => !v);
    } else if ((e.metaKey || e.ctrlKey) && e.key === "/" && activeNote?.kind === "md") {
      e.preventDefault();
      setMdViewMode((m) => (m === "source" ? "preview" : "source"));
    } else if (e.key === "Escape") {
      if (settingsOpen) setSettingsOpen(false);
      else if (searchOpen) setSearchOpen(false);
    } else if (searchOpen && e.key === "ArrowDown") {
      e.preventDefault();
      setSearchSelected((i) => (searchHits.length ? (i + 1) % searchHits.length : 0));
    } else if (searchOpen && e.key === "ArrowUp") {
      e.preventDefault();
      setSearchSelected((i) =>
        searchHits.length ? (i - 1 + searchHits.length) % searchHits.length : 0
      );
    } else if (searchOpen && e.key === "Enter" && previewNote) {
      e.preventDefault();
      navigateTo({ kind: "note", noteId: previewNote.id });
    }
  };

  const currentFolder = currentLoc.kind === "home" ? currentLoc.folder : "";
  const rootFiles = sortedNotes.filter((n) => n.folder === "");
  const homeFiles = sortedNotes.filter((n) => n.folder === currentFolder);

  const noteAttributionStats = useMemo(() => {
    if (!activeNote || activeNote.kind !== "md") return { ai: 0, total: 0, agents: [] as string[] };
    let ai = 0;
    let total = 0;
    const agents = new Set<string>();
    for (const sec of activeNote.sections) {
      total += sec.body.length;
      for (const sp of sec.aiSpans ?? []) {
        const len = Math.max(0, Math.min(sec.body.length, sp.end) - Math.max(0, sp.start));
        ai += len;
        if (len > 0) agents.add(`${sp.agent} · ${sp.model}`);
      }
    }
    return { ai, total, agents: [...agents] };
  }, [activeNote]);

  const shellBg = dark ? "bg-[#18191C] border-white/[0.1]" : "bg-[#DFE0E4] border-black/[0.11]";
  const islandBg = dark
    ? "bg-[#222327] border-white/[0.07] text-[#E4E5E8]"
    : "bg-[#ECECED] border-black/[0.06] text-[#2C2C2E]";
  const cardBg = dark
    ? "bg-[#2A2B30] border-white/[0.07] hover:bg-[#313339]"
    : "bg-[#F1F1F2] border-black/[0.08] hover:bg-[#F7F7F8]";

  return (
    <div id="simulator" className="relative flex flex-col items-center">
      {/* Outer Resizable Stage Wrapper */}
      <div
        ref={containerRef}
        tabIndex={-1}
        onKeyDown={handleWindowKeyDown}
        style={{
          width: customWidth ? `${customWidth}px` : "100%",
          maxWidth: DEFAULT_W,
          height: customHeight,
        }}
        className={`group/stage relative mx-auto w-full select-none outline-none transition-[box-shadow] ${
          draggingEdge ? "" : "transition-[width,height] duration-150"
        }`}
      >
        {/* Tactile Edge Resize Handles (desktop, Quiet.md style) */}
        <button
          type="button"
          aria-label="Resize left edge"
          onPointerDown={(e) => startResize("left", e.clientX, e.clientY)}
          onDoubleClick={resetFrameSize}
          title={ui.resizeHandleHint}
          className="absolute top-1/2 -left-4 z-20 hidden h-12 w-1.5 -translate-y-1/2 cursor-ew-resize rounded-full bg-black/15 opacity-0 transition-opacity hover:bg-[#4183C4] group-hover/stage:opacity-100 md:block"
        />
        <button
          type="button"
          aria-label="Resize right edge"
          onPointerDown={(e) => startResize("right", e.clientX, e.clientY)}
          onDoubleClick={resetFrameSize}
          title={ui.resizeHandleHint}
          className="absolute top-1/2 -right-4 z-20 hidden h-12 w-1.5 -translate-y-1/2 cursor-ew-resize rounded-full bg-black/15 opacity-0 transition-opacity hover:bg-[#4183C4] group-hover/stage:opacity-100 md:block"
        />
        <button
          type="button"
          aria-label="Resize bottom edge"
          onPointerDown={(e) => startResize("bottom", e.clientX, e.clientY)}
          onDoubleClick={resetFrameSize}
          title={ui.resizeHandleHint}
          className="absolute -bottom-3.5 left-1/2 z-20 hidden h-1.5 w-14 -translate-x-1/2 cursor-ns-resize rounded-full bg-black/15 opacity-0 transition-opacity hover:bg-[#4183C4] group-hover/stage:opacity-100 md:block"
        />

        {/* Plinth Two-Island Native macOS Window Frame */}
        <div
          className={`relative flex size-full flex-col overflow-hidden rounded-[16px] border p-[6px] shadow-[0_28px_70px_-12px_rgba(17,17,19,0.22),0_4px_16px_rgba(17,17,19,0.06)] transition-colors ${shellBg}`}
        >
          <div className="grid min-h-0 flex-1 grid-cols-[auto_1fr] gap-[6px]">
            {/* LEFT ISLAND: Sidebar Card */}
            {sidebarOpen && (
              <aside
                className={`flex w-[228px] shrink-0 flex-col justify-between rounded-[11px] border transition-colors ${islandBg}`}
              >
                <div className="flex min-h-0 flex-1 flex-col overflow-hidden">
                  {/* Top Bar: macOS Traffic Lights + Sidebar Controls */}
                  <div className="flex items-center justify-between px-3 pt-2.5 pb-2">
                    <div className="flex items-center gap-[7px]">
                      <span className="size-[11px] rounded-full border border-black/10 bg-[#FF5F57]" />
                      <span className="size-[11px] rounded-full border border-black/10 bg-[#FEBC2E]" />
                      <span className="size-[11px] rounded-full border border-black/10 bg-[#28C840]" />
                    </div>

                    <div className="flex items-center gap-0.5">
                      <button
                        type="button"
                        onClick={() => setSidebarOpen(false)}
                        title="⌘B"
                        className={`inline-flex size-6 cursor-pointer items-center justify-center rounded-md transition-colors ${
                          dark
                            ? "text-[#9CA3AF] hover:bg-white/[0.08] hover:text-white"
                            : "text-[#5D5E62] hover:bg-black/[0.05] hover:text-[#222224]"
                        }`}
                      >
                        <PanelLeftIcon className="size-[14px]" />
                      </button>
                      <button
                        type="button"
                        onClick={() => {
                          setSettingsOpen(false);
                          setSearchOpen(true);
                          setSearchSelected(0);
                        }}
                        title="⌘P"
                        className={`inline-flex size-6 cursor-pointer items-center justify-center rounded-md transition-colors ${
                          dark
                            ? "text-[#9CA3AF] hover:bg-white/[0.08] hover:text-white"
                            : "text-[#5D5E62] hover:bg-black/[0.05] hover:text-[#222224]"
                        }`}
                      >
                        <SearchIcon className="size-[13.5px]" />
                      </button>
                      <button
                        type="button"
                        onClick={() => setSortDesc((v) => !v)}
                        title={sortDesc ? ui.sortDescTip : ui.sortAscTip}
                        className={`inline-flex size-6 cursor-pointer items-center justify-center rounded-md transition-colors ${
                          dark
                            ? "text-[#9CA3AF] hover:bg-white/[0.08] hover:text-white"
                            : "text-[#5D5E62] hover:bg-black/[0.05] hover:text-[#222224]"
                        }`}
                      >
                        <FilterIcon className="size-[13.5px]" />
                      </button>
                    </div>
                  </div>

                  {/* Workspace Header */}
                  <button
                    type="button"
                    onClick={() => navigateTo({ kind: "home", folder: "" })}
                    className={`mx-1.5 mb-1 flex cursor-pointer items-center justify-between rounded-[7px] px-2.5 py-1.5 text-left transition-colors ${
                      dark ? "hover:bg-white/[0.06]" : "hover:bg-black/[0.04]"
                    }`}
                  >
                    <span className="truncate text-[13px] font-semibold">{ui.workspaceTitle}</span>
                    <ChevronsUpDownIcon className="size-3.5 shrink-0 opacity-50" />
                  </button>

                  {/* File Tree */}
                  <div className="flex-1 space-y-0.5 overflow-y-auto px-1.5 pb-2">
                    {sortedFolders.map((folder) => {
                      const isOpen = !!expandedFolders[folder.name];
                      const children = sortedNotes.filter((n) => n.folder === folder.name);
                      const folderActive =
                        currentLoc.kind === "home" && currentLoc.folder === folder.name;
                      return (
                        <div key={folder.name}>
                          <button
                            type="button"
                            onClick={() => {
                              setExpandedFolders((prev) => ({
                                ...prev,
                                [folder.name]: !prev[folder.name],
                              }));
                              navigateTo({ kind: "home", folder: folder.name });
                            }}
                            className={`flex w-full cursor-pointer items-center gap-1.5 rounded-[7px] px-2 py-1.5 text-left text-[12.5px] transition-colors ${
                              folderActive
                                ? dark
                                  ? "bg-white/[0.1] text-white"
                                  : "bg-[#DCE1E8] text-[#1C1C1E]"
                                : dark
                                  ? "text-[#C5C7CE] hover:bg-white/[0.06]"
                                  : "text-[#3A3A3D] hover:bg-black/[0.04]"
                            }`}
                          >
                            {isOpen ? (
                              <ChevronDownIcon className="size-3 shrink-0 opacity-60" />
                            ) : (
                              <ChevronRightIcon className="size-3 shrink-0 opacity-60" />
                            )}
                            <FolderIcon className="size-3.5 shrink-0 opacity-70" />
                            <span className="truncate">{folder.name}</span>
                          </button>

                          {isOpen && (
                            <div className="mt-0.5 space-y-0.5 pl-5">
                              {children.map((note) => {
                                const active =
                                  currentLoc.kind === "note" && currentLoc.noteId === note.id;
                                return (
                                  <button
                                    key={note.id}
                                    type="button"
                                    onClick={() => navigateTo({ kind: "note", noteId: note.id })}
                                    className={`flex w-full cursor-pointer items-center gap-2 rounded-[7px] px-2 py-1.5 text-left text-[12.5px] transition-colors ${
                                      active
                                        ? dark
                                          ? "bg-white/[0.11] font-medium text-white"
                                          : "bg-[#DCE1E8] font-medium text-[#1C1C1E]"
                                        : dark
                                          ? "text-[#B0B3BC] hover:bg-white/[0.06]"
                                          : "text-[#4A4A4E] hover:bg-black/[0.04]"
                                    }`}
                                  >
                                    <FileTextIcon className="size-3.5 shrink-0 opacity-60" />
                                    <span className="truncate">{note.filename}</span>
                                  </button>
                                );
                              })}
                            </div>
                          )}
                        </div>
                      );
                    })}

                    {rootFiles.map((note) => {
                      const active = currentLoc.kind === "note" && currentLoc.noteId === note.id;
                      const hasAi =
                        attributionEnabled &&
                        note.sections.some((s) => s.aiSpans && s.aiSpans.length > 0);
                      return (
                        <button
                          key={note.id}
                          type="button"
                          onClick={() => navigateTo({ kind: "note", noteId: note.id })}
                          className={`flex w-full cursor-pointer items-center justify-between gap-1.5 rounded-[7px] px-2.5 py-1.5 text-left text-[12.5px] transition-colors ${
                            active
                              ? dark
                                ? "bg-white/[0.11] font-medium text-white"
                                : "bg-[#DCE1E8] font-medium text-[#1C1C1E]"
                              : dark
                                ? "text-[#D1D3DA] hover:bg-white/[0.06]"
                                : "text-[#3A3A3D] hover:bg-black/[0.04]"
                          }`}
                        >
                          <span className="flex min-w-0 items-center gap-2">
                            {note.kind === "json" ? (
                              <BracesIcon className="size-3.5 shrink-0 text-[#B4784E]" />
                            ) : (
                              <FileTextIcon className="size-3.5 shrink-0 opacity-60" />
                            )}
                            <span className="truncate">{note.filename}</span>
                          </span>
                          {hasAi && (
                            <span
                              title={ui.aiAttributionBadge}
                              className="size-1.5 shrink-0 rounded-full bg-[#3B82F6]"
                            />
                          )}
                        </button>
                      );
                    })}
                  </div>
                </div>

                {/* Bottom "+ New file" + Agent Connector & Settings */}
                <div className="flex items-center justify-between gap-1 px-2 pt-1 pb-2.5">
                  <button
                    type="button"
                    onClick={() => handleCreateNote(currentFolder)}
                    className={`flex flex-1 cursor-pointer items-center gap-1.5 rounded-[7px] px-2 py-1.5 text-left text-[12.5px] transition-colors ${
                      dark
                        ? "text-[#9CA3AF] hover:bg-white/[0.06] hover:text-white"
                        : "text-[#5D5E62] hover:bg-black/[0.04] hover:text-[#222224]"
                    }`}
                  >
                    <PlusIcon className="size-3.5" />
                    <span>{ui.newFileLabel}</span>
                  </button>
                  <button
                    type="button"
                    onClick={() => {
                      setSettingsTab("agent");
                      setSettingsOpen(true);
                    }}
                    title={ui.agentConnectorLabel}
                    className={`inline-flex size-7 cursor-pointer items-center justify-center rounded-[7px] transition-colors ${
                      dark
                        ? "text-[#9CA3AF] hover:bg-white/[0.08] hover:text-white"
                        : "text-[#5D5E62] hover:bg-black/[0.05] hover:text-[#222224]"
                    }`}
                  >
                    <Code2Icon className="size-3.5" />
                  </button>
                  <button
                    type="button"
                    onClick={() => setSettingsOpen(true)}
                    title={ui.settingsTip}
                    className={`inline-flex size-7 cursor-pointer items-center justify-center rounded-[7px] transition-colors ${
                      dark
                        ? "text-[#9CA3AF] hover:bg-white/[0.08] hover:text-white"
                        : "text-[#5D5E62] hover:bg-black/[0.05] hover:text-[#222224]"
                    }`}
                  >
                    <SettingsIcon className="size-3.5" />
                  </button>
                </div>
              </aside>
            )}

            {/* RIGHT ISLAND: Main Content Card */}
            <div
              className={`relative flex min-w-0 flex-col overflow-hidden rounded-[11px] border transition-colors ${islandBg}`}
            >
              {/* Seamless Top Bar */}
              <div className="flex items-center justify-between gap-2 px-3.5 pt-2.5 pb-1.5">
                <div className="flex min-w-0 items-center gap-1.5">
                  {!sidebarOpen && (
                    <>
                      <div className="mr-1.5 flex items-center gap-[6px]">
                        <span className="size-[10px] rounded-full bg-[#FF5F57]" />
                        <span className="size-[10px] rounded-full bg-[#FEBC2E]" />
                        <span className="size-[10px] rounded-full bg-[#28C840]" />
                      </div>
                      <button
                        type="button"
                        onClick={() => setSidebarOpen(true)}
                        title="⌘B"
                        className={`mr-1 inline-flex size-6 cursor-pointer items-center justify-center rounded-md ${
                          dark
                            ? "text-[#9CA3AF] hover:bg-white/[0.08]"
                            : "text-[#5D5E62] hover:bg-black/[0.05]"
                        }`}
                      >
                        <PanelLeftIcon className="size-[15px]" />
                      </button>
                    </>
                  )}

                  <button
                    type="button"
                    disabled={!canBack}
                    onClick={() => stepHistory(-1)}
                    title={ui.backTip}
                    className={`inline-flex size-6 cursor-pointer items-center justify-center rounded-md transition-colors disabled:cursor-default disabled:opacity-35 ${
                      dark ? "text-[#9CA3AF] hover:bg-white/[0.08]" : "text-[#5D5E62] hover:bg-black/[0.05]"
                    }`}
                  >
                    <ChevronLeftIcon className="size-3.5" />
                  </button>
                  <button
                    type="button"
                    disabled={!canForward}
                    onClick={() => stepHistory(1)}
                    title={ui.forwardTip}
                    className={`inline-flex size-6 cursor-pointer items-center justify-center rounded-md transition-colors disabled:cursor-default disabled:opacity-35 ${
                      dark ? "text-[#9CA3AF] hover:bg-white/[0.08]" : "text-[#5D5E62] hover:bg-black/[0.05]"
                    }`}
                  >
                    <ChevronRightIcon className="size-3.5" />
                  </button>

                  {activeNote && (
                    <div
                      className={`ml-1.5 flex min-w-0 items-center gap-2 text-[12.5px] ${
                        dark ? "text-[#B4B7C0]" : "text-[#5D5E62]"
                      }`}
                    >
                      {activeNote.kind === "json" ? (
                        <BracesIcon className="size-3.5 shrink-0 text-[#B4784E]" />
                      ) : (
                        <span
                          className={`rounded border px-1 py-0.2 font-mono text-[9px] font-semibold ${
                            dark
                              ? "border-white/15 text-[#9CA3AF]"
                              : "border-black/15 text-[#7A7B80]"
                          }`}
                        >
                          M↓
                        </span>
                      )}
                      <span className="truncate">{activeNote.filename}</span>
                    </div>
                  )}
                </div>

                {/* Right-aligned View Switchers + Agent Connector + Theme Toggle */}
                <div className="flex items-center gap-1.5">
                  {activeNote?.kind === "md" && (
                    <>
                      <button
                        type="button"
                        onClick={() => setFocusMode((v) => !v)}
                        className={`hidden cursor-pointer items-center gap-1 rounded-md px-2 py-1 text-[11px] font-medium transition-colors sm:inline-flex ${
                          focusMode
                            ? "bg-[#3B82F6]/15 text-[#3B82F6]"
                            : dark
                              ? "text-[#9CA3AF] hover:bg-white/[0.07]"
                              : "text-[#6E6E73] hover:bg-black/[0.05]"
                        }`}
                      >
                        <SparklesIcon className="size-3" />
                        <span>{ui.focusModeLabel}</span>
                      </button>

                      <div
                        className={`flex items-center gap-0.5 rounded-lg p-0.5 ${
                          dark ? "bg-white/[0.06]" : "bg-black/[0.045]"
                        }`}
                      >
                        <button
                          type="button"
                          onClick={() => setMdViewMode("source")}
                          title={ui.viewSourceTip}
                          className={`inline-flex size-6 cursor-pointer items-center justify-center rounded-md transition-colors ${
                            mdViewMode === "source"
                              ? dark
                                ? "bg-[#32343A] text-white shadow-2xs"
                                : "bg-white text-[#2C2C2E] shadow-2xs"
                              : dark
                                ? "text-[#9CA3AF]"
                                : "text-[#7A7B80]"
                          }`}
                        >
                          <Code2Icon className="size-3.5" />
                        </button>
                        <button
                          type="button"
                          onClick={() => setMdViewMode("split")}
                          title={ui.viewSplitTip}
                          className={`inline-flex size-6 cursor-pointer items-center justify-center rounded-md transition-colors ${
                            mdViewMode === "split"
                              ? dark
                                ? "bg-[#32343A] text-white shadow-2xs"
                                : "bg-white text-[#2C2C2E] shadow-2xs"
                              : dark
                                ? "text-[#9CA3AF]"
                                : "text-[#7A7B80]"
                          }`}
                        >
                          <Columns2Icon className="size-3.5" />
                        </button>
                        <button
                          type="button"
                          onClick={() => setMdViewMode("preview")}
                          title={ui.viewPreviewTip}
                          className={`inline-flex size-6 cursor-pointer items-center justify-center rounded-md transition-colors ${
                            mdViewMode === "preview"
                              ? dark
                                ? "bg-[#32343A] text-white shadow-2xs"
                                : "bg-white text-[#2C2C2E] shadow-2xs"
                              : dark
                                ? "text-[#9CA3AF]"
                                : "text-[#7A7B80]"
                          }`}
                        >
                          <EyeIcon className="size-3.5" />
                        </button>
                      </div>
                    </>
                  )}

                  {activeNote?.kind === "json" && (
                    <div
                      className={`flex items-center gap-0.5 rounded-lg p-0.5 ${
                        dark ? "bg-white/[0.06]" : "bg-black/[0.045]"
                      }`}
                    >
                      <button
                        type="button"
                        onClick={() => setJsonViewMode("source")}
                        className={`inline-flex size-6 cursor-pointer items-center justify-center rounded-md transition-colors ${
                          jsonViewMode === "source"
                            ? dark
                              ? "bg-[#32343A] text-white shadow-2xs"
                              : "bg-white text-[#2C2C2E] shadow-2xs"
                            : "text-[#7A7B80]"
                        }`}
                      >
                        <Code2Icon className="size-3.5" />
                      </button>
                      <button
                        type="button"
                        onClick={() => setJsonViewMode("split")}
                        className={`inline-flex size-6 cursor-pointer items-center justify-center rounded-md transition-colors ${
                          jsonViewMode === "split"
                            ? dark
                              ? "bg-[#32343A] text-white shadow-2xs"
                              : "bg-white text-[#2C2C2E] shadow-2xs"
                            : "text-[#7A7B80]"
                        }`}
                      >
                        <Columns2Icon className="size-3.5" />
                      </button>
                      <button
                        type="button"
                        onClick={() => setJsonViewMode("graph")}
                        className={`inline-flex size-6 cursor-pointer items-center justify-center rounded-md transition-colors ${
                          jsonViewMode === "graph"
                            ? dark
                              ? "bg-[#32343A] text-white shadow-2xs"
                              : "bg-white text-[#2C2C2E] shadow-2xs"
                            : "text-[#7A7B80]"
                        }`}
                      >
                        <EyeIcon className="size-3.5" />
                      </button>
                    </div>
                  )}

                  <button
                    type="button"
                    onClick={() => {
                      setSettingsTab("agent");
                      setSettingsOpen(true);
                    }}
                    className={`inline-flex cursor-pointer items-center gap-1 rounded-md border px-2 py-1 text-[11px] font-medium transition-colors ${
                      dark
                        ? "border-white/10 bg-white/[0.05] text-[#D1D5DB] hover:bg-white/[0.1]"
                        : "border-black/8 bg-white/70 text-[#2C2C2E] hover:bg-white"
                    }`}
                  >
                    <TerminalIcon className="size-3 text-[#4183C4]" />
                    <span>{ui.agentConnectorLabel}</span>
                  </button>

                  <button
                    type="button"
                    onClick={() => setDark((d) => !d)}
                    title={ui.themeToggleTip}
                    className={`inline-flex size-6 cursor-pointer items-center justify-center rounded-md transition-colors ${
                      dark
                        ? "text-[#FBBF24] hover:bg-white/[0.08]"
                        : "text-[#5D5E62] hover:bg-black/[0.05]"
                    }`}
                  >
                    {dark ? <SunIcon className="size-3.5" /> : <MoonIcon className="size-3.5" />}
                  </button>
                </div>
              </div>

              {/* MAIN CONTENT */}
              {currentLoc.kind === "home" ? (
                /* VIEW 1: Home / Subfolder Paper-Card Library */
                <div className="flex-1 overflow-y-auto px-7 pt-2 pb-6">
                  <div className="mb-4 flex items-end justify-between">
                    <div>
                      <h2 className="text-[21px] font-bold tracking-[-0.02em]">
                        {currentFolder || ui.homeLabel}
                      </h2>
                      <p className={`text-[12px] ${dark ? "text-[#9CA3AF]" : "text-[#7A7B80]"}`}>
                        {ui.workspaceTitle}
                      </p>
                    </div>
                  </div>

                  {/* 4-Column Stacked-Paper Folder Cards */}
                  {currentFolder === "" && (
                    <div className="mb-4 grid grid-cols-2 gap-3 sm:grid-cols-4">
                      {sortedFolders.map((folder) => (
                        <button
                          key={folder.name}
                          type="button"
                          onClick={() => navigateTo({ kind: "home", folder: folder.name })}
                          className="group relative flex h-[176px] cursor-pointer flex-col justify-end overflow-hidden rounded-[14px] text-left transition-transform duration-150 hover:-translate-y-0.5"
                        >
                          <div className="absolute inset-0">
                            <div
                              className={`h-5 w-[44%] rounded-t-[11px] ${
                                dark ? "bg-[#2E3036]" : "bg-[#D6D7DA]"
                              }`}
                            />
                            <div
                              className={`-mt-1.5 h-[calc(100%-14px)] rounded-[14px] ${
                                dark ? "bg-[#2E3036]" : "bg-[#D6D7DA]"
                              }`}
                            />
                          </div>

                          <div className="pointer-events-none absolute inset-x-3 top-4 h-[104px]">
                            <div
                              className={`absolute inset-x-2.5 top-0 h-[86px] rounded-[9px] border transition-transform duration-200 group-hover:-translate-y-1.5 group-hover:-rotate-1 ${
                                dark
                                  ? "border-white/[0.06] bg-[#363840]"
                                  : "border-black/[0.06] bg-[#F7F7F8]"
                              }`}
                            />
                            <div
                              className={`absolute inset-x-0 top-1.5 h-[94px] rounded-[9px] border px-3 py-2.5 shadow-2xs transition-transform duration-200 group-hover:-translate-y-2 ${
                                dark
                                  ? "border-white/[0.08] bg-[#26272C]"
                                  : "border-black/[0.07] bg-white"
                              }`}
                            >
                              <div className="truncate text-[11px] font-bold">
                                {folder.previewTitle}
                              </div>
                              <p
                                className={`mt-1 line-clamp-3 text-[8.5px] leading-[1.45] ${
                                  dark ? "text-[#9CA3AF]" : "text-[#6E6E73]"
                                }`}
                              >
                                {folder.previewExcerpt}
                              </p>
                            </div>
                          </div>

                          <div
                            className={`relative z-10 flex h-[84px] flex-col justify-end rounded-b-[14px] rounded-t-[10px] border-t px-3.5 pb-3 backdrop-blur-[3px] ${
                              dark
                                ? "border-white/[0.09] bg-[#232429]/82"
                                : "border-white/80 bg-white/74"
                            }`}
                          >
                            <div className="text-[13px] font-semibold">{folder.name}</div>
                            <div
                              className={`text-[11px] ${
                                dark ? "text-[#9CA3AF]" : "text-[#7A7B80]"
                              }`}
                            >
                              {ui.folderCountLabel.replace("{n}", String(folder.count))}
                            </div>
                          </div>
                        </button>
                      ))}
                    </div>
                  )}

                  {/* 4-Column Paper Cards Grid */}
                  <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
                    {homeFiles.map((note) => {
                      const hasAi =
                        attributionEnabled &&
                        note.sections.some((s) => s.aiSpans && s.aiSpans.length > 0);
                      return (
                        <button
                          key={note.id}
                          type="button"
                          onClick={() => navigateTo({ kind: "note", noteId: note.id })}
                          className={`flex h-[200px] cursor-pointer flex-col overflow-hidden rounded-[14px] border p-3.5 text-left transition-all duration-150 hover:-translate-y-0.5 hover:border-[#4183C4]/50 hover:shadow-sm ${cardBg}`}
                        >
                          <div className="flex items-center justify-between gap-1.5">
                            <div className="truncate text-[12.5px] font-bold">{note.title}</div>
                            {hasAi && (
                              <span className="shrink-0 rounded bg-[#3B82F6]/15 px-1.5 py-0.5 text-[9px] font-semibold text-[#3B82F6]">
                                AI
                              </span>
                            )}
                          </div>

                          {note.kind === "json" && note.jsonHomeLines ? (
                            <div
                              className={`mt-2.5 flex-1 rounded-[9px] p-2.5 font-mono text-[9.5px] leading-[1.6] ${
                                dark ? "bg-[#1F2024]" : "bg-[#E4E5E7]"
                              }`}
                            >
                              {note.jsonHomeLines.map((line) => (
                                <div key={line.key} className="flex justify-between gap-2 truncate">
                                  <span className={dark ? "text-[#E879F9]" : "text-[#8B3A70]"}>
                                    {line.key}
                                  </span>
                                  <span
                                    className={
                                      line.isString
                                        ? dark
                                          ? "text-[#4ADE80]"
                                          : "text-[#1D691A]"
                                        : dark
                                          ? "text-[#9CA3AF]"
                                          : "text-[#7A7B80]"
                                    }
                                  >
                                    {line.value}
                                  </span>
                                </div>
                              ))}
                            </div>
                          ) : (
                            <div
                              className={`mt-2 space-y-1.5 overflow-hidden text-[9.5px] leading-[1.48] ${
                                dark ? "text-[#B4B7C0]" : "text-[#5E5E62]"
                              }`}
                            >
                              {note.callout && (
                                <div
                                  className={`border-l-2 border-[#4183C4] pl-2 ${
                                    dark ? "text-[#D1D5DB]" : "text-[#4A4A4E]"
                                  }`}
                                >
                                  {note.callout.body}
                                  {note.callout.linkLabel}
                                </div>
                              )}

                              {note.sections[0]?.body && (
                                <p className="line-clamp-3">{note.sections[0].body}</p>
                              )}

                              {note.bullets && (
                                <ul className="space-y-0.5">
                                  {note.bullets.slice(0, 3).map((b) => (
                                    <li key={b} className="flex items-start gap-1 truncate">
                                      <span className="opacity-60">•</span>
                                      <span className="truncate">{b}</span>
                                    </li>
                                  ))}
                                </ul>
                              )}

                              {note.mathFormula && (
                                <div
                                  className={`mt-1 rounded px-2 py-1.5 font-mono text-[8px] leading-tight ${
                                    dark ? "bg-[#1F2024] text-[#9CA3AF]" : "bg-[#E4E5E7] text-[#4A4A4E]"
                                  }`}
                                >
                                  \frac&#123;dS&#125;&#123;dt&#125; = -\frac&#123;\beta SI&#125;&#123;N&#125;
                                </div>
                              )}
                            </div>
                          )}
                        </button>
                      );
                    })}
                  </div>
                </div>
              ) : activeNote?.kind === "json" ? (
                /* VIEW 3: Interactive JSON Structure Graph */
                <div className="flex flex-1 flex-col overflow-hidden">
                  {jsonViewMode !== "source" && (
                    <div
                      className={`flex items-center gap-3 px-4 pb-2 text-[11.5px] ${
                        dark ? "text-[#9CA3AF]" : "text-[#5D5E62]"
                      }`}
                    >
                      <button
                        type="button"
                        onClick={() => setJsonZoom((z) => Math.max(75, z - 15))}
                        className="cursor-pointer rounded p-1 hover:bg-black/[0.05]"
                      >
                        <MinusIcon className="size-3" />
                      </button>
                      <span className="font-num w-9 text-center font-medium">{jsonZoom}%</span>
                      <button
                        type="button"
                        onClick={() => setJsonZoom((z) => Math.min(130, z + 15))}
                        className="cursor-pointer rounded p-1 hover:bg-black/[0.05]"
                      >
                        <PlusIcon className="size-3" />
                      </button>
                      <button
                        type="button"
                        onClick={() => setJsonZoom(100)}
                        className="cursor-pointer rounded px-2 py-0.5 hover:bg-black/[0.05]"
                      >
                        {ui.fitWindowLabel}
                      </button>
                    </div>
                  )}

                  <div
                    className={`grid flex-1 overflow-hidden ${
                      jsonViewMode === "split" ? "grid-cols-[260px_1fr]" : "grid-cols-1"
                    }`}
                  >
                    {jsonViewMode !== "graph" && (
                      <pre
                        className={`overflow-y-auto border-r p-4 font-mono text-[11.5px] leading-[1.65] ${
                          dark
                            ? "border-white/[0.07] bg-[#1C1D20] text-[#E5E7EB]"
                            : "border-black/[0.06] bg-[#F5F5F7] text-[#333333]"
                        }`}
                      >
                        {activeNote.jsonRaw}
                      </pre>
                    )}

                    {jsonViewMode !== "source" && (
                      <div
                        className="relative flex items-center justify-center overflow-auto p-6"
                        style={{
                          backgroundColor: dark ? "#1D1E22" : "#EFEFF1",
                          backgroundImage: dark
                            ? "linear-gradient(to right, rgba(255,255,255,0.03) 1px, transparent 1px), linear-gradient(to bottom, rgba(255,255,255,0.03) 1px, transparent 1px)"
                            : "linear-gradient(to right, rgba(0,0,0,0.035) 1px, transparent 1px), linear-gradient(to bottom, rgba(0,0,0,0.035) 1px, transparent 1px)",
                          backgroundSize: "20px 20px",
                        }}
                      >
                        <div
                          className="relative h-[380px] w-[640px] shrink-0 origin-center transition-transform duration-150"
                          style={{ transform: `scale(${jsonZoom / 100})` }}
                        >
                          <svg
                            viewBox="0 0 640 380"
                            className="pointer-events-none absolute inset-0 size-full"
                            fill="none"
                          >
                            <path
                              d="M 164 176 C 195 176, 200 62, 232 62"
                              stroke={dark ? "#52555E" : "#B8BAC0"}
                              strokeWidth="1.2"
                            />
                            <path
                              d="M 164 196 C 195 196, 200 176, 232 176"
                              stroke={dark ? "#52555E" : "#B8BAC0"}
                              strokeWidth="1.2"
                            />
                            <path
                              d="M 164 216 C 195 216, 200 302, 232 302"
                              stroke={dark ? "#5255E" : "#B8BAC0"}
                              strokeWidth="1.2"
                            />
                            {!collapsedJsonBranches["links"] && (
                              <path
                                d="M 358 198 C 392 198, 405 162, 444 162"
                                stroke={dark ? "#5255E" : "#B8BAC0"}
                                strokeWidth="1.2"
                              />
                            )}
                          </svg>

                          {/* Root Node */}
                          <div
                            className={`absolute top-[134px] left-[22px] w-[142px] overflow-hidden rounded-[8px] border font-mono text-[10.5px] shadow-2xs ${
                              dark ? "border-white/10 bg-[#2A2B30]" : "border-black/[0.1] bg-[#E6E7E9]"
                            }`}
                          >
                            <div className="border-b border-black/[0.06] px-2.5 py-1.5">
                              <span className={dark ? "text-[#E879F9]" : "text-[#8B3A70]"}>
                                app:{" "}
                              </span>
                              <span className={dark ? "text-[#4ADE80]" : "text-[#1D691A]"}>
                                &quot;Plinth&quot;
                              </span>
                            </div>
                            <button
                              type="button"
                              onClick={() =>
                                setCollapsedJsonBranches((p) => ({ ...p, engine: !p.engine }))
                              }
                              className="flex w-full cursor-pointer items-center justify-between border-b border-black/[0.06] px-2.5 py-1 text-left hover:bg-black/[0.04]"
                            >
                              <span>
                                {collapsedJsonBranches.engine ? "+ " : "− "}
                                <span className={dark ? "text-[#E879F9]" : "text-[#8B3A70]"}>
                                  engine:
                                </span>
                              </span>
                              <span className="opacity-60">&#123;3&#125;</span>
                            </button>
                            <button
                              type="button"
                              onClick={() =>
                                setCollapsedJsonBranches((p) => ({ ...p, writing: !p.writing }))
                              }
                              className="flex w-full cursor-pointer items-center justify-between border-b border-black/[0.06] px-2.5 py-1 text-left hover:bg-black/[0.04]"
                            >
                              <span>
                                {collapsedJsonBranches.writing ? "+ " : "− "}
                                <span className={dark ? "text-[#E879F9]" : "text-[#8B3A70]"}>
                                  writing:
                                </span>
                              </span>
                              <span className="opacity-60">&#123;3&#125;</span>
                            </button>
                            <button
                              type="button"
                              onClick={() =>
                                setCollapsedJsonBranches((p) => ({ ...p, previews: !p.previews }))
                              }
                              className="flex w-full cursor-pointer items-center justify-between px-2.5 py-1 text-left hover:bg-black/[0.04]"
                            >
                              <span>
                                {collapsedJsonBranches.previews ? "+ " : "− "}
                                <span className={dark ? "text-[#E879F9]" : "text-[#8B3A70]"}>
                                  previews:
                                </span>
                              </span>
                              <span className="opacity-60">[6]</span>
                            </button>
                          </div>

                          {/* Engine Child Node */}
                          {!collapsedJsonBranches.engine && (
                            <div
                              className={`absolute top-[16px] left-[232px] w-[206px] overflow-hidden rounded-[8px] border font-mono text-[10.5px] shadow-2xs ${
                                dark ? "border-white/10 bg-[#2A2B30]" : "border-black/[0.1] bg-[#E6E7E9]"
                              }`}
                            >
                              <div className="border-b border-black/[0.06] px-2.5 py-1.5">
                                <span className={dark ? "text-[#E879F9]" : "text-[#8B3A70]"}>
                                  renderer:{" "}
                                </span>
                                <span className={dark ? "text-[#4ADE80]" : "text-[#1D691A]"}>
                                  &quot;Rust + CPU Rasterizer&quot;
                                </span>
                              </div>
                              <div className="border-b border-black/[0.06] px-2.5 py-1.5">
                                <span className={dark ? "text-[#E879F9]" : "text-[#8B3A70]"}>
                                  storage:{" "}
                                </span>
                                <span className={dark ? "text-[#4ADE80]" : "text-[#1D691A]"}>
                                  &quot;Plain .md files&quot;
                                </span>
                              </div>
                              <div className="px-2.5 py-1.5">
                                <span className={dark ? "text-[#E879F9]" : "text-[#8B3A70]"}>
                                  workspace:{" "}
                                </span>
                                <span className={dark ? "text-[#4ADE80]" : "text-[#1D691A]"}>
                                  &quot;Local folder&quot;
                                </span>
                              </div>
                            </div>
                          )}

                          {/* Writing Child Node */}
                          {!collapsedJsonBranches.writing && (
                            <div
                              className={`absolute top-[134px] left-[232px] w-[126px] overflow-hidden rounded-[8px] border font-mono text-[10.5px] shadow-2xs ${
                                dark ? "border-white/10 bg-[#2A2B30]" : "border-black/[0.1] bg-[#E6E7E9]"
                              }`}
                            >
                              <div className="border-b border-black/[0.06] px-2.5 py-1.5">
                                <span className={dark ? "text-[#E879F9]" : "text-[#8B3A70]"}>
                                  liveFormat:{" "}
                                </span>
                                <span className="text-[#3B82F6]">true</span>
                              </div>
                              <div className="border-b border-black/[0.06] px-2.5 py-1.5">
                                <span className={dark ? "text-[#E879F9]" : "text-[#8B3A70]"}>
                                  frontmatter:{" "}
                                </span>
                                <span className={dark ? "text-[#4ADE80]" : "text-[#1D691A]"}>
                                  &quot;YAML&quot;
                                </span>
                              </div>
                              <button
                                type="button"
                                onClick={() =>
                                  setCollapsedJsonBranches((p) => ({ ...p, links: !p.links }))
                                }
                                className="flex w-full cursor-pointer items-center justify-between px-2.5 py-1.5 text-left hover:bg-black/[0.04]"
                              >
                                <span>
                                  {collapsedJsonBranches.links ? "+ " : "− "}
                                  <span className={dark ? "text-[#E879F9]" : "text-[#8B3A70]"}>
                                    links:
                                  </span>
                                </span>
                                <span className="opacity-60">[2]</span>
                              </button>
                            </div>
                          )}

                          {/* Links Grandchild Node */}
                          {!collapsedJsonBranches.writing && !collapsedJsonBranches.links && (
                            <div
                              className={`absolute top-[138px] left-[444px] w-[148px] overflow-hidden rounded-[8px] border font-mono text-[10.5px] shadow-2xs ${
                                dark ? "border-white/10 bg-[#2A2B30]" : "border-black/[0.1] bg-[#E6E7E9]"
                              }`}
                            >
                              <div className="border-b border-black/[0.06] px-2.5 py-1.5">
                                <span className="opacity-60">[0]: </span>
                                <span className={dark ? "text-[#4ADE80]" : "text-[#1D691A]"}>
                                  &quot;Markdown&quot;
                                </span>
                              </div>
                              <div className="px-2.5 py-1.5">
                                <span className="opacity-60">[1]: </span>
                                <span className={dark ? "text-[#4ADE80]" : "text-[#1D691A]"}>
                                  &quot;WikiLinks&quot;
                                </span>
                              </div>
                            </div>
                          )}

                          {/* Previews Child Node */}
                          {!collapsedJsonBranches.previews && (
                            <div
                              className={`absolute top-[236px] left-[232px] w-[134px] overflow-hidden rounded-[8px] border font-mono text-[10.5px] shadow-2xs ${
                                dark ? "border-white/10 bg-[#2A2B30]" : "border-black/[0.1] bg-[#E6E7E9]"
                              }`}
                            >
                              {["Markdown", "LaTeX", "Mermaid", "PDF", "DOCX", "JSON Graph"].map(
                                (item, i) => (
                                  <div
                                    key={item}
                                    className="border-b border-black/[0.06] px-2.5 py-1 last:border-b-0"
                                  >
                                    <span className="opacity-60">[{i}]: </span>
                                    <span className={dark ? "text-[#4ADE80]" : "text-[#1D691A]"}>
                                      &quot;{item}&quot;
                                    </span>
                                  </div>
                                )
                              )}
                            </div>
                          )}
                        </div>
                      </div>
                    )}
                  </div>
                </div>
              ) : activeNote ? (
                /* VIEW 2: Live-Formatted Markdown Note + Split / Source View */
                <div
                  className={`grid min-h-0 flex-1 overflow-hidden ${
                    mdViewMode === "split" ? "grid-cols-2" : "grid-cols-1"
                  }`}
                >
                  {/* SOURCE PANE */}
                  {mdViewMode !== "preview" && (
                    <div
                      className={`flex min-h-0 flex-col overflow-hidden ${
                        mdViewMode === "split"
                          ? dark
                            ? "border-r border-white/[0.07]"
                            : "border-r border-black/[0.06]"
                          : ""
                      } ${dark ? "bg-[#1B1C20]" : "bg-[#F5F5F7]"}`}
                    >
                      <div
                        className={`flex items-center justify-between border-b px-4 py-1.5 text-[11px] ${
                          dark
                            ? "border-white/[0.06] text-[#9CA3AF]"
                            : "border-black/[0.05] text-[#6E6E73]"
                        }`}
                      >
                        <span className="font-mono">{activeNote.filename}</span>
                        <span className="rounded bg-[#16805F]/15 px-1.5 py-0.5 text-[10px] font-medium text-[#16805F]">
                          {ui.cleanMdLabel}
                        </span>
                      </div>
                      <pre
                        className={`flex-1 overflow-y-auto px-5 py-4 font-mono text-[12px] leading-[1.7] whitespace-pre-wrap ${
                          dark ? "text-[#D1D5DB]" : "text-[#333333]"
                        }`}
                      >
                        {buildPlainMarkdownSource(activeNote)}
                      </pre>
                    </div>
                  )}

                  {/* LIVE FORMATTED PREVIEW & EDITOR PANE */}
                  {mdViewMode !== "source" && (
                    <div className="flex-1 overflow-y-auto px-8 pt-3 pb-10 sm:px-10">
                      <div className="mx-auto max-w-[650px]">
                        {/* AI Attribution Live Status Strip when note has AI spans or is Agent Collaboration */}
                        {(activeNote.id === "agent-collab" || noteAttributionStats.ai > 0) &&
                          attributionEnabled && (
                            <div
                              className={`mb-4 flex flex-wrap items-center justify-between gap-2 rounded-[10px] border px-3 py-2 text-[11.5px] ${
                                dark
                                  ? "border-[#3B82F6]/30 bg-[#3B82F6]/10 text-[#BFDBFE]"
                                  : "border-[#3B82F6]/25 bg-[#EFF6FF] text-[#1E40AF]"
                              }`}
                            >
                              <div className="flex min-w-0 flex-wrap items-center gap-2">
                                <span className="inline-flex items-center gap-1 font-semibold">
                                  <span className="size-1.5 rounded-full bg-[#3B82F6]" />
                                  {ui.aiAttributionBadge}
                                </span>
                                <span className="opacity-75">
                                  AI {noteAttributionStats.ai} /{" "}
                                  {Math.max(0, noteAttributionStats.total - noteAttributionStats.ai)}{" "}
                                  {locale === "zh-CN" ? "人类字符" : "human chars"}
                                </span>
                                {noteAttributionStats.agents.map((ag) => (
                                  <span
                                    key={ag}
                                    className={`rounded px-1.5 py-0.5 font-mono text-[10px] ${
                                      dark ? "bg-white/10" : "bg-white/80"
                                    }`}
                                  >
                                    {ag}
                                  </span>
                                ))}
                              </div>

                              <button
                                type="button"
                                onClick={() => handleSimulateCliWrite(activeNote.id)}
                                className="inline-flex cursor-pointer items-center gap-1 rounded-md bg-[#3B82F6] px-2.5 py-1 text-[11px] font-medium text-white shadow-2xs transition-colors hover:bg-[#2563EB]"
                              >
                                <TerminalIcon className="size-3" />
                                <span>{ui.simulateAgentBtn}</span>
                              </button>
                            </div>
                          )}

                        {/* Collapsible Properties Card */}
                        {(activeNote.id === "agent-collab" ||
                          activeNote.id === "sir-modeling" ||
                          activeNote.id === "evergreen-core" ||
                          activeNote.id === "reading-list") && (
                          <div
                            className={`mb-5 rounded-[12px] px-4 py-2.5 text-[12px] ${
                              dark ? "bg-[#2A2B31]" : "bg-[#E4E5E7]"
                            }`}
                          >
                            <div className="flex items-center justify-between">
                              <button
                                type="button"
                                onClick={() => setPropsExpanded((v) => !v)}
                                className="flex cursor-pointer items-center gap-1.5 font-medium opacity-80"
                              >
                                {propsExpanded ? (
                                  <ChevronDownIcon className="size-3.5" />
                                ) : (
                                  <ChevronRightIcon className="size-3.5" />
                                )}
                                <span>{ui.propertiesTitle}</span>
                              </button>

                              <div className="flex items-center gap-2.5">
                                <button
                                  type="button"
                                  onClick={() => {
                                    setPropsExpanded(true);
                                    setAddingTag(true);
                                  }}
                                  className="cursor-pointer text-[11.5px] font-medium opacity-75 hover:opacity-100"
                                >
                                  {ui.addPropertyLabel}
                                </button>
                                <div className="flex items-center rounded-md bg-black/[0.08] p-0.5">
                                  <button
                                    type="button"
                                    onClick={() => setRawYamlView(false)}
                                    className={`inline-flex size-5 cursor-pointer items-center justify-center rounded ${
                                      !rawYamlView ? "bg-white text-[#4183C4] shadow-2xs" : "opacity-60"
                                    }`}
                                  >
                                    <ListIcon className="size-3" />
                                  </button>
                                  <button
                                    type="button"
                                    onClick={() => setRawYamlView(true)}
                                    className={`inline-flex size-5 cursor-pointer items-center justify-center rounded font-mono text-[10px] ${
                                      rawYamlView ? "bg-white text-[#4183C4] shadow-2xs" : "opacity-60"
                                    }`}
                                  >
                                    &#123;&#125;
                                  </button>
                                </div>
                              </div>
                            </div>

                            {propsExpanded &&
                              (rawYamlView ? (
                                <pre className="mt-3 overflow-x-auto border-t border-black/[0.06] pt-2.5 font-mono text-[11.5px] leading-relaxed opacity-80">
                                  {[
                                    "---",
                                    `topic: ${activeNote.topic ?? "General"}`,
                                    `status: ${activeNote.status}`,
                                    `date: ${activeNote.updatedAt}`,
                                    `tags: [${activeNote.tags.join(", ")}]`,
                                    `reviewed: ${activeNote.reviewed}`,
                                    "---",
                                  ].join("\n")}
                                </pre>
                              ) : (
                                <div className="mt-3 space-y-2 border-t border-black/[0.06] pt-2.5">
                                  {activeNote.topic && (
                                    <div className="grid grid-cols-[120px_1fr] items-center">
                                      <span className="flex items-center gap-2 opacity-65">
                                        <TypeIcon className="size-3.5" />
                                        {ui.propTopic}
                                      </span>
                                      <span>{activeNote.topic}</span>
                                    </div>
                                  )}

                                  <div className="grid grid-cols-[120px_1fr] items-center">
                                    <span className="flex items-center gap-2 opacity-65">
                                      <TypeIcon className="size-3.5" />
                                      {ui.propStatus}
                                    </span>
                                    <div>
                                      <button
                                        type="button"
                                        onClick={() => handleCycleStatus(activeNote.id)}
                                        className="cursor-pointer rounded px-1.5 py-0.5 text-left transition-colors hover:bg-black/[0.05]"
                                      >
                                        {activeNote.status}
                                      </button>
                                    </div>
                                  </div>

                                  <div className="grid grid-cols-[120px_1fr] items-center">
                                    <span className="flex items-center gap-2 opacity-65">
                                      <CalendarIcon className="size-3.5" />
                                      {ui.propDate}
                                    </span>
                                    <span className="font-num">{activeNote.updatedAt}</span>
                                  </div>

                                  <div className="grid grid-cols-[120px_1fr] items-center">
                                    <span className="flex items-center gap-2 opacity-65">
                                      <ListIcon className="size-3.5" />
                                      {ui.propTags}
                                    </span>
                                    <div className="flex flex-wrap items-center gap-1.5">
                                      {activeNote.tags.map((tag) => (
                                        <span
                                          key={tag}
                                          className="inline-flex items-center gap-1 rounded-[5px] bg-[#CFE3DE] px-2 py-0.5 text-[11px] font-medium text-[#2A3F3A]"
                                        >
                                          <span>{tag}</span>
                                          <button
                                            type="button"
                                            onClick={() => handleRemoveTag(activeNote.id, tag)}
                                            className="cursor-pointer opacity-60 hover:opacity-100"
                                          >
                                            <XIcon className="size-2.5" />
                                          </button>
                                        </span>
                                      ))}
                                      {addingTag ? (
                                        <form
                                          onSubmit={(e) => {
                                            e.preventDefault();
                                            handleAddTag(activeNote.id);
                                          }}
                                        >
                                          <input
                                            type="text"
                                            autoFocus
                                            value={newTagText}
                                            onChange={(e) => setNewTagText(e.target.value)}
                                            onBlur={() => handleAddTag(activeNote.id)}
                                            placeholder="tag"
                                            className="h-5 w-16 rounded border border-[#4183C4] bg-white px-1.5 text-[11px] text-[#1C1C1E] outline-none"
                                          />
                                        </form>
                                      ) : (
                                        <button
                                          type="button"
                                          onClick={() => setAddingTag(true)}
                                          className="inline-flex size-5 cursor-pointer items-center justify-center rounded opacity-70 hover:bg-black/[0.06]"
                                        >
                                          <PlusIcon className="size-3" />
                                        </button>
                                      )}
                                    </div>
                                  </div>

                                  <div className="grid grid-cols-[120px_1fr] items-center">
                                    <span className="flex items-center gap-2 opacity-65">
                                      <CheckSquareIcon className="size-3.5" />
                                      {ui.propReviewed}
                                    </span>
                                    <div>
                                      <button
                                        type="button"
                                        role="switch"
                                        aria-checked={activeNote.reviewed}
                                        onClick={() => handleToggleReviewed(activeNote.id)}
                                        className={`relative inline-flex h-[18px] w-[32px] cursor-pointer items-center rounded-full transition-colors ${
                                          activeNote.reviewed ? "bg-[#3B76B8]" : "bg-[#C7C9CE]"
                                        }`}
                                      >
                                        <span
                                          className={`inline-block size-[14px] rounded-full bg-white shadow-xs transition-transform ${
                                            activeNote.reviewed ? "translate-x-[16px]" : "translate-x-[2px]"
                                          }`}
                                        />
                                      </button>
                                    </div>
                                  </div>
                                </div>
                              ))}
                          </div>
                        )}

                        {/* Editable Document Title */}
                        <input
                          type="text"
                          value={activeNote.title}
                          onChange={(e) => handleTitleChange(activeNote.id, e.target.value)}
                          className="mb-4 w-full bg-transparent text-[28px] font-bold tracking-[-0.02em] outline-none"
                        />

                        {/* Callout */}
                        {activeNote.callout && (
                          <div className="mb-5 border-l-[3px] border-[#2F6FEB] py-0.5 pl-3.5">
                            <div className="mb-1 text-[13.5px] font-semibold text-[#2F6FEB]">
                              {activeNote.callout.kind}
                            </div>
                            <p
                              className={`text-[14px] leading-[1.6] ${
                                dark ? "text-[#D1D5DB]" : "text-[#333333]"
                              }`}
                            >
                              {activeNote.callout.body}
                              {activeNote.callout.linkLabel && activeNote.callout.linkTargetId && (
                                <button
                                  type="button"
                                  onClick={() =>
                                    navigateTo({
                                      kind: "note",
                                      noteId: activeNote.callout!.linkTargetId!,
                                    })
                                  }
                                  className="cursor-pointer font-medium text-[#2F6FEB] hover:underline"
                                >
                                  {activeNote.callout.linkLabel}
                                </button>
                              )}
                              .
                            </p>
                          </div>
                        )}

                        {/* Editable Live-Formatted Paragraphs + AI Attribution Real-Time Split */}
                        <div className="space-y-4">
                          {activeNote.sections.map((sec, idx) => {
                            const isEditing = editingSectionId === sec.id;
                            const hasAi =
                              attributionEnabled &&
                              showHighlights &&
                              sec.aiSpans &&
                              sec.aiSpans.length > 0;
                            const dimmed =
                              focusMode && focusedSectionId !== null && focusedSectionId !== sec.id;

                            return (
                              <div
                                key={sec.id}
                                className={`relative rounded-[8px] transition-opacity duration-150 ${
                                  dimmed ? "opacity-35" : "opacity-100"
                                }`}
                              >
                                {selectionBar && selectionBar.sectionIdx === idx && (
                                  <div
                                    className={`absolute -top-10 left-0 z-10 flex items-center gap-1 rounded-[9px] border px-1.5 py-1 shadow-md ${
                                      dark
                                        ? "border-white/10 bg-[#2C2D33]"
                                        : "border-black/[0.08] bg-white"
                                    }`}
                                  >
                                    <button
                                      type="button"
                                      onMouseDown={(e) => {
                                        e.preventDefault();
                                        applyInlineFormat(["**", "**"]);
                                      }}
                                      className="inline-flex size-6 cursor-pointer items-center justify-center rounded hover:bg-black/[0.06]"
                                    >
                                      <BoldIcon className="size-3.5" />
                                    </button>
                                    <button
                                      type="button"
                                      onMouseDown={(e) => {
                                        e.preventDefault();
                                        applyInlineFormat(["*", "*"]);
                                      }}
                                      className="inline-flex size-6 cursor-pointer items-center justify-center rounded hover:bg-black/[0.06]"
                                    >
                                      <ItalicIcon className="size-3.5" />
                                    </button>
                                    <button
                                      type="button"
                                      onMouseDown={(e) => {
                                        e.preventDefault();
                                        applyInlineFormat(["`", "`"]);
                                      }}
                                      className="inline-flex size-6 cursor-pointer items-center justify-center rounded hover:bg-black/[0.06]"
                                    >
                                      <Code2Icon className="size-3.5" />
                                    </button>
                                    <button
                                      type="button"
                                      onMouseDown={(e) => {
                                        e.preventDefault();
                                        applyInlineFormat(["==", "=="]);
                                      }}
                                      className="inline-flex size-6 cursor-pointer items-center justify-center rounded hover:bg-black/[0.06]"
                                    >
                                      <HighlighterIcon className="size-3.5 text-[#4183C4]" />
                                    </button>
                                    <button
                                      type="button"
                                      onMouseDown={(e) => {
                                        e.preventDefault();
                                        applyInlineFormat(["[[", "]]"]);
                                      }}
                                      className="inline-flex size-6 cursor-pointer items-center justify-center rounded hover:bg-black/[0.06]"
                                    >
                                      <Link2Icon className="size-3.5" />
                                    </button>
                                  </div>
                                )}

                                {sec.heading && (
                                  <div className="mb-1.5 flex items-center justify-between gap-2">
                                    <h3 className="text-[17px] font-semibold">{sec.heading}</h3>
                                    {hasAi && sec.aiSpans?.[0] && (
                                      <span
                                        className={`rounded px-1.5 py-0.5 font-mono text-[10px] ${
                                          dark
                                            ? "bg-[#3B82F6]/20 text-[#93C5FD]"
                                            : "bg-[#DBEAFE] text-[#1D4ED8]"
                                        }`}
                                      >
                                        {sec.aiSpans[0].agent} · {sec.aiSpans[0].model}
                                      </span>
                                    )}
                                  </div>
                                )}

                                {isEditing ? (
                                  <div>
                                    <textarea
                                      autoFocus
                                      value={sec.body}
                                      onFocus={() => setFocusedSectionId(sec.id)}
                                      onBlur={() => {
                                        setEditingSectionId(null);
                                        setSelectionBar(null);
                                      }}
                                      onSelect={(e) => {
                                        const el = e.currentTarget;
                                        if (el.selectionEnd > el.selectionStart) {
                                          setSelectionBar({
                                            sectionIdx: idx,
                                            start: el.selectionStart,
                                            end: el.selectionEnd,
                                          });
                                        } else {
                                          setSelectionBar(null);
                                        }
                                      }}
                                      onChange={(e) =>
                                        handleSectionBodyChange(activeNote.id, idx, e.target.value)
                                      }
                                      rows={Math.max(3, Math.ceil(sec.body.length / 56))}
                                      className={`w-full resize-none rounded-[6px] border px-2 py-1 text-[14.5px] leading-[1.7] outline-none ${
                                        dark
                                          ? "border-[#3B82F6]/45 bg-white/[0.04] text-[#F3F4F6]"
                                          : "border-[#3B82F6]/40 bg-white/70 text-[#222224]"
                                      }`}
                                    />
                                    {sec.aiSpans && sec.aiSpans.length > 0 && (
                                      <div
                                        className={`mt-1.5 rounded-[6px] px-2.5 py-1.5 text-[13px] leading-[1.6] ${
                                          dark ? "bg-white/[0.03]" : "bg-black/[0.025]"
                                        }`}
                                      >
                                        {renderBodyWithAiSpans(
                                          sec.body,
                                          sec.aiSpans,
                                          attributionEnabled && showHighlights,
                                          dark,
                                          navigateByTitle
                                        )}
                                      </div>
                                    )}
                                  </div>
                                ) : (
                                  <div
                                    role="textbox"
                                    tabIndex={0}
                                    onClick={() => {
                                      setFocusedSectionId(sec.id);
                                      setEditingSectionId(sec.id);
                                    }}
                                    onKeyDown={(e) => {
                                      if (e.key === "Enter") {
                                        setFocusedSectionId(sec.id);
                                        setEditingSectionId(sec.id);
                                      }
                                    }}
                                    className={`cursor-text rounded-[6px] px-1 py-0.5 text-[14.5px] leading-[1.75] transition-colors ${
                                      dark
                                        ? "text-[#D4D6DC] hover:bg-white/[0.03]"
                                        : "text-[#333333] hover:bg-black/[0.025]"
                                    }`}
                                  >
                                    {renderBodyWithAiSpans(
                                      sec.body,
                                      sec.aiSpans,
                                      attributionEnabled && showHighlights,
                                      dark,
                                      navigateByTitle
                                    )}
                                    {sec.aiSpans && sec.aiSpans.length > 0 && (
                                      <div
                                        className={`mt-1 text-[11px] ${
                                          dark ? "text-[#9CA3AF]" : "text-[#6E6E73]"
                                        }`}
                                      >
                                        {ui.humanSplitHint}
                                      </div>
                                    )}
                                  </div>
                                )}
                              </div>
                            );
                          })}
                        </div>

                        {/* Bullet List */}
                        {activeNote.bullets && (
                          <ul
                            className={`mt-3 space-y-1.5 pl-4 text-[14px] ${
                              dark ? "text-[#D4D6DC]" : "text-[#333333]"
                            }`}
                          >
                            {activeNote.bullets.map((b) => (
                              <li key={b} className="list-disc">
                                {renderFormattedInline(b, dark, navigateByTitle)}
                              </li>
                            ))}
                          </ul>
                        )}

                        {/* Math Equations */}
                        {activeNote.mathFormula && (
                          <div className="my-5 flex flex-wrap items-center justify-center gap-1 py-2 font-serif text-[16px]">
                            {activeNote.mathFormula.equations.map((eq, i) => (
                              <span key={i} className="inline-flex items-center gap-1.5">
                                {eq.prefix && <span className="whitespace-pre italic">{eq.prefix}</span>}
                                <span className="inline-flex flex-col items-center leading-tight">
                                  <span
                                    className={`border-b px-1 pb-0.5 text-[14.5px] italic ${
                                      dark ? "border-[#9CA3AF]" : "border-[#333333]"
                                    }`}
                                  >
                                    {eq.num}
                                  </span>
                                  <span className="pt-0.5 text-[14.5px] italic">{eq.den}</span>
                                </span>
                                {eq.suffix && <span className="whitespace-pre italic">{eq.suffix}</span>}
                              </span>
                            ))}
                          </div>
                        )}

                        {/* Mermaid Flowchart Pills */}
                        {activeNote.mermaidNodes && (
                          <div className="my-5 flex flex-wrap items-center justify-center gap-2">
                            {activeNote.mermaidNodes.map((node, i) => (
                              <div key={node.label} className="flex items-center gap-2">
                                <span
                                  className={`rounded-[9px] border px-3 py-1.5 text-[12px] font-medium ${
                                    dark
                                      ? "border-white/15 bg-[#2A2B30] text-[#E5E7EB]"
                                      : "border-black/[0.15] bg-[#E6E7E9] text-[#2C2C2E]"
                                  }`}
                                >
                                  {node.label}
                                </span>
                                {node.edge && (
                                  <span className="flex items-center gap-1 text-[11px] opacity-65">
                                    <span className="h-px w-4 bg-current" />
                                    <span className="font-mono">{node.edge}</span>
                                    <span className="h-px w-4 bg-current" />
                                    <span>›</span>
                                  </span>
                                )}
                                {!node.edge && i < activeNote.mermaidNodes!.length - 1 && (
                                  <span className="opacity-50">→</span>
                                )}
                              </div>
                            ))}
                          </div>
                        )}

                        {/* Table */}
                        {activeNote.table && (
                          <div
                            className={`mt-5 overflow-x-auto rounded-[10px] border ${
                              dark
                                ? "border-white/10 bg-[#27282E]"
                                : "border-black/[0.1] bg-[#E8E9EB]"
                            }`}
                          >
                            <table className="w-full border-collapse text-left text-[12.5px]">
                              <thead>
                                <tr className="border-b border-black/[0.08]">
                                  {activeNote.table.headers.map((h) => (
                                    <th key={h} className="px-3.5 py-2.5 font-semibold">
                                      {h}
                                    </th>
                                  ))}
                                </tr>
                              </thead>
                              <tbody className={dark ? "bg-[#222327]" : "bg-[#ECECED]"}>
                                {activeNote.table.rows.map((row, rIdx) => (
                                  <tr
                                    key={rIdx}
                                    className="border-b border-black/[0.06] last:border-b-0"
                                  >
                                    {row.map((cell, cIdx) => (
                                      <td key={cIdx} className="px-3.5 py-2.5">
                                        {cell}
                                      </td>
                                    ))}
                                  </tr>
                                ))}
                              </tbody>
                            </table>
                          </div>
                        )}

                        {/* Clickable WikiLinks */}
                        {activeNote.wikiLinks.length > 0 && (
                          <div className="mt-6 flex flex-wrap items-center gap-2">
                            {activeNote.wikiLinks.map((wl) => (
                              <button
                                key={wl.targetId}
                                type="button"
                                onClick={() => navigateTo({ kind: "note", noteId: wl.targetId })}
                                className={`cursor-pointer rounded-md px-2 py-0.5 text-[12px] font-medium hover:opacity-85 ${
                                  dark
                                    ? "bg-[#3B82F6]/20 text-[#93C5FD]"
                                    : "bg-[#DCE6F2] text-[#2F6FEB]"
                                }`}
                              >
                                [[{wl.label}]]
                              </button>
                            ))}
                          </div>
                        )}
                      </div>
                    </div>
                  )}
                </div>
              ) : null}
            </div>
          </div>

          {/* Embedded Native-Style Settings Modal (matching Plinth + Quiet.md Agent Connector) */}
          {settingsOpen && (
            <div
              className="absolute inset-0 z-30 flex items-center justify-center bg-black/35 p-4 backdrop-blur-[2px]"
              onClick={() => setSettingsOpen(false)}
            >
              <div
                onClick={(e) => e.stopPropagation()}
                className={`flex h-[492px] w-full max-w-[780px] overflow-hidden rounded-[14px] border shadow-2xl ${
                  dark
                    ? "border-white/12 bg-[#232429] text-[#F3F4F6]"
                    : "border-black/[0.12] bg-[#F7F7F8] text-[#1C1C1E]"
                }`}
              >
                {/* Left Settings Nav */}
                <div
                  className={`flex w-[196px] shrink-0 flex-col border-r p-3 ${
                    dark
                      ? "border-white/[0.07] bg-[#1E1F23]"
                      : "border-black/[0.06] bg-[#EFEFF1]"
                  }`}
                >
                  <div className="mb-3 px-2 text-[12px] font-semibold opacity-60">
                    {ui.settingsModal.title}
                  </div>
                  <nav className="space-y-1">
                    {(
                      [
                        { id: "appearance", label: ui.settingsModal.navAppearance, icon: PaletteIcon },
                        { id: "editor", label: ui.settingsModal.navEditor, icon: FileTextIcon },
                        { id: "shortcuts", label: ui.settingsModal.navShortcuts, icon: KeyboardIcon },
                        { id: "agent", label: ui.settingsModal.navAgent, icon: Code2Icon },
                        { id: "about", label: ui.settingsModal.navAbout, icon: InfoIcon },
                      ] as const
                    ).map((item) => {
                      const Icon = item.icon;
                      const active = settingsTab === item.id;
                      return (
                        <button
                          key={item.id}
                          type="button"
                          onClick={() => setSettingsTab(item.id)}
                          className={`flex w-full cursor-pointer items-center gap-2.5 rounded-[8px] px-2.5 py-1.5 text-left text-[13px] transition-colors ${
                            active
                              ? dark
                                ? "border border-white/10 bg-[#2E3037] font-medium text-white"
                                : "border border-black/[0.08] bg-white font-medium text-[#1C1C1E] shadow-2xs"
                              : dark
                                ? "text-[#9CA3AF] hover:bg-white/[0.06]"
                                : "text-[#5D5E62] hover:bg-black/[0.04]"
                          }`}
                        >
                          <Icon className="size-3.5 shrink-0 opacity-75" />
                          <span className="truncate">{item.label}</span>
                        </button>
                      );
                    })}
                  </nav>
                </div>

                {/* Right Settings Content */}
                <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
                  <div className="flex items-center justify-between px-6 pt-5 pb-3">
                    <h3 className="text-[17px] font-semibold">
                      {settingsTab === "appearance" && ui.settingsModal.navAppearance}
                      {settingsTab === "editor" && ui.settingsModal.navEditor}
                      {settingsTab === "shortcuts" && ui.settingsModal.navShortcuts}
                      {settingsTab === "agent" && ui.settingsModal.navAgent}
                      {settingsTab === "about" && ui.settingsModal.navAbout}
                    </h3>
                    <button
                      type="button"
                      onClick={() => setSettingsOpen(false)}
                      className="inline-flex size-7 cursor-pointer items-center justify-center rounded-md opacity-60 hover:bg-black/[0.06] hover:opacity-100"
                    >
                      <XIcon className="size-4" />
                    </button>
                  </div>

                  <div className="flex-1 space-y-3.5 overflow-y-auto px-6 pb-6">
                    {settingsTab === "agent" && (
                      <>
                        {/* Card 1: Install the Skill */}
                        <div
                          className={`rounded-[12px] border p-4 ${
                            dark
                              ? "border-white/[0.08] bg-[#2B2C32]"
                              : "border-black/[0.07] bg-white"
                          }`}
                        >
                          <div className="flex items-center gap-2">
                            <span className="text-[13.5px] font-semibold">
                              {ui.settingsModal.agentSkillTitle}
                            </span>
                            <span
                              className={`rounded-full px-2 py-0.5 text-[10.5px] font-medium ${
                                dark
                                  ? "bg-white/10 text-[#E5E7EB]"
                                  : "bg-[#F0F0F2] text-[#5D5E62]"
                              }`}
                            >
                              {ui.settingsModal.agentSkillBadge}
                            </span>
                          </div>
                          <p
                            className={`mt-1 text-[12px] ${
                              dark ? "text-[#9CA3AF]" : "text-[#6E6E73]"
                            }`}
                          >
                            {ui.settingsModal.agentSkillDesc}
                          </p>
                          <div
                            className={`mt-2.5 flex items-center justify-between gap-2 rounded-[8px] px-3 py-2 font-mono text-[12px] ${
                              dark ? "bg-[#1C1D21]" : "bg-[#F4F4F5]"
                            }`}
                          >
                            <span className="truncate">{ui.settingsModal.agentSkillCmd}</span>
                            <button
                              type="button"
                              onClick={() =>
                                handleCopySnippet("skill", ui.settingsModal.agentSkillCmd)
                              }
                              className="inline-flex size-6 shrink-0 cursor-pointer items-center justify-center rounded opacity-70 hover:bg-black/10 hover:opacity-100"
                            >
                              {copiedId === "skill" ? (
                                <CheckIcon className="size-3.5 text-[#16805F]" />
                              ) : (
                                <CopyIcon className="size-3.5" />
                              )}
                            </button>
                          </div>
                        </div>

                        {/* Card 2: Let Your Agent Set It Up */}
                        <div
                          className={`rounded-[12px] border p-4 ${
                            dark
                              ? "border-white/[0.08] bg-[#2B2C32]"
                              : "border-black/[0.07] bg-white"
                          }`}
                        >
                          <div className="text-[13.5px] font-semibold">
                            {ui.settingsModal.agentPromptTitle}
                          </div>
                          <p
                            className={`mt-1 text-[12px] ${
                              dark ? "text-[#9CA3AF]" : "text-[#6E6E73]"
                            }`}
                          >
                            {ui.settingsModal.agentPromptDesc}
                          </p>
                          <div
                            className={`mt-2.5 flex items-start justify-between gap-2 rounded-[8px] px-3 py-2 text-[12px] leading-relaxed ${
                              dark ? "bg-[#1C1D21]" : "bg-[#F4F4F5]"
                            }`}
                          >
                            <span className="break-all">{ui.settingsModal.agentPromptText}</span>
                            <button
                              type="button"
                              onClick={() =>
                                handleCopySnippet("prompt", ui.settingsModal.agentPromptText)
                              }
                              className="inline-flex size-6 shrink-0 cursor-pointer items-center justify-center rounded opacity-70 hover:bg-black/10 hover:opacity-100"
                            >
                              {copiedId === "prompt" ? (
                                <CheckIcon className="size-3.5 text-[#16805F]" />
                              ) : (
                                <CopyIcon className="size-3.5" />
                              )}
                            </button>
                          </div>
                        </div>

                        {/* Card 3: CLI (plinth-cli) */}
                        <div
                          className={`rounded-[12px] border p-4 ${
                            dark
                              ? "border-white/[0.08] bg-[#2B2C32]"
                              : "border-black/[0.07] bg-white"
                          }`}
                        >
                          <div className="text-[13.5px] font-semibold">
                            {ui.settingsModal.agentCliTitle}
                          </div>
                          <p
                            className={`mt-1 text-[12px] ${
                              dark ? "text-[#9CA3AF]" : "text-[#6E6E73]"
                            }`}
                          >
                            {ui.settingsModal.agentCliDesc}
                          </p>
                          <div className="mt-2.5 flex flex-wrap items-center gap-2.5">
                            <button
                              type="button"
                              onClick={() => {
                                setCliInstalled(true);
                                showToast(ui.settingsModal.agentCliInstalledHint);
                              }}
                              className={`cursor-pointer rounded-[7px] border px-3 py-1 text-[12px] font-medium transition-colors ${
                                cliInstalled
                                  ? dark
                                    ? "border-white/10 bg-white/5 text-[#9CA3AF]"
                                    : "border-black/10 bg-[#F4F4F5] text-[#6E6E73]"
                                  : dark
                                    ? "border-white/15 bg-white/10 hover:bg-white/15"
                                    : "border-black/12 bg-white hover:bg-[#F5F5F7]"
                              }`}
                            >
                              {cliInstalled
                                ? ui.settingsModal.agentCliInstalledLabel
                                : ui.settingsModal.agentCliInstallLabel}
                            </button>
                            <span
                              className={`text-[11.5px] ${
                                dark ? "text-[#9CA3AF]" : "text-[#7A7B80]"
                              }`}
                            >
                              {ui.settingsModal.agentCliInstalledHint}
                            </span>
                          </div>
                          <div
                            className={`mt-2.5 flex items-start justify-between gap-2 rounded-[8px] px-3 py-2 font-mono text-[11.5px] leading-relaxed whitespace-pre-wrap ${
                              dark ? "bg-[#1C1D21]" : "bg-[#F4F4F5]"
                            }`}
                          >
                            <span>{ui.settingsModal.agentCliExamples}</span>
                            <button
                              type="button"
                              onClick={() =>
                                handleCopySnippet("cli", ui.settingsModal.agentCliExamples)
                              }
                              className="inline-flex size-6 shrink-0 cursor-pointer items-center justify-center rounded opacity-70 hover:bg-black/10 hover:opacity-100"
                            >
                              {copiedId === "cli" ? (
                                <CheckIcon className="size-3.5 text-[#16805F]" />
                              ) : (
                                <CopyIcon className="size-3.5" />
                              )}
                            </button>
                          </div>
                        </div>

                        {/* Card 4: AI Attribution & Hooks */}
                        <div
                          className={`rounded-[12px] border p-4 ${
                            dark
                              ? "border-white/[0.08] bg-[#2B2C32]"
                              : "border-black/[0.07] bg-white"
                          }`}
                        >
                          <div className="text-[13.5px] font-semibold">
                            {ui.settingsModal.agentAttrTitle}
                          </div>
                          <div className="mt-3 space-y-3">
                            <div className="flex items-center justify-between gap-4">
                              <div>
                                <div className="text-[12.5px] font-medium">
                                  {ui.settingsModal.agentAttrEnabledLabel}
                                </div>
                                <div
                                  className={`text-[11.5px] ${
                                    dark ? "text-[#9CA3AF]" : "text-[#6E6E73]"
                                  }`}
                                >
                                  {ui.settingsModal.agentAttrEnabledDesc}
                                </div>
                              </div>
                              <button
                                type="button"
                                role="switch"
                                aria-checked={attributionEnabled}
                                onClick={() => setAttributionEnabled((v) => !v)}
                                className={`relative inline-flex h-[18px] w-[32px] shrink-0 cursor-pointer items-center rounded-full transition-colors ${
                                  attributionEnabled ? "bg-[#3B76B8]" : "bg-[#C7C9CE]"
                                }`}
                              >
                                <span
                                  className={`inline-block size-[14px] rounded-full bg-white shadow-xs transition-transform ${
                                    attributionEnabled ? "translate-x-[16px]" : "translate-x-[2px]"
                                  }`}
                                />
                              </button>
                            </div>

                            <div className="flex items-center justify-between gap-4 border-t border-black/[0.06] pt-3">
                              <div>
                                <div className="text-[12.5px] font-medium">
                                  {ui.settingsModal.agentAttrHighlightsLabel}
                                </div>
                                <div
                                  className={`text-[11.5px] ${
                                    dark ? "text-[#9CA3AF]" : "text-[#6E6E73]"
                                  }`}
                                >
                                  {ui.settingsModal.agentAttrHighlightsDesc}
                                </div>
                              </div>
                              <button
                                type="button"
                                role="switch"
                                aria-checked={showHighlights}
                                onClick={() => setShowHighlights((v) => !v)}
                                className={`relative inline-flex h-[18px] w-[32px] shrink-0 cursor-pointer items-center rounded-full transition-colors ${
                                  showHighlights ? "bg-[#3B76B8]" : "bg-[#C7C9CE]"
                                }`}
                              >
                                <span
                                  className={`inline-block size-[14px] rounded-full bg-white shadow-xs transition-transform ${
                                    showHighlights ? "translate-x-[16px]" : "translate-x-[2px]"
                                  }`}
                                />
                              </button>
                            </div>

                            <div className="border-t border-black/[0.06] pt-3">
                              <div className="mb-1.5 text-[12px] font-medium">
                                {ui.settingsModal.agentHookLabel}
                              </div>
                              <div
                                className={`flex items-center justify-between gap-2 rounded-[8px] px-3 py-2 font-mono text-[11.5px] ${
                                  dark ? "bg-[#1C1D21]" : "bg-[#F4F4F5]"
                                }`}
                              >
                                <span className="truncate">{ui.settingsModal.agentHookCmd}</span>
                                <button
                                  type="button"
                                  onClick={() =>
                                    handleCopySnippet("hook", ui.settingsModal.agentHookCmd)
                                  }
                                  className="inline-flex size-6 shrink-0 cursor-pointer items-center justify-center rounded opacity-70 hover:bg-black/10 hover:opacity-100"
                                >
                                  {copiedId === "hook" ? (
                                    <CheckIcon className="size-3.5 text-[#16805F]" />
                                  ) : (
                                    <CopyIcon className="size-3.5" />
                                  )}
                                </button>
                              </div>
                            </div>
                          </div>
                        </div>
                      </>
                    )}

                    {settingsTab === "appearance" && (
                      <div
                        className={`rounded-[12px] border p-4 ${
                          dark ? "border-white/[0.08] bg-[#2B2C32]" : "border-black/[0.07] bg-white"
                        }`}
                      >
                        <div className="flex items-center justify-between">
                          <span className="text-[13px] font-medium">
                            {ui.settingsModal.appearanceThemeLabel}
                          </span>
                          <div className="flex items-center gap-1 rounded-lg bg-black/[0.08] p-0.5 text-[12px]">
                            <button
                              type="button"
                              onClick={() => setDark(false)}
                              className={`cursor-pointer rounded-md px-3 py-1 font-medium transition-colors ${
                                !dark ? "bg-white text-[#1C1C1E] shadow-2xs" : "opacity-70"
                              }`}
                            >
                              {ui.settingsModal.appearanceLight}
                            </button>
                            <button
                              type="button"
                              onClick={() => setDark(true)}
                              className={`cursor-pointer rounded-md px-3 py-1 font-medium transition-colors ${
                                dark ? "bg-[#3A3C44] text-white shadow-2xs" : "opacity-70"
                              }`}
                            >
                              {ui.settingsModal.appearanceDark}
                            </button>
                          </div>
                        </div>
                      </div>
                    )}

                    {settingsTab === "editor" && (
                      <div
                        className={`space-y-4 rounded-[12px] border p-4 ${
                          dark ? "border-white/[0.08] bg-[#2B2C32]" : "border-black/[0.07] bg-white"
                        }`}
                      >
                        <div className="flex items-center justify-between gap-4">
                          <div>
                            <div className="text-[13px] font-medium">
                              {ui.settingsModal.editorFocusLabel}
                            </div>
                            <div className="text-[11.5px] opacity-65">
                              {ui.settingsModal.editorFocusDesc}
                            </div>
                          </div>
                          <button
                            type="button"
                            role="switch"
                            aria-checked={focusMode}
                            onClick={() => setFocusMode((v) => !v)}
                            className={`relative inline-flex h-[18px] w-[32px] shrink-0 cursor-pointer items-center rounded-full transition-colors ${
                              focusMode ? "bg-[#3B76B8]" : "bg-[#C7C9CE]"
                            }`}
                          >
                            <span
                              className={`inline-block size-[14px] rounded-full bg-white shadow-xs transition-transform ${
                                focusMode ? "translate-x-[16px]" : "translate-x-[2px]"
                              }`}
                            />
                          </button>
                        </div>

                        <div className="flex items-center justify-between border-t border-black/[0.06] pt-3">
                          <span className="text-[13px] font-medium">
                            {ui.settingsModal.editorModeLabel}
                          </span>
                          <div className="flex items-center gap-1 rounded-lg bg-black/[0.08] p-0.5 text-[11.5px]">
                            {(["preview", "split", "source"] as const).map((mode) => (
                              <button
                                key={mode}
                                type="button"
                                onClick={() => setMdViewMode(mode)}
                                className={`cursor-pointer rounded-md px-2.5 py-1 capitalize transition-colors ${
                                  mdViewMode === mode
                                    ? dark
                                      ? "bg-[#3A3C44] text-white shadow-2xs"
                                      : "bg-white text-[#1C1C1E] shadow-2xs"
                                    : "opacity-70"
                                }`}
                              >
                                {mode}
                              </button>
                            ))}
                          </div>
                        </div>
                      </div>
                    )}

                    {settingsTab === "shortcuts" && (
                      <div
                        className={`divide-y rounded-[12px] border ${
                          dark
                            ? "divide-white/[0.07] border-white/[0.08] bg-[#2B2C32]"
                            : "divide-black/[0.06] border-black/[0.07] bg-white"
                        }`}
                      >
                        {ui.settingsModal.shortcuts.map((s) => (
                          <div
                            key={s.keys}
                            className="flex items-center justify-between px-4 py-2.5 text-[12.5px]"
                          >
                            <span>{s.label}</span>
                            <kbd
                              className={`rounded border px-2 py-0.5 font-mono text-[11px] ${
                                dark
                                  ? "border-white/15 bg-white/5"
                                  : "border-black/10 bg-[#F4F4F5]"
                              }`}
                            >
                              {s.keys}
                            </kbd>
                          </div>
                        ))}
                      </div>
                    )}

                    {settingsTab === "about" && (
                      <div
                        className={`rounded-[12px] border p-5 text-[12.5px] leading-relaxed ${
                          dark ? "border-white/[0.08] bg-[#2B2C32]" : "border-black/[0.07] bg-white"
                        }`}
                      >
                        <div className="text-[15px] font-semibold">Plinth</div>
                        <p className="mt-1.5 opacity-75">{ui.settingsModal.aboutDesc}</p>
                      </div>
                    )}
                  </div>
                </div>
              </div>
            </div>
          )}

          {/* Centered ⌘P Quick Search Overlay */}
          {searchOpen && (
            <div
              className="absolute inset-0 z-20 flex items-center justify-center bg-black/35 p-4 backdrop-blur-[1px]"
              onClick={() => setSearchOpen(false)}
            >
              <div
                className={`flex w-full max-w-[740px] flex-col overflow-hidden rounded-[14px] border shadow-2xl ${
                  dark
                    ? "border-white/12 bg-[#232429] text-[#F3F4F6]"
                    : "border-black/[0.12] bg-[#ECECED] text-[#2C2C2E]"
                }`}
                onClick={(e) => e.stopPropagation()}
              >
                <div className="flex items-center gap-2.5 px-4 pt-3.5 pb-2.5">
                  <SearchIcon className="size-4 shrink-0 opacity-60" />
                  <input
                    ref={searchInputRef}
                    type="text"
                    value={searchQuery}
                    onChange={(e) => {
                      setSearchQuery(e.target.value);
                      setSearchSelected(0);
                    }}
                    placeholder={ui.searchPlaceholder}
                    className="flex-1 bg-transparent text-[14px] outline-none placeholder:opacity-50"
                  />
                  <button
                    type="button"
                    onClick={() => setSearchPreview((v) => !v)}
                    title={ui.previewToggleTip}
                    className="inline-flex size-7 cursor-pointer items-center justify-center rounded-md transition-colors hover:bg-black/[0.06]"
                    style={{ color: searchPreview ? "#2F6FEB" : "#7A7B80" }}
                  >
                    <ListIcon className="size-4" />
                  </button>
                  <button
                    type="button"
                    onClick={() => setSearchOpen(false)}
                    className="inline-flex size-7 cursor-pointer items-center justify-center rounded-md opacity-60 hover:bg-black/[0.06]"
                  >
                    <XIcon className="size-4" />
                  </button>
                </div>

                <div className="px-4 pb-2.5">
                  <button
                    type="button"
                    onClick={() => setTitlesOnly((v) => !v)}
                    className="inline-flex cursor-pointer items-center gap-1.5 rounded-md px-2 py-1 text-[11.5px] transition-colors hover:bg-black/[0.05]"
                    style={{
                      backgroundColor: titlesOnly ? "#DCE6F2" : "transparent",
                      color: titlesOnly ? "#2F6FEB" : "#7A7B80",
                    }}
                  >
                    <span className="font-mono text-[11px] opacity-70">Aa</span>
                    <span>{ui.titlesOnlyLabel}</span>
                  </button>
                </div>

                <div className="grid max-h-[340px] min-h-[260px] grid-cols-[1.05fr_0.95fr] gap-3 px-4 pb-3">
                  <div className="overflow-y-auto pr-1">
                    <div className="mb-1.5 px-2 text-[11px] font-medium opacity-60">
                      {ui.searchResultsHeader}
                    </div>
                    {searchHits.length === 0 ? (
                      <div className="px-2 py-6 text-[12.5px] opacity-60">{ui.searchEmpty}</div>
                    ) : (
                      searchHits.map((note, idx) => {
                        const active = idx === searchSelected;
                        return (
                          <button
                            key={note.id}
                            type="button"
                            onMouseEnter={() => setSearchSelected(idx)}
                            onClick={() => navigateTo({ kind: "note", noteId: note.id })}
                            className={`flex w-full cursor-pointer items-center gap-2 rounded-[8px] px-2.5 py-2 text-left transition-colors ${
                              active ? (dark ? "bg-white/10" : "bg-[#DFE0E3]") : ""
                            }`}
                          >
                            <FileTextIcon className="size-3.5 shrink-0 opacity-60" />
                            <span className="truncate text-[13px] font-medium">{note.title}</span>
                            {note.folder && (
                              <span className="truncate text-[11.5px] opacity-60">
                                {note.folder}
                              </span>
                            )}
                          </button>
                        );
                      })
                    )}
                  </div>

                  {searchPreview && (
                    <div
                      className={`overflow-y-auto rounded-[10px] border p-4 ${
                        dark
                          ? "border-white/[0.08] bg-[#2A2B30]"
                          : "border-black/[0.08] bg-[#F1F1F2]"
                      }`}
                    >
                      {previewNote ? (
                        <>
                          {previewNote.folder && (
                            <div className="mb-1 text-[11px] opacity-60">{previewNote.folder}</div>
                          )}
                          <div className="text-[16px] font-bold">{previewNote.title}</div>
                          <div className="mt-2.5 space-y-2 text-[12px] leading-relaxed opacity-80">
                            {previewNote.sections.map((s) => (
                              <div key={s.id}>
                                {s.heading && <div className="font-semibold">{s.heading}</div>}
                                <p>{s.body}</p>
                              </div>
                            ))}
                            {previewNote.bullets && (
                              <ul className="space-y-1 pl-4">
                                {previewNote.bullets.map((b) => (
                                  <li key={b} className="list-disc">
                                    {b}
                                  </li>
                                ))}
                              </ul>
                            )}
                          </div>
                        </>
                      ) : null}
                    </div>
                  )}
                </div>

                <div className="border-t border-black/[0.06] px-4 py-2 text-[11px] opacity-60">
                  {ui.searchKeysHint}
                </div>
              </div>
            </div>
          )}

          {/* Subtle In-Window Toast */}
          {toast && (
            <div className="pointer-events-none absolute right-4 bottom-4 z-40 rounded-lg border border-black/10 bg-[#1C1C1E]/90 px-3 py-1.5 text-[12px] font-medium text-white shadow-lg">
              {toast}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
