import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

const MODELS = ["tiny", "base", "small", "medium", "large"];
const LANGUAGES = [
  { value: "auto", label: "Auto" },
  { value: "pl", label: "Polski" },
  { value: "en", label: "English" },
  { value: "de", label: "Deutsch" },
  { value: "fr", label: "Français" },
  { value: "es", label: "Español" },
  { value: "uk", label: "Українська" },
];

type AppStatus = "idle" | "recording" | "processing";
type Screen = "main" | "settings" | "history";

function App() {
  const [screen, setScreen] = useState<Screen>("main");
  const [model, setModel] = useState("small");
  const [language, setLanguage] = useState("pl");
  const [status, setStatus] = useState<AppStatus>("idle");
  const [history, setHistory] = useState<string[]>([]);

  useEffect(() => {
    invoke<{ model: string; language: string }>("get_settings")
      .then((settings) => {
        setModel(settings.model);
        setLanguage(settings.language);
      })
      .catch(console.error);

    invoke<string>("get_state")
      .then((state) => setStatus(state as AppStatus))
      .catch(console.error);

    const unlistenRecording = listen("recording-started", () => {
      setStatus("recording");
    });

    const unlistenStopped = listen("recording-stopped", () => {
      setStatus("processing");
    });

    const unlistenResult = listen<string>("transcription-result", (event) => {
      if (event.payload) {
        setHistory((prev) => [event.payload, ...prev].slice(0, 20));
      }
      setStatus("idle");
    });

    return () => {
      unlistenRecording.then((f) => f());
      unlistenStopped.then((f) => f());
      unlistenResult.then((f) => f());
    };
  }, []);

  const handleSave = async () => {
    try {
      await invoke("set_settings", { model, language });
      setScreen("main");
    } catch (e) {
      console.error("Failed to save settings:", e);
    }
  };

  if (screen === "settings") {
    return (
      <div className="container">
        <div className="top-bar">
          <button className="icon-btn" onClick={() => setScreen("main")}>←</button>
        </div>
        <div className="settings-row">
          <div className="field">
            <label>Model</label>
            <select value={model} onChange={(e) => setModel(e.target.value)}>
              {MODELS.map((m) => (
                <option key={m} value={m}>{m}</option>
              ))}
            </select>
          </div>
          <div className="field">
            <label>Język</label>
            <select value={language} onChange={(e) => setLanguage(e.target.value)}>
              {LANGUAGES.map((l) => (
                <option key={l.value} value={l.value}>{l.label}</option>
              ))}
            </select>
          </div>
          <button className="save-btn" onClick={handleSave}>Zapisz</button>
        </div>
      </div>
    );
  }

  if (screen === "history") {
    return (
      <div className="container">
        <div className="top-bar">
          <button className="icon-btn" onClick={() => setScreen("main")}>←</button>
        </div>
        <div className="history-list">
          {history.length === 0 ? (
            <span className="empty">Brak historii</span>
          ) : (
            history.map((item, i) => (
              <span key={i} className="history-item">{item}</span>
            ))
          )}
        </div>
      </div>
    );
  }

  return (
    <div className="container">
      <div className="top-bar">
        <div className="buttons">
          <button className="icon-btn" onClick={() => setScreen("settings")}>⚙</button>
          <button className="icon-btn" onClick={() => setScreen("history")}>☰</button>
        </div>
      </div>

      <div className="status-area">
        {status === "idle" && <span className="status-text">Gotowy</span>}
        {status === "recording" && (
          <div className="bars">
            <div className="bar"></div>
            <div className="bar"></div>
            <div className="bar"></div>
            <div className="bar"></div>
            <div className="bar"></div>
          </div>
        )}
        {status === "processing" && <div className="spinner"></div>}
      </div>
    </div>
  );
}

export default App;
