import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import type { AppConfig, CaptionEvent, CaptionStatus, AudioDevice, AudioLevelEvent } from "./types";

export async function getConfig(): Promise<AppConfig> {
  return invoke("get_config");
}

export async function saveConfig(config: AppConfig): Promise<void> {
  return invoke("save_config", { config });
}

export async function startCaption(): Promise<void> {
  return invoke("start_caption");
}

export async function stopCaption(): Promise<void> {
  return invoke("stop_caption");
}

export async function getCaptionStatus(): Promise<CaptionStatus> {
  return invoke("get_caption_status");
}

export async function getAudioDevices(): Promise<AudioDevice[]> {
  return invoke("get_audio_devices");
}

export async function setAudioDevice(deviceId: string): Promise<void> {
  return invoke("set_audio_device", { deviceId });
}

export function onCaptionUpdate(callback: (event: CaptionEvent) => void): Promise<UnlistenFn> {
  return listen<CaptionEvent>("caption:update", (e) => callback(e.payload));
}

export function onStatusChange(callback: (status: CaptionStatus) => void): Promise<UnlistenFn> {
  return listen<CaptionStatus>("caption:status", (e) => callback(e.payload));
}

export function onCaptionError(callback: (message: string) => void): Promise<UnlistenFn> {
  return listen<string>("caption:error", (e) => callback(e.payload));
}

export function onAudioLevel(callback: (event: AudioLevelEvent) => void): Promise<UnlistenFn> {
  return listen<AudioLevelEvent>("caption:audio-level", (e) => callback(e.payload));
}

export function onConfigUpdate(callback: (config: AppConfig) => void): Promise<UnlistenFn> {
  return listen<AppConfig>("config:update", (e) => callback(e.payload));
}

export function onShortcutToggle(callback: () => void): Promise<UnlistenFn> {
  return listen<string>("caption:shortcut-toggle", () => callback());
}
