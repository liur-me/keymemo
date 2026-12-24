# Mobile Platform Feasibility & Architecture Decision

**English** · [简体中文](MOBILE_FEASIBILITY.zh-CN.md)

**Status:** Deferred (Research Concluded, 2026-12)  
**Scope:** Unobtrusive background typing capture on **HarmonyOS NEXT**, **iOS**, and **Android**

---

## Executive Summary

Mobile support is **not** skipped out of lack of interest—it is deferred because mobile operating systems enforce strict sandboxing and privacy boundaries that make KeyMemo's core desktop experience (**keeping the user's existing IME, zero screenshots/OCR, no root or debug-bridge workarounds, quiet 24/7 background recording**) either impossible at the OS level or heavily compromised in daily usability.

| Mobile OS | Keep Existing IME + Unobtrusive Capture? | Official API Path | Real-World Blockers / Trade-offs | Decision |
| --- | --- | --- | --- | --- |
| **HarmonyOS NEXT** (5.0 / 6.0 / 7.0+) | **No** | Blocked across public, Atomic Service, Enterprise, and MDM APIs | Only workarounds require replacing the system IME, running a local `hdcd` + `uitest` debug-bridge daemon, or continuous screen capture + OCR | **Not viable under current OS policy** |
| **iOS / iPadOS** | **No** | Blocked by app sandbox (no global Accessibility or key-event APIs) | Only official path is a Custom Keyboard Extension (forces replacing the IME) or `ReplayKit` screen broadcast (persistent indicator, lock-screen stops, OCR) | **Not viable under current OS policy** |
| **Android** (AOSP, no GMS required) | **Yes** | Public `AccessibilityService` (`TYPE_VIEW_TEXT_CHANGED` + `isPassword()`) | Sideload-only (rejected by Google Play), Android 13+ restricted-settings unlock, aggressive OEM background killing; does not cover the other two mobile ecosystems | **Deferred (best candidate if mobile capture is revisited)** |

---

## Platform-by-Platform Findings

### 1. HarmonyOS NEXT (5.0 / 6.0 / 7.0+, API 12–26)

Verified directly against Huawei Developer official documentation (`HarmonyOS-Guides` and `HarmonyOS-references`, up to API 26):

- **Accessibility Kit (`@kit.AccessibilityKit`)**:
  - The official Accessibility Kit overview explicitly states that it only provides accessibility state queries and accessibility event sending, and **does not support querying UI hierarchy nodes or screen content**.
  - `AccessibilityExtensionAbility` callbacks (`onConnect`, `onAccessibilityEvent`, `onKeyEvent`) and `AccessibilityExtensionContext` query methods (`getFocusElement`, `getWindowRootElement`, `getWindows`) were all deprecated starting in API 12 with no third-party replacement.
- **Input Kit (`@kit.InputKit` / `oh_input_manager.h`)**:
  - `ohos.permission.INPUT_MONITORING` (`OH_Input_AddKeyEventMonitor`) is a restricted ACL permission limited to screen-recording/desktop-sharing apps and explicitly **disallows locally installed apps**; furthermore, on phones it only surfaces hardware keys / touch coordinates, not committed CJK text from soft keyboards.
  - `ohos.permission.INTERCEPT_INPUT_EVENT` (`OH_Input_AddKeyEventInterceptor`) only intercepts events when the calling app itself is focused.
  - `ohos.permission.HOOK_KEY_EVENT` (`OH_Input_AddKeyEventHook`, API 21+) is restricted to financial security controls and supports `PC/2in1` and `Tablet` only (not `Phone`).
- **IME Kit (`@kit.IMEKit`)**:
  - Only establishes a point-to-point channel between the active editor and the currently selected `InputMethodExtensionAbility`. There is no observer/hook API to passively read output from another installed IME.
