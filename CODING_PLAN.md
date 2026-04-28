# LiveCaption 可执行编码计划

## 0. 目标范围

构建一个支持 macOS 和 Windows 的实时字幕桌面应用：

- 使用 Tauri + Rust + WebSocket。
- 捕获电脑播放音频，转成服务端要求的音频流。
- 通过阿里云百炼 Gummy 实时语音识别/翻译 WebSocket API 上传音频。
- 在悬浮字幕窗口中展示两行字幕：不开翻译时展示两行原文上下文，开翻译时上方原文、下方译文。
- 提供配置界面：ApiKey、翻译开关、目标语言、字号、透明度。
- 最后补齐 README、开发文档、使用文档和打包说明。

## 1. 技术决策

### 1.1 前端

- 使用 Vite + React + TypeScript。
- 样式使用普通 CSS 或 Tailwind CSS，优先轻量、低依赖。
- 字幕窗口以透明、无边框、可拖动窗口为主。
- 配置窗口使用独立路由或独立 Tauri 窗口。

### 1.2 后端

- Rust 负责音频采集、WebSocket 连接、配置持久化、事件推送。
- 使用 Tauri command 暴露 start/stop/update_config/get_config 等接口。
- 使用 Tauri event 将识别结果推给前端。

### 1.3 WebSocket 接入

阿里云 Gummy 实时接口使用固定 WebSocket 地址：

```text
wss://dashscope.aliyuncs.com/api-ws/v1/inference
```

连接后按如下状态机执行：

1. 携带 Authorization 请求头建立连接。
2. 发送 `run-task` 指令，模型使用 `gummy-realtime-v1`。
3. 等待 `task-started`。
4. 持续发送二进制音频帧。
5. 持续接收 `result-generated`。
6. 停止时发送 `finish-task`。
7. 收到 `task-finished` 或 `task-failed` 后关闭连接。

基础参数：

```json
{
  "header": {
    "action": "run-task",
    "task_id": "<uuid>",
    "streaming": "duplex"
  },
  "payload": {
    "task_group": "audio",
    "task": "asr",
    "function": "recognition",
    "model": "gummy-realtime-v1",
    "parameters": {
      "format": "pcm",
      "sample_rate": 16000,
      "source_language": "auto",
      "transcription_enabled": true,
      "translation_enabled": true,
      "translation_target_languages": ["en"]
    },
    "input": {}
  }
}
```

当用户关闭翻译时：

```json
{
  "transcription_enabled": true,
  "translation_enabled": false
}
```

## 2. 项目初始化

### 2.1 创建 Tauri 项目

```bash
npm create tauri-app@latest .
```

建议选择：

- Package manager: pnpm 或 npm，优先沿用本机已有工具。
- Frontend: React。
- Language: TypeScript。

初始化后执行：

```bash
npm install
npm run tauri dev
```

验收标准：

- 桌面窗口能正常启动。
- 前端热更新可用。
- `src-tauri` Rust 工程可编译。

### 2.2 基础目录规划

```text
.
├── src/
│   ├── app/
│   │   ├── App.tsx
│   │   ├── CaptionWindow.tsx
│   │   └── SettingsWindow.tsx
│   ├── components/
│   │   ├── CaptionBar.tsx
│   │   ├── IconButton.tsx
│   │   └── SettingsForm.tsx
│   ├── lib/
│   │   ├── tauri.ts
│   │   └── types.ts
│   ├── styles/
│   │   └── app.css
│   └── main.tsx
├── src-tauri/
│   ├── src/
│   │   ├── audio/
│   │   │   ├── mod.rs
│   │   │   ├── capture.rs
│   │   │   └── resample.rs
│   │   ├── caption/
│   │   │   ├── mod.rs
│   │   │   └── state.rs
│   │   ├── config/
│   │   │   ├── mod.rs
│   │   │   └── store.rs
│   │   ├── aliyun/
│   │   │   ├── mod.rs
│   │   │   ├── protocol.rs
│   │   │   └── websocket.rs
│   │   ├── commands.rs
│   │   ├── error.rs
│   │   └── main.rs
│   └── tauri.conf.json
├── docs/
│   ├── architecture.md
│   ├── aliyun-websocket.md
│   ├── audio-capture.md
│   ├── development.md
│   └── release.md
└── README.md
```

