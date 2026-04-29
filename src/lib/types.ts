export type AsrModel = "qwen_asr" | "fun_asr";

export type AppConfig = {
  api_key: string;
  audio_device_id?: string | null;
  asr_model: AsrModel;
  translation_enabled: boolean;
  translation_only: boolean;
  source_language: string;
  target_language: string;
  font_size: number;
  opacity: number;
  shortcut_toggle: string;
};

export type CaptionEvent = {
  transcription: string;
  translation?: string;
  is_final: boolean;
  sentence_id?: number;
  diagnostic?: boolean;
};

export type CaptionStatus = "idle" | "connecting" | "running" | "error";

export type AudioDevice = {
  id: string;
  name: string;
  is_default: boolean;
};

export type AudioLevelEvent = {
  level: number;
  chunks?: number;
  bytes?: number;
  dump_path?: string;
  dump_bytes?: number;
};
