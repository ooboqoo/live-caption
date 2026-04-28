import { useState, useEffect } from "react";
import type { AppConfig, AudioDevice } from "../lib/types";
import { getAudioDevices, getConfig, saveConfig } from "../lib/tauri";
import { SettingsForm } from "../components/SettingsForm";

export function SettingsWindow() {
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [audioDevices, setAudioDevices] = useState<AudioDevice[]>([]);
  const [saving, setSaving] = useState(false);
  const [message, setMessage] = useState("");

  useEffect(() => {
    getConfig().then(setConfig);
    getAudioDevices().then(setAudioDevices).catch(() => setAudioDevices([]));
  }, []);

  const handleSave = async (newConfig: AppConfig) => {
    setSaving(true);
    setMessage("");
    try {
      await saveConfig(newConfig);
      setConfig(newConfig);
      setMessage("保存成功");
    } catch (e) {
      setMessage(`保存失败: ${e}`);
    } finally {
      setSaving(false);
    }
  };

  if (!config) return <div className="settings-loading">加载中...</div>;

  return (
    <div className="settings-window">
      <h2>设置</h2>
      <SettingsForm
        config={config}
        audioDevices={audioDevices}
        onSave={handleSave}
        saving={saving}
      />
      {message && <div className="settings-message">{message}</div>}
    </div>
  );
}