### 2.3 Rust 依赖

预计依赖：

- `tokio`: 异步任务。
- `tokio-tungstenite`: WebSocket 客户端。
- `serde`, `serde_json`: 协议序列化。
- `uuid`: task_id。
- `cpal`: 音频采集。
- `rubato` 或 `dasp`: 重采样到 16kHz。
- `thiserror`: 错误定义。
- `tauri-plugin-store` 或自定义 JSON 文件：配置持久化。
- `keyring`: 可选，用于安全存储 ApiKey。

验收标准：

- `cargo check` 通过。
- 前端 `npm run build` 通过。

## 3. 核心模块编码计划

### 3.1 配置模块

实现文件：

- `src-tauri/src/config/mod.rs`
- `src-tauri/src/config/store.rs`
- `src/lib/types.ts`
- `src/components/SettingsForm.tsx`

配置结构：

```rust
pub struct AppConfig {
    pub api_key: String,
    pub translation_enabled: bool,
    pub target_language: String,
    pub font_size: u32,
    pub opacity: f32,
}
```

任务：

1. 实现默认配置。
2. 实现读取和保存配置。
3. 暴露 Tauri commands：
   - `get_config`
   - `save_config`
4. 前端配置表单能读取、编辑、保存。
5. 保存后立即更新字幕窗口样式与识别参数。

验收标准：

- 重启应用后配置不丢失。
- ApiKey 不在日志中明文输出。
- 字号和透明度保存后立即生效。

### 3.2 窗口与 UI

实现文件：

- `src/app/CaptionWindow.tsx`
- `src/app/SettingsWindow.tsx`
- `src/components/CaptionBar.tsx`
- `src/styles/app.css`
- `src-tauri/tauri.conf.json`

任务：

1. 配置主字幕窗口：
   - transparent: true
   - decorations: false
   - alwaysOnTop: true
   - resizable: true
2. 实现拖动区域。
3. 字幕窗口右侧或角落显示设置 icon。
4. 点击 icon 打开配置窗口。
5. 字幕文本支持两行布局：
   - 翻译关闭：展示最近两条原文或当前句 + 上一句。
   - 翻译开启：第一行原文，第二行译文。
6. 字体大小、透明度从配置读取。
7. 增加连接状态展示：idle、connecting、running、error。

验收标准：

- 字幕窗口可拖动。
- 透明度与字号符合配置。
- 设置窗口可打开、保存、关闭。
- 文本过长时不溢出窗口，自动换行或省略。

### 3.3 音频采集模块

实现文件：

- `src-tauri/src/audio/mod.rs`
- `src-tauri/src/audio/capture.rs`
- `src-tauri/src/audio/resample.rs`

任务：

1. 先实现最小可运行音频输入链路：
   - MVP 阶段优先支持默认输入设备或系统回环设备。
   - macOS 电脑播放音频捕获通常需要虚拟音频设备或系统级权限，先在文档中明确前置条件。
   - Windows 优先使用 WASAPI loopback 思路。
2. 使用 `cpal` 枚举音频设备。
3. 采集音频帧并转为单声道。
4. 重采样为 16kHz。
5. 转为 16-bit little-endian PCM。
6. 通过 async channel 输出音频 chunk。
7. 支持 start/stop。

验收标准：

- 能列出音频设备。
- 能从选中设备持续获取音频数据。
- 输出数据满足：pcm、16kHz、单声道、16-bit。
- stop 后音频线程正常退出。

风险处理：

- macOS 系统音频捕获不是 Tauri/Rust 标准能力，可能需要 BlackHole、Loopback、Soundflower 等虚拟设备，或后续接入平台专用实现。
- Windows loopback 需要单独验证 WASAPI 采集路径。

