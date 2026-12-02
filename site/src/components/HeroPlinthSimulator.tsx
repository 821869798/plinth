"use client";

import {
  BoldIcon,
  BracesIcon,
  CalendarIcon,
  CheckSquareIcon,
  ChevronDownIcon,
  ChevronLeftIcon,
  ChevronRightIcon,
  ChevronsUpDownIcon,
  Code2Icon,
  Columns2Icon,
  EyeIcon,
  FileTextIcon,
  FilterIcon,
  FolderIcon,
  HighlighterIcon,
  ItalicIcon,
  Link2Icon,
  ListIcon,
  MinusIcon,
  PanelLeftIcon,
  PlusIcon,
  SearchIcon,
  TypeIcon,
  XIcon,
} from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import type { Locale, SiteContent, VaultNote } from "@/lib/content";

interface HeroPlinthSimulatorProps {
  locale: Locale;
  ui: SiteContent["simulatorUi"];
}

const DESKTOP_W = 1096;
const DESKTOP_H = 640;

type ViewLocation =
  | { kind: "home"; folder: string }
  | { kind: "note"; noteId: string };

type JsonViewMode = "graph" | "split" | "source";

function cloneNotes(notes: VaultNote[]): VaultNote[] {
  return notes.map((n) => ({
    ...n,
    tags: [...n.tags],
    callout: n.callout ? { ...n.callout } : undefined,
    sections: n.sections.map((s) => ({ ...s })),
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

export function HeroPlinthSimulator({ locale, ui }: HeroPlinthSimulatorProps) {
  const [notes, setNotes] = useState<VaultNote[]>(() => cloneNotes(ui.notes));
  const [history, setHistory] = useState<ViewLocation[]>([{ kind: "home", folder: "" }]);
  const [historyIdx, setHistoryIdx] = useState(0);

  const [sidebarOpen, setSidebarOpen] = useState(true);
  const [sortDesc, setSortDesc] = useState(false);
  const [expandedFolders, setExpandedFolders] = useState<Record<string, boolean>>({});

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

  const [selectionBar, setSelectionBar] = useState<{
    sectionIdx: number;
    start: number;
    end: number;
  } | null>(null);

  const searchInputRef = useRef<HTMLInputElement>(null);
  const stageRef = useRef<HTMLDivElement>(null);
  const [scale, setScale] = useState(1);

  useEffect(() => {
    const el = stageRef.current;
    if (!el) return;
    const update = () => {
      if (el.clientWidth > 0) {
        setScale(Math.min(1, el.clientWidth / DESKTOP_W));
      }
    };
    update();
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(update);
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    setNotes(cloneNotes(ui.notes));
    setHistory([{ kind: "home", folder: "" }]);
    setHistoryIdx(0);
    setRawYamlView(false);
    setJsonViewMode("graph");
    setJsonZoom(100);
    setCollapsedJsonBranches({});
    setSearchOpen(false);
    setSearchQuery("");
    setSelectionBar(null);
  }, [locale, ui.notes]);

  useEffect(() => {
    if (searchOpen) {
      searchInputRef.current?.focus();
    }
  }, [searchOpen]);

  const currentLoc = history[historyIdx] ?? { kind: "home", folder: "" };
  const canBack = historyIdx > 0;
  const canForward = historyIdx < history.length - 1;

  const navigateTo = (loc: ViewLocation) => {
    setSelectionBar(null);
    setAddingTag(false);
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

  const stepHistory = (delta: -1 | 1) => {
    const next = historyIdx + delta;
    if (next < 0 || next >= history.length) return;
    setHistoryIdx(next);
    setSelectionBar(null);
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
      updatedAt: "2026-12-01",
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
      prev.map((n) =>
        n.id === noteId
          ? { ...n, sections: n.sections.map((s, i) => (i === idx ? { ...s, body } : s)) }
          : n
      )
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
      prev.map((n) => (n.id === noteId ? { ...n, tags: n.tags.filter((t) => t !== tag) } : n))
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
      setSearchOpen((v) => !v);
      setSearchSelected(0);
    } else if (e.key === "Escape" && searchOpen) {
      setSearchOpen(false);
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

  return (
    <div
      id="simulator"
      ref={stageRef}
      tabIndex={-1}
      onKeyDown={handleWindowKeyDown}
      className="relative mx-auto w-full max-w-[1096px] outline-none"
      style={{ height: Math.round(DESKTOP_H * scale) }}
    >
      {/* Plinth Two-Island Native Window Frame (#DFE0E4 outer shell) */}
      <div
        style={{
          width: DESKTOP_W,
          height: DESKTOP_H,
          transform: `scale(${scale})`,
          transformOrigin: "top left",
        }}
        className="relative overflow-hidden rounded-[16px] border border-black/[0.1] bg-[#DFE0E4] p-[6px] shadow-[0_24px_70px_rgba(17,17,19,0.1),0_4px_16px_rgba(17,17,19,0.04)]"
      >
        <div className="grid h-[626px] grid-cols-[auto_1fr] gap-[6px]">
          {/* LEFT ISLAND: Sidebar Card (#ECECED) */}
          {sidebarOpen && (
            <aside className="flex w-[224px] shrink-0 flex-col justify-between rounded-[11px] border border-black/[0.06] bg-[#ECECED]">
              <div className="flex flex-col overflow-hidden">
                {/* Top Icon Bar: Collapse + Search + Filter */}
                <div className="flex items-center justify-between px-3 pt-2.5 pb-2">
                  <button
                    type="button"
                    onClick={() => setSidebarOpen(false)}
                    title="⌘B"
                    className="inline-flex size-6 cursor-pointer items-center justify-center rounded-md text-[#5D5E62] transition-colors hover:bg-black/[0.05] hover:text-[#222224]"
                  >
                    <PanelLeftIcon className="size-[15px]" />
                  </button>

                  <div className="flex items-center gap-1">
                    <button
                      type="button"
                      onClick={() => {
                        setSearchOpen(true);
                        setSearchSelected(0);
                      }}
                      title="⌘P"
                      className="inline-flex size-6 cursor-pointer items-center justify-center rounded-md text-[#5D5E62] transition-colors hover:bg-black/[0.05] hover:text-[#222224]"
                    >
                      <SearchIcon className="size-[14px]" />
                    </button>
                    <button
                      type="button"
                      onClick={() => setSortDesc((v) => !v)}
                      title={sortDesc ? ui.sortDescTip : ui.sortAscTip}
                      className="inline-flex size-6 cursor-pointer items-center justify-center rounded-md text-[#5D5E62] transition-colors hover:bg-black/[0.05] hover:text-[#222224]"
                    >
                      <FilterIcon className="size-[14px]" />
                    </button>
                  </div>
                </div>

                {/* Workspace Header ("Plinth Workspace" + ChevronsUpDown) */}
                <button
                  type="button"
                  onClick={() => navigateTo({ kind: "home", folder: "" })}
                  className="mx-1.5 mb-1 flex cursor-pointer items-center justify-between rounded-[7px] px-2.5 py-1.5 text-left transition-colors hover:bg-black/[0.04]"
                >
                  <span className="truncate text-[13px] font-semibold text-[#2C2C2E]">
                    {ui.workspaceTitle}
                  </span>
                  <ChevronsUpDownIcon className="size-3.5 shrink-0 text-[#7A7B80]" />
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
                          className="flex w-full cursor-pointer items-center gap-1.5 rounded-[7px] px-2 py-1.5 text-left text-[12.5px] transition-colors hover:bg-black/[0.04]"
                          style={{
                            backgroundColor: folderActive ? "#DCE1E8" : undefined,
                            color: "#3A3A3D",
                          }}
                        >
                          {isOpen ? (
                            <ChevronDownIcon className="size-3 shrink-0 text-[#7A7B80]" />
                          ) : (
                            <ChevronRightIcon className="size-3 shrink-0 text-[#7A7B80]" />
                          )}
                          <FolderIcon className="size-3.5 shrink-0 text-[#5D5E62]" />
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
                                  className="flex w-full cursor-pointer items-center gap-2 rounded-[7px] px-2 py-1.5 text-left text-[12.5px] transition-colors hover:bg-black/[0.04]"
                                  style={{
                                    backgroundColor: active ? "#DCE1E8" : undefined,
                                    color: active ? "#1C1C1E" : "#4A4A4E",
                                    fontWeight: active ? 500 : 400,
                                  }}
                                >
                                  <FileTextIcon className="size-3.5 shrink-0 text-[#7A7B80]" />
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
                    return (
                      <button
                        key={note.id}
                        type="button"
                        onClick={() => navigateTo({ kind: "note", noteId: note.id })}
                        className="flex w-full cursor-pointer items-center gap-2 rounded-[7px] px-2.5 py-1.5 text-left text-[12.5px] transition-colors hover:bg-black/[0.04]"
                        style={{
                          backgroundColor: active ? "#DCE1E8" : undefined,
                          color: active ? "#1C1C1E" : "#3A3A3D",
                          fontWeight: active ? 500 : 400,
                        }}
                      >
                        {note.kind === "json" ? (
                          <BracesIcon className="size-3.5 shrink-0 text-[#8D5A3B]" />
                        ) : (
                          <FileTextIcon className="size-3.5 shrink-0 text-[#7A7B80]" />
                        )}
                        <span className="truncate">{note.filename}</span>
                      </button>
                    );
                  })}
                </div>
              </div>

              {/* Bottom "+ New file" (clean, no border line) */}
              <div className="px-2 pb-2.5 pt-1">
                <button
                  type="button"
                  onClick={() => handleCreateNote(currentFolder)}
                  className="flex w-full cursor-pointer items-center gap-1.5 rounded-[7px] px-2 py-1.5 text-left text-[12.5px] text-[#5D5E62] transition-colors hover:bg-black/[0.04] hover:text-[#222224]"
                >
                  <PlusIcon className="size-3.5" />
                  <span>{ui.newFileLabel}</span>
                </button>
              </div>
            </aside>
          )}

          {/* RIGHT ISLAND: Main Content Card (#ECECED) */}
          <div className="relative flex min-w-0 flex-col overflow-hidden rounded-[11px] border border-black/[0.06] bg-[#ECECED]">
            {/* Seamless Top Bar (no divider border) */}
            <div className="flex items-center justify-between gap-2 px-3.5 pt-2.5 pb-1.5">
              <div className="flex min-w-0 items-center gap-1.5">
                {!sidebarOpen && (
                  <button
                    type="button"
                    onClick={() => setSidebarOpen(true)}
                    title="⌘B"
                    className="mr-1 inline-flex size-6 cursor-pointer items-center justify-center rounded-md text-[#5D5E62] hover:bg-black/[0.05]"
                  >
                    <PanelLeftIcon className="size-[15px]" />
                  </button>
                )}

                <button
                  type="button"
                  disabled={!canBack}
                  onClick={() => stepHistory(-1)}
                  title={ui.backTip}
                  className="inline-flex size-6 cursor-pointer items-center justify-center rounded-md text-[#5D5E62] transition-colors hover:bg-black/[0.05] disabled:cursor-default disabled:opacity-35"
                >
                  <ChevronLeftIcon className="size-3.5" />
                </button>
                <button
                  type="button"
                  disabled={!canForward}
                  onClick={() => stepHistory(1)}
                  title={ui.forwardTip}
                  className="inline-flex size-6 cursor-pointer items-center justify-center rounded-md text-[#5D5E62] transition-colors hover:bg-black/[0.05] disabled:cursor-default disabled:opacity-35"
                >
                  <ChevronRightIcon className="size-3.5" />
                </button>

                {activeNote && (
                  <div className="ml-1.5 flex min-w-0 items-center gap-2 text-[12.5px] text-[#5D5E62]">
                    {activeNote.kind === "json" ? (
                      <BracesIcon className="size-3.5 shrink-0 text-[#8D5A3B]" />
                    ) : (
                      <span className="rounded border border-black/15 px-1 py-0.2 font-mono text-[9px] font-semibold text-[#7A7B80]">
                        M↓
                      </span>
                    )}
                    <span className="truncate">{activeNote.filename}</span>
                  </div>
                )}
              </div>

              {/* Right-aligned JSON View Switcher when JSON file is open */}
              {activeNote?.kind === "json" && (
                <div className="flex items-center gap-0.5 rounded-lg bg-black/[0.04] p-0.5">
                  <button
                    type="button"
                    onClick={() => setJsonViewMode("source")}
                    className={`inline-flex size-6 cursor-pointer items-center justify-center rounded-md transition-colors ${
                      jsonViewMode === "source" ? "bg-white text-[#2C2C2E] shadow-2xs" : "text-[#7A7B80]"
                    }`}
                  >
                    <Code2Icon className="size-3.5" />
                  </button>
                  <button
                    type="button"
                    onClick={() => setJsonViewMode("split")}
                    className={`inline-flex size-6 cursor-pointer items-center justify-center rounded-md transition-colors ${
                      jsonViewMode === "split" ? "bg-white text-[#2C2C2E] shadow-2xs" : "text-[#7A7B80]"
                    }`}
                  >
                    <Columns2Icon className="size-3.5" />
                  </button>
                  <button
                    type="button"
                    onClick={() => setJsonViewMode("graph")}
                    className={`inline-flex size-6 cursor-pointer items-center justify-center rounded-md transition-colors ${
                      jsonViewMode === "graph" ? "bg-white text-[#2C2C2E] shadow-2xs" : "text-[#7A7B80]"
                    }`}
                  >
                    <EyeIcon className="size-3.5" />
                  </button>
                </div>
              )}
            </div>

            {/* MAIN CONTENT */}
            {currentLoc.kind === "home" ? (
              /* VIEW 1: Home / Subfolder Paper-Card Library (readme-home.webp) */
              <div className="flex-1 overflow-y-auto px-7 pt-2 pb-6">
                <div className="mb-4">
                  <h2 className="text-[21px] font-bold tracking-[-0.02em] text-[#2B2B2E]">
                    {currentFolder || ui.homeLabel}
                  </h2>
                  <p className="text-[12px] text-[#7A7B80]">{ui.workspaceTitle}</p>
                </div>

                {/* 4-Column Stacked-Paper Folder Cards (shown at Home root) */}
                {currentFolder === "" && (
                  <div className="mb-4 grid grid-cols-4 gap-3">
                    {sortedFolders.map((folder) => (
                      <button
                        key={folder.name}
                        type="button"
                        onClick={() => navigateTo({ kind: "home", folder: folder.name })}
                        className="group relative flex h-[178px] cursor-pointer flex-col justify-end overflow-hidden rounded-[14px] text-left transition-transform duration-150 hover:-translate-y-0.5"
                      >
                        {/* Manila Back Folder Tab */}
                        <div className="absolute inset-0">
                          <div className="h-5 w-[44%] rounded-t-[11px] bg-[#D6D7DA]" />
                          <div className="-mt-1.5 h-[calc(100%-14px)] rounded-[14px] bg-[#D6D7DA]" />
                        </div>

                        {/* Two Stacked White Paper Sheets */}
                        <div className="pointer-events-none absolute inset-x-3 top-4 h-[106px]">
                          <div className="absolute inset-x-2.5 top-0 h-[88px] rounded-[9px] border border-black/[0.06] bg-[#F7F7F8] transition-transform duration-200 group-hover:-translate-y-1.5 group-hover:-rotate-1" />
                          <div className="absolute inset-x-0 top-1.5 h-[96px] rounded-[9px] border border-black/[0.07] bg-white px-3 py-2.5 shadow-2xs transition-transform duration-200 group-hover:-translate-y-2">
                            <div className="truncate text-[11px] font-bold text-[#2C2C2E]">
                              {folder.previewTitle}
                            </div>
                            <p className="mt-1 line-clamp-3 text-[8.5px] leading-[1.45] text-[#6E6E73]">
                              {folder.previewExcerpt}
                            </p>
                          </div>
                        </div>

                        {/* Translucent Frosted Front Pocket */}
                        <div className="relative z-10 flex h-[86px] flex-col justify-end rounded-b-[14px] rounded-t-[10px] border-t border-white/80 bg-white/72 px-3.5 pb-3 backdrop-blur-[3px]">
                          <div className="text-[13px] font-semibold text-[#2C2C2E]">
                            {folder.name}
                          </div>
                          <div className="text-[11px] text-[#7A7B80]">
                            {ui.folderCountLabel.replace("{n}", String(folder.count))}
                          </div>
                        </div>
                      </button>
                    ))}
                  </div>
                )}

                {/* 4-Column Paper Cards Grid */}
                <div className="grid grid-cols-4 gap-3">
                  {homeFiles.map((note) => (
                    <button
                      key={note.id}
                      type="button"
                      onClick={() => navigateTo({ kind: "note", noteId: note.id })}
                      className="flex h-[202px] cursor-pointer flex-col overflow-hidden rounded-[14px] border border-black/[0.08] bg-[#F1F1F2] p-3.5 text-left transition-all duration-150 hover:-translate-y-0.5 hover:border-[#4183C4]/50 hover:bg-[#F7F7F8] hover:shadow-sm"
                    >
                      <div className="truncate text-[12.5px] font-bold text-[#2C2C2E]">
                        {note.title}
                      </div>

                      {note.kind === "json" && note.jsonHomeLines ? (
                        <div className="mt-2.5 flex-1 rounded-[9px] bg-[#E4E5E7] p-2.5 font-mono text-[9.5px] leading-[1.6]">
                          {note.jsonHomeLines.map((line) => (
                            <div key={line.key} className="flex justify-between gap-2 truncate">
                              <span className="text-[#8B3A70]">{line.key}</span>
                              <span className={line.isString ? "text-[#1D691A]" : "text-[#7A7B80]"}>
                                {line.value}
                              </span>
                            </div>
                          ))}
                        </div>
                      ) : (
                        <div className="mt-2 space-y-1.5 overflow-hidden text-[9.5px] leading-[1.48] text-[#5E5E62]">
                          {note.callout && (
                            <div className="border-l-2 border-[#4183C4] pl-2 text-[#4A4A4E]">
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
                                  <span className="text-[#8E8E93]">•</span>
                                  <span className="truncate">{b}</span>
                                </li>
                              ))}
                            </ul>
                          )}

                          {note.mathFormula && (
                            <div className="mt-1 rounded bg-[#E4E5E7] px-2 py-1.5 font-mono text-[8px] leading-tight text-[#4A4A4E]">
                              \frac&#123;dS&#125;&#123;dt&#125; = -\frac&#123;\beta SI&#125;&#123;N&#125;
                            </div>
                          )}
                        </div>
                      )}
                    </button>
                  ))}
                </div>
              </div>
            ) : activeNote?.kind === "json" ? (
              /* VIEW 3: Interactive JSON Structure Graph (readme-reference.webp) */
              <div className="flex flex-1 flex-col overflow-hidden">
                {jsonViewMode !== "source" && (
                  <div className="flex items-center gap-3 px-4 pb-2 text-[11.5px] text-[#5D5E62]">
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
                    <pre className="overflow-y-auto border-r border-black/[0.06] bg-[#F5F5F7] p-4 font-mono text-[11.5px] leading-[1.65] text-[#333333]">
                      {activeNote.jsonRaw}
                    </pre>
                  )}

                  {jsonViewMode !== "source" && (
                    <div
                      className="relative flex items-center justify-center overflow-auto p-6"
                      style={{
                        backgroundColor: "#EFEFF1",
                        backgroundImage:
                          "linear-gradient(to right, rgba(0,0,0,0.035) 1px, transparent 1px), linear-gradient(to bottom, rgba(0,0,0,0.035) 1px, transparent 1px)",
                        backgroundSize: "20px 20px",
                      }}
                    >
                      <div
                        className="relative h-[380px] w-[640px] shrink-0 origin-center transition-transform duration-150"
                        style={{ transform: `scale(${jsonZoom / 100})` }}
                      >
                        {/* SVG Bezier Connectors */}
                        <svg
                          viewBox="0 0 640 380"
                          className="pointer-events-none absolute inset-0 size-full"
                          fill="none"
                        >
                          <path
                            d="M 164 176 C 195 176, 200 62, 232 62"
                            stroke="#B8BAC0"
                            strokeWidth="1.2"
                          />
                          <path
                            d="M 164 196 C 195 196, 200 176, 232 176"
                            stroke="#B8BAC0"
                            strokeWidth="1.2"
                          />
                          <path
                            d="M 164 216 C 195 216, 200 302, 232 302"
                            stroke="#B8BAC0"
                            strokeWidth="1.2"
                          />
                          {!collapsedJsonBranches["links"] && (
                            <path
                              d="M 358 198 C 392 198, 405 162, 444 162"
                              stroke="#B8BAC0"
                              strokeWidth="1.2"
                            />
                          )}
                        </svg>

                        {/* Root Node */}
                        <div className="absolute top-[134px] left-[22px] w-[142px] overflow-hidden rounded-[8px] border border-black/[0.1] bg-[#E6E7E9] font-mono text-[10.5px] shadow-2xs">
                          <div className="border-b border-black/[0.06] px-2.5 py-1.5">
                            <span className="text-[#8B3A70]">app: </span>
                            <span className="text-[#1D691A]">&quot;Plinth&quot;</span>
                          </div>
                          <button
                            type="button"
                            onClick={() =>
                              setCollapsedJsonBranches((p) => ({ ...p, engine: !p.engine }))
                            }
                            className="flex w-full cursor-pointer items-center justify-between border-b border-black/[0.06] px-2.5 py-1 text-left hover:bg-black/[0.03]"
                          >
                            <span>
                              {collapsedJsonBranches.engine ? "+ " : "− "}
                              <span className="text-[#8B3A70]">engine:</span>
                            </span>
                            <span className="text-[#7A7B80]">&#123;3&#125;</span>
                          </button>
                          <button
                            type="button"
                            onClick={() =>
                              setCollapsedJsonBranches((p) => ({ ...p, writing: !p.writing }))
                            }
                            className="flex w-full cursor-pointer items-center justify-between border-b border-black/[0.06] px-2.5 py-1 text-left hover:bg-black/[0.03]"
                          >
                            <span>
                              {collapsedJsonBranches.writing ? "+ " : "− "}
                              <span className="text-[#8B3A70]">writing:</span>
                            </span>
                            <span className="text-[#7A7B80]">&#123;3&#125;</span>
                          </button>
                          <button
                            type="button"
                            onClick={() =>
                              setCollapsedJsonBranches((p) => ({ ...p, previews: !p.previews }))
                            }
                            className="flex w-full cursor-pointer items-center justify-between px-2.5 py-1 text-left hover:bg-black/[0.03]"
                          >
                            <span>
                              {collapsedJsonBranches.previews ? "+ " : "− "}
                              <span className="text-[#8B3A70]">previews:</span>
                            </span>
                            <span className="text-[#7A7B80]">[6]</span>
                          </button>
                        </div>

                        {/* Engine Child Node */}
                        {!collapsedJsonBranches.engine && (
                          <div className="absolute top-[16px] left-[232px] w-[206px] overflow-hidden rounded-[8px] border border-black/[0.1] bg-[#E6E7E9] font-mono text-[10.5px] shadow-2xs">
                            <div className="border-b border-black/[0.06] px-2.5 py-1.5">
                              <span className="text-[#8B3A70]">renderer: </span>
                              <span className="text-[#1D691A]">&quot;Rust + CPU Rasterizer&quot;</span>
                            </div>
                            <div className="border-b border-black/[0.06] px-2.5 py-1.5">
                              <span className="text-[#8B3A70]">storage: </span>
                              <span className="text-[#1D691A]">&quot;Plain .md files&quot;</span>
                            </div>
                            <div className="px-2.5 py-1.5">
                              <span className="text-[#8B3A70]">workspace: </span>
                              <span className="text-[#1D691A]">&quot;Local folder&quot;</span>
                            </div>
                          </div>
                        )}

                        {/* Writing Child Node */}
                        {!collapsedJsonBranches.writing && (
                          <div className="absolute top-[134px] left-[232px] w-[126px] overflow-hidden rounded-[8px] border border-black/[0.1] bg-[#E6E7E9] font-mono text-[10.5px] shadow-2xs">
                            <div className="border-b border-black/[0.06] px-2.5 py-1.5">
                              <span className="text-[#8B3A70]">liveFormat: </span>
                              <span className="text-[#0A59CA]">true</span>
                            </div>
                            <div className="border-b border-black/[0.06] px-2.5 py-1.5">
                              <span className="text-[#8B3A70]">frontmatter: </span>
                              <span className="text-[#1D691A]">&quot;YAML&quot;</span>
                            </div>
                            <button
                              type="button"
                              onClick={() =>
                                setCollapsedJsonBranches((p) => ({ ...p, links: !p.links }))
                              }
                              className="flex w-full cursor-pointer items-center justify-between px-2.5 py-1.5 text-left hover:bg-black/[0.03]"
                            >
                              <span>
                                {collapsedJsonBranches.links ? "+ " : "− "}
                                <span className="text-[#8B3A70]">links:</span>
                              </span>
                              <span className="text-[#7A7B80]">[2]</span>
                            </button>
                          </div>
                        )}

                        {/* Links Grandchild Node */}
                        {!collapsedJsonBranches.writing && !collapsedJsonBranches.links && (
                          <div className="absolute top-[138px] left-[444px] w-[148px] overflow-hidden rounded-[8px] border border-black/[0.1] bg-[#E6E7E9] font-mono text-[10.5px] shadow-2xs">
                            <div className="border-b border-black/[0.06] px-2.5 py-1.5">
                              <span className="text-[#7A7B80]">[0]: </span>
                              <span className="text-[#1D691A]">&quot;Markdown&quot;</span>
                            </div>
                            <div className="px-2.5 py-1.5">
                              <span className="text-[#7A7B80]">[1]: </span>
                              <span className="text-[#1D691A]">&quot;WikiLinks&quot;</span>
                            </div>
                          </div>
                        )}

                        {/* Previews Child Node */}
                        {!collapsedJsonBranches.previews && (
                          <div className="absolute top-[236px] left-[232px] w-[134px] overflow-hidden rounded-[8px] border border-black/[0.1] bg-[#E6E7E9] font-mono text-[10.5px] shadow-2xs">
                            {["Markdown", "LaTeX", "Mermaid", "PDF", "DOCX", "JSON Graph"].map(
                              (item, i) => (
                                <div
                                  key={item}
                                  className="border-b border-black/[0.06] px-2.5 py-1 last:border-b-0"
                                >
                                  <span className="text-[#7A7B80]">[{i}]: </span>
                                  <span className="text-[#1D691A]">&quot;{item}&quot;</span>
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
              /* VIEW 2: Live-Formatted Markdown Note (readme-write.webp) */
              <div className="flex-1 overflow-y-auto px-10 pt-3 pb-10">
                <div className="mx-auto max-w-[650px]">
                  {/* Collapsible Properties Card (only for notes with YAML properties; collapsed by default) */}
                  {(activeNote.id === "sir-modeling" ||
                    activeNote.id === "evergreen-core" ||
                    activeNote.id === "reading-list") && (
                    <div className="mb-6 rounded-[12px] bg-[#E4E5E7] px-4 py-2.5 text-[12px]">
                    <div className="flex items-center justify-between">
                      <button
                        type="button"
                        onClick={() => setPropsExpanded((v) => !v)}
                        className="flex cursor-pointer items-center gap-1.5 font-medium text-[#5D5E62]"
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
                          className="cursor-pointer text-[11.5px] font-medium text-[#5D5E62] hover:text-[#222224]"
                        >
                          {ui.addPropertyLabel}
                        </button>
                        <div className="flex items-center rounded-md bg-black/[0.06] p-0.5">
                          <button
                            type="button"
                            onClick={() => setRawYamlView(false)}
                            className={`inline-flex size-5 cursor-pointer items-center justify-center rounded ${
                              !rawYamlView ? "bg-white text-[#4183C4] shadow-2xs" : "text-[#7A7B80]"
                            }`}
                          >
                            <ListIcon className="size-3" />
                          </button>
                          <button
                            type="button"
                            onClick={() => setRawYamlView(true)}
                            className={`inline-flex size-5 cursor-pointer items-center justify-center rounded font-mono text-[10px] ${
                              rawYamlView ? "bg-white text-[#4183C4] shadow-2xs" : "text-[#7A7B80]"
                            }`}
                          >
                            &#123;&#125;
                          </button>
                        </div>
                      </div>
                    </div>

                    {propsExpanded &&
                      (rawYamlView ? (
                        <pre className="mt-3 overflow-x-auto border-t border-black/[0.06] pt-2.5 font-mono text-[11.5px] leading-relaxed text-[#4A4A4E]">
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
                              <span className="flex items-center gap-2 text-[#7A7B80]">
                                <TypeIcon className="size-3.5" />
                                {ui.propTopic}
                              </span>
                              <span className="text-[#2C2C2E]">{activeNote.topic}</span>
                            </div>
                          )}

                          <div className="grid grid-cols-[120px_1fr] items-center">
                            <span className="flex items-center gap-2 text-[#7A7B80]">
                              <TypeIcon className="size-3.5" />
                              {ui.propStatus}
                            </span>
                            <div>
                              <button
                                type="button"
                                onClick={() => handleCycleStatus(activeNote.id)}
                                className="cursor-pointer rounded px-1.5 py-0.5 text-left text-[#2C2C2E] transition-colors hover:bg-black/[0.05]"
                              >
                                {activeNote.status}
                              </button>
                            </div>
                          </div>

                          <div className="grid grid-cols-[120px_1fr] items-center">
                            <span className="flex items-center gap-2 text-[#7A7B80]">
                              <CalendarIcon className="size-3.5" />
                              {ui.propDate}
                            </span>
                            <span className="font-num text-[#2C2C2E]">{activeNote.updatedAt}</span>
                          </div>

                          <div className="grid grid-cols-[120px_1fr] items-center">
                            <span className="flex items-center gap-2 text-[#7A7B80]">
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
                                    className="h-5 w-16 rounded border border-[#4183C4] bg-white px-1.5 text-[11px] outline-none"
                                  />
                                </form>
                              ) : (
                                <button
                                  type="button"
                                  onClick={() => setAddingTag(true)}
                                  className="inline-flex size-5 cursor-pointer items-center justify-center rounded text-[#5D5E62] hover:bg-black/[0.06]"
                                >
                                  <PlusIcon className="size-3" />
                                </button>
                              )}
                            </div>
                          </div>

                          <div className="grid grid-cols-[120px_1fr] items-center">
                            <span className="flex items-center gap-2 text-[#7A7B80]">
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
                    className="mb-4 w-full bg-transparent text-[28px] font-bold tracking-[-0.02em] text-[#2C2C2E] outline-none"
                  />

                  {/* Blue-Bordered Callout ("Note" + WikiLink) */}
                  {activeNote.callout && (
                    <div className="mb-5 border-l-[3px] border-[#2F6FEB] py-0.5 pl-3.5">
                      <div className="mb-1 text-[13.5px] font-semibold text-[#2F6FEB]">
                        {activeNote.callout.kind}
                      </div>
                      <p className="text-[14px] leading-[1.6] text-[#333333]">
                        {activeNote.callout.body}
                        {activeNote.callout.linkLabel && activeNote.callout.linkTargetId && (
                          <button
                            type="button"
                            onClick={() =>
                              navigateTo({ kind: "note", noteId: activeNote.callout!.linkTargetId! })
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

                  {/* Editable Paragraphs + Floating Selection Toolbar */}
                  <div className="space-y-4">
                    {activeNote.sections.map((sec, idx) => (
                      <div key={sec.id} className="relative">
                        {selectionBar && selectionBar.sectionIdx === idx && (
                          <div className="absolute -top-10 left-0 z-10 flex items-center gap-1 rounded-[9px] border border-black/[0.08] bg-white px-1.5 py-1 shadow-md">
                            <button
                              type="button"
                              onMouseDown={(e) => {
                                e.preventDefault();
                                applyInlineFormat(["**", "**"]);
                              }}
                              className="inline-flex size-6 cursor-pointer items-center justify-center rounded hover:bg-black/[0.05]"
                            >
                              <BoldIcon className="size-3.5 text-[#333333]" />
                            </button>
                            <button
                              type="button"
                              onMouseDown={(e) => {
                                e.preventDefault();
                                applyInlineFormat(["*", "*"]);
                              }}
                              className="inline-flex size-6 cursor-pointer items-center justify-center rounded hover:bg-black/[0.05]"
                            >
                              <ItalicIcon className="size-3.5 text-[#333333]" />
                            </button>
                            <button
                              type="button"
                              onMouseDown={(e) => {
                                e.preventDefault();
                                applyInlineFormat(["`", "`"]);
                              }}
                              className="inline-flex size-6 cursor-pointer items-center justify-center rounded hover:bg-black/[0.05]"
                            >
                              <Code2Icon className="size-3.5 text-[#333333]" />
                            </button>
                            <button
                              type="button"
                              onMouseDown={(e) => {
                                e.preventDefault();
                                applyInlineFormat(["==", "=="]);
                              }}
                              className="inline-flex size-6 cursor-pointer items-center justify-center rounded hover:bg-black/[0.05]"
                            >
                              <HighlighterIcon className="size-3.5 text-[#4183C4]" />
                            </button>
                            <button
                              type="button"
                              onMouseDown={(e) => {
                                e.preventDefault();
                                applyInlineFormat(["[[", "]]"]);
                              }}
                              className="inline-flex size-6 cursor-pointer items-center justify-center rounded hover:bg-black/[0.05]"
                            >
                              <Link2Icon className="size-3.5 text-[#333333]" />
                            </button>
                          </div>
                        )}

                        {sec.heading && (
                          <h3 className="mb-1.5 text-[17px] font-semibold text-[#2C2C2E]">
                            {sec.heading}
                          </h3>
                        )}
                        <textarea
                          value={sec.body}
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
                          rows={Math.max(2, Math.ceil(sec.body.length / 66))}
                          className="w-full resize-none bg-transparent text-[14.5px] leading-[1.7] text-[#333333] outline-none"
                        />
                      </div>
                    ))}
                  </div>

                  {/* Bullet List */}
                  {activeNote.bullets && (
                    <ul className="mt-3 space-y-1.5 pl-4 text-[14px] text-[#333333]">
                      {activeNote.bullets.map((b) => (
                        <li key={b} className="list-disc">
                          {b}
                        </li>
                      ))}
                    </ul>
                  )}

                  {/* Typeset Math Equations */}
                  {activeNote.mathFormula && (
                    <div className="my-5 flex flex-wrap items-center justify-center gap-1 py-2 font-serif text-[16px] text-[#222224]">
                      {activeNote.mathFormula.equations.map((eq, i) => (
                        <span key={i} className="inline-flex items-center gap-1.5">
                          {eq.prefix && <span className="whitespace-pre italic">{eq.prefix}</span>}
                          <span className="inline-flex flex-col items-center leading-tight">
                            <span className="border-b border-[#333333] px-1 pb-0.5 text-[14.5px] italic">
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
                          <span className="rounded-[9px] border border-black/[0.15] bg-[#E6E7E9] px-3 py-1.5 text-[12px] font-medium text-[#2C2C2E]">
                            {node.label}
                          </span>
                          {node.edge && (
                            <span className="flex items-center gap-1 text-[11px] text-[#7A7B80]">
                              <span className="h-px w-4 bg-[#A0A4AC]" />
                              <span className="font-mono">{node.edge}</span>
                              <span className="h-px w-4 bg-[#A0A4AC]" />
                              <span>›</span>
                            </span>
                          )}
                          {!node.edge && i < activeNote.mermaidNodes!.length - 1 && (
                            <span className="text-[#A0A4AC]">→</span>
                          )}
                        </div>
                      ))}
                    </div>
                  )}

                  {/* Clean Rounded Markdown Table */}
                  {activeNote.table && (
                    <div className="mt-5 overflow-x-auto rounded-[10px] border border-black/[0.1] bg-[#E8E9EB]">
                      <table className="w-full border-collapse text-left text-[12.5px]">
                        <thead>
                          <tr className="border-b border-black/[0.08]">
                            {activeNote.table.headers.map((h) => (
                              <th key={h} className="px-3.5 py-2.5 font-semibold text-[#2C2C2E]">
                                {h}
                              </th>
                            ))}
                          </tr>
                        </thead>
                        <tbody className="bg-[#ECECED]">
                          {activeNote.table.rows.map((row, rIdx) => (
                            <tr
                              key={rIdx}
                              className="border-b border-black/[0.06] last:border-b-0"
                            >
                              {row.map((cell, cIdx) => (
                                <td key={cIdx} className="px-3.5 py-2.5 text-[#333333]">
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
                          className="cursor-pointer rounded-md bg-[#DCE6F2] px-2 py-0.5 text-[12px] font-medium text-[#2F6FEB] hover:opacity-85"
                        >
                          [[{wl.label}]]
                        </button>
                      ))}
                    </div>
                  )}
                </div>
              </div>
            ) : null}
          </div>
        </div>

        {/* Centered ⌘P Quick Search Overlay (readme-search-dark.webp layout) */}
        {searchOpen && (
          <div
            className="absolute inset-0 z-20 flex items-center justify-center bg-black/35 p-4 backdrop-blur-[1px]"
            onClick={() => setSearchOpen(false)}
          >
            <div
              className="flex w-full max-w-[740px] flex-col overflow-hidden rounded-[14px] border border-black/[0.12] bg-[#ECECED] shadow-2xl"
              onClick={(e) => e.stopPropagation()}
            >
              {/* Search Bar */}
              <div className="flex items-center gap-2.5 px-4 pt-3.5 pb-2.5">
                <SearchIcon className="size-4 shrink-0 text-[#5D5E62]" />
                <input
                  ref={searchInputRef}
                  type="text"
                  value={searchQuery}
                  onChange={(e) => {
                    setSearchQuery(e.target.value);
                    setSearchSelected(0);
                  }}
                  placeholder={ui.searchPlaceholder}
                  className="flex-1 bg-transparent text-[14px] text-[#2C2C2E] outline-none placeholder:text-[#8E8E93]"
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
                  className="inline-flex size-7 cursor-pointer items-center justify-center rounded-md text-[#7A7B80] hover:bg-black/[0.06]"
                >
                  <XIcon className="size-4" />
                </button>
              </div>

              {/* Aa Titles Only Toggle */}
              <div className="px-4 pb-2.5">
                <button
                  type="button"
                  onClick={() => setTitlesOnly((v) => !v)}
                  className="inline-flex cursor-pointer items-center gap-1.5 rounded-md px-2 py-1 text-[11.5px] transition-colors hover:bg-black/[0.05]"
                  style={{
                    backgroundColor: titlesOnly ? "#DCE6F2" : "transparent",
                    color: titlesOnly ? "#2F6FEB" : "#5D5E62",
                  }}
                >
                  <span className="font-mono text-[11px] text-[#8E8E93]">Aa</span>
                  <span>{ui.titlesOnlyLabel}</span>
                </button>
              </div>

              {/* Left Search Results + Right Bordered Preview */}
              <div className="grid max-h-[340px] min-h-[260px] grid-cols-[1.05fr_0.95fr] gap-3 px-4 pb-3">
                <div className="overflow-y-auto pr-1">
                  <div className="mb-1.5 px-2 text-[11px] font-medium text-[#8E8E93]">
                    {ui.searchResultsHeader}
                  </div>
                  {searchHits.length === 0 ? (
                    <div className="px-2 py-6 text-[12.5px] text-[#8E8E93]">{ui.searchEmpty}</div>
                  ) : (
                    searchHits.map((note, idx) => {
                      const active = idx === searchSelected;
                      return (
                        <button
                          key={note.id}
                          type="button"
                          onMouseEnter={() => setSearchSelected(idx)}
                          onClick={() => navigateTo({ kind: "note", noteId: note.id })}
                          className="flex w-full cursor-pointer items-center gap-2 rounded-[8px] px-2.5 py-2 text-left transition-colors"
                          style={{
                            backgroundColor: active ? "#DFE0E3" : "transparent",
                          }}
                        >
                          <FileTextIcon className="size-3.5 shrink-0 text-[#7A7B80]" />
                          <span className="truncate text-[13px] font-medium text-[#2C2C2E]">
                            {note.title}
                          </span>
                          {note.folder && (
                            <span className="truncate text-[11.5px] text-[#8E8E93]">
                              {note.folder}
                            </span>
                          )}
                        </button>
                      );
                    })
                  )}
                </div>

                {searchPreview && (
                  <div className="overflow-y-auto rounded-[10px] border border-black/[0.08] bg-[#F1F1F2] p-4">
                    {previewNote ? (
                      <>
                        {previewNote.folder && (
                          <div className="mb-1 text-[11px] text-[#8E8E93]">
                            {previewNote.folder}
                          </div>
                        )}
                        <div className="text-[16px] font-bold text-[#2C2C2E]">
                          {previewNote.title}
                        </div>
                        <div className="mt-2.5 space-y-2 text-[12px] leading-relaxed text-[#5D5E62]">
                          {previewNote.sections.map((s) => (
                            <div key={s.id}>
                              {s.heading && (
                                <div className="font-semibold text-[#2C2C2E]">{s.heading}</div>
                              )}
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

              {/* Bottom Keyboard Hint */}
              <div className="border-t border-black/[0.06] px-4 py-2 text-[11px] text-[#8E8E93]">
                {ui.searchKeysHint}
              </div>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
