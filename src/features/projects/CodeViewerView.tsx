import { useMemo, useState } from "react";
import { ChevronLeft, ChevronRight, FileCode2, Search, ShieldCheck } from "lucide-react";
import { useProjectStore } from "@/stores/projectStore";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import { FIXTURE_CODE_SAMPLE } from "@/features/dashboard/devFixtures";
import { EmptyState } from "@/components/feedback/EmptyState";
import { ErrorBanner } from "@/components/feedback/ErrorBanner";
import { StatusPill } from "@/components/common/StatusPill";
import { formatStorageBytes } from "@/features/tool-manager/toolFormatters";

const PAGE_LINES = 500;

const CODE_KEYWORDS = new Set([
  "fn", "pub", "struct", "enum", "impl", "let", "mut", "const", "use", "mod", "match", "if",
  "else", "for", "while", "loop", "return", "async", "await", "true", "false", "null", "None",
  "Some", "Ok", "Err", "import", "export", "from", "function", "interface", "type", "class",
  "extends", "def", "with", "as", "in", "try", "except", "finally", "param", "void", "int",
  "uint32_t", "uint64_t", "char", "static", "extern", "include",
]);

interface CodeToken {
  text: string;
  cls: string;
}

/** Zero-dependency single-pass line syntax highlighter (OLED-dark palette). */
function tokenizeLine(line: string, lang: string): CodeToken[] {
  const lower = lang.toLowerCase();
  const trimmed = line.trimStart();

  // Whole-line comments
  if (
    trimmed.startsWith("//") ||
    ((lower === "python" || lower === "py" || lower === "ps1" || lower === "toml" || lower === "yaml" || lower === "sh") &&
      trimmed.startsWith("#"))
  ) {
    return [{ text: line, cls: "text-fg-muted italic" }];
  }

  // Markdown headings
  if ((lower === "md" || lower === "markdown") && /^#{1,6}\s/.test(trimmed)) {
    return [{ text: line, cls: "text-accent font-semibold" }];
  }

  const tokens: CodeToken[] = [];
  const regex =
    /("(?:\\.|[^"\\])*"(?=\s*:)|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|\/\/.*$|0x[0-9a-fA-F]+|\b\d+(?:\.\d+)?\b|\b[A-Za-z_][A-Za-z0-9_]*\b)/g;

  let lastIndex = 0;
  let match: RegExpExecArray | null;
  while ((match = regex.exec(line)) !== null) {
    if (match.index > lastIndex) {
      tokens.push({ text: line.slice(lastIndex, match.index), cls: "text-fg-secondary" });
    }
    const word = match[0];
    let cls = "text-fg-primary";
    if (word.startsWith("//")) {
      cls = "text-fg-muted italic";
    } else if (word.startsWith('"') && line[match.index + word.length] === ":") {
      cls = "text-status-info";
    } else if (word.startsWith('"') || word.startsWith("'")) {
      cls = "text-status-success";
    } else if (/^(?:0x[0-9a-fA-F]+|\d)/.test(word)) {
      cls = "text-status-warning";
    } else if (CODE_KEYWORDS.has(word)) {
      cls = "text-accent";
    }
    tokens.push({ text: word, cls });
    lastIndex = match.index + word.length;
  }

  if (lastIndex < line.length) {
    tokens.push({ text: line.slice(lastIndex), cls: "text-fg-secondary" });
  }
  return tokens.length > 0 ? tokens : [{ text: line, cls: "text-fg-primary" }];
}

