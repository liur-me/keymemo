<div align="center">

# KeyMemo

**本地优先、口令加密的无感个人文字档案。**  
零录屏、零 OCR、零云端上传，静默留存你每天敲下的思考与表达。

[English](README.md) · **简体中文**

[![CI](https://github.com/liur-me/keymemo/actions/workflows/ci.yml/badge.svg)](https://github.com/liur-me/keymemo/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-2021-orange.svg)](https://www.rust-lang.org/)
[![Tauri v2](https://img.shields.io/badge/Tauri-v2-24C8DB.svg)](https://v2.tauri.app/)

</div>

---

## 为什么做 KeyMemo？

我们每天在聊天软件、笔记、浏览器、邮件和编辑器里敲下几千上万字，但这些最真实的思考碎片往往散落在各个应用里，事后几乎无法回溯。

KeyMemo 用极低侵入的方式，把**你自己输入的文字**加密保存在本机：
- **不换输入法**（照常用微信输入法等原生/第三方输入法）
- **不录屏、不跑 OCR**（不截屏、不吃电、不误扫别人发来的屏幕内容）
- **不上传云端**（完全本地加密，支持自带网盘同步）
- **纯 CLI 开放接口**，方便由外部 AI 驱动日 / 周 / 月 / 年自动整理，再加密写回同一份本地手记库

## 核心特性

- **平时无感记录，无需输密码**  
  首次设置主密码（非空即可）后生成 X25519 密钥对。开机自启驻留系统托盘时，后台仅加载**公钥**（`VaultWriter`）将每次输入加密写入本地——锁定状态下程序本身也无法解密任何历史记录。
- **翻看详情才解锁（支持 macOS 触控 ID），锁屏/关窗自动清零内存**  
  打开时间轴、搜索或导出时，通过 **Argon2id** 派生密钥在内存中解开私钥并建立毫秒级内存索引，支持可选开启 **macOS 触控 ID** 快速解锁（口令仅存于本机钥匙串，不联网同步）；关闭窗口、手动锁定、闲置超时或系统锁屏/休眠时，立即清零内存中的私钥与所有明文缓存（`zeroize`）。
- **换电脑零密钥文件，多设备同步零冲突**  
  所有密钥封装信息保存在 `vault/vault.meta` 中，换电脑只需同步或拷贝整个 `vault/` 目录（iCloud Drive / Syncthing / Dropbox 等）并输入同一主密码即可解密，无需额外保管 `.key` 文件。每台设备独立写入专属分片 `vault/YYYY-MM-DD.<device_id>.kmv2`（带系统排他文件锁），删除操作以加密 **Tombstone** 追加而非原地覆写，多端同步无冲突。
- **改密码毫秒完成**  
  修改主密码只需重新包裹 `vault.meta` 中的 32 字节私钥，无需重加密历史密文。
- **App 无关 + 零录屏 / 零 OCR**  
  macOS 端通过只读 `CGEventTap` + 可扩展输入法候选栏适配器（`ImeCandidateAdapter` + `AXObserver`）精准融合中英文混合输入，无需替换微信输入法。
- **默认拉满安全边界**
  - 无条件跳过 KeyMemo 自身窗口（即使在设置里清空排除列表也绝不记录主密码输入）。
  - 跳过系统安全输入模式（`IsSecureEventInputEnabled`），并叠加 `AXSecureTextField` 焦点兜底检查。
  - 内置主流密码管理器黑名单（1Password、Bitwarden、KeePassXC、Apple 密码、钥匙串访问）。
  - 默认不记录剪贴板粘贴内容（仅记 `[⌘V]` 标记，需手动开启才记录）。
- **精简纯 CLI + 沉浸式双栏手记阅读器**  
  KeyMemo 本身不内置模型、不发起任何网络请求，只通过精简的 `keymemo` 命令行提供检索、导出，以及 **日 / 周 / 月 / 年** 整理素材输出与公钥加密写回（`keymemo digest`，整理提示词规范见 [`docs/DIGEST_GUIDE.zh-CN.md`](docs/DIGEST_GUIDE.zh-CN.md)）。桌面端采用可折叠双栏阅读布局，支持日/周/月/年四级切换、侧栏实时检索、标签筛选、带月份脉搏与空日贴纸的月历视图、原文抽屉，以及三套内置主题（`暖纸 Paper` / `原生 Native` / `暗房 Darkroom` × 浅色/深色/跟随系统）。

## 加密与数据流架构

```text
  ┌─────────────────────────────────────────────────────────────────────┐
  │  后台无感采集 & 整理写回（锁定状态 —— 仅持有 X25519 公钥）              │
  │                                                                     │
  │  CGEventTap + ImeCandidateAdapter ──► 临时 X25519 + HKDF-SHA256     │
  │  (自动跳过自身 / 密码框 / 密码管理器) ──► XChaCha20-Poly1305          │
  │                                    ──► vault/YYYY-MM-DD.<id>.kmv2   │
  │  keymemo digest save (CLI)         ──► vault/digests/<p>.<id>.kmv2  │
  └─────────────────────────────────────────────────────────────────────┘

  ┌─────────────────────────────────────────────────────────────────────┐
  │  查看 / 搜索 / 导出 / 阅读整理（仅解锁期间驻留内存）                    │
  │                                                                     │
  │  主密码 ──► Argon2id ──► 解包 X25519 私钥 (vault.meta)               │
  │         ──► 解密全部分片 + 合并 Tombstone ──► 毫秒级内存索引          │
  │  关窗 / 闲置 / 系统锁屏 / 休眠 ──► 立即清零并释放内存中的私钥与明文     │
  └─────────────────────────────────────────────────────────────────────┘
```

完整密码学协议、AAD 绑定字段、设备分片格式与威胁模型详见 [`docs/CRYPTO.md`](docs/CRYPTO.md)。

## 平台支持矩阵

| 平台 | 加密存储 / 桌面时间轴 / 搜索 / CLI | 后台无感采集 |
| --- | --- | --- |
| **macOS** (13+) | 完整支持 | 已实现（`CGEventTap` + `AXObserver` + `ImeCandidateAdapter`） |
| **Windows** | 完整支持 | 适配器骨架已预留（`crates/keymemo-core/src/capture/windows.rs`） |
| **Linux** | 完整支持 | 适配器骨架已预留（`crates/keymemo-core/src/capture/linux.rs`） |
| **Android**（AOSP，不依赖 GMS） | 核心库可复用 | 暂缓开发 —— 可通过官方 `AccessibilityService` 保留原输入法实现，但受限侧载与 ROM 保活（详见 [`docs/MOBILE_FEASIBILITY.zh-CN.md`](docs/MOBILE_FEASIBILITY.zh-CN.md)） |
| **iOS / 纯血鸿蒙（HarmonyOS NEXT）** | 核心库可复用 | 系统级限制 —— 不换输入法且不走录屏 OCR / 无线调试旁路时无官方可行方案（详见 [`docs/MOBILE_FEASIBILITY.zh-CN.md`](docs/MOBILE_FEASIBILITY.zh-CN.md)） |

## 仓库结构

| 目录 | 说明 |
| --- | --- |
| `crates/keymemo-core` | 跨平台 Rust 核心库（Argon2id + X25519 + XChaCha20-Poly1305 分片加密库、日/周/月/年整理金字塔、Tombstone 逻辑删除、输入融合状态机、纯 Rust 多音字拼音校验、可扩展 `ImeCandidateAdapter` 与 `CaptureBackend`） |
| `crates/keymemo-cli` | 独立 `keymemo` 命令行工具（检索、导出与日/周/月/年整理接口） |
| `apps/desktop` | Tauri v2 跨平台桌面端（单实例保护、系统托盘、开机自启、系统锁屏/休眠自动锁库、可折叠双栏阅读界面、侧栏检索、带月份脉搏与空日贴纸的月历视图，以及 Paper / Native / Darkroom 三套内置主题） |
| `docs/CRYPTO.md` | 加密协议、分片存储格式与安全边界规范 |
| `docs/DIGEST_GUIDE.zh-CN.md` | 日 / 周 / 月 / 年手记写作规范、温暖清晰标题指南与可直接复用的 AI 提示词模板（[English](docs/DIGEST_GUIDE.md)） |
| `docs/MOBILE_FEASIBILITY.zh-CN.md` | 移动端（纯血鸿蒙 / iOS / Android）系统限制调研与暂缓结论（[English](docs/MOBILE_FEASIBILITY.md)） |
| `scripts/build-macos.sh` | 开源友好的 macOS 本地构建与签名脚本 |

## 本地开发与构建

### 环境依赖

- Rust 稳定版工具链
- Node.js 22+ 与 `pnpm` 10+
- macOS：Xcode Command Line Tools

### 测试与打包

```bash
# 运行全部 Rust 核心与工作区测试
cargo test --workspace

# 构建独立 CLI
cargo build --release -p keymemo-cli

# 构建 macOS 桌面应用（自动检测本地自签证书，无证书时回退 ad-hoc）
./scripts/build-macos.sh

# 或手动构建跨平台安装包
cd apps/desktop
pnpm install
pnpm tauri build
```

> **macOS 隐私权限（TCC）提示：**  
> 默认 ad-hoc 签名在每次重编后会改变二进制哈希，导致 macOS 需要重新勾选辅助功能/输入监控权限。可在「钥匙串访问」中创建一个名为 `KeyMemo Local Dev` 的本机自签代码签名证书，`./scripts/build-macos.sh` 会自动识别并固定签名，重装更新不再掉权限；未配置时自动回退 ad-hoc 签名（`-`），不影响直接开源构建。

## CLI 与日 / 周 / 月 / 年整理闭环

KeyMemo 刻意**不内置任何 AI 模型与联网能力**。你可以用任意外部 AI 或定时脚本，通过 3 条精简 CLI 命令完成全周期自动整理：

```bash
# 查看档案库状态（无需输入密码）
keymemo status

# 查看今日记录（支持终端安全输入、--password-stdin 或 KEYMEMO_PASSPHRASE 环境变量）
keymemo show

# 全文搜索并输出 JSONL 供脚本或 AI 消费
keymemo search "架构" --jsonl

# 1) 查出缺失或已过时的待整理周期（默认跳过未结束周期，按 day -> week -> month -> year 排序）
keymemo digest pending --json

# 2) 导出金字塔整理素材
#    （日 <- 原始记录；周 <- 该周 7 篇日整理；月 <- 该自然月全部日整理；年 <- 12 篇月整理）
keymemo digest sources day 2026-12-23

# 3) 将整理好的 Markdown 加密写回 Vault（仅用公钥加密，无需主密码）
cat summary.md | keymemo digest save day 2026-12-23 --title "今日手记" --tags "架构,复盘"

# 列出、查看或删除已保存的整理手记
keymemo digest list
keymemo digest show week 2026-W52
keymemo digest delete day 2026-12-23
```

如需直接复用的正文写作规范、温暖清晰标题指南与开箱即用 AI 提示词模板，请参阅 [`docs/DIGEST_GUIDE.zh-CN.md`](docs/DIGEST_GUIDE.zh-CN.md)。

## 欢迎贡献

非常欢迎社区一起完善以下方向：

- **更多输入法适配器**：实现 `ImeCandidateAdapter`，支持苹果自带拼音、鼠须管 / Rime、搜狗、日韩输入法等。
- **Windows / Linux 采集后端**：补全 `crates/keymemo-core/src/capture/{windows,linux}.rs` 中的 `CaptureBackend`。
- **安全与密码学审计**：欢迎审阅 [`docs/CRYPTO.md`](docs/CRYPTO.md) 与 `crates/keymemo-core/src/crypto.rs`。

## 开源协议

基于 [MIT License](LICENSE) 开源。