### 3.4 阿里云 WebSocket 模块

实现文件：

- `src-tauri/src/aliyun/protocol.rs`
- `src-tauri/src/aliyun/websocket.rs`

任务：

1. 定义协议结构：
   - RunTaskRequest
   - FinishTaskRequest
   - ServerEvent
   - TranscriptionResult
   - TranslationResult
2. 建立 WebSocket 连接。
3. 设置请求头：
   - `Authorization: Bearer <api_key>`
   - `user-agent: LiveCaption/<version> (<os>; <arch>)`
4. 发送 `run-task`。
5. 等待 `task-started` 后再发送音频。
6. 接收并解析 `result-generated`。
7. 根据 `sentence_end` 区分中间结果和最终结果。
8. stop 时发送 `finish-task`。
9. 处理 `task-failed`，把错误推送给前端。
10. 实现断线清理与任务取消。

验收标准：

- 使用测试音频文件能跑通 WebSocket。
- 能解析原文和译文。
- 翻译关闭时只显示识别文本。
- 错误状态能在 UI 中展示。

### 3.5 字幕状态聚合

实现文件：

- `src-tauri/src/caption/state.rs`
- `src-tauri/src/commands.rs`
- `src/lib/tauri.ts`

任务：

1. 维护当前句、中间句、上一句。
2. 接收 WebSocket 结果后生成前端事件：

```ts
type CaptionEvent = {
  transcription: string;
  translation?: string;
  isFinal: boolean;
  sentenceId?: number;
};
```

3. 前端监听 `caption:update`。
4. 如果 `isFinal = false`，更新当前行。
5. 如果 `isFinal = true`，固化为上一句并等待下一句。

验收标准：

- 中间结果平滑更新。
- 最终结果不会闪烁丢失。
- 翻译结果与原文在最终句时同步。

### 3.6 应用控制命令

实现文件：

- `src-tauri/src/commands.rs`
- `src/app/CaptionWindow.tsx`
- `src/components/SettingsForm.tsx`

命令：

```rust
start_caption(config_override: Option<AppConfig>)
stop_caption()
get_caption_status()
get_audio_devices()
set_audio_device(device_id: String)
get_config()
save_config(config: AppConfig)
```

验收标准：

- 前端按钮能启动/停止字幕。
- 重复启动不会创建多个采集和 WebSocket 任务。
- stop 后能再次 start。

## 4. 集成顺序

### Milestone 1: 项目骨架

1. 初始化 Tauri + React + TypeScript。
2. 清理默认模板。
3. 建立目录结构。
4. 建立主窗口、设置窗口基本 UI。
5. 完成配置读写。

验收命令：

```bash
npm run tauri dev
npm run build
cargo check --manifest-path src-tauri/Cargo.toml
```

### Milestone 2: WebSocket 最小闭环

1. 不接真实音频采集，先读取本地测试 wav/pcm 文件。
2. 连接阿里云 WebSocket。
3. 发送 `run-task`。
4. 等待 `task-started`。
5. 分片发送音频文件。
6. 解析 `result-generated` 并输出日志。
7. 推送字幕事件到前端。

验收标准：

- 配置有效 ApiKey 后，测试音频能显示识别文本。
- 开启翻译时显示译文。

### Milestone 3: 实时音频采集

1. 枚举音频设备。
2. 支持选择设备。
3. 接入 `cpal` 音频流。
4. 完成单声道、16kHz、16-bit PCM 转换。
5. 将实时音频 chunk 接入 WebSocket。

验收标准：

- 播放音频或通过配置的输入设备发声时，字幕实时更新。
- start/stop 稳定。

### Milestone 4: 产品体验完善

1. 悬浮字幕窗口样式优化。
2. 拖动、置顶、透明度、字号调试。
3. 配置保存后实时生效。
4. 错误提示优化。
5. 日志脱敏。

验收标准：

- 常用路径不需要看终端也能完成配置和启动。
- 出错时用户知道需要检查 ApiKey、网络、音频设备或权限。

### Milestone 5: 跨平台验证与打包

