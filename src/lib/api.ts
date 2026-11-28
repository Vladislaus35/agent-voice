import { invoke } from "@tauri-apps/api/core";
import type {
  AppMeta,
  EngineStatus,
  IntegrationSnippet,
  SanitizePreview,
  SpeakRequest,
  SpeechHistoryItem,
  VoiceInfo,
  VoiceSettings,
} from "./types";

export const api = {
  getAppMeta: () => invoke<AppMeta>("get_app_meta"),
  getSettings: () => invoke<VoiceSettings>("get_settings"),
  saveSettings: (settings: VoiceSettings) => invoke<VoiceSettings>("save_settings", { settings }),
  setMuted: (muted: boolean) => invoke<VoiceSettings>("set_muted", { muted }),
  listVoices: () => invoke<VoiceInfo[]>("list_voices"),
  previewSanitize: (rawText: string) => invoke<SanitizePreview>("preview_sanitize", { rawText }),
  speak: (request: SpeakRequest) => invoke<SpeechHistoryItem>("speak", { request }),
  stopSpeaking: (clearQueue = true) => invoke<void>("stop_speaking", { clearQueue }),
  getStatus: () => invoke<EngineStatus>("get_status"),
  listHistory: (query?: string, sourceFilter?: string, limit = 100) =>
    invoke<SpeechHistoryItem[]>("list_history", {
      query: query || null,
      sourceFilter: sourceFilter || null,
      limit,
    }),
  clearHistory: () => invoke<number>("clear_history"),
  getIntegrationSnippets: () => invoke<IntegrationSnippet[]>("get_integration_snippets"),
};
