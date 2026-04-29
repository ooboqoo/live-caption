import { useState, useEffect, useCallback, useRef } from 'react';
import type { CaptionEvent, CaptionStatus, AppConfig } from '../lib/types';
import {
  startCaption,
  stopCaption,
  getCaptionStatus,
  getConfig,
  onCaptionUpdate,
  onStatusChange,
  onCaptionError,
  onAudioLevel,
  onConfigUpdate,
  onShortcutToggle,
} from '../lib/tauri';
import { CaptionBar, type CaptionEntry } from '../components/CaptionBar';
import { IconButton } from '../components/IconButton';
import { WebviewWindow } from '@tauri-apps/api/webviewWindow';
import { getCurrentWindow } from '@tauri-apps/api/window';

const MAX_ENTRIES = 50;
const SENTENCE_ID_STRIDE = 1000;

function splitSentences(text: string) {
  const trimmed = text.trim();
  if (!trimmed) return [];

  const chunks =
    trimmed.match(/[^.!?。！？]+[.!?。！？]+["'”’)]*|[^.!?。！？]+$/g) ?? [trimmed];

  return chunks.map((chunk) => chunk.trim()).filter(Boolean);
}

function hasSentenceEnd(text: string) {
  return /[.!?。！？]+["'”’)]*$/.test(text.trim());
}

function entryId(sentenceId: number, index: number) {
  return sentenceId * SENTENCE_ID_STRIDE + index;
}

export function CaptionWindow() {
  const [entries, setEntries] = useState<CaptionEntry[]>([]);
  const [status, setStatus] = useState<CaptionStatus>('idle');
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [errorMessage, setErrorMessage] = useState('');
  const [audioLevel, setAudioLevel] = useState(0);
  const [silentSeconds, setSilentSeconds] = useState(0);
  const [audioBufferSeen, setAudioBufferSeen] = useState(false);
  const configRef = useRef<AppConfig | null>(null);
  const entriesRef = useRef<CaptionEntry[]>([]);
  const lastSoundAtRef = useRef(Date.now());

  useEffect(() => {
    getConfig().then((cfg) => {
      configRef.current = cfg;
      setConfig(cfg);
    });
    getCaptionStatus().then(setStatus);

    const unlistenCaption = onCaptionUpdate((event: CaptionEvent) => {
      console.log('[caption:update]', event);
      setErrorMessage('');
      if (event.diagnostic) return;

      const sourceChunks = splitSentences(event.transcription);
      const translationChunks = splitSentences(event.translation ?? '');
      const chunkCount = Math.max(sourceChunks.length, translationChunks.length, 1);
      const baseSentenceId = event.sentence_id ?? 0;
      let next = [...entriesRef.current];

      // Remove stale entries from the same sentence_id that exceed current chunk count
      const baseId = entryId(baseSentenceId, 0);
      const maxId = baseId + SENTENCE_ID_STRIDE;
      next = next.filter(
        (entry) => entry.id < baseId || entry.id >= maxId || entry.id < entryId(baseSentenceId, chunkCount)
      );

      for (let index = 0; index < chunkCount; index += 1) {
        const id = entryId(baseSentenceId, index);
        const idx = next.findIndex((entry) => entry.id === id);
        const previous = idx >= 0 ? next[idx] : undefined;
        const transcription = sourceChunks[index] ?? previous?.transcription ?? '';
        const translation = translationChunks[index] ?? previous?.translation;

        if (!transcription.trim() && !translation?.trim() && !previous) {
          continue;
        }

        const isLocallyComplete =
          hasSentenceEnd(transcription) ||
          (sourceChunks.length === 0 && Boolean(translation && hasSentenceEnd(translation)));

        const apiConfirmed = event.is_final || (previous?.apiConfirmed === true);

        const entry: CaptionEntry = {
          id,
          transcription,
          translation,
          isFinal: apiConfirmed || isLocallyComplete,
          apiConfirmed,
        };

        if (idx >= 0) {
          next[idx] = entry;
        } else {
          next = [...next, entry];
        }
      }

      entriesRef.current = next.slice(-MAX_ENTRIES);
      setEntries(entriesRef.current);
    });

    const unlistenStatus = onStatusChange((s: CaptionStatus) => {
      console.log('[caption:status]', s);
      setStatus(s);
    });

    const unlistenError = onCaptionError((message: string) => {
      console.log('[caption:error]', message);
      setErrorMessage(message);
      setStatus('error');
    });

    const unlistenAudioLevel = onAudioLevel((event) => {
      setAudioBufferSeen(true);
      setSilentSeconds(0);
      setAudioLevel(event.level);
      if (event.level > 0.01) {
        lastSoundAtRef.current = Date.now();
        setSilentSeconds(0);
      }
    });

    const unlistenConfig = onConfigUpdate((cfg: AppConfig) => {
      configRef.current = cfg;
      setConfig(cfg);
    });

    const unlistenShortcut = onShortcutToggle(() => {
      startCaption().catch((e) => {
        setStatus('error');
        setErrorMessage(String(e));
      });
    });

    return () => {
      unlistenCaption.then((fn) => fn());
      unlistenStatus.then((fn) => fn());
      unlistenError.then((fn) => fn());
      unlistenAudioLevel.then((fn) => fn());
      unlistenConfig.then((fn) => fn());
      unlistenShortcut.then((fn) => fn());
    };
  }, []);

  useEffect(() => {
    if (status !== 'running') {
      setSilentSeconds(0);
      setAudioBufferSeen(false);
      return;
    }

    const timer = window.setInterval(() => {
      setSilentSeconds(Math.floor((Date.now() - lastSoundAtRef.current) / 1000));
    }, 1000);

    return () => window.clearInterval(timer);
  }, [status]);

  const handleToggle = useCallback(async () => {
    setErrorMessage('');
    try {
      if (status === 'running' || status === 'connecting') {
        await stopCaption();
      } else {
        await startCaption();
      }
    } catch (e) {
      setStatus('error');
      setErrorMessage(String(e));
    }
  }, [status]);

  const openSettings = useCallback(async () => {
    const existing = await WebviewWindow.getByLabel('settings');
    if (existing) {
      await existing.setFocus();
      return;
    }
    new WebviewWindow('settings', {
      url: '/settings.html',
      title: '设置',
      width: 400,
      height: 480,
      resizable: false,
      center: true,
    });
  }, []);

  const fontSize = config?.font_size ?? 20;
  const opacity = config?.opacity ?? 0.85;

  const handleDragStart = useCallback((event: React.MouseEvent<HTMLDivElement>) => {
    if (event.button !== 0) return;
    const target = event.target as HTMLElement;
    if (target.closest('button, input, select, textarea, a')) return;
    getCurrentWindow()
      .startDragging()
      .catch(() => {});
  }, []);

  const handleClose = useCallback(() => {
    getCurrentWindow()
      .destroy()
      .catch(() => {});
  }, []);

  return (
    <div
      className="caption-window"
      style={{ opacity, fontSize: `${fontSize}px` }}
      data-tauri-drag-region
      onMouseDown={handleDragStart}
    >
      <div className="caption-content">
        <CaptionBar entries={entries} translationEnabled={config?.translation_enabled ?? false} />
      </div>
      <div className="caption-overlay">
        <div className="caption-top-right">
          <IconButton icon="settings" onClick={openSettings} title="设置" size="small" />
          <IconButton icon="close" onClick={handleClose} title="退出" size="small" />
        </div>
        <div className="caption-bottom-right">
          <IconButton
            icon={status === 'running' || status === 'connecting' ? 'stop' : 'play'}
            onClick={handleToggle}
            title={status === 'running' || status === 'connecting' ? '停止' : '开始'}
            size="large"
          />
        </div>
      </div>
      {status === 'error' && (
        <div className="caption-status">{errorMessage || '连接出错，请检查配置'}</div>
      )}
      {status === 'connecting' && (
        <div className="caption-status caption-status-warn">连接中...</div>
      )}
      {status === 'running' && silentSeconds >= 3 && audioLevel <= 0.01 && (
        <div className="caption-status caption-status-warn">
          {audioBufferSeen
            ? '音频输入电平过低'
            : '未收到系统音频数据，请检查屏幕与系统音频录制权限'}
        </div>
      )}
    </div>
  );
}
