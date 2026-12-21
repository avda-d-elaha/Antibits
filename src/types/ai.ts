export interface AiModelDescriptor {
  name: string;
  sizeBytes: number;
  family: string | null;
  parameterSize: string | null;
  quantization: string | null;
  modifiedAt: string | null;
}

export interface AiModelDetails {
  name: string;
  family: string | null;
  parameterSize: string | null;
  quantization: string | null;
  contextLength: number | null;
  capabilities: string[];
}

export interface AiRuntimeStatus {
  provider: string;
  endpoint: string;
  localOnlyEnforced: boolean;
  installed: boolean;
  binaryPath: string | null;
  reachable: boolean;
  version: string | null;
  models: AiModelDescriptor[];
  supportedCapabilities: string[];
  statusMessage: string;
  checkedAt: string;
}

export type AiAttachmentKind = "project" | "file" | "report" | "job_error";

export interface AiContextAttachment {
  id: string;
  kind: AiAttachmentKind;
  label: string;
  sourcePath: string | null;
  content: string;
  truncated: boolean;
}

export type AiProposalActionType =
  | "submit_pipeline_job"
  | "check_engine_health"
  | "open_report"
  | "verify_project_inputs";

export type AiProposalStatus = "pending" | "approved" | "declined" | "executed";

export interface AiActionProposal {
  proposalId: string;
  conversationId: string;
  messageId: string;
  actionType: AiProposalActionType;
  title: string;
  description: string;
  operationIds: string[];
  targetPath: string | null;
  artifactId: string | null;
  status: AiProposalStatus;
  resultNote: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface AiConversationSummary {
  conversationId: string;
  title: string;
  projectId: string | null;
  projectName: string | null;
  modelName: string | null;
  contextScope: string;
  messageCount: number;
  createdAt: string;
  updatedAt: string;
}

export interface AiMessageRecord {
  messageId: string;
  conversationId: string;
  role: "user" | "assistant" | "system";
  content: string;
  modelName: string | null;
  attachments: AiContextAttachment[];
  proposals: AiActionProposal[];
  promptTokens: number | null;
  evalTokens: number | null;
  totalDurationMs: number | null;
  cancelled: boolean;
  createdAt: string;
}

export interface AiConversationDetail {
  summary: AiConversationSummary;
  messages: AiMessageRecord[];
}

export interface AiSendMessageRequest {
  conversationId: string;
  modelName: string;
  prompt: string;
  contextScope: string;
  projectSummary: string | null;
  attachments: AiContextAttachment[];
}

export interface AiStreamChunkEvent {
  conversationId: string;
  messageId: string;
  delta: string;
  done: boolean;
  cancelled: boolean;
  promptTokens: number | null;
  evalTokens: number | null;
  totalDurationMs: number | null;
}
