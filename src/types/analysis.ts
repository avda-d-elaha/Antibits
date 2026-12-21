export interface EntropyWindowPoint {
  offset: number;
  size: number;
  entropy: number;
}

export interface ByteFrequencyEntry {
  byte: number;
  hex: string;
  count: number;
  ratio: number;
}

export interface StatisticalRandomnessReport {
  shannonEntropy: number;
  normalizedEntropy: number;
  packingAssessment: string;
  chiSquare: number;
  chiSquareZScore: number;
  chiSquareInterpretation: string;
  serialAutocorrelation: number;
  monteCarloPiEstimate: number;
  monteCarloPiErrorPct: number;
  uniqueByteValues: number;
  nullByteRatio: number;
  asciiPrintableRatio: number;
  topBytes: ByteFrequencyEntry[];
  entropyCurve: EntropyWindowPoint[];
}

export interface PeMitigations {
  aslr: boolean;
  highEntropyVa: boolean;
  depNx: boolean;
  cfg: boolean;
  noSeh: boolean;
  forceIntegrity: boolean;
  appContainer: boolean;
  terminalServerAware: boolean;
  mitigationScore: number;
}

export interface PeSectionReport {
  name: string;
  virtualAddress: number;
  virtualSize: number;
  rawOffset: number;
  rawSize: number;
  characteristics: number;
  permissions: string;
  entropy: number;
  anomalies: string[];
}

export interface PeImportDll {
  dllName: string;
  functionCount: number;
  functions: string[];
}

export interface PeStructureSummary {
  isPe: boolean;
  formatLabel: string;
  machine: string;
  subsystem: string;
  isDll: boolean;
  timestampUtc: string | null;
  entryPointRva: number;
  imageBase: number;
  sectionCount: number;
  headerChecksum: number;
  computedChecksum: number;
  checksumValid: boolean;
  overlayOffset: number | null;
  overlaySize: number;
  authenticodeStatus: string | null;
  imphashSha256: string | null;
  mitigations: PeMitigations;
  sections: PeSectionReport[];
  imports: PeImportDll[];
  totalImportedFunctions: number;
  exports: string[];
  totalExportedFunctions: number;
  anomalies: string[];
}

export interface BinaryMathReport {
  filePath: string;
  fileName: string;
  fileSize: number;
  analyzedBytes: number;
  truncatedForAnalysis: boolean;
  sha256: string;
  magicSignature: string;
  statistics: StatisticalRandomnessReport;
  pe: PeStructureSummary | null;
  analysisDurationMs: number;
  analyzedAt: string;
}

export interface SectionEntropyDelta {
  sectionName: string;
  entropyA: number | null;
  entropyB: number | null;
  delta: number | null;
  rawSizeA: number | null;
  rawSizeB: number | null;
}

export interface BinarySimilarityReport {
  pathA: string;
  pathB: string;
  sizeA: number;
  sizeB: number;
  sha256A: string;
  sha256B: string;
  exactIdentical: boolean;
  minhashJaccardSimilarity: number;
  byteCosineSimilarity: number;
  prefixByteMatchRatio: number;
  entropyDelta: number;
  importJaccardSimilarity: number | null;
  exportJaccardSimilarity: number | null;
  sectionDeltas: SectionEntropyDelta[];
  verdict: string;
  durationMs: number;
}

export interface HexLine {
  offset: number;
  hexBytes: string;
  ascii: string;
}

export interface HexPageResponse {
  filePath: string;
  fileSize: number;
  offset: number;
  pageSize: number;
  bytesRead: number;
  lines: HexLine[];
}

export interface ExtractedStringItem {
  offset: number;
  encoding: string;
  value: string;
}

export interface ExtractedStringsResponse {
  filePath: string;
  minLength: number;
  scannedBytes: number;
  truncated: boolean;
  totalMatched: number;
  items: ExtractedStringItem[];
}

export interface CoreSecurityStatus {
  schemaVersion: number;
  dbIntegrityOk: boolean;
  dbIntegrityDetail: string;
  singleInstancePrimary: boolean;
  dpapiVaultAvailable: boolean;
  panicHookActive: boolean;
  auditChainValid: boolean;
  auditChainEntries: number;
  auditChainHeadHash: string;
  logsDir: string;
  crashLogCount: number;
}

export interface AuditChainVerification {
  valid: boolean;
  totalEntries: number;
  headHash: string;
  brokenAtSeq: number | null;
  detail: string;
  verifiedAt: string;
}

export interface RetentionCleanupResult {
  scannedFiles: number;
  deletedFiles: number;
  reclaimedBytes: number;
  retentionDays: number;
  targetDirs: string[];
  message: string;
}

export interface SupportDiagnosticsExportResult {
  outputPath: string;
  sizeBytes: number;
  sha256: string;
  includedSections: string[];
}
