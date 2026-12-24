# 移动端可行性调研与架构结论

[English](MOBILE_FEASIBILITY.md) · **简体中文**

**当前状态**：暂缓开发（调研已收口，2026-12）  
**调研范围**：**纯血鸿蒙（HarmonyOS NEXT）**、**iOS**、**Android** 三大移动系统的「不换输入法 + 后台无感记录」可行性

---

## 一、核心结论

KeyMemo 目前暂不做移动端无感记录，**不是不想做，而是移动操作系统的底层安全沙箱与权限策略存在刚性限制**。在同时坚持 KeyMemo 核心产品原则（**保留用户原有输入法、零录屏零 OCR、不依赖 Root 或无线调试旁路、全天候低耗电无感运行**）的前提下，三大移动系统的最终结论如下：

| 移动系统 | 能否保留原输入法并无感录字 | 官方 API 状态 | 核心阻塞与现实代价 | 结论 |
| --- | --- | --- | --- | --- |
| **纯血鸿蒙** (HarmonyOS 5 / 6 / 7+) | **不能** | 普通应用、元服务、企业应用、MDM 均未开放跨应用读输入框/监听输入法能力 | 剩余路径均违背产品原则：强制替换现有输入法 / 走本机 `hdcd` + `uitest` 调试通道 / 持续录屏 + OCR（常驻红条、锁屏易断、耗电） | **系统级限制，暂不投入** |
| **iOS / iPadOS** | **不能** | 沙箱彻底隔离，无跨应用无障碍读屏或后台按键监听 API | 官方仅允许做自定义键盘扩展（必须替换原有输入法）或 `ReplayKit` 录屏（红条、锁屏中断、OCR 耗电） | **系统级限制，暂不投入** |
| **Android** (AOSP，不依赖 GMS) | **可以** | 原生公开 `AccessibilityService`（无需 Root / 调试桥 / GMS） | 不能上架 Google Play（仅能侧载 APK）、Android 13+ 需手动解除“受限设置”、部分 OEM 系统需手动配置保活；且无法覆盖另外两大移动系统 | **技术可行但暂缓，列为未来移动端首选方向** |

---

## 二、三大系统详细调研依据

### 1. 纯血鸿蒙（HarmonyOS NEXT 5.0 / 6.0 / 7.0+，API 12–26）

以下结论均核对自华为开发者官网最新版主线文档（`HarmonyOS-Guides` 与 `HarmonyOS-references`，覆盖至 API 26）：

- **Accessibility Kit（无障碍服务）**：
  - 官方《Accessibility Kit 简介》原文明确写明：**「目前仅支持无障碍状态查询和无障碍事件发送能力，不支持通过无障碍节点查询获取界面节点及屏幕内容信息。」**
  - `AccessibilityExtensionAbility` 的全部回调（`onConnect`、`onAccessibilityEvent`、`onKeyEvent`）与 `AccessibilityExtensionContext` 的节点查询方法（`getFocusElement`、`getWindowRootElement`、`getWindows`）均自 **API 12 起标记废弃（deprecated）**，且无面向三方应用的替代接口。
- **Input Kit（多模输入服务 / `oh_input_manager.h`）**：
  - `ohos.permission.INPUT_MONITORING`（`OH_Input_AddKeyEventMonitor`）属于受限开放权限（ACL），仅面向录屏/共享桌面类应用审核申请，且官方文档明确规定**「本地安装应用不允许申请此权限」**；即便具备权限，手机端也只能获取硬件按键与触控坐标，无法直接获得软键盘的中文上屏文本。
  - `ohos.permission.INTERCEPT_INPUT_EVENT`（`OH_Input_AddKeyEventInterceptor`）仅在自身应用窗口获焦时生效，无法跨应用监听。
  - `ohos.permission.HOOK_KEY_EVENT`（`OH_Input_AddKeyEventHook`，API 21+）仅限证券/网银密码控件场景，且仅支持 `PC/2in1` 与 `Tablet`，不支持手机设备。
- **IME Kit（输入法开发服务）**：
  - 仅在「当前编辑框所在应用」与「当前激活的输入法应用（`InputMethodExtensionAbility`）」之间建立点对点通道，不提供旁听或抄送其他第三方输入法输出的公开机制。
