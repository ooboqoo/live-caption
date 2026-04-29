import { useState, useEffect, useCallback, useRef } from "react";
import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";
import type { AppConfig, AudioDevice } from "../lib/types";
import { getAudioDevices, getConfig, saveConfig } from "../lib/tauri";
import { SettingsForm } from "../components/SettingsForm";

const WINDOW_WIDTH = 400;
const PADDING = 32;

export function SettingsWindow() {
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [audioDevices, setAudioDevices] = useState<AudioDevice[]>([]);
  const containerRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    getConfig().then(setConfig);
    getAudioDevices().then(setAudioDevices).catch(() => setAudioDevices([]));
  }, []);

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const observer = new ResizeObserver(() => {
      const height = el.scrollHeight + PADDING;
      getCurrentWindow().setSize(new LogicalSize(WINDOW_WIDTH, height));
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, [config]);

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
    <div className="settings-window" ref={containerRef}>
      <h2>设置</h2>
      <SettingsForm
        config={config}
        audioDevices={audioDevices}
        onChange={handleChange}
      />
    </div>
  );
}
