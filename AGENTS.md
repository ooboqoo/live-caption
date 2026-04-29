# AGENTS.md — LiveCaption 项目 AI 编码指引

## 项目概述

LiveCaption 是一款跨平台（macOS / Windows）实时字幕桌面应用，技术栈为 **Tauri 2 + Rust + React + TypeScript**。它捕获电脑音频，通过 WebSocket 上报给阿里云百炼 Gummy 实时语音识别/翻译服务，再将返回的文本展示在悬浮字幕窗口中。

## 技术栈与版本

| 层面 | 技术 | 版本约束 |
|------|------|----------|
| 桌面框架 | Tauri | 2.x |
| 后端语言 | Rust | edition 2021 |
| 前端框架 | React | 18.x |
| 前端语言 | TypeScript | 5.x |
| 构建工具 | Vite | 5.x |
| 包管理 | pnpm | 10.x |
| 音频采集 | cpal | 0.15 |
| 重采样 | rubato | 0.16 |
| WebSocket | tokio-tungstenite | 0.24 |
| 异步运行时 | tokio | 1.x (full features) |
| 全局快捷键 | tauri-plugin-global-shortcut | 2.x |

## 目录结构

```
.
├── src/                        # 前端源码
│   ├── app/                    # 页面级组件
│   │   ├── CaptionWindow.tsx   # 主字幕窗口
│   │   └── SettingsWindow.tsx  # 设置窗口
│   ├── components/             # UI 组件
│   │   ├── CaptionBar.tsx      # 两行字幕展示
│   │   ├── IconButton.tsx      # 图标按钮
│   │   └── SettingsForm.tsx    # 配置表单
│   ├── lib/                    # 工具/类型
│   │   ├── tauri.ts            # Tauri command/event 封装
│   │   └── types.ts            # TypeScript 类型定义
│   ├── styles/
│   │   └── app.css             # 全局样式
│   ├── main.tsx                # 主窗口入口
│   └── settings.tsx            # 设置窗口入口
├── src-tauri/                  # Rust 后端
│   ├── src/
│   │   ├── aliyun/             # 阿里云 WebSocket 接入
│   │   │   ├── mod.rs
│   │   │   ├── protocol.rs     # 协议结构体（请求/响应）
│   │   │   └── websocket.rs    # WebSocket 客户端实现
│   │   ├── audio/              # 音频采集
│   │   │   ├── mod.rs
│   │   │   ├── capture.rs      # cpal 设备枚举与流采集
│   │   │   └── resample.rs     # 重采样到 16kHz mono PCM
│   │   ├── caption/            # 字幕状态管理
│   │   │   ├── mod.rs          # CaptionEvent, CaptionStatus
│   │   │   └── state.rs        # SharedCaptionState
│   │   ├── config/             # 配置持久化
│   │   │   ├── mod.rs          # AppConfig 结构体
│   │   │   └── store.rs        # JSON 文件读写
│   │   ├── commands.rs         # 所有 Tauri commands
│   │   ├── error.rs            # 错误类型
│   │   ├── lib.rs              # lib crate 入口，注册 commands
│   │   └── main.rs             # bin 入口
│   ├── capabilities/
│   │   └── default.json        # Tauri 权限声明
│   ├── Cargo.toml
│   ├── build.rs
│   └── tauri.conf.json         # Tauri 窗口/构建配置
├── index.html                  # 主窗口 HTML
├── settings.html               # 设置窗口 HTML
├── vite.config.ts              # Vite 多页面构建配置
├── tsconfig.json
├── package.json
├── CODING_PLAN.md              # 详细编码计划
└── TODO.md                     # 原始需求
```

## 架构与数据流

```
┌──────────────┐     audio chunks (PCM 16kHz mono 16-bit)
│ Audio Device │ ──────────────────────────────────────────┐
│  (cpal)      │                                           │
└──────────────┘                                           ▼
                                                ┌────────────────────┐
                                                │  AliyunWsClient    │
                                                │  (tokio-tungstenite)│
                                                └────────┬───────────┘
                                                         │ transcription events
                                                         ▼
                                                ┌────────────────────┐
                                                │  CaptionState      │
                                                │  (SharedCaptionState)│
                                                └────────┬───────────┘
                                                         │ Tauri event: caption:update
                                                         ▼
                                                ┌────────────────────┐
                                                │  React Frontend    │
                                                │  (CaptionWindow)   │
                                                └────────────────────┘
```

## 开发命令

```bash
# 安装依赖
pnpm install

# 启动开发（前端 + Rust 热编译）
pnpm tauri dev

# 仅前端类型检查
npx tsc --noEmit

# 仅前端构建
pnpm build

# 仅 Rust 检查
cd src-tauri && cargo check

# 仅 Rust 构建
cd src-tauri && cargo build

# 生产打包
pnpm tauri build
```