export function CodeViewerView() {
  const activeTextPreview = useProjectStore((s) => s.activeTextPreview);
  const textPreviewError = useProjectStore((s) => s.textPreviewError);
  const clearError = useProjectStore((s) => s.clearError);
  const devFixturesEnabled = useWorkspaceStore((s) => s.devFixturesEnabled);
  const toggleDevFixtures = useWorkspaceStore((s) => s.toggleDevFixtures);

  const [findQuery, setFindQuery] = useState("");
  const [page, setPage] = useState(0);

  const sourceDoc = useMemo(() => {
    if (activeTextPreview) {
      return {
        fileName: activeTextPreview.fileName,
        lang: activeTextPreview.languageHint,
        lines: activeTextPreview.content.split(/\r?\n/),
        lineCount: activeTextPreview.lineCount,
        sizeLabel: formatStorageBytes(activeTextPreview.sizeBytes),
        truncated: activeTextPreview.truncated,
        isFixture: false,
      };
    }
    if (devFixturesEnabled) {
      const lines = FIXTURE_CODE_SAMPLE.split("\n");
      return {
        fileName: "inventory.manifest.json",
        lang: "json",
        lines,
        lineCount: lines.length,
        sizeLabel: "UTF-8",
        truncated: false,
        isFixture: true,
      };
    }
    return null;
  }, [activeTextPreview, devFixturesEnabled]);

  const { filteredLines, totalMatches } = useMemo(() => {
    if (!sourceDoc) return { filteredLines: [] as { num: number; text: string }[], totalMatches: 0 };
    const q = findQuery.trim().toLowerCase();
    const indexed = sourceDoc.lines.map((text, idx) => ({ num: idx + 1, text }));
    if (!q) {
      return { filteredLines: indexed, totalMatches: indexed.length };
    }
    const matched = indexed.filter((l) => l.text.toLowerCase().includes(q));
    return { filteredLines: matched, totalMatches: matched.length };
  }, [findQuery, sourceDoc]);

  if (textPreviewError) {
    return (
      <div className="h-full p-6 max-w-2xl mx-auto flex flex-col justify-center gap-4">
        <ErrorBanner error={textPreviewError} onDismiss={clearError} />
      </div>
    );
  }

  if (!sourceDoc) {
    return (
      <div className="h-full flex items-center justify-center">
        <EmptyState
          icon={<FileCode2 className="h-4 w-4" />}
          badge="Read-Only Artifact Viewer"
          title="No Text or Source Artifact Open"
          description="Expand an imported folder in Project Explorer and click any UTF-8 text, JSON, Markdown, or source file to inspect it safely read-only with syntax highlighting (capped at 256 KB)."
          actions={
            import.meta.env.DEV ? (
              <button
                type="button"
                onClick={toggleDevFixtures}
                className="px-3.5 py-1.5 bg-panel-elevated border border-border-subtle text-secondary text-fg-primary hover:bg-hover"
              >
                Preview Sample Manifest (Fixture)
              </button>
            ) : undefined
          }
        />
      </div>
    );
  }

  const totalPages = Math.max(1, Math.ceil(filteredLines.length / PAGE_LINES));
  const safePage = Math.min(page, totalPages - 1);
  const pageSlice = filteredLines.slice(safePage * PAGE_LINES, (safePage + 1) * PAGE_LINES);

  return (
    <div className="h-full flex flex-col overflow-hidden">
      <div className="px-4 py-2 border-b border-border-subtle bg-panel-secondary flex flex-wrap items-center justify-between gap-2 text-secondary shrink-0">
        <div className="flex items-center gap-2 min-w-0">
          <FileCode2 className="h-3.5 w-3.5 text-accent shrink-0" />
          <span className="font-mono text-fg-primary truncate">{sourceDoc.fileName}</span>
          {sourceDoc.isFixture ? (
            <StatusPill variant="fixture">Dev Fixture</StatusPill>
          ) : (
            <StatusPill variant="success">
              <ShieldCheck className="h-3 w-3" />
              Read-Only
            </StatusPill>
          )}
          {sourceDoc.truncated && <StatusPill variant="warning">Truncated at 256 KB</StatusPill>}
        </div>

        <div className="flex items-center gap-2 shrink-0">
          <div className="relative">
            <Search className="h-3 w-3 text-fg-muted absolute left-2 top-2" />
            <input
              type="text"
              aria-label="Filter lines in code viewer"
              value={findQuery}
              onChange={(e) => {
                setFindQuery(e.target.value);
                setPage(0);
              }}
              placeholder="Filter lines..."
              className="h-6 w-40 pl-6 pr-2 bg-app border border-border-subtle font-mono text-[11px] text-fg-primary placeholder:text-fg-muted focus:border-accent focus:outline-none"
            />
          </div>
          {findQuery.trim() && (
            <span className="font-mono text-[11px] text-accent">
              {totalMatches} match{totalMatches === 1 ? "" : "es"}
            </span>
          )}
          <span className="font-mono text-[11px] text-fg-muted">
            {sourceDoc.lang.toUpperCase()} · {sourceDoc.lineCount} lines · {sourceDoc.sizeLabel}
          </span>
          {totalPages > 1 && (
            <div className="inline-flex items-center gap-1 border border-border-subtle bg-panel-primary px-1">
              <button
                type="button"
                disabled={safePage === 0}
                onClick={() => setPage((p) => Math.max(0, p - 1))}
                aria-label="Previous code page"
                className="p-0.5 text-fg-muted hover:text-fg-primary disabled:opacity-40"
              >
                <ChevronLeft className="h-3.5 w-3.5" />
              </button>
              <span className="font-mono text-[10px] text-fg-secondary">
                {safePage + 1}/{totalPages}
              </span>
              <button
                type="button"
                disabled={safePage + 1 >= totalPages}
                onClick={() => setPage((p) => Math.min(totalPages - 1, p + 1))}
                aria-label="Next code page"
                className="p-0.5 text-fg-muted hover:text-fg-primary disabled:opacity-40"
              >
                <ChevronRight className="h-3.5 w-3.5" />
              </button>
            </div>
          )}
        </div>
      </div>

      <div className="flex-1 overflow-auto bg-app p-3 font-mono text-code">
        <table className="w-full border-collapse">
          <tbody>
            {pageSlice.map((row) => {
              const tokens = tokenizeLine(row.text, sourceDoc.lang);
              return (
                <tr key={row.num} className="hover:bg-hover/30">
                  <td className="select-none text-right pr-4 pl-2 text-fg-muted w-12 align-top">
                    {row.num}
                  </td>
                  <td className="whitespace-pre">
                    {tokens.map((tok, tIdx) => (
                      <span key={tIdx} className={tok.cls}>
                        {tok.text}
                      </span>
                    ))}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </div>
  );
}
