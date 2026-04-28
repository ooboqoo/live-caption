import { useState, useEffect, useCallback } from "react";
import type { AppConfig, AudioDevice } from "../lib/types";
import { getAudioDevices, getConfig, saveConfig } from "../lib/tauri";
import { SettingsForm } from "../components/SettingsForm";

export function SettingsWindow() {
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [audioDevices, setAudioDevices] = useState<AudioDevice[]>([]);

  useEffect(() => {
    getConfig().then(setConfig);
    getAudioDevices().then(setAudioDevices).catch(() => setAudioDevices([]));
  }, []);

  const handleChange = useCallback(async (newConfig: AppConfig) => {
    setConfig(newConfig);
    try {
      await saveConfig(newConfig);
    } catch (e) {
      console.error("save config failed:", e);
    }
  }, []);

  if (!config) return <div className="settings-loading">加载中...</div>;

  return (
    <div className="settings-window">
      <h2>设置</h2>
      <SettingsForm
        config={config}
        audioDevices={audioDevices}
        onChange={handleChange}
      />
    </div>
  );
}