- **其余形态全部排查排除**：
  - **元服务（Atomic Service）**：只能使用「元服务 API 集」（普通应用 API 的更严格子集），权限更窄而非更宽。
  - **企业应用 / MDM（`MDM Kit`）**：官方《仅 MDM 应用可用权限》与《企业类应用可用权限》全表中没有任何跨应用读输入框或软键盘记录权限（`KeyEventPolicy` 仅面向电源键、音量键等物理按键）。
  - **`SelectionExtensionAbility` / `AgentExtensionAbility` / `ShareExtensionAbility`**：分别为仅限 PC 端划词或必须用户主动显式触发，无法后台无感采集。
  - **Android 兼容容器**：运行在隔离容器内，未打通 Android 无障碍开关，亦无法访问宿主机原生鸿蒙应用界面或接管系统输入法。
  - **第三方闭源输入法自身**：主流闭源输入法不提供按时间顺序记录/导出完整输入流水的接口，亦无插件扩展机制。
- **为什么不采用折中旁路**：
  1. **自研开源鸿蒙输入法**：唯一干净、低耗电且精准的官方路径，但强迫用户放弃原有输入法习惯，迁移门槛过高。
  2. **本机无线调试 `hdcd` + `uitest`（类 Shizuku）**：需侧载并开启开发者模式，设备重启或进程被系统回收后需重新通过 Wi-Fi 激活，稳定性和日常体验不足。
  3. **公开录屏 + 端侧 OCR（`AVScreenCapture` + `Core Vision Kit`）**：顶部常驻录屏指示条、锁屏/来电易中断且手机端无免弹窗权限、持续抽帧耗电明显，同时违背 KeyMemo「零录屏、零 OCR」的设计原则。

### 2. iOS / iPadOS

- **系统沙箱限制**：iOS 不向第三方应用提供任何跨应用无障碍节点读取或全局后台键盘事件监听 API。
- **自定义键盘扩展（`UIInputViewController`）**：唯一官方合法的采集路径，但要求用户替换原有输入法，且在密码框、金融类应用或禁用三方键盘的场景下会被系统强制切回原生键盘，同时需要开启「允许完全访问」以完成本地持久化。
- **录屏扩展（`ReplayKit`）**：同样面临状态栏录制提示、锁屏或内存回收断流、耗电与违背零截屏原则的问题。

### 3. Android（AOSP）

- **技术上唯一完全可行，且不依赖 GMS**：
  - Android 底座（AOSP）原生公开 **`AccessibilityService`**（`TYPE_VIEW_TEXT_CHANGED` + 窗口状态事件 + `isPassword()` 密码框过滤），无需 Root、无需调试桥、不依赖 Google 服务（GMS），各类基于 AOSP 的设备均可直接运行。
  - 可在**保留用户原有输入法**的前提下读取输入框最终上屏文字（同时覆盖语音转文字上屏），并可通过 JNI / UniFFI 直接复用 Rust 核心库 `crates/keymemo-core` 的全部加密、设备分片与零密码公钥写入逻辑。
- **现实使用与分发阻力**：
  - **应用商店限制**：Google Play 严格限制 `AccessibilityService` 仅用于残障辅助场景，因此仅能通过 GitHub Releases 以 APK 侧载分发。
  - **系统权限与保活成本**：Android 13+ 对侧载 APK 默认锁定无障碍开关，需用户手动在应用详情中开启「允许受限设置」；部分 OEM 系统对后台无障碍服务清理激进，需用户手动配置自启动、电池无限制与后台加锁。
  - **生态覆盖局限**：无法解决 iOS 与纯血鸿蒙生态的统一体验问题。

---

## 三、当前策略与未来重启条件

综合以上客观限制，与其在受限移动系统上做体验割裂、耗电或脆弱的妥协方案，KeyMemo 当前阶段选择**先搁置移动端无感采集，集中精力把桌面端做深**（macOS 持续打磨 + Windows/Linux 跨平台扩展 + 更丰富的上下文整理与检索体验）。

未来若出现以下任一条件，将重新评估并推进移动端：
1. **Android 端专项 / 社区共建**：基于 `keymemo-core` 推出独立开源侧载版 Android 无障碍采集端。
2. **移动端「随身伴侣」形态**：明确不做跨应用后台录字，而是专注「加密档案随身查阅/搜索 + 零密码语音速记 + 系统分享归档」（配合密文多端同步）。
3. **系统政策开放**：若 iOS 或 HarmonyOS 未来向普通应用开放经用户明确授权的跨应用个人归档官方接口。
