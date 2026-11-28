import { useCallback, useEffect, useMemo, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  Check,
  Copy,
  History,
  Mic,
  Moon,
  Play,
  Plug,
  Plus,
  Save,
  Search,
  Settings,
  ShieldCheck,
  Square,
  Sun,
  Trash2,
  Volume2,
  VolumeX,
} from "lucide-react";
import { getTranslations } from "./i18n/translations";
import { api } from "./lib/api";
import type {
  AppMeta,
  EngineStatus,
  IntegrationSnippet,
  Language,
  PronunciationRule,
  SanitizePreview,
  SpeechHistoryItem,
  SpeechPriority,
  Theme,
  VoiceEvent,
  VoiceInfo,
  VoiceSettings,
} from "./lib/types";

type ActiveTab = "studio" | "integrations" | "history" | "settings";

const DEFAULT_SETTINGS: VoiceSettings = {
  language: "en",
  theme: "dark",
  backend: "native",
  voiceId: null,
  rate: 1.0,
  pitch: 1.0,
  volume: 0.9,
  muted: false,
  stripCodeBlocks: true,
  announceCodeBlocks: true,
  stripUrls: true,
  maxSpokenChars: 1600,
  streamSentences: true,
  quietHoursEnabled: false,
  quietHoursStart: "23:00",
  quietHoursEnd: "08:00",
  minimizeToTray: true,
  piperBinaryPath: "",
  piperModelPath: "",
  pronunciationRules: [],
};

