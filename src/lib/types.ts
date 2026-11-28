export type Language = "en" | "tr";
export type Theme = "dark" | "light";
export type SpeechPriority = "low" | "normal" | "high" | "urgent";

export interface PronunciationRule {
  pattern: string;
  replacement: string;
  caseSensitive: boolean;
}

export interface VoiceSettings {
  language: Language;
  theme: Theme;
  backend: "native" | "piper";
  voiceId: string | null;
  rate: number;
  pitch: number;
  volume: number;
  muted: boolean;
  stripCodeBlocks: boolean;
  announceCodeBlocks: boolean;
  stripUrls: boolean;
  maxSpokenChars: number;
  streamSentences: boolean;
  quietHoursEnabled: boolean;
  quietHoursStart: string;
  quietHoursEnd: string;
  minimizeToTray: boolean;
  piperBinaryPath: string;
  piperModelPath: string;
  pronunciationRules: PronunciationRule[];
}

export interface VoiceInfo {
  id: string;
  name: string;
  language: string;
  backend: string;
  gender: string | null;
}

export interface SpeakRequest {
  text: string;
  source?: string;
  priority?: SpeechPriority;
  interrupt?: boolean;
  voiceId?: string | null;
  rate?: number;
  rawMode?: boolean;
}

export interface SanitizePreview {
  spokenText: string;
  sentences: string[];
  codeBlocksStripped: number;
  urlsStripped: number;
  truncated: boolean;
}

export interface SpeechHistoryItem {
  id: string;
  source: string;
  priority: SpeechPriority;
  rawText: string;
  spokenText: string;
  voiceName: string;
  backend: string;
  status: string;
  sentenceCount: number;
  durationMs: number;
  createdAt: string;
}

export interface EngineStatus {
  state: "idle" | "speaking" | "muted" | "quiet_hours" | "error";
  activeItemId: string | null;
  activeSentence: string | null;
  queueLength: number;
  muted: boolean;
  inQuietHours: boolean;
  backend: string;
  activeVoice: string;
}

export interface VoiceEvent {
  kind: string;
  status: EngineStatus;
  message: string | null;
}

export interface IntegrationSnippet {
  id: string;
  name: string;
  fileHint: string;
  language: string;
  snippet: string;
  description: string;
}

export interface AppMeta {
  version: string;
  dataDir: string;
  cliPath: string;
  platform: string;
}
