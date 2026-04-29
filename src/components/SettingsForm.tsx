import { useCallback, useRef } from 'react';
import type { AppConfig, AudioDevice } from '../lib/types';

type Props = {
  config: AppConfig;
  audioDevices: AudioDevice[];
  onChange: (config: AppConfig) => void;
};

export function SettingsForm({ config, audioDevices, onChange }: Props) {
  const debounceRef = useRef<ReturnType<typeof setTimeout>>();
  const translationAvailable = config.asr_model === 'qwen_asr';

  const update = useCallback(
    <K extends keyof AppConfig>(key: K, value: AppConfig[K], debounceMs = 0) => {
      const next = { ...config, [key]: value };
      if (debounceMs > 0) {
        clearTimeout(debounceRef.current);
        debounceRef.current = setTimeout(() => onChange(next), debounceMs);
      } else {
        onChange(next);
      }
    },
    [config, onChange],
  );

  const updateAsrModel = useCallback(
    (asrModel: AppConfig['asr_model']) => {
      onChange({
        ...config,
        asr_model: asrModel,
        translation_enabled: asrModel === 'qwen_asr' ? config.translation_enabled : false,
        translation_only: asrModel === 'qwen_asr' ? config.translation_only : false,
      });
    },
    [config, onChange],
  );

  return (
    <div className="settings-form">
      <div className="form-group">
        <label htmlFor="api_key">API Key</label>
        <input
          id="api_key"
          type="password"
          value={config.api_key}
          onChange={(e) => update('api_key', e.target.value, 500)}
          placeholder="请输入阿里云百炼 API Key"
        />
      </div>

      <div className="form-group">
        <label htmlFor="audio_device_id">音频输入</label>
        <select
          id="audio_device_id"
          value={config.audio_device_id ?? ''}
          onChange={(e) => update('audio_device_id', e.target.value || null)}
        >
          <option value="">macOS 系统音频</option>
          {audioDevices.map((device) => (
            <option key={device.id} value={device.id}>
              {device.name}
              {device.is_default ? '（默认）' : ''}
            </option>
          ))}
        </select>
      </div>

      <div className="form-group">
        <label htmlFor="asr_model">转录模型</label>
        <select
          id="asr_model"
          value={config.asr_model}
          onChange={(e) => updateAsrModel(e.target.value as AppConfig['asr_model'])}
        >
          <option value="qwen_asr">Qwen-ASR</option>
          <option value="fun_asr">Fun-ASR</option>
        </select>
      </div>

      {translationAvailable && (
        <div className="form-group">
          <label htmlFor="translation_enabled">
            <input
              id="translation_enabled"
              type="checkbox"
              checked={config.translation_enabled}
              onChange={(e) =>
                onChange({
                  ...config,
                  translation_enabled: e.target.checked,
                  translation_only: e.target.checked ? config.translation_only : false,
                })
              }
            />
            开启翻译
          </label>
        </div>
      )}

      {translationAvailable && config.translation_enabled && (
        <>
          <div className="form-group">
            <label htmlFor="translation_only">
              <input
                id="translation_only"
                type="checkbox"
                checked={config.translation_only}
                onChange={(e) => update('translation_only', e.target.checked)}
              />
              仅显示译文
            </label>
          </div>

          <div className="form-group">
            <label htmlFor="source_language">源语言</label>
            <select
              id="source_language"
              value={config.source_language}
              onChange={(e) => update('source_language', e.target.value)}
            >
              <option value="zh">中文</option>
              <option value="en">英文</option>
              <option value="ja">日文</option>
              <option value="ko">韩文</option>
            </select>
          </div>

          <div className="form-group">
            <label htmlFor="target_language">目标语言</label>
            <select
              id="target_language"
              value={config.target_language}
              onChange={(e) => update('target_language', e.target.value)}
            >
              <option value="en">英文</option>
              <option value="zh">中文</option>
              <option value="ja">日文</option>
              <option value="ko">韩文</option>
            </select>
          </div>
        </>
      )}

      <div className="form-group">
        <label htmlFor="font_size">字号: {config.font_size}px</label>
        <input
          id="font_size"
          type="range"
          min={12}
          max={48}
          value={config.font_size}
          onChange={(e) => update('font_size', Number(e.target.value))}
        />
      </div>

      <div className="form-group">
        <label htmlFor="opacity">透明度: {Math.round(config.opacity * 100)}%</label>
        <input
          id="opacity"
          type="range"
          min={20}
          max={100}
          value={Math.round(config.opacity * 100)}
          onChange={(e) => update('opacity', Number(e.target.value) / 100)}
        />
      </div>

      <div className="form-group">
        <label htmlFor="shortcut_toggle">快捷键（开始/停止）</label>
        <input
          id="shortcut_toggle"
          type="text"
          value={config.shortcut_toggle}
          onChange={(e) => update('shortcut_toggle', e.target.value, 800)}
          placeholder="CommandOrControl+Shift+K"
        />
      </div>
    </div>
  );
}
