import { useState } from "react";
import type { AppConfig, AudioDevice } from "../lib/types";

type Props = {
  config: AppConfig;
  audioDevices: AudioDevice[];
  onSave: (config: AppConfig) => void;
  saving: boolean;
};

export function SettingsForm({ config, audioDevices, onSave, saving }: Props) {
  const [form, setForm] = useState<AppConfig>({ ...config });

  const update = <K extends keyof AppConfig>(key: K, value: AppConfig[K]) => {
    setForm((prev) => ({ ...prev, [key]: value }));
  };

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    onSave(form);
  };

  return (
    <form className="settings-form" onSubmit={handleSubmit}>
      <div className="form-group">
        <label htmlFor="api_key">API Key</label>
        <input
          id="api_key"
          type="password"
          value={form.api_key}
          onChange={(e) => update("api_key", e.target.value)}
          placeholder="请输入阿里云百炼 API Key"
        />
      </div>

      <div className="form-group">
        <label htmlFor="audio_device_id">音频输入</label>
        <select
          id="audio_device_id"
          value={form.audio_device_id ?? ""}
          onChange={(e) => update("audio_device_id", e.target.value || null)}
        >
          <option value="">macOS 系统音频（无需虚拟声卡）</option>
          {audioDevices.map((device) => (
            <option key={device.id} value={device.id}>
              {device.name}{device.is_default ? "（默认）" : ""}
            </option>
          ))}
        </select>
      </div>

      <div className="form-group">
        <label htmlFor="translation_enabled">
          <input
            id="translation_enabled"
            type="checkbox"
            checked={form.translation_enabled}
            onChange={(e) => update("translation_enabled", e.target.checked)}
          />
          开启翻译
        </label>
      </div>

      <div className="form-group">
        <label htmlFor="target_language">目标语言</label>
        <select
          id="target_language"
          value={form.target_language}
          onChange={(e) => update("target_language", e.target.value)}
          disabled={!form.translation_enabled}
        >
          <option value="en">英文</option>
          <option value="zh">中文</option>
          <option value="ja">日文</option>
          <option value="ko">韩文</option>
        </select>
      </div>

      <div className="form-group">
        <label htmlFor="font_size">字号: {form.font_size}px</label>
        <input
          id="font_size"
          type="range"
          min={12}
          max={48}
          value={form.font_size}
          onChange={(e) => update("font_size", Number(e.target.value))}
        />
      </div>

      <div className="form-group">
        <label htmlFor="opacity">透明度: {Math.round(form.opacity * 100)}%</label>
        <input
          id="opacity"
          type="range"
          min={20}
          max={100}
          value={Math.round(form.opacity * 100)}
          onChange={(e) => update("opacity", Number(e.target.value) / 100)}
        />
      </div>

      <div className="form-group">
        <label htmlFor="shortcut_toggle">快捷键（开始/停止）</label>
        <input
          id="shortcut_toggle"
          type="text"
          value={form.shortcut_toggle}
          onChange={(e) => update("shortcut_toggle", e.target.value)}
          placeholder="CommandOrControl+Shift+K"
        />
        <small className="form-hint">重启应用后生效</small>
      </div>

      <button type="submit" disabled={saving || !form.api_key}>
        {saving ? "保存中..." : "保存"}
      </button>
    </form>
  );
}