- **Other Form Factors Checked (All Ruled Out)**:
  - **Atomic Services**: Restricted to a stricter subset of APIs than standard apps.
  - **Enterprise / MDM (`MDM Kit`)**: Official MDM and enterprise permission lists contain no cross-app screen-node or soft-keyboard text capture APIs (`KeyEventPolicy` covers hardware buttons such as power/volume only).
  - **`SelectionExtensionAbility` / `AgentExtensionAbility` / `ShareExtensionAbility`**: PC-only (`Selection`) or strictly user-triggered (`Agent` / `Share`), never passive background capture.
  - **Android Compatibility Containers**: Run in isolated containers that neither expose Android `AccessibilityService` toggles nor access native HarmonyOS apps.
- **Why Workarounds Were Rejected**:
  1. **Custom HarmonyOS IME (`InputMethodExtensionAbility`)**: Technically clean and accurate, but forces users to abandon their existing IME.
  2. **Local Wireless Debug Bridge (`hdcd` + `uitest`, Shizuku-style)**: Requires sideloading, Developer Mode, and Wi-Fi wireless-debugging re-activation after reboots/process kills; fragile and outside normal user expectations.
  3. **Screen Capture + On-Device OCR (`AVScreenCapture` + `Core Vision Kit`)**: Leaves a persistent recording indicator in the status bar, interrupts on lock/calls (phone lacks silent-capture permission), drains battery, and violates KeyMemo's zero-screenshot/zero-OCR principle.

### 2. iOS / iPadOS

- **Strict Sandbox**: iOS offers no public API for a third-party app to read Accessibility trees of other apps, listen to global key events, or inspect another IME's committed text in the background.
- **Custom Keyboard Extension (`UIInputViewController`)**: The only sanctioned text-capture mechanism, but it forces users to replace their preferred keyboard, is automatically disabled by iOS in password/secure fields and sensitive apps, and requires granting "Allow Full Access" for vault persistence.
- **Screen Broadcast (`ReplayKit`)**: Suffers from the same persistent recording indicator, lock-screen/memory-pressure interruptions, battery overhead, and screenshot/OCR privacy trade-offs.

### 3. Android (AOSP)

- **Technically Feasible & GMS-Free**:
  - AOSP's public `AccessibilityService` (`TYPE_VIEW_TEXT_CHANGED`, window-state events, and `AccessibilityNodeInfo.isPassword()` filtering) can unobtrusively capture committed text across apps—including CJK IME commits and voice-to-text—**without** replacing the user's IME, without root, without Shizuku, and without Google Mobile Services.
  - `crates/keymemo-core` (Rust) can be compiled to native Android `.so` libraries via JNI/UniFFI, sharing 100% of the encrypted shard format (`YYYY-MM-DD.<device_id>.kmv2`) and passphrase-free background public-key writing.
- **Practical Friction**:
  - **Distribution**: Google Play strictly restricts `AccessibilityService` apps to genuine disability-assistance tools, meaning distribution is sideload-only (GitHub Releases APK).
  - **Onboarding & Reliability**: Android 13+ blocks accessibility toggles on sideloaded APKs until the user manually enables "Allow restricted settings" in App Info; OEM ROMs aggressively kill background services unless users manually configure autostart, unrestricted battery, and task locking.
  - **Ecosystem Fragmentation**: Does not cover iOS or HarmonyOS NEXT devices, making cross-mobile parity unattainable without compromised workarounds.

---

## Current Direction & Revisit Criteria

Because desktop platforms (`macOS` live; `Windows` / `Linux` architecturally straightforward) allow clean, low-overhead capture without fighting mobile sandboxes, KeyMemo currently focuses on **desktop capture quality, search/digest workflows, and cross-platform desktop support**.

Mobile work may be revisited under any of these conditions:
1. **Android-First Contribution**: A community or standalone push to ship an open-source sideloaded Android `AccessibilityService` client reusing `keymemo-core`.
2. **Mobile Companion Mode**: A lightweight cross-platform mobile reader / voice quick-capture / system-share companion app synced via encrypted vault shards (without claiming passive cross-app keystroke capture).
3. **OS Policy Changes**: If iOS or HarmonyOS introduces a sanctioned, user-consented personal-archive API.