export function App() {
  const [tab, setTab] = useState<ActiveTab>("studio");
  const [meta, setMeta] = useState<AppMeta>({
    version: "1.0.0",
    dataDir: "",
    cliPath: "agent-voice",
    platform: "windows",
  });
  const [settings, setSettings] = useState<VoiceSettings>(DEFAULT_SETTINGS);
  const [voices, setVoices] = useState<VoiceInfo[]>([]);
  const [status, setStatus] = useState<EngineStatus>({
    state: "idle",
    activeItemId: null,
    activeSentence: null,
    queueLength: 0,
    muted: false,
    inQuietHours: false,
    backend: "native",
    activeVoice: "System Default",
  });

  const [sampleInput, setSampleInput] = useState("");
  const [priority, setPriority] = useState<SpeechPriority>("normal");
  const [preview, setPreview] = useState<SanitizePreview | null>(null);

  const [snippets, setSnippets] = useState<IntegrationSnippet[]>([]);
  const [copiedId, setCopiedId] = useState<string | null>(null);

  const [history, setHistory] = useState<SpeechHistoryItem[]>([]);
  const [historyQuery, setHistoryQuery] = useState("");
  const [historySource, setHistorySource] = useState("all");

  const [newPattern, setNewPattern] = useState("");
  const [newReplacement, setNewReplacement] = useState("");
  const [toast, setToast] = useState<string | null>(null);

  const t = useMemo(() => getTranslations(settings.language), [settings.language]);

  const showToast = useCallback((msg: string) => {
    setToast(msg);
    window.setTimeout(() => setToast((cur) => (cur === msg ? null : cur)), 3200);
  }, []);

  useEffect(() => {
    document.documentElement.setAttribute("data-theme", settings.theme);
  }, [settings.theme]);

  const refreshHistory = useCallback(async (q: string, src: string) => {
    try {
      const list = await api.listHistory(q, src, 120);
      setHistory(list);
    } catch {
      // ignore
    }
  }, []);

  useEffect(() => {
    (async () => {
      const [m, s, v, st, snips] = await Promise.all([
        api.getAppMeta(),
        api.getSettings(),
        api.listVoices(),
        api.getStatus(),
        api.getIntegrationSnippets(),
      ]);
      setMeta(m);
      setSettings(s);
      setVoices(v);
      setStatus(st);
      setSnippets(snips);
      const initialSample = getTranslations(s.language).studio.sampleText;
      setSampleInput(initialSample);
      const prev = await api.previewSanitize(initialSample);
      setPreview(prev);
      await refreshHistory("", "all");
    })().catch(() => {});
  }, [refreshHistory]);

  // Listen to backend voice status & history events
  useEffect(() => {
    let unlisten: (() => void) | null = null;
    (async () => {
      unlisten = await listen<VoiceEvent>("agent-voice://event", (ev) => {
        setStatus(ev.payload.status);
        if (ev.payload.kind === "history_added" || ev.payload.kind === "status") {
          refreshHistory(historyQuery, historySource);
        }
        if (ev.payload.kind === "error" && ev.payload.message) {
          showToast(ev.payload.message);
        }
      });
    })();
    return () => {
      if (unlisten) unlisten();
    };
  }, [historyQuery, historySource, refreshHistory, showToast]);

  // Live sanitize preview as user edits text or filter toggles
  useEffect(() => {
    if (!sampleInput) {
      setPreview(null);
      return;
    }
    const timer = window.setTimeout(() => {
      api.previewSanitize(sampleInput).then(setPreview).catch(() => {});
    }, 120);
    return () => window.clearTimeout(timer);
  }, [sampleInput, settings]);

  useEffect(() => {
    refreshHistory(historyQuery, historySource);
  }, [historyQuery, historySource, refreshHistory]);

  const updateAndSave = async (next: VoiceSettings, notify = false) => {
    setSettings(next);
    try {
      const saved = await api.saveSettings(next);
      setSettings(saved);
      const v = await api.listVoices();
      setVoices(v);
      const st = await api.getStatus();
      setStatus(st);
      if (notify) showToast(t.settings.saved);
    } catch {
      // ignore
    }
  };

  const handleToggleMute = async () => {
    const saved = await api.setMuted(!settings.muted);
    setSettings(saved);
    const st = await api.getStatus();
    setStatus(st);
  };

  const handleSpeakNow = async () => {
    if (!sampleInput.trim()) return;
    await api.speak({
      text: sampleInput,
      source: "desktop",
      priority,
      interrupt: priority === "urgent",
      voiceId: settings.voiceId,
      rate: settings.rate,
      rawMode: false,
    });
    await refreshHistory(historyQuery, historySource);
  };

  const handleCopy = async (id: string, text: string) => {
    await navigator.clipboard.writeText(text);
    setCopiedId(id);
    window.setTimeout(() => setCopiedId((c) => (c === id ? null : c)), 1800);
  };

  const handleAddRule = () => {
    if (!newPattern.trim() || !newReplacement.trim()) return;
    const rule: PronunciationRule = {
      pattern: newPattern.trim(),
      replacement: newReplacement.trim(),
      caseSensitive: false,
    };
    setSettings({
      ...settings,
      pronunciationRules: [...settings.pronunciationRules, rule],
    });
    setNewPattern("");
    setNewReplacement("");
  };

  const statusText = t.status[status.state] ?? t.status.idle;

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="sidebar-brand">
          <div className="brand-mark" aria-hidden="true">
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none">
              <line x1="4" y1="10" x2="4" y2="14" stroke="#38bdf8" strokeWidth="2.3" strokeLinecap="round" />
              <line x1="8" y1="7" x2="8" y2="17" stroke="#38bdf8" strokeWidth="2.3" strokeLinecap="round" />
              <line x1="12" y1="4" x2="12" y2="20" stroke="#f8fafc" strokeWidth="2.3" strokeLinecap="round" />
              <line x1="16" y1="7" x2="16" y2="17" stroke="#38bdf8" strokeWidth="2.3" strokeLinecap="round" />
              <line x1="20" y1="10" x2="20" y2="14" stroke="#38bdf8" strokeWidth="2.3" strokeLinecap="round" />
            </svg>
          </div>
          <div>
            <div className="brand-title">{t.appName}</div>
            <div className="brand-sub">{t.tagline}</div>
          </div>
        </div>

        <div className="status-card">
          <div className="status-row">
            <div style={{ display: "flex", alignItems: "center", gap: 8, fontWeight: 600 }}>
              <span className={`status-dot ${status.state}`} />
              <span>{statusText}</span>
            </div>
            {status.queueLength > 0 && (
              <span className="badge badge-accent">
                {status.queueLength} {t.status.queue}
              </span>
            )}
          </div>

          {status.activeSentence && (
            <div
              style={{
                fontSize: 11.5,
                color: "var(--text-secondary)",
                borderLeft: "2px solid var(--accent)",
                paddingLeft: 8,
              }}
            >
              “{status.activeSentence}”
            </div>
          )}

          <div style={{ display: "flex", gap: 6 }}>
            <button className="btn btn-xs" style={{ flex: 1 }} onClick={handleToggleMute}>
              {settings.muted ? <Volume2 size={12} /> : <VolumeX size={12} />}
              {settings.muted ? t.status.unmute : t.status.mute}
            </button>
            <button
              className="btn btn-xs"
              onClick={() => api.stopSpeaking(true)}
              disabled={status.state !== "speaking" && status.queueLength === 0}
            >
              <Square size={11} />
              {t.status.stop}
            </button>
          </div>
        </div>

        <nav className="sidebar-nav">
          <button
            className={`nav-btn ${tab === "studio" ? "active" : ""}`}
            onClick={() => setTab("studio")}
          >
            <Mic size={15} />
            {t.nav.studio}
          </button>
          <button
            className={`nav-btn ${tab === "integrations" ? "active" : ""}`}
            onClick={() => setTab("integrations")}
          >
            <Plug size={15} />
            {t.nav.integrations}
          </button>
          <button
            className={`nav-btn ${tab === "history" ? "active" : ""}`}
            onClick={() => setTab("history")}
          >
            <History size={15} />
            {t.nav.history}
          </button>
          <button
            className={`nav-btn ${tab === "settings" ? "active" : ""}`}
            onClick={() => setTab("settings")}
          >
            <Settings size={15} />
            {t.nav.settings}
          </button>
        </nav>

        <div className="sidebar-footer">
          <span className="badge badge-neutral">
            <ShieldCheck size={11} />
            {t.offline}
          </span>
          <div style={{ display: "flex", alignItems: "center", gap: 3 }}>
            <button
              className="btn btn-xs btn-ghost"
              onClick={() =>
                updateAndSave({
                  ...settings,
                  language: settings.language === "en" ? "tr" : "en",
                })
              }
            >
              {settings.language.toUpperCase()}
            </button>
            <button
              className="btn btn-xs btn-ghost"
              onClick={() =>
                updateAndSave({
                  ...settings,
                  theme: settings.theme === "dark" ? "light" : "dark",
                })
              }
            >
              {settings.theme === "dark" ? <Sun size={13} /> : <Moon size={13} />}
            </button>
            <span className="mono" style={{ fontSize: 10.5 }}>
              v{meta.version}
            </span>
          </div>
        </div>
      </aside>

      <main className="main-area">
        {tab === "studio" && (
          <>
            <div className="page-header">
              <div>
                <h1>{t.studio.title}</h1>
                <p>{t.studio.subtitle}</p>
              </div>
              <div style={{ display: "flex", gap: 8 }}>
                <button
                  className="btn btn-sm"
                  onClick={() => api.stopSpeaking(true)}
                  disabled={status.state !== "speaking"}
                >
                  <Square size={13} />
                  {t.studio.stopBtn}
                </button>
                <button className="btn btn-sm btn-primary" onClick={handleSpeakNow}>
                  <Play size={13} />
                  {t.studio.speakBtn}
                </button>
              </div>
            </div>

            <div className="card">
              <div className="grid-3">
                <div className="field">
                  <label>{t.studio.backend}</label>
                  <select
                    className="select"
                    value={settings.backend}
                    onChange={(e) =>
                      updateAndSave({
                        ...settings,
                        backend: e.target.value as "native" | "piper",
                      })
                    }
                  >
                    <option value="native">{t.studio.backendNative}</option>
                    <option value="piper">{t.studio.backendPiper}</option>
                  </select>
                </div>

                <div className="field">
                  <label>{t.studio.voiceSelect}</label>
                  <select
                    className="select"
                    value={settings.voiceId ?? ""}
                    onChange={(e) =>
                      updateAndSave({
                        ...settings,
                        voiceId: e.target.value || null,
                      })
                    }
                  >
                    <option value="">System Default</option>
                    {voices.map((v) => (
                      <option key={v.id} value={v.id}>
                        {v.name} ({v.language})
                      </option>
                    ))}
                  </select>
                </div>

                <div className="field">
                  <label>{t.studio.priority}</label>
                  <select
                    className="select"
                    value={priority}
                    onChange={(e) => setPriority(e.target.value as SpeechPriority)}
                  >
                    <option value="low">Low</option>
                    <option value="normal">Normal</option>
                    <option value="high">High (Queue Front)</option>
                    <option value="urgent">Urgent (Interrupt)</option>
                  </select>
                </div>
              </div>

              <div className="grid-3">
                <div className="field">
                  <label>
                    {t.studio.rate}: <strong>{settings.rate.toFixed(2)}x</strong>
                  </label>
                  <input
                    type="range"
                    min={0.5}
                    max={2.0}
                    step={0.05}
                    value={settings.rate}
                    onChange={(e) =>
                      updateAndSave({ ...settings, rate: Number(e.target.value) })
                    }
                  />
                </div>
                <div className="field">
                  <label>
                    {t.studio.pitch}: <strong>{settings.pitch.toFixed(2)}</strong>
                  </label>
                  <input
                    type="range"
                    min={0.5}
                    max={2.0}
                    step={0.05}
                    value={settings.pitch}
                    onChange={(e) =>
                      updateAndSave({ ...settings, pitch: Number(e.target.value) })
                    }
                  />
                </div>
                <div className="field">
                  <label>
                    {t.studio.volume}: <strong>{Math.round(settings.volume * 100)}%</strong>
                  </label>
                  <input
                    type="range"
                    min={0}
                    max={1}
                    step={0.05}
                    value={settings.volume}
                    onChange={(e) =>
                      updateAndSave({ ...settings, volume: Number(e.target.value) })
                    }
                  />
                </div>
              </div>
            </div>

            <div className="grid-2" style={{ flex: 1 }}>
              <div className="card">
                <h2>{t.studio.inputLabel}</h2>
                <textarea
                  className="textarea mono"
                  rows={12}
                  style={{ flex: 1, resize: "vertical", fontSize: 12.5 }}
                  value={sampleInput}
                  onChange={(e) => setSampleInput(e.target.value)}
                />
              </div>

              <div className="card">
                <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                  <h2>{t.studio.previewLabel}</h2>
                  {preview && (
                    <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                      <span className="badge badge-accent">
                        {preview.sentences.length} {t.studio.sentencesCount}
                      </span>
                      {preview.codeBlocksStripped > 0 && (
                        <span className="badge badge-success">
                          {preview.codeBlocksStripped} {t.studio.codeStripped}
                        </span>
                      )}
                      {preview.urlsStripped > 0 && (
                        <span className="badge badge-neutral">
                          {preview.urlsStripped} {t.studio.urlsStripped}
                        </span>
                      )}
                    </div>
                  )}
                </div>

                <div style={{ display: "flex", flexDirection: "column", gap: 7, overflowY: "auto" }}>
                  {(preview?.sentences ?? []).map((s, idx) => (
                    <div key={idx} className="sentence-chip">
                      <span className="sentence-num">{idx + 1}</span>
                      <span>{s}</span>
                    </div>
                  ))}
                </div>
              </div>
            </div>
          </>
        )}

        {tab === "integrations" && (
          <>
            <div className="page-header">
              <div>
                <h1>{t.integrations.title}</h1>
                <p>{t.integrations.subtitle}</p>
              </div>
            </div>

            <div className="card">
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 10, flexWrap: "wrap" }}>
                <div>
                  <div style={{ fontSize: 12, color: "var(--text-muted)" }}>
                    {t.integrations.cliPathLabel}
                  </div>
                  <div className="mono" style={{ fontSize: 12.5, marginTop: 2 }}>
                    {meta.cliPath}
                  </div>
                </div>
                <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                  {["speak", "notify", "list_voices", "stop_speaking", "get_voice_status"].map(
                    (tool) => (
                      <span key={tool} className="badge badge-accent mono">
                        {tool}
                      </span>
                    ),
                  )}
                </div>
              </div>
            </div>

            {snippets.map((snip) => (
              <div key={snip.id} className="card">
                <div style={{ display: "flex", justifyContent: "space-between", alignItems: "flex-start", gap: 10 }}>
                  <div>
                    <h2>{snip.name}</h2>
                    <div style={{ fontSize: 12, color: "var(--text-secondary)", marginTop: 2 }}>
                      {snip.description} · <span className="mono">{snip.fileHint}</span>
                    </div>
                  </div>
                  <button
                    className="btn btn-xs"
                    onClick={() => handleCopy(snip.id, snip.snippet)}
                  >
                    {copiedId === snip.id ? <Check size={12} /> : <Copy size={12} />}
                    {copiedId === snip.id ? t.integrations.copied : t.integrations.copy}
                  </button>
                </div>
                <pre className="code-block mono">{snip.snippet}</pre>
              </div>
            ))}
          </>
        )}

        {tab === "history" && (
          <>
            <div className="page-header">
              <div>
                <h1>{t.history.title}</h1>
                <p>{t.history.subtitle}</p>
              </div>
              <button
                className="btn btn-sm"
                onClick={async () => {
                  await api.clearHistory();
                  await refreshHistory(historyQuery, historySource);
                }}
              >
                <Trash2 size={13} />
                {t.history.clear}
              </button>
            </div>

            <div className="card">
              <div style={{ display: "flex", gap: 10, alignItems: "center", flexWrap: "wrap" }}>
                <div style={{ position: "relative", flex: 1, minWidth: 220 }}>
                  <Search
                    size={14}
                    style={{ position: "absolute", left: 10, top: 10, color: "var(--text-muted)" }}
                  />
                  <input
                    className="input"
                    style={{ paddingLeft: 32 }}
                    value={historyQuery}
                    onChange={(e) => setHistoryQuery(e.target.value)}
                    placeholder={t.history.searchPlaceholder}
                  />
                </div>
                <div style={{ display: "flex", gap: 5 }}>
                  {["all", "mcp", "cli", "hook", "desktop"].map((src) => (
                    <button
                      key={src}
                      className={`pill ${historySource === src ? "active" : ""}`}
                      onClick={() => setHistorySource(src)}
                    >
                      {src === "all" ? t.history.all : src.toUpperCase()}
                    </button>
                  ))}
                </div>
              </div>

              {history.length === 0 ? (
                <div style={{ padding: 28, textAlign: "center", color: "var(--text-muted)" }}>
                  {t.history.empty}
                </div>
              ) : (
                <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
                  {history.map((item) => (
                    <div key={item.id} className="history-item">
                      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                        <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
                          <span className="badge badge-accent">{item.source.toUpperCase()}</span>
                          <span className="badge badge-neutral">{item.priority}</span>
                          <span className={`badge ${item.status === "completed" ? "badge-success" : "badge-warn"}`}>
                            {item.status}
                          </span>
                          <span style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
                            {item.voiceName} · {item.sentenceCount} sentences
                            {item.durationMs > 0 ? ` · ${(item.durationMs / 1000).toFixed(1)}s` : ""}
                          </span>
                        </div>
                        <button
                          className="btn btn-xs"
                          onClick={() =>
                            api.speak({
                              text: item.rawText,
                              source: "desktop",
                              priority: "normal",
                            })
                          }
                        >
                          <Play size={11} />
                          {t.history.replay}
                        </button>
                      </div>
                      <div style={{ fontSize: 13 }}>{item.spokenText}</div>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </>
        )}

        {tab === "settings" && (
          <>
            <div className="page-header">
              <div>
                <h1>{t.settings.title}</h1>
                <p>{t.settings.subtitle}</p>
              </div>
              <button
                className="btn btn-primary"
                onClick={() => updateAndSave(settings, true)}
              >
                <Save size={14} />
                {t.settings.save}
              </button>
            </div>

            <div className="card">
              <h2>{t.settings.general}</h2>
              <div className="grid-2">
                <div className="field">
                  <label>{t.settings.language}</label>
                  <select
                    className="select"
                    value={settings.language}
                    onChange={(e) =>
                      setSettings({ ...settings, language: e.target.value as Language })
                    }
                  >
                    <option value="en">English</option>
                    <option value="tr">Türkçe</option>
                  </select>
                </div>
                <div className="field">
                  <label>{t.settings.theme}</label>
                  <select
                    className="select"
                    value={settings.theme}
                    onChange={(e) =>
                      setSettings({ ...settings, theme: e.target.value as Theme })
                    }
                  >
                    <option value="dark">{t.settings.themeDark}</option>
                    <option value="light">{t.settings.themeLight}</option>
                  </select>
                </div>
              </div>
              <label className="checkbox-row">
                <input
                  type="checkbox"
                  checked={settings.minimizeToTray}
                  onChange={(e) =>
                    setSettings({ ...settings, minimizeToTray: e.target.checked })
                  }
                />
                <span>{t.settings.minimizeToTray}</span>
              </label>
            </div>

            <div className="card">
              <h2>{t.settings.filterTitle}</h2>
              <label className="checkbox-row">
                <input
                  type="checkbox"
                  checked={settings.stripCodeBlocks}
                  onChange={(e) =>
                    setSettings({ ...settings, stripCodeBlocks: e.target.checked })
                  }
                />
                <span>{t.settings.stripCodeBlocks}</span>
              </label>
              <label className="checkbox-row">
                <input
                  type="checkbox"
                  checked={settings.announceCodeBlocks}
                  onChange={(e) =>
                    setSettings({ ...settings, announceCodeBlocks: e.target.checked })
                  }
                />
                <span>{t.settings.announceCodeBlocks}</span>
              </label>
              <label className="checkbox-row">
                <input
                  type="checkbox"
                  checked={settings.stripUrls}
                  onChange={(e) => setSettings({ ...settings, stripUrls: e.target.checked })}
                />
                <span>{t.settings.stripUrls}</span>
              </label>
              <label className="checkbox-row">
                <input
                  type="checkbox"
                  checked={settings.streamSentences}
                  onChange={(e) =>
                    setSettings({ ...settings, streamSentences: e.target.checked })
                  }
                />
                <span>{t.settings.streamSentences}</span>
              </label>
              <div className="field" style={{ maxWidth: 260 }}>
                <label>{t.settings.maxChars}</label>
                <input
                  type="number"
                  min={100}
                  max={20000}
                  className="input"
                  value={settings.maxSpokenChars}
                  onChange={(e) =>
                    setSettings({
                      ...settings,
                      maxSpokenChars: Number(e.target.value) || 1600,
                    })
                  }
                />
              </div>
            </div>

            <div className="card">
              <h2>{t.settings.quietTitle}</h2>
              <label className="checkbox-row">
                <input
                  type="checkbox"
                  checked={settings.quietHoursEnabled}
                  onChange={(e) =>
                    setSettings({ ...settings, quietHoursEnabled: e.target.checked })
                  }
                />
                <span>{t.settings.quietEnable}</span>
              </label>
              <div className="grid-2" style={{ maxWidth: 360 }}>
                <div className="field">
                  <label>{t.settings.quietStart}</label>
                  <input
                    className="input mono"
                    value={settings.quietHoursStart}
                    onChange={(e) =>
                      setSettings({ ...settings, quietHoursStart: e.target.value })
                    }
                  />
                </div>
                <div className="field">
                  <label>{t.settings.quietEnd}</label>
                  <input
                    className="input mono"
                    value={settings.quietHoursEnd}
                    onChange={(e) =>
                      setSettings({ ...settings, quietHoursEnd: e.target.value })
                    }
                  />
                </div>
              </div>
            </div>

            <div className="card">
              <h2>{t.settings.piperTitle}</h2>
              <div className="grid-2">
                <div className="field">
                  <label>{t.settings.piperBin}</label>
                  <input
                    className="input mono"
                    value={settings.piperBinaryPath}
                    onChange={(e) =>
                      setSettings({ ...settings, piperBinaryPath: e.target.value })
                    }
                    placeholder="C:\Tools\piper\piper.exe"
                  />
                </div>
                <div className="field">
                  <label>{t.settings.piperModel}</label>
                  <input
                    className="input mono"
                    value={settings.piperModelPath}
                    onChange={(e) =>
                      setSettings({ ...settings, piperModelPath: e.target.value })
                    }
                    placeholder="C:\Tools\piper\tr_TR-fahrettin-medium.onnx"
                  />
                </div>
              </div>
            </div>

            <div className="card">
              <h2>{t.settings.pronunciationTitle}</h2>
              <div style={{ display: "flex", gap: 8 }}>
                <input
                  className="input"
                  placeholder={t.settings.pattern}
                  value={newPattern}
                  onChange={(e) => setNewPattern(e.target.value)}
                />
                <input
                  className="input"
                  placeholder={t.settings.replacement}
                  value={newReplacement}
                  onChange={(e) => setNewReplacement(e.target.value)}
                />
                <button className="btn btn-sm" onClick={handleAddRule}>
                  <Plus size={13} />
                  {t.settings.addRule}
                </button>
              </div>
              <div style={{ display: "flex", flexWrap: "wrap", gap: 6 }}>
                {settings.pronunciationRules.map((r, i) => (
                  <span key={i} className="badge badge-neutral" style={{ gap: 6, padding: "4px 8px" }}>
                    <span className="mono">{r.pattern}</span> → <span>{r.replacement}</span>
                    <button
                      className="btn-ghost"
                      style={{ border: "none", padding: 0, lineHeight: 1 }}
                      onClick={() =>
                        setSettings({
                          ...settings,
                          pronunciationRules: settings.pronunciationRules.filter(
                            (_, idx) => idx !== i,
                          ),
                        })
                      }
                    >
                      ×
                    </button>
                  </span>
                ))}
              </div>
            </div>

            <div className="card">
              <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                <ShieldCheck size={17} color="var(--accent)" />
                <h2>{t.settings.privacyTitle}</h2>
              </div>
              <p style={{ margin: 0, color: "var(--text-secondary)" }}>
                {t.settings.privacyDesc}
              </p>
              <div className="mono" style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
                Agent Voice v{meta.version} · Store: {meta.dataDir}
              </div>
            </div>
          </>
        )}
      </main>

      {toast && <div className="toast-bar">{toast}</div>}
    </div>
  );
}

export default App;