## 关键 Tauri Commands（Rust ↔ 前端接口）

| Command | 参数 | 返回值 | 说明 |
|---------|------|--------|------|
| `get_config` | — | `AppConfig` | 读取配置 |
| `save_config` | `config: AppConfig` | — | 保存配置 |
| `get_audio_devices` | — | `AudioDeviceInfo[]` | 列出输入设备 |
| `get_caption_status` | — | `CaptionStatus` | 当前状态 |
| `start_caption` | — | — | 启动采集 + WebSocket |
| `stop_caption` | — | — | 停止 |

## 关键 Tauri Events（后端 → 前端）

| Event | Payload | 说明 |
|-------|---------|------|
| `caption:update` | `CaptionEvent` | 识别/翻译结果推送 |
| `caption:status` | `CaptionStatus` | 状态变更通知 |
| `caption:shortcut-toggle` | `"start"` | 全局快捷键触发启动转录 |

## 核心类型

```typescript
// 前端 (src/lib/types.ts)
type AppConfig = {
  api_key: string;
  translation_enabled: boolean;
  source_language: string;
  target_language: string;
  font_size: number;
  opacity: number;
  shortcut_toggle: string;
};

type CaptionEvent = {
  transcription: string;
  translation?: string;
  is_final: boolean;
  sentence_id?: number;
};

type CaptionStatus = "idle" | "connecting" | "running" | "error";
```

```rust
// Rust (src-tauri/src/config/mod.rs)
pub struct AppConfig {
    pub api_key: String,
    pub translation_enabled: bool,
    pub source_language: String,
    pub target_language: String,
    pub font_size: u32,
    pub opacity: f32,
    pub shortcut_toggle: String,
}
```

## 阿里云 WebSocket 协议要点

- 地址: `wss://dashscope.aliyuncs.com/api-ws/v1/realtime?model=<model>`
- 认证: `Authorization: Bearer <api_key>` 请求头；ASR 模式额外使用 `OpenAI-Beta: realtime=v1`
- 模型: 只转写使用 `qwen3-asr-flash-realtime`，开启翻译使用 `qwen3-livetranslate-flash-realtime`
- 状态机: connect → `session.update` → `input_audio_buffer.append` → 接收原文 `conversation.item.input_audio_transcription.text` / `completed`，翻译模式额外接收 `response.text.done` → `session.finish` → `session.finished`
- 音频格式: Base64 包装的 PCM, 16kHz, 单声道, 16-bit little-endian
- 关键字段: 原文中间结果使用 `text + stash`，原文最终结果使用 `transcript`；翻译模式通过 `input_audio_transcription.language` 指定源语言，通过 `translation.language` 指定目标语言，翻译文本使用 `response.text.done.text`

## 已知问题 & 待解决项

1. **窗口拖动不生效** — `data-tauri-drag-region` 未正确工作，需排查 Tauri 2 透明无边框窗口的拖拽配置
2. **字幕不显示** — start_caption 中音频采集线程生命周期管理有问题（`std::thread::park()` 方案需验证），WebSocket 连接流程需端到端调试
3. **macOS 系统音频捕获** — 需要虚拟音频设备（如 BlackHole），cpal 只能采集输入设备
4. **Windows loopback** — WASAPI loopback 支持需单独验证
5. **图标** — 当前为占位 PNG，需替换为正式图标

## 全局快捷键

- 默认快捷键: `CommandOrControl+Shift+K`（切换 开始/停止 转录）
- 用户可在设置中自定义快捷键字符串，修改后需重启应用生效
- 快捷键格式遵循 Tauri global-shortcut 规范，如 `CommandOrControl+Shift+K`、`Alt+S` 等
- 实现方式: Rust `setup` 阶段注册全局快捷键 → 按键触发时判断当前状态 → 运行中则停止（直接操作 state），空闲/错误则发射 `caption:shortcut-toggle` 事件由前端调用 `start_caption`

## 编码规范

- Rust: 遵循 `cargo clippy` 建议，错误使用 `thiserror`，异步使用 tokio
- TypeScript: strict mode，类型定义放 `src/lib/types.ts`
- 前端与后端通信统一走 Tauri commands + events，类型须两端同步
- 配置文件存储在 Tauri app data 目录（`app.path().app_data_dir()`）
- 不在日志中明文输出 API Key

## 迭代指引

- 修改 Tauri command 后需同步更新 `src/lib/tauri.ts` 中的封装
- 新增 command 需在 `src-tauri/src/lib.rs` 的 `invoke_handler` 中注册
- 新增前端页面需同时在 `vite.config.ts` 的 `rollupOptions.input` 中添加入口
- 涉及权限的新功能需更新 `src-tauri/capabilities/default.json`
- 详细编码计划见 `CODING_PLAN.md`，原始需求见 `TODO.md`
