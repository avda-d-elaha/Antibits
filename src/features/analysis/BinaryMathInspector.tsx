import { useCallback, useEffect, useState } from "react";
import {
  Activity,
  AlertTriangle,
  Binary,
  ChevronLeft,
  ChevronRight,
  FolderOpen,
  GitCompareArrows,
  RefreshCw,
  Search,
  ShieldCheck,
  Sparkles,
  Type,
} from "lucide-react";
import { ipc, normalizeAppError } from "@/services/ipc";
import { useAiStore } from "@/stores/aiStore";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import { StatusPill } from "@/components/common/StatusPill";
import { ErrorBanner } from "@/components/feedback/ErrorBanner";
import type { AppErrorPayload } from "@/types/ipc";
import type {
  BinaryMathReport,
  BinarySimilarityReport,
  ExtractedStringsResponse,
  HexPageResponse,
} from "@/types/analysis";

type InspectorSubTab = "math" | "pe" | "compare" | "hex" | "strings";

interface BinaryMathInspectorProps {
  filePath: string;
  fileName: string;
}

function formatHexAddr(v: number): string {
  return `0x${v.toString(16).toUpperCase().padStart(8, "0")}`;
}

export function BinaryMathInspector({ filePath, fileName }: BinaryMathInspectorProps) {
  const askAboutContext = useAiStore((s) => s.askAboutContext);
  const refreshLogs = useWorkspaceStore((s) => s.refreshLogs);

  const [subTab, setSubTab] = useState<InspectorSubTab>("math");
  const [report, setReport] = useState<BinaryMathReport | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<AppErrorPayload | null>(null);
  const [hoverPointIdx, setHoverPointIdx] = useState<number | null>(null);

  // Structural Similarity Compare state
  const [comparePath, setComparePath] = useState("");
  const [comparing, setComparing] = useState(false);
  const [similarity, setSimilarity] = useState<BinarySimilarityReport | null>(null);
  const [compareError, setCompareError] = useState<AppErrorPayload | null>(null);

  // Bounded Hex Page state
  const [hexOffset, setHexOffset] = useState(0);
  const [hexPageSize, setHexPageSize] = useState(512);
  const [hexJumpInput, setHexJumpInput] = useState("0x0");
  const [hexPage, setHexPage] = useState<HexPageResponse | null>(null);
  const [loadingHex, setLoadingHex] = useState(false);

  // Bounded Strings Extractor state
  const [stringsMinLen, setStringsMinLen] = useState(5);
  const [stringsFilter, setStringsFilter] = useState("");
  const [stringsResp, setStringsResp] = useState<ExtractedStringsResponse | null>(null);
  const [loadingStrings, setLoadingStrings] = useState(false);

  const runAnalysis = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const res = await ipc.analyzeBinaryMath(filePath);
      setReport(res);
      void refreshLogs();
    } catch (err) {
      setError(normalizeAppError(err));
    } finally {
      setLoading(false);
    }
  }, [filePath, refreshLogs]);

  useEffect(() => {
    setReport(null);
    setSimilarity(null);
    setHexPage(null);
    setStringsResp(null);
    setHexOffset(0);
    setSubTab("math");
    void runAnalysis();
  }, [filePath, runAnalysis]);

  const loadHexPage = useCallback(
    async (offset: number, pageSize: number) => {
      setLoadingHex(true);
      try {
        const res = await ipc.readBinaryHexPage(filePath, offset, pageSize);
        setHexPage(res);
        setHexOffset(res.offset);
      } catch (err) {
        setError(normalizeAppError(err));
      } finally {
        setLoadingHex(false);
      }
    },
    [filePath]
  );

  const loadStrings = useCallback(
    async (minLen: number, filter: string) => {
      setLoadingStrings(true);
      try {
        const res = await ipc.extractBinaryStrings(filePath, minLen, filter, 200);
        setStringsResp(res);
      } catch (err) {
        setError(normalizeAppError(err));
      } finally {
        setLoadingStrings(false);
      }
    },
    [filePath]
  );

  useEffect(() => {
    if (subTab === "hex" && !hexPage && !loadingHex) {
      void loadHexPage(0, hexPageSize);
    } else if (subTab === "strings" && !stringsResp && !loadingStrings) {
      void loadStrings(stringsMinLen, stringsFilter);
    }
  }, [
    hexPage,
    hexPageSize,
    loadHexPage,
    loadStrings,
    loadingHex,
    loadingStrings,
    stringsFilter,
    stringsMinLen,
    stringsResp,
    subTab,
  ]);

  const handleCompare = async () => {
    if (!comparePath.trim()) return;
    setComparing(true);
    setCompareError(null);
    try {
      const res = await ipc.compareBinariesMath(filePath, comparePath.trim());
      setSimilarity(res);
      void refreshLogs();
    } catch (err) {
      setCompareError(normalizeAppError(err));
    } finally {
      setComparing(false);
    }
  };

  const handleExplainWithAi = () => {
    if (!report) return;
    const summaryJson = JSON.stringify(
      {
        fileName: report.fileName,
        fileSize: report.fileSize,
        sha256: report.sha256,
        magicSignature: report.magicSignature,
        shannonEntropy: report.statistics.shannonEntropy,
        packingAssessment: report.statistics.packingAssessment,
        chiSquare: report.statistics.chiSquare,
        chiSquareZScore: report.statistics.chiSquareZScore,
        serialAutocorrelation: report.statistics.serialAutocorrelation,
        monteCarloPiEstimate: report.statistics.monteCarloPiEstimate,
        pe: report.pe
          ? {
              format: report.pe.formatLabel,
              machine: report.pe.machine,
              subsystem: report.pe.subsystem,
              checksumValid: report.pe.checksumValid,
              authenticode: report.pe.authenticodeStatus,
              imphashSha256: report.pe.imphashSha256,
              mitigations: report.pe.mitigations,
              sections: report.pe.sections.map((s) => ({
                name: s.name,
                permissions: s.permissions,
                entropy: s.entropy,
                anomalies: s.anomalies,
              })),
              anomalies: report.pe.anomalies,
            }
          : null,
      },
      null,
      2
    );
    void askAboutContext(
      `Explain the offline mathematical & PE static inspection metrics for ${report.fileName}, highlighting any entropy, packing, or exploit-mitigation observations.`,
      {
        id: `math-${report.sha256.slice(0, 12)}`,
        kind: "report",
        label: `Math Report: ${report.fileName}`,
        sourcePath: report.filePath,
        content: summaryJson,
        truncated: false,
      }
    );
  };

  return (
    <section
      aria-label="Offline Mathematical Binary Inspector"
      className="border border-border-subtle bg-panel-secondary space-y-0"
    >
      {/* Inspector Header */}
      <div className="px-4 py-2.5 border-b border-border-subtle bg-panel-primary flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2 min-w-0">
          <Activity className="h-4 w-4 text-accent shrink-0" />
          <span className="text-secondary font-semibold text-fg-primary">
            Offline Mathematical &amp; PE Binary Engine
          </span>
          <StatusPill variant="success">
            <ShieldCheck className="h-3 w-3" />
            Pure Rust · Zero Execution
          </StatusPill>
          {report && (
            <span className="font-mono text-[11px] text-fg-muted">
              {report.analysisDurationMs} ms
            </span>
          )}
        </div>
        <div className="flex items-center gap-1.5">
          {report && (
            <button
              type="button"
              onClick={handleExplainWithAi}
              className="inline-flex items-center gap-1.5 px-2.5 py-1 border border-accent/60 bg-accent-muted text-[11px] text-fg-primary hover:bg-accent hover:text-white transition-colors duration-fast"
            >
              <Sparkles className="h-3 w-3" />
              Explain with AI
            </button>
          )}
          <button
            type="button"
            disabled={loading}
            onClick={() => void runAnalysis()}
            className="inline-flex items-center gap-1.5 px-2.5 py-1 border border-border-subtle bg-panel-secondary text-[11px] text-fg-primary hover:bg-hover disabled:opacity-50"
          >
            <RefreshCw className={`h-3 w-3 ${loading ? "animate-spin" : ""}`} />
            {loading ? "Analyzing..." : "Re-Analyze"}
          </button>
        </div>
      </div>

      {/* Sub-Tabs */}
      <div
        className="px-2.5 border-b border-border-subtle bg-panel-secondary flex items-center gap-0.5 overflow-x-auto"
        role="tablist"
        aria-label="Binary Math Inspector Views"
      >
        {(
          [
            { id: "math", label: "Entropy & Math", icon: Activity },
            {
              id: "pe",
              label: report?.pe ? `PE Structure (${report.pe.sectionCount})` : "PE Structure",
              icon: ShieldCheck,
            },
            { id: "compare", label: "MinHash Diff", icon: GitCompareArrows },
            { id: "hex", label: "Hex", icon: Binary },
            { id: "strings", label: "Strings", icon: Type },
          ] as const
        ).map((tab) => {
          const Icon = tab.icon;
          const active = subTab === tab.id;
          return (
            <button
              key={tab.id}
              type="button"
              role="tab"
              aria-selected={active}
              onClick={() => setSubTab(tab.id)}
              className={`inline-flex items-center gap-1.5 px-2.5 py-2 text-[12px] border-b-2 whitespace-nowrap transition-colors duration-fast ${
                active
                  ? "border-accent text-fg-primary font-medium"
                  : "border-transparent text-fg-muted hover:text-fg-secondary"
              }`}
            >
              <Icon className="h-3.5 w-3.5 shrink-0" />
              {tab.label}
            </button>
          );
        })}
      </div>

      {error && (
        <div className="p-3">
          <ErrorBanner error={error} onRetry={() => void runAnalysis()} onDismiss={() => setError(null)} />
        </div>
      )}

      {/* TAB 1: ENTROPY & STATISTICAL RANDOMNESS */}
      {subTab === "math" && (
        <div className="p-4 space-y-4">
          {loading && !report ? (
            <div className="py-8 text-center font-mono text-[12px] text-fg-muted">
              Computing Shannon entropy curve, χ² uniformity, lag-1 autocorrelation &amp; PE headers for {fileName}...
            </div>
          ) : report ? (
            <>
              {/* Dense Mathematical KPI Strip */}
              <div className="grid grid-cols-2 lg:grid-cols-4 gap-2.5">
                <div className="p-3 bg-panel-primary border border-border-subtle space-y-1">
                  <div className="text-[10px] uppercase tracking-wider text-fg-muted">
                    Shannon Entropy H(X)
                  </div>
                  <div className="flex items-baseline gap-1.5">
                    <span className="font-mono text-[18px] font-semibold text-fg-primary">
                      {report.statistics.shannonEntropy.toFixed(4)}
                    </span>
                    <span className="font-mono text-[11px] text-fg-muted">/ 8.00</span>
                  </div>
                  <div className="text-[11px] text-accent truncate">
                    {report.statistics.packingAssessment}
                  </div>
                </div>

                <div className="p-3 bg-panel-primary border border-border-subtle space-y-1">
                  <div className="text-[10px] uppercase tracking-wider text-fg-muted">
                    Pearson χ² Uniformity
                  </div>
                  <div className="font-mono text-[16px] font-semibold text-fg-primary">
                    {report.statistics.chiSquare.toLocaleString(undefined, {
                      maximumFractionDigits: 1,
                    })}
                  </div>
                  <div className="font-mono text-[11px] text-fg-muted">
                    Z = {report.statistics.chiSquareZScore.toFixed(2)} (df=255)
                  </div>
                </div>

                <div className="p-3 bg-panel-primary border border-border-subtle space-y-1">
                  <div className="text-[10px] uppercase tracking-wider text-fg-muted">
                    Serial Autocorrelation r₁
                  </div>
                  <div className="font-mono text-[16px] font-semibold text-fg-primary">
                    {report.statistics.serialAutocorrelation >= 0 ? "+" : ""}
                    {report.statistics.serialAutocorrelation.toFixed(4)}
                  </div>
                  <div className="text-[11px] text-fg-muted">
                    0 ≈ uncorrelated · ±1 ≈ structured
                  </div>
                </div>

                <div className="p-3 bg-panel-primary border border-border-subtle space-y-1">
                  <div className="text-[10px] uppercase tracking-wider text-fg-muted">
                    Monte Carlo π Estimator
                  </div>
                  <div className="font-mono text-[16px] font-semibold text-fg-primary">
                    {report.statistics.monteCarloPiEstimate.toFixed(4)}
                  </div>
                  <div className="font-mono text-[11px] text-fg-muted">
                    Error: {report.statistics.monteCarloPiErrorPct.toFixed(2)}% vs π
                  </div>
                </div>
              </div>

              {/* Sliding-Window Entropy Curve SVG */}
              <div className="p-3.5 bg-panel-primary border border-border-subtle space-y-2">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <div className="text-secondary font-medium text-fg-primary">
                      Sliding-Window Shannon Entropy Profile
                    </div>
                    <div className="text-[11px] text-fg-muted">
                      {report.statistics.entropyCurve.length} byte windows · Dashed amber line marks 7.2 bits/byte packing/encryption threshold
                    </div>
                  </div>
                  <div className="font-mono text-[11px] text-fg-secondary">
                    {hoverPointIdx !== null && report.statistics.entropyCurve[hoverPointIdx] ? (
                      <>
                        Offset {formatHexAddr(report.statistics.entropyCurve[hoverPointIdx]!.offset)} · H=
                        <span className="text-accent">
                          {report.statistics.entropyCurve[hoverPointIdx]!.entropy.toFixed(3)}
                        </span>
                      </>
                    ) : (
                      <>
                        Magic: {report.magicSignature}
                      </>
                    )}
                  </div>
                </div>

                {report.statistics.entropyCurve.length > 1 ? (
                  <EntropyCurveSvg
                    points={report.statistics.entropyCurve}
                    onHoverIndex={setHoverPointIdx}
                  />
                ) : (
                  <div className="py-4 text-center font-mono text-[11px] text-fg-muted">
                    File too small for multi-window entropy curve.
                  </div>
                )}
              </div>

              {/* Byte Composition & SHA-256 */}
              <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
                <div className="p-3 bg-panel-primary border border-border-subtle space-y-2">
                  <div className="text-[11px] uppercase tracking-wider text-fg-muted">
                    Byte Distribution Profile
                  </div>
                  <div className="grid grid-cols-3 gap-2 font-mono text-[11px]">
                    <div>
                      <span className="text-fg-muted block">Unique Bytes</span>
                      <span className="text-fg-primary">{report.statistics.uniqueByteValues} / 256</span>
                    </div>
                    <div>
                      <span className="text-fg-muted block">Null (0x00)</span>
                      <span className="text-fg-primary">
                        {(report.statistics.nullByteRatio * 100).toFixed(1)}%
                      </span>
                    </div>
                    <div>
                      <span className="text-fg-muted block">Printable ASCII</span>
                      <span className="text-fg-primary">
                        {(report.statistics.asciiPrintableRatio * 100).toFixed(1)}%
                      </span>
                    </div>
                  </div>
                  <div className="text-[11px] text-fg-secondary pt-1 border-t border-border-subtle">
                    {report.statistics.chiSquareInterpretation}
                  </div>
                  <div className="space-y-1 pt-1">
                    {report.statistics.topBytes.slice(0, 5).map((tb) => (
                      <div key={tb.byte} className="flex items-center gap-2 font-mono text-[11px]">
                        <span className="w-10 text-fg-secondary">{tb.hex}</span>
                        <div className="flex-1 h-1.5 bg-app overflow-hidden">
                          <div
                            className="h-full bg-accent"
                            style={{ width: `${Math.min(100, tb.ratio * 100)}%` }}
                          />
                        </div>
                        <span className="w-14 text-right text-fg-muted">
                          {(tb.ratio * 100).toFixed(1)}%
                        </span>
                      </div>
                    ))}
                  </div>
                </div>

                <div className="p-3 bg-panel-primary border border-border-subtle space-y-2">
                  <div className="text-[11px] uppercase tracking-wider text-fg-muted">
                    Cryptographic Digest &amp; Bounds
                  </div>
                  <div className="space-y-1 font-mono text-[11px]">
                    <div className="text-fg-muted">Full File SHA-256</div>
                    <div className="text-fg-primary break-all bg-app p-2 border border-border-subtle">
                      {report.sha256}
                    </div>
                  </div>
                  <div className="grid grid-cols-2 gap-2 font-mono text-[11px] pt-1">
                    <div>
                      <span className="text-fg-muted block">Total File Size</span>
                      <span className="text-fg-primary">{report.fileSize.toLocaleString()} B</span>
                    </div>
                    <div>
                      <span className="text-fg-muted block">Analyzed Window</span>
                      <span className="text-fg-primary">
                        {report.analyzedBytes.toLocaleString()} B
                        {report.truncatedForAnalysis ? " (64 MB cap)" : " (100%)"}
                      </span>
                    </div>
                  </div>
                </div>
              </div>
            </>
          ) : null}
        </div>
      )}

      {/* TAB 2: PE STRUCTURE & MITIGATIONS */}
      {subTab === "pe" && (
        <div className="p-4 space-y-4">
          {!report?.pe ? (
            <div className="py-6 text-center text-secondary text-fg-muted">
              Target file is not a Windows PE32 / PE32+ executable or DLL ({report?.magicSignature ?? "unknown format"}).
            </div>
          ) : (
            <>
              {/* PE Header Summary Grid */}
              <div className="grid grid-cols-2 sm:grid-cols-4 gap-2.5 font-mono text-[11px]">
                <div className="p-2.5 bg-panel-primary border border-border-subtle">
                  <div className="text-fg-muted">Format / Arch</div>
                  <div className="text-fg-primary">{report.pe.formatLabel} · {report.pe.machine}</div>
                </div>
                <div className="p-2.5 bg-panel-primary border border-border-subtle">
                  <div className="text-fg-muted">Subsystem / Role</div>
                  <div className="text-fg-primary">
                    {report.pe.subsystem} ({report.pe.isDll ? "DLL" : "EXE"})
                  </div>
                </div>
                <div className="p-2.5 bg-panel-primary border border-border-subtle">
                  <div className="text-fg-muted">PE Header Checksum</div>
                  <div className={report.pe.checksumValid ? "text-status-success" : "text-status-warning"}>
                    {report.pe.headerChecksum === 0
                      ? `Unset (0x00000000)`
                      : report.pe.checksumValid
                        ? `Valid (${formatHexAddr(report.pe.headerChecksum)})`
                        : `Mismatch (${formatHexAddr(report.pe.headerChecksum)})`}
                  </div>
                </div>
                <div className="p-2.5 bg-panel-primary border border-border-subtle">
                  <div className="text-fg-muted">Mitigation Score</div>
                  <div className="text-accent font-semibold">
                    {report.pe.mitigations.mitigationScore} / 100
                  </div>
                </div>
              </div>

              {/* Exploit Mitigations Matrix */}
              <div className="p-3 bg-panel-primary border border-border-subtle space-y-2">
                <div className="text-[11px] uppercase tracking-wider text-fg-muted">
                  Exploit Mitigation Hardening Flags (DllCharacteristics)
                </div>
                <div className="flex flex-wrap gap-1.5">
                  {[
                    { name: "ASLR", on: report.pe.mitigations.aslr },
                    { name: "HighEntropyVA", on: report.pe.mitigations.highEntropyVa },
                    { name: "DEP / NX", on: report.pe.mitigations.depNx },
                    { name: "CFG", on: report.pe.mitigations.cfg },
                    { name: "NoSEH", on: report.pe.mitigations.noSeh },
                    { name: "ForceIntegrity", on: report.pe.mitigations.forceIntegrity },
                    { name: "TSAware", on: report.pe.mitigations.terminalServerAware },
                  ].map((m) => (
                    <StatusPill key={m.name} variant={m.on ? "success" : "neutral"}>
                      {m.name}: {m.on ? "ON" : "OFF"}
                    </StatusPill>
                  ))}
                </div>
                <div className="grid grid-cols-1 md:grid-cols-2 gap-2 pt-2 border-t border-border-subtle font-mono text-[11px]">
                  <div>
                    <span className="text-fg-muted">Authenticode (WinVerifyTrust): </span>
                    <span className="text-fg-primary">
                      {report.pe.authenticodeStatus ?? "Not applicable"}
                    </span>
                  </div>
                  <div className="truncate" title={report.pe.imphashSha256 ?? ""}>
                    <span className="text-fg-muted">ImpHash (SHA-256): </span>
                    <span className="text-fg-primary">
                      {report.pe.imphashSha256 ?? "No import table"}
                    </span>
                  </div>
                </div>
              </div>

              {/* PE Anomalies */}
              {report.pe.anomalies.length > 0 && (
                <div className="p-3 bg-panel-primary border border-status-warning/40 space-y-1">
                  <div className="flex items-center gap-1.5 text-[12px] font-medium text-status-warning">
                    <AlertTriangle className="h-3.5 w-3.5" />
                    Static Structural Observations ({report.pe.anomalies.length})
                  </div>
                  <ul className="list-disc list-inside text-[11px] text-fg-secondary space-y-0.5">
                    {report.pe.anomalies.map((a, idx) => (
                      <li key={idx}>{a}</li>
                    ))}
                  </ul>
                </div>
              )}

              {/* PE Sections Table */}
              <div className="border border-border-subtle overflow-x-auto bg-panel-primary">
                <table className="w-full text-left border-collapse font-mono text-[11px]">
                  <thead>
                    <tr className="border-b border-border-subtle bg-panel-secondary text-fg-muted">
                      <th className="py-2 px-3">Section</th>
                      <th className="py-2 px-3">Perm</th>
                      <th className="py-2 px-3">VirtAddr</th>
                      <th className="py-2 px-3">VirtSize</th>
                      <th className="py-2 px-3">RawSize</th>
                      <th className="py-2 px-3">Entropy H</th>
                      <th className="py-2 px-3">Notes</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-border-subtle">
                    {report.pe.sections.map((sec) => {
                      const isRwx = sec.permissions.includes("WX");
                      const highEnt = sec.entropy >= 7.2;
                      return (
                        <tr key={`${sec.name}-${sec.virtualAddress}`} className="hover:bg-hover/40">
                          <td className="py-1.5 px-3 text-fg-primary font-semibold">{sec.name}</td>
                          <td className="py-1.5 px-3">
                            <span
                              className={
                                isRwx
                                  ? "text-status-error font-semibold"
                                  : sec.permissions.includes("X")
                                    ? "text-accent"
                                    : "text-fg-secondary"
                              }
                            >
                              {sec.permissions}
                            </span>
                          </td>
                          <td className="py-1.5 px-3 text-fg-secondary">
                            {formatHexAddr(sec.virtualAddress)}
                          </td>
                          <td className="py-1.5 px-3 text-fg-secondary">
                            {sec.virtualSize.toLocaleString()}
                          </td>
                          <td className="py-1.5 px-3 text-fg-secondary">
                            {sec.rawSize.toLocaleString()}
                          </td>
                          <td className="py-1.5 px-3">
                            <span className={highEnt ? "text-status-warning font-semibold" : "text-fg-primary"}>
                              {sec.entropy.toFixed(3)}
                            </span>
                          </td>
                          <td className="py-1.5 px-3 font-sans text-fg-muted">
                            {sec.anomalies.length > 0 ? sec.anomalies.join("; ") : "Nominal"}
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>

              {/* Imports & Exports Summary */}
              <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
                <div className="p-3 bg-panel-primary border border-border-subtle space-y-2 max-h-56 overflow-y-auto">
                  <div className="text-[11px] uppercase tracking-wider text-fg-muted">
                    Imported DLLs ({report.pe.imports.length} DLLs · {report.pe.totalImportedFunctions} functions)
                  </div>
                  {report.pe.imports.length === 0 ? (
                    <div className="text-[11px] text-fg-muted">No static import table entries.</div>
                  ) : (
                    <div className="space-y-1.5">
                      {report.pe.imports.map((dll) => (
                        <div key={dll.dllName} className="text-[11px] font-mono">
                          <div className="text-fg-primary font-medium">
                            {dll.dllName}{" "}
                            <span className="text-fg-muted">({dll.functionCount})</span>
                          </div>
                          <div className="text-[10px] text-fg-muted truncate">
                            {dll.functions.slice(0, 6).join(", ")}
                            {dll.functionCount > 6 ? " ..." : ""}
                          </div>
                        </div>
                      ))}
                    </div>
                  )}
                </div>

                <div className="p-3 bg-panel-primary border border-border-subtle space-y-2 max-h-56 overflow-y-auto">
                  <div className="text-[11px] uppercase tracking-wider text-fg-muted">
                    Exported Symbols ({report.pe.totalExportedFunctions})
                  </div>
                  {report.pe.exports.length === 0 ? (
                    <div className="text-[11px] text-fg-muted">No exported named symbols.</div>
                  ) : (
                    <div className="flex flex-wrap gap-1 font-mono text-[10px]">
                      {report.pe.exports.map((exp) => (
                        <span
                          key={exp}
                          className="px-1.5 py-0.5 bg-app border border-border-subtle text-fg-secondary"
                        >
                          {exp}
                        </span>
                      ))}
                    </div>
                  )}
                </div>
              </div>
            </>
          )}
        </div>
      )}

      {/* TAB 3: STRUCTURAL SIMILARITY (MINHASH + COSINE) */}
      {subTab === "compare" && (
        <div className="p-4 space-y-4">
          <div className="p-3 bg-panel-primary border border-border-subtle space-y-2.5">
            <div className="text-secondary font-medium text-fg-primary">
              Mathematical Structural Binary Comparator (MinHash 4-gram Jaccard + Byte Cosine)
            </div>
            <div className="flex flex-wrap gap-2">
              <input
                type="text"
                aria-label="Second binary path to compare"
                value={comparePath}
                onChange={(e) => setComparePath(e.target.value)}
                placeholder="Enter or browse second file path (e.g., candidate.dll)..."
                className="flex-1 min-w-[220px] h-8 px-2.5 bg-app border border-border-subtle font-mono text-[12px] text-fg-primary placeholder:text-fg-muted focus:border-accent focus:outline-none"
              />
              <button
                type="button"
                onClick={async () => {
                  const picked = await ipc.browseFileOrFolder(false);
                  if (picked) setComparePath(picked);
                }}
                className="inline-flex items-center gap-1.5 h-8 px-3 border border-border-subtle bg-panel-secondary text-secondary text-fg-primary hover:bg-hover"
              >
                <FolderOpen className="h-3.5 w-3.5" />
                Browse...
              </button>
              <button
                type="button"
                disabled={comparing || !comparePath.trim()}
                onClick={() => void handleCompare()}
                className="h-8 px-3.5 bg-accent text-white text-secondary font-medium hover:opacity-90 disabled:opacity-40"
              >
                {comparing ? "Comparing..." : "Compare Binaries"}
              </button>
            </div>
          </div>

          {compareError && (
            <ErrorBanner error={compareError} onDismiss={() => setCompareError(null)} />
          )}

          {similarity && (
            <div className="space-y-3">
              <div className="p-3 bg-panel-primary border border-accent/40 flex flex-wrap items-center justify-between gap-2">
                <span className="text-secondary font-medium text-fg-primary">
                  {similarity.verdict}
                </span>
                <span className="font-mono text-[11px] text-fg-muted">
                  Computed in {similarity.durationMs} ms
                </span>
              </div>

              <div className="grid grid-cols-2 lg:grid-cols-4 gap-2.5 font-mono">
                <div className="p-3 bg-panel-primary border border-border-subtle">
                  <div className="text-[10px] uppercase text-fg-muted">MinHash Jaccard</div>
                  <div className="text-[18px] font-semibold text-accent">
                    {(similarity.minhashJaccardSimilarity * 100).toFixed(1)}%
                  </div>
                </div>
                <div className="p-3 bg-panel-primary border border-border-subtle">
                  <div className="text-[10px] uppercase text-fg-muted">Byte Cosine</div>
                  <div className="text-[18px] font-semibold text-fg-primary">
                    {(similarity.byteCosineSimilarity * 100).toFixed(2)}%
                  </div>
                </div>
                <div className="p-3 bg-panel-primary border border-border-subtle">
                  <div className="text-[10px] uppercase text-fg-muted">Prefix Byte Match</div>
                  <div className="text-[18px] font-semibold text-fg-primary">
                    {(similarity.prefixByteMatchRatio * 100).toFixed(1)}%
                  </div>
                </div>
                <div className="p-3 bg-panel-primary border border-border-subtle">
                  <div className="text-[10px] uppercase text-fg-muted">Global Δ Entropy</div>
                  <div className="text-[18px] font-semibold text-fg-primary">
                    {similarity.entropyDelta >= 0 ? "+" : ""}
                    {similarity.entropyDelta.toFixed(4)}
                  </div>
                </div>
              </div>

              {similarity.sectionDeltas.length > 0 && (
                <div className="border border-border-subtle bg-panel-primary overflow-x-auto">
                  <table className="w-full text-left font-mono text-[11px]">
                    <thead>
                      <tr className="border-b border-border-subtle bg-panel-secondary text-fg-muted">
                        <th className="py-1.5 px-3">Section</th>
                        <th className="py-1.5 px-3">Entropy A</th>
                        <th className="py-1.5 px-3">Entropy B</th>
                        <th className="py-1.5 px-3">ΔH</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-border-subtle">
                      {similarity.sectionDeltas.map((sd) => (
                        <tr key={sd.sectionName}>
                          <td className="py-1.5 px-3 text-fg-primary">{sd.sectionName}</td>
                          <td className="py-1.5 px-3 text-fg-secondary">
                            {sd.entropyA?.toFixed(3) ?? "—"}
                          </td>
                          <td className="py-1.5 px-3 text-fg-secondary">
                            {sd.entropyB?.toFixed(3) ?? "—"}
                          </td>
                          <td className="py-1.5 px-3 text-accent">
                            {sd.delta !== null
                              ? `${sd.delta >= 0 ? "+" : ""}${sd.delta.toFixed(3)}`
                              : "N/A"}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </div>
          )}
        </div>
      )}

      {/* TAB 4: BOUNDED HEX INSPECTOR */}
      {subTab === "hex" && (
        <div className="p-4 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-1.5">
              <input
                type="text"
                aria-label="Hex jump offset"
                value={hexJumpInput}
                onChange={(e) => setHexJumpInput(e.target.value)}
                placeholder="0x0000"
                className="h-7 w-28 px-2 bg-app border border-border-subtle font-mono text-[11px] text-fg-primary focus:border-accent focus:outline-none"
              />
              <button
                type="button"
                onClick={() => {
                  const parsed = hexJumpInput.trim().toLowerCase().startsWith("0x")
                    ? parseInt(hexJumpInput.trim(), 16)
                    : parseInt(hexJumpInput.trim(), 10);
                  if (!Number.isNaN(parsed) && parsed >= 0) {
                    void loadHexPage(parsed, hexPageSize);
                  }
                }}
                className="h-7 px-2.5 border border-border-subtle bg-panel-primary text-[11px] text-fg-primary hover:bg-hover"
              >
                Jump
              </button>
              <select
                aria-label="Hex page size"
                value={hexPageSize}
                onChange={(e) => {
                  const next = Number(e.target.value);
                  setHexPageSize(next);
                  void loadHexPage(hexOffset, next);
                }}
                className="h-7 px-2 bg-app border border-border-subtle font-mono text-[11px] text-fg-secondary"
              >
                <option value={256}>256 B / page</option>
                <option value={512}>512 B / page</option>
                <option value={2048}>2 KB / page</option>
                <option value={4096}>4 KB / page</option>
              </select>
            </div>

            <div className="flex items-center gap-1.5 font-mono text-[11px]">
              <button
                type="button"
                disabled={loadingHex || hexOffset === 0}
                onClick={() => void loadHexPage(Math.max(0, hexOffset - hexPageSize), hexPageSize)}
                className="inline-flex items-center gap-1 h-7 px-2 border border-border-subtle bg-panel-primary text-fg-primary hover:bg-hover disabled:opacity-40"
              >
                <ChevronLeft className="h-3.5 w-3.5" />
                Prev
              </button>
              <span className="text-fg-muted px-1">
                {formatHexAddr(hexOffset)} / {hexPage ? formatHexAddr(hexPage.fileSize) : "—"}
              </span>
              <button
                type="button"
                disabled={
                  loadingHex || !hexPage || hexOffset + hexPage.bytesRead >= hexPage.fileSize
                }
                onClick={() => void loadHexPage(hexOffset + hexPageSize, hexPageSize)}
                className="inline-flex items-center gap-1 h-7 px-2 border border-border-subtle bg-panel-primary text-fg-primary hover:bg-hover disabled:opacity-40"
              >
                Next
                <ChevronRight className="h-3.5 w-3.5" />
              </button>
            </div>
          </div>

          <div className="bg-app border border-border-subtle p-3 max-h-72 overflow-auto font-mono text-[11px] leading-5">
            {loadingHex && !hexPage ? (
              <div className="text-fg-muted py-4 text-center">Reading bounded hex page...</div>
            ) : (
              hexPage?.lines.map((line) => (
                <div key={line.offset} className="flex items-center gap-4 hover:bg-hover/30 px-1">
                  <span className="text-accent shrink-0">{formatHexAddr(line.offset)}</span>
                  <span className="text-fg-primary whitespace-pre shrink-0">{line.hexBytes}</span>
                  <span className="text-fg-muted whitespace-pre border-l border-border-subtle pl-3">
                    {line.ascii}
                  </span>
                </div>
              ))
            )}
          </div>
        </div>
      )}

      {/* TAB 5: BOUNDED STRINGS EXTRACTOR */}
      {subTab === "strings" && (
        <div className="p-4 space-y-3">
          <div className="flex flex-wrap items-center gap-2">
            <div className="relative flex-1 min-w-[180px]">
              <Search className="h-3.5 w-3.5 text-fg-muted absolute left-2.5 top-2" />
              <input
                type="text"
                aria-label="Filter extracted strings"
                value={stringsFilter}
                onChange={(e) => setStringsFilter(e.target.value)}
                placeholder="Filter ASCII / UTF-16LE strings..."
                className="w-full h-7 pl-8 pr-2.5 bg-app border border-border-subtle font-mono text-[11px] text-fg-primary focus:border-accent focus:outline-none"
              />
            </div>
            <label className="inline-flex items-center gap-1.5 text-[11px] text-fg-muted">
              Min Len
              <input
                type="number"
                min={4}
                max={32}
                value={stringsMinLen}
                onChange={(e) => setStringsMinLen(Number(e.target.value) || 5)}
                className="h-7 w-14 px-1.5 bg-app border border-border-subtle font-mono text-[11px] text-fg-primary"
              />
            </label>
            <button
              type="button"
              disabled={loadingStrings}
              onClick={() => void loadStrings(stringsMinLen, stringsFilter)}
              className="h-7 px-3 bg-accent text-white text-[11px] font-medium hover:opacity-90 disabled:opacity-50"
            >
              {loadingStrings ? "Extracting..." : "Extract Strings"}
            </button>
          </div>

          {stringsResp && (
            <>
              <div className="font-mono text-[11px] text-fg-muted">
                Showing {stringsResp.items.length} of {stringsResp.totalMatched} matched strings
                (scanned {stringsResp.scannedBytes.toLocaleString()} bytes)
              </div>
              <div className="bg-app border border-border-subtle max-h-72 overflow-y-auto divide-y divide-border-subtle/50 font-mono text-[11px]">
                {stringsResp.items.length === 0 ? (
                  <div className="p-4 text-center text-fg-muted">No strings matched the current filter.</div>
                ) : (
                  stringsResp.items.map((it, idx) => (
                    <div
                      key={`${it.offset}-${idx}`}
                      className="flex items-start gap-3 px-2.5 py-1 hover:bg-hover/30"
                    >
                      <span className="text-accent shrink-0">{formatHexAddr(it.offset)}</span>
                      <span className="text-[10px] px-1 bg-panel-secondary border border-border-subtle text-fg-muted shrink-0">
                        {it.encoding}
                      </span>
                      <span className="text-fg-primary break-all">{it.value}</span>
                    </div>
                  ))
                )}
              </div>
            </>
          )}
        </div>
      )}
    </section>
  );
}

function EntropyCurveSvg({
  points,
  onHoverIndex,
}: {
  points: { offset: number; size: number; entropy: number }[];
  onHoverIndex: (idx: number | null) => void;
}) {
  const width = 640;
  const height = 112;
  const padX = 8;
  const padY = 8;
  const innerW = width - padX * 2;
  const innerH = height - padY * 2;

  const coords = points.map((p, idx) => {
    const x = padX + (idx / Math.max(1, points.length - 1)) * innerW;
    const y = padY + innerH - (Math.min(8, Math.max(0, p.entropy)) / 8) * innerH;
    return { x, y };
  });

  const linePath = coords
    .map((c, idx) => `${idx === 0 ? "M" : "L"} ${c.x.toFixed(1)} ${c.y.toFixed(1)}`)
    .join(" ");
  const areaPath = `${linePath} L ${(padX + innerW).toFixed(1)} ${(padY + innerH).toFixed(1)} L ${padX.toFixed(1)} ${(padY + innerH).toFixed(1)} Z`;
  const thresholdY = padY + innerH - (7.2 / 8) * innerH;

  return (
    <svg
      viewBox={`0 0 ${width} ${height}`}
      className="w-full h-28 bg-app border border-border-subtle block"
      role="img"
      aria-label="Sliding-window Shannon entropy graph"
      onMouseLeave={() => onHoverIndex(null)}
      onMouseMove={(e) => {
        const rect = e.currentTarget.getBoundingClientRect();
        const relX = (e.clientX - rect.left) / Math.max(1, rect.width);
        const idx = Math.min(
          points.length - 1,
          Math.max(0, Math.round(relX * (points.length - 1)))
        );
        onHoverIndex(idx);
      }}
    >
      {/* Horizontal gridlines at 2, 4, 6 bits */}
      {[2, 4, 6].map((hVal) => {
        const gy = padY + innerH - (hVal / 8) * innerH;
        return (
          <line
            key={hVal}
            x1={padX}
            y1={gy}
            x2={width - padX}
            y2={gy}
            stroke="#29292E"
            strokeWidth="1"
          />
        );
      })}
      {/* 7.2 Packing threshold line */}
      <line
        x1={padX}
        y1={thresholdY}
        x2={width - padX}
        y2={thresholdY}
        stroke="#FBBF24"
        strokeWidth="1"
        strokeDasharray="4 3"
      />
      <path d={areaPath} fill="var(--accent)" fillOpacity="0.16" />
      <path d={linePath} fill="none" stroke="var(--accent)" strokeWidth="1.75" />
    </svg>
  );
}