1. macOS 验证：
   - 启动。
   - 配置。
   - 音频采集。
   - WebSocket。
   - 打包。
2. Windows 验证：
   - 启动。
   - WASAPI loopback 或可用输入设备。
   - WebSocket。
   - 打包。
3. 整理平台限制。

验收命令：

```bash
npm run tauri build
```

## 5. 测试计划

手工测试清单

- 无 ApiKey 时不能启动，并显示明确错误。
- ApiKey 错误时显示服务端错误。
- 网络断开时任务停止并提示。
- stop 后没有继续占用音频设备。
- 翻译开关切换后下一次启动生效。
- 字幕窗口拖动后位置保持。
- macOS 和 Windows 分别完成一次端到端测试。

## 6. 文档交付计划

### 6.1 README.md

必须包含：

- 项目简介。
- 功能列表。
- 技术栈。
- 环境要求。
- 本地开发命令。
- 配置 ApiKey 的方式。
- macOS/Windows 音频采集说明。
- 打包命令。
- 常见问题。

### 6.2 docs/architecture.md

必须包含：

- 前端、Tauri command、Rust 后端、音频采集、WebSocket 的整体架构。
- 数据流图。
- 关键状态机。
- 错误处理策略。

### 6.3 docs/aliyun-websocket.md

必须包含：

- WebSocket URL。
- 请求头。
- run-task 示例。
- finish-task 示例。
- result-generated 解析说明。
- transcription 和 translations 字段映射。
- `sentence_end` 的使用方式。

### 6.4 docs/audio-capture.md

必须包含：

- 音频格式要求：pcm、16kHz、单声道、16-bit。
- macOS 系统音频捕获限制和推荐方案。
- Windows loopback 方案。
- 设备选择说明。

### 6.5 docs/development.md

必须包含：

- 初始化步骤。
- 开发服务器启动。
- Rust 和前端代码结构。
- 测试命令。
- 调试日志说明。

### 6.6 docs/release.md

必须包含：

- macOS 打包。
- Windows 打包。
- 签名和权限注意事项。
- 发布前检查清单。

## 7. 预计执行顺序清单

1. 初始化 Tauri 项目。
2. 建立目录结构。
3. 实现配置读写。
4. 实现字幕窗口和设置窗口。
5. 实现阿里云协议结构。
6. 使用测试音频跑通 WebSocket。
7. 将 WebSocket 结果推送到前端。
8. 实现字幕状态聚合。
9. 实现音频设备枚举。
10. 实现实时音频采集和格式转换。
11. 接通实时音频到 WebSocket。
12. 完成启动/停止控制。
13. 完成 UI 状态和错误提示。
14. 编写 Rust 单元测试。
15. 编写前端测试或最小渲染测试。
16. 完成 README 和 docs 文档。
17. macOS 端到端验证。
18. Windows 端到端验证。
19. 执行打包。
20. 整理已知限制和后续优化项。

## 8. 风险与待确认项

- macOS 捕获电脑播放音频需要额外方案，可能不是开箱即用能力。
- Windows loopback 与 `cpal` 支持情况需要实测，必要时要补平台专用采集实现。
- ApiKey 建议使用系统 keychain/credential manager 存储，MVP 可先落本地配置但必须避免日志泄露。
- 阿里云北京地域 API Key 是前置条件。
- 翻译会与识别分别计费，翻译开关需要清晰可控。
- 如果用户要求完全无虚拟声卡的 macOS 系统音频捕获，需要单独做平台技术预研。

## 9. 完成定义

项目完成需要同时满足：

- 应用能在 macOS 和 Windows 启动。
- 用户能配置 ApiKey、翻译开关、目标语言、字号、透明度。
- 能捕获可用音频源并上传到阿里云 WebSocket。
- 能实时展示识别文本。
- 开启翻译时能实时展示译文。
- start/stop 稳定，不残留后台任务。
- 基础测试通过。
- README 和 `docs/` 文档完整。
- 至少完成一次 macOS 和 Windows 的打包验证。

