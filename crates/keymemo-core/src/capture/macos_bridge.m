#import <Cocoa/Cocoa.h>
#import <ApplicationServices/ApplicationServices.h>
#import <CoreGraphics/CoreGraphics.h>
#import <Carbon/Carbon.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdbool.h>
#include <stdint.h>
#include <string.h>

static pthread_mutex_t g_cache_lock = PTHREAD_MUTEX_INITIALIZER;
static char g_front_app_name[256] = "Unknown";
static char g_front_app_bundle[256] = "";
static _Atomic int32_t g_front_app_pid = 0;
static _Atomic uint64_t g_front_app_gen = 1;
static char g_input_source_id[256] = "";
static _Atomic bool g_sleep_flag = false;
static _Atomic bool g_lock_flag = false;
static _Atomic bool g_cache_inited = false;
static _Atomic uintptr_t g_active_runloop = 0;

static void km_refresh_frontmost_locked(NSRunningApplication *app) {
    const char *name = app.localizedName ? app.localizedName.UTF8String : "Unknown";
    const char *bid = app.bundleIdentifier ? app.bundleIdentifier.UTF8String : "";
    int32_t pid = app ? (int32_t)app.processIdentifier : 0;
    pthread_mutex_lock(&g_cache_lock);
    strlcpy(g_front_app_name, name ? name : "Unknown", sizeof(g_front_app_name));
    strlcpy(g_front_app_bundle, bid ? bid : "", sizeof(g_front_app_bundle));
    pthread_mutex_unlock(&g_cache_lock);
    atomic_store(&g_front_app_pid, pid);
    atomic_fetch_add(&g_front_app_gen, 1);
}

static void km_refresh_tis_on_main(void) {
    TISInputSourceRef src = TISCopyCurrentKeyboardInputSource();
    const char *utf8 = "";
    NSString *nsCopy = nil;
    if (src != NULL) {
        CFStringRef sid = (CFStringRef)TISGetInputSourceProperty(src, kTISPropertyInputSourceID);
        if (sid != NULL) {
            nsCopy = [(__bridge NSString *)sid copy];
            if (nsCopy.UTF8String) {
                utf8 = nsCopy.UTF8String;
            }
        }
        CFRelease(src);
    }
    pthread_mutex_lock(&g_cache_lock);
    strlcpy(g_input_source_id, utf8, sizeof(g_input_source_id));
    pthread_mutex_unlock(&g_cache_lock);
}

static void km_tis_changed_cb(
    CFNotificationCenterRef center,
    void *observer,
    CFNotificationName name,
    const void *object,
    CFDictionaryRef userInfo
) {
    (void)center; (void)observer; (void)name; (void)object; (void)userInfo;
    km_refresh_tis_on_main();
}

static void km_wake_capture_runloop(void) {
    CFRunLoopRef rl = (CFRunLoopRef)atomic_load(&g_active_runloop);
    if (rl != NULL) {
        CFRunLoopWakeUp(rl);
    }
}

void km_macos_init_workspace_cache(void) {
    if (atomic_exchange(&g_cache_inited, true)) {
        return;
    }

    dispatch_block_t setupBlock = ^{
        km_refresh_frontmost_locked([NSWorkspace sharedWorkspace].frontmostApplication);
        km_refresh_tis_on_main();

        NSNotificationCenter *nc = [NSWorkspace sharedWorkspace].notificationCenter;
        [nc addObserverForName:NSWorkspaceDidActivateApplicationNotification
                        object:nil
                         queue:[NSOperationQueue mainQueue]
                    usingBlock:^(NSNotification *note) {
            NSRunningApplication *app = note.userInfo[NSWorkspaceApplicationKey];
            if (app) {
                km_refresh_frontmost_locked(app);
            }
            km_refresh_tis_on_main();
        }];

        [nc addObserverForName:NSWorkspaceDidLaunchApplicationNotification
                        object:nil
                         queue:[NSOperationQueue mainQueue]
                    usingBlock:^(NSNotification *note) {
            (void)note;
            km_wake_capture_runloop();
        }];

        [nc addObserverForName:NSWorkspaceDidTerminateApplicationNotification
                        object:nil
                         queue:[NSOperationQueue mainQueue]
                    usingBlock:^(NSNotification *note) {
            (void)note;
            km_wake_capture_runloop();
        }];

        [nc addObserverForName:NSWorkspaceWillSleepNotification
                        object:nil
                         queue:[NSOperationQueue mainQueue]
                    usingBlock:^(NSNotification *note) {
            (void)note;
            atomic_store(&g_sleep_flag, true);
            atomic_store(&g_lock_flag, true);
            km_wake_capture_runloop();
        }];

        [[NSDistributedNotificationCenter defaultCenter]
            addObserverForName:@"com.apple.screenIsLocked"
                        object:nil
                         queue:[NSOperationQueue mainQueue]
                    usingBlock:^(NSNotification *note) {
            (void)note;
            atomic_store(&g_lock_flag, true);
            km_wake_capture_runloop();
        }];

        CFNotificationCenterAddObserver(
            CFNotificationCenterGetDistributedCenter(),
            NULL,
            km_tis_changed_cb,
            kTISNotifySelectedKeyboardInputSourceChanged,
            NULL,
            CFNotificationSuspensionBehaviorDeliverImmediately
        );
    };

    if ([NSThread isMainThread]) {
        setupBlock();
    } else {
        dispatch_async(dispatch_get_main_queue(), setupBlock);
    }
}

typedef struct {
    int32_t pid;
    bool is_secure_field;
    char app_name[256];
    char app_bundle_id[256];
    char window_title[512];
    char context_url[1024];
} KmFocusedContextC;

static bool km_is_ime_helper_bundle(NSString *bid) {
    if (!bid || bid.length == 0) return false;
    NSString *lower = [bid lowercaseString];
    return [lower containsString:@"inputmethod"]
        || [lower hasPrefix:@"com.apple.inputmethod"]
        || [lower isEqualToString:@"com.apple.textinputmenuagent"]
        || [lower isEqualToString:@"com.apple.textinputuiservice"];
}

static void km_extract_window_title_and_url(
    AXUIElementRef winEl,
    char *title_buf,
    size_t title_cap,
    char *url_buf,
    size_t url_cap
) {
    if (!winEl) return;
    if (title_buf && title_cap > 0 && title_buf[0] == '\0') {
        CFTypeRef tRef = NULL;
        if (AXUIElementCopyAttributeValue(winEl, kAXTitleAttribute, &tRef) == kAXErrorSuccess &&
            tRef && CFGetTypeID(tRef) == CFStringGetTypeID()) {
            NSString *t = (__bridge NSString *)tRef;
            if (t.UTF8String) {
                strlcpy(title_buf, t.UTF8String, title_cap);
            }
        }
        if (tRef) CFRelease(tRef);
    }
    if (url_buf && url_cap > 0 && url_buf[0] == '\0') {
        CFTypeRef dRef = NULL;
        if (AXUIElementCopyAttributeValue(winEl, kAXDocumentAttribute, &dRef) == kAXErrorSuccess &&
            dRef && CFGetTypeID(dRef) == CFStringGetTypeID()) {
            NSString *d = (__bridge NSString *)dRef;
            if (d.UTF8String) {
                strlcpy(url_buf, d.UTF8String, url_cap);
            }
        }
        if (dRef) CFRelease(dRef);
    }
}

uint64_t km_macos_front_app_gen(void) {
    return atomic_load(&g_front_app_gen);
}

void km_macos_query_focused_context(KmFocusedContextC *out) {
    if (!out) return;
    memset(out, 0, sizeof(*out));

    // Seed with NSWorkspace frontmost application cache as fallback.
    pthread_mutex_lock(&g_cache_lock);
    strlcpy(out->app_name, g_front_app_name, sizeof(out->app_name));
    strlcpy(out->app_bundle_id, g_front_app_bundle, sizeof(out->app_bundle_id));
    pthread_mutex_unlock(&g_cache_lock);
    out->pid = atomic_load(&g_front_app_pid);

    @autoreleasepool {
        AXUIElementRef sysWide = AXUIElementCreateSystemWide();
        AXUIElementRef focusedEl = NULL;
        if (sysWide) {
            CFTypeRef focusedRef = NULL;
            if (AXUIElementCopyAttributeValue(sysWide, kAXFocusedUIElementAttribute, &focusedRef) == kAXErrorSuccess &&
                focusedRef) {
                focusedEl = (AXUIElementRef)focusedRef;
            } else if (focusedRef) {
                CFRelease(focusedRef);
            }
        }

        // Check AXSecureTextField subrole on the live focused element.
        if (focusedEl) {
            CFTypeRef subroleRef = NULL;
            if (AXUIElementCopyAttributeValue(focusedEl, kAXSubroleAttribute, &subroleRef) == kAXErrorSuccess &&
                subroleRef && CFGetTypeID(subroleRef) == CFStringGetTypeID()) {
                NSString *subrole = (__bridge NSString *)subroleRef;
                if ([subrole isEqualToString:@"AXSecureTextField"]) {
                    out->is_secure_field = true;
                }
            }
            if (subroleRef) CFRelease(subroleRef);
        }

        // Resolve the TRUE keyboard-focused PID (handles non-activating LSUIElement panels
        // such as Raycast, Spotlight, Alfred, 1Password Quick Access, and SecurityAgent).
        pid_t axPid = 0;
        if (focusedEl) {
            if (AXUIElementGetPid(focusedEl, &axPid) != kAXErrorSuccess) {
                axPid = 0;
            }
        }
        if (axPid <= 0 && sysWide) {
            CFTypeRef appRef = NULL;
            if (AXUIElementCopyAttributeValue(sysWide, kAXFocusedApplicationAttribute, &appRef) == kAXErrorSuccess &&
                appRef) {
                if (AXUIElementGetPid((AXUIElementRef)appRef, &axPid) != kAXErrorSuccess) {
                    axPid = 0;
                }
            }
            if (appRef) CFRelease(appRef);
        }
        if (sysWide) CFRelease(sysWide);

        if (axPid > 0 && (int32_t)axPid != out->pid) {
            NSRunningApplication *axApp = [NSRunningApplication runningApplicationWithProcessIdentifier:axPid];
            if (axApp && !km_is_ime_helper_bundle(axApp.bundleIdentifier)) {
                const char *name = axApp.localizedName ? axApp.localizedName.UTF8String : NULL;
                const char *bid = axApp.bundleIdentifier ? axApp.bundleIdentifier.UTF8String : NULL;
                if ((name && name[0] != '\0') || (bid && bid[0] != '\0')) {
                    out->pid = (int32_t)axPid;
                    strlcpy(out->app_name, (name && name[0] != '\0') ? name : (bid ? bid : "Unknown"), sizeof(out->app_name));
                    strlcpy(out->app_bundle_id, bid ? bid : "", sizeof(out->app_bundle_id));
                }
            }
        }

        // Prefer the focused element's own enclosing window (crucial for floating panels
        // that do not expose kAXMainWindowAttribute), only when it belongs to the resolved app.
        if (focusedEl) {
            if ((int32_t)axPid == out->pid) {
                CFTypeRef winRef = NULL;
                if (AXUIElementCopyAttributeValue(focusedEl, kAXWindowAttribute, &winRef) == kAXErrorSuccess &&
                    winRef) {
                    km_extract_window_title_and_url(
                        (AXUIElementRef)winRef,
                        out->window_title,
                        sizeof(out->window_title),
                        out->context_url,
                        sizeof(out->context_url)
                    );
                    CFRelease(winRef);
                }
            }
            CFRelease(focusedEl);
        }

        // Fallback to application-level focused/main window for the resolved PID.
        if (out->pid > 0 && (out->window_title[0] == '\0' || out->context_url[0] == '\0')) {
            AXUIElementRef appEl = AXUIElementCreateApplication((pid_t)out->pid);
            if (appEl) {
                CFTypeRef winRef = NULL;
                AXError err = AXUIElementCopyAttributeValue(appEl, kAXFocusedWindowAttribute, &winRef);
                if (err != kAXErrorSuccess || !winRef) {
                    if (winRef) { CFRelease(winRef); winRef = NULL; }
                    err = AXUIElementCopyAttributeValue(appEl, kAXMainWindowAttribute, &winRef);
                }
                if (err != kAXErrorSuccess || !winRef) {
                    if (winRef) { CFRelease(winRef); winRef = NULL; }
                    CFTypeRef winsRef = NULL;
                    if (AXUIElementCopyAttributeValue(appEl, kAXWindowsAttribute, &winsRef) == kAXErrorSuccess &&
                        winsRef && CFGetTypeID(winsRef) == CFArrayGetTypeID()) {
                        NSArray *wins = (__bridge NSArray *)winsRef;
                        if (wins.count > 0) {
                            winRef = CFRetain((__bridge CFTypeRef)wins.firstObject);
                        }
                    }
                    if (winsRef) CFRelease(winsRef);
                }
                CFRelease(appEl);
                if (winRef) {
                    km_extract_window_title_and_url(
                        (AXUIElementRef)winRef,
                        out->window_title,
                        sizeof(out->window_title),
                        out->context_url,
                        sizeof(out->context_url)
                    );
                    CFRelease(winRef);
                }
            }
        }
    }
}

void km_macos_get_frontmost_app(char *name_buf, size_t name_cap, char *bid_buf, size_t bid_cap) {
    KmFocusedContextC ctx;
    km_macos_query_focused_context(&ctx);
    if (name_buf && name_cap > 0) {
        strlcpy(name_buf, ctx.app_name, name_cap);
    }
    if (bid_buf && bid_cap > 0) {
        strlcpy(bid_buf, ctx.app_bundle_id, bid_cap);
    }
}

void km_macos_get_frontmost_window_context(
    char *title_buf,
    size_t title_cap,
    char *url_buf,
    size_t url_cap
) {
    KmFocusedContextC ctx;
    km_macos_query_focused_context(&ctx);
    if (title_buf && title_cap > 0) {
        strlcpy(title_buf, ctx.window_title, title_cap);
    }
    if (url_buf && url_cap > 0) {
        strlcpy(url_buf, ctx.context_url, url_cap);
    }
}

void km_macos_get_input_source_id(char *buf, size_t cap) {
    if (!buf || cap == 0) return;
    pthread_mutex_lock(&g_cache_lock);
    strlcpy(buf, g_input_source_id, cap);
    pthread_mutex_unlock(&g_cache_lock);
}

int32_t km_macos_get_pid_for_bundle(const char *bundle_id) {
    if (!bundle_id || bundle_id[0] == '\0') return 0;
    @autoreleasepool {
        NSString *nsBid = [NSString stringWithUTF8String:bundle_id];
        if (!nsBid) return 0;
        NSArray<NSRunningApplication *> *apps =
            [NSRunningApplication runningApplicationsWithBundleIdentifier:nsBid];
        return apps.count > 0 ? (int32_t)apps.firstObject.processIdentifier : 0;
    }
}

bool km_macos_is_secure_input_enabled(void) {
    return IsSecureEventInputEnabled();
}

bool km_macos_is_focused_secure_field(void) {
    @autoreleasepool {
        AXUIElementRef sysWide = AXUIElementCreateSystemWide();
        if (!sysWide) return false;
        CFTypeRef focusedRef = NULL;
        AXError err = AXUIElementCopyAttributeValue(sysWide, kAXFocusedUIElementAttribute, &focusedRef);
        CFRelease(sysWide);
        if (err != kAXErrorSuccess || !focusedRef) {
            if (focusedRef) CFRelease(focusedRef);
            return false;
        }
        bool isSecure = false;
        CFTypeRef subroleRef = NULL;
        if (AXUIElementCopyAttributeValue((AXUIElementRef)focusedRef, kAXSubroleAttribute, &subroleRef) == kAXErrorSuccess &&
            subroleRef && CFGetTypeID(subroleRef) == CFStringGetTypeID()) {
            NSString *subrole = (__bridge NSString *)subroleRef;
            if ([subrole isEqualToString:@"AXSecureTextField"]) {
                isSecure = true;
            }
        }
        if (subroleRef) CFRelease(subroleRef);
        CFRelease(focusedRef);
        return isSecure;
    }
}

bool km_macos_take_sleep_flag(void) {
    return atomic_exchange(&g_sleep_flag, false);
}

bool km_macos_take_lock_flag(void) {
    return atomic_exchange(&g_lock_flag, false);
}

int32_t km_macos_get_clipboard_string(char *buf, size_t cap) {
    if (!buf || cap == 0) return 0;
    @autoreleasepool {
        NSString *s = [[NSPasteboard generalPasteboard] stringForType:NSPasteboardTypeString];
        if (!s || s.length == 0) return 0;
        const char *utf8 = s.UTF8String;
        if (!utf8) return 0;
        size_t copied = strlcpy(buf, utf8, cap);
        return (int32_t)(copied < cap ? copied : cap - 1);
    }
}

void km_macos_check_permissions(bool *ax_out, bool *input_out) {
    if (ax_out) *ax_out = AXIsProcessTrusted();
    if (input_out) *input_out = CGPreflightListenEventAccess();
}

void km_macos_request_permissions(void) {
    NSDictionary *opts = @{(__bridge NSString *)kAXTrustedCheckOptionPrompt: @YES};
    AXIsProcessTrustedWithOptions((__bridge CFDictionaryRef)opts);
    CGRequestListenEventAccess();
}

void km_macos_open_accessibility_settings(void) {
    NSURL *url = [NSURL URLWithString:@"x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"];
    if (url) {
        [[NSWorkspace sharedWorkspace] openURL:url];
    }
}

void km_macos_open_input_monitoring_settings(void) {
    NSURL *url = [NSURL URLWithString:@"x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent"];
    if (url) {
        [[NSWorkspace sharedWorkspace] openURL:url];
    }
}

void km_macos_reveal_in_finder(const char *path) {
    if (!path) return;
    @autoreleasepool {
        NSString *nsPath = [NSString stringWithUTF8String:path];
        if (!nsPath) return;
        NSURL *url = [NSURL fileURLWithPath:nsPath];
        [[NSWorkspace sharedWorkspace] activateFileViewerSelectingURLs:@[url]];
    }
}

// MARK: - AX Snapshot Reader

typedef struct {
    const char *role;
    const char *description;
    const char *value;
    double x;
    double y;
    double width;
    double height;
} KmRawAxNodeC;

typedef bool (*KmAxWindowVisitorFn)(
    void *ctx,
    double win_x,
    double win_y,
    double win_w,
    double win_h,
    const KmRawAxNodeC *nodes,
    size_t node_count
);

static bool km_ax_get_point(AXUIElementRef el, CFStringRef attr, CGPoint *out) {
    CFTypeRef ref = NULL;
    if (AXUIElementCopyAttributeValue(el, attr, &ref) != kAXErrorSuccess || !ref) return false;
    bool ok = false;
    if (CFGetTypeID(ref) == AXValueGetTypeID()) {
        ok = AXValueGetValue((AXValueRef)ref, kAXValueTypeCGPoint, out);
    }
    CFRelease(ref);
    return ok;
}

static bool km_ax_get_size(AXUIElementRef el, CFStringRef attr, CGSize *out) {
    CFTypeRef ref = NULL;
    if (AXUIElementCopyAttributeValue(el, attr, &ref) != kAXErrorSuccess || !ref) return false;
    bool ok = false;
    if (CFGetTypeID(ref) == AXValueGetTypeID()) {
        ok = AXValueGetValue((AXValueRef)ref, kAXValueTypeCGSize, out);
    }
    CFRelease(ref);
    return ok;
}

static NSString *km_ax_get_string(AXUIElementRef el, CFStringRef attr) {
    CFTypeRef ref = NULL;
    if (AXUIElementCopyAttributeValue(el, attr, &ref) != kAXErrorSuccess || !ref) return @"";
    NSString *result = @"";
    if (CFGetTypeID(ref) == CFStringGetTypeID()) {
        result = [(__bridge NSString *)ref copy];
    }
    CFRelease(ref);
    return result;
}

// Returns: 1 = matched & accepted by visitor, 0 = no matching window, -1 = invalid/dead pid
int32_t km_macos_scan_ax_windows(int32_t pid, void *ctx, KmAxWindowVisitorFn visitor) {
    if (pid <= 0 || !visitor) return 0;
    @autoreleasepool {
        AXUIElementRef appEl = AXUIElementCreateApplication((pid_t)pid);
        if (!appEl) return -1;

        CFTypeRef winsRef = NULL;
        AXError err = AXUIElementCopyAttributeValue(appEl, kAXWindowsAttribute, &winsRef);
        CFRelease(appEl);

        if (err == kAXErrorInvalidUIElement || err == kAXErrorCannotComplete) {
            if (winsRef) CFRelease(winsRef);
            return -1;
        }
        if (err != kAXErrorSuccess || !winsRef || CFGetTypeID(winsRef) != CFArrayGetTypeID()) {
            if (winsRef) CFRelease(winsRef);
            return 0;
        }

        NSArray *windows = (__bridge NSArray *)winsRef;
        int32_t matched = 0;

        for (id winObj in windows) {
            AXUIElementRef win = (__bridge AXUIElementRef)winObj;
            CGPoint pos = CGPointZero;
            CGSize sz = CGSizeZero;
            if (!km_ax_get_point(win, kAXPositionAttribute, &pos) ||
                !km_ax_get_size(win, kAXSizeAttribute, &sz)) {
                continue;
            }
            CFTypeRef childrenRef = NULL;
            if (AXUIElementCopyAttributeValue(win, kAXChildrenAttribute, &childrenRef) != kAXErrorSuccess ||
                !childrenRef || CFGetTypeID(childrenRef) != CFArrayGetTypeID()) {
                if (childrenRef) CFRelease(childrenRef);
                continue;
            }

            NSArray *children = (__bridge NSArray *)childrenRef;
            NSUInteger count = children.count;
            if (count > 0 && count <= 128) {
                NSMutableArray<NSString *> *retained = [NSMutableArray arrayWithCapacity:count * 3];
                KmRawAxNodeC stackNodes[128];
                for (NSUInteger i = 0; i < count; i++) {
                    AXUIElementRef ch = (__bridge AXUIElementRef)children[i];
                    NSString *role = km_ax_get_string(ch, kAXRoleAttribute);
                    NSString *desc = km_ax_get_string(ch, kAXDescriptionAttribute);
                    NSString *val = km_ax_get_string(ch, kAXValueAttribute);
                    [retained addObject:role];
                    [retained addObject:desc];
                    [retained addObject:val];

                    CGPoint cPos = CGPointZero;
                    CGSize cSz = CGSizeZero;
                    km_ax_get_point(ch, kAXPositionAttribute, &cPos);
                    km_ax_get_size(ch, kAXSizeAttribute, &cSz);

                    stackNodes[i].role = role.UTF8String ? role.UTF8String : "";
                    stackNodes[i].description = desc.UTF8String ? desc.UTF8String : "";
                    stackNodes[i].value = val.UTF8String ? val.UTF8String : "";
                    stackNodes[i].x = cPos.x;
                    stackNodes[i].y = cPos.y;
                    stackNodes[i].width = cSz.width;
                    stackNodes[i].height = cSz.height;
                }
                if (visitor(ctx, pos.x, pos.y, sz.width, sz.height, stackNodes, (size_t)count)) {
                    matched = 1;
                    CFRelease(childrenRef);
                    break;
                }
            }
            CFRelease(childrenRef);
        }

        CFRelease(winsRef);
        return matched;
    }
}

// MARK: - Dedicated Capture RunLoop (CGEventTap + AXObserver)

typedef void (*KmKeyDownFn)(
    void *ctx,
    uint16_t keycode,
    const char *utf8_chars,
    bool is_shift,
    bool is_cmd,
    bool is_ctrl,
    bool is_opt
);
typedef void (*KmMouseDownFn)(void *ctx, double x, double y);
typedef void (*KmAxNotifyFn)(void *ctx);

typedef struct {
    void *ctx;
    KmKeyDownFn on_key_down;
    KmMouseDownFn on_mouse_down;
    KmAxNotifyFn on_ax_notify;
    CFMachPortRef tap;
    CFRunLoopSourceRef tap_source;
    AXObserverRef ax_observer;
    CFRunLoopSourceRef ax_source;
    int32_t attached_pid;
    CFRunLoopRef runloop;
} KmCaptureSession;

static CGEventRef km_event_tap_cb(
    CGEventTapProxy proxy,
    CGEventType type,
    CGEventRef event,
    void *userInfo
) {
    (void)proxy;
    KmCaptureSession *sess = (KmCaptureSession *)userInfo;
    if (!sess) return event;

    if (type == kCGEventTapDisabledByTimeout || type == kCGEventTapDisabledByUserInput) {
        if (sess->tap) {
            CGEventTapEnable(sess->tap, true);
        }
        return event;
    }

    if (type == kCGEventKeyDown && sess->on_key_down) {
        CGEventFlags flags = CGEventGetFlags(event);
        uint16_t keycode = (uint16_t)CGEventGetIntegerValueField(event, kCGKeyboardEventKeycode);
        UniChar chars[8];
        UniCharCount len = 0;
        CGEventKeyboardGetUnicodeString(event, 8, &len, chars);

        char utf8[32];
        utf8[0] = '\0';
        if (len > 0) {
            @autoreleasepool {
                NSString *s = [[NSString alloc] initWithCharacters:chars length:len];
                if (s.UTF8String) {
                    strlcpy(utf8, s.UTF8String, sizeof(utf8));
                }
            }
        }
        sess->on_key_down(
            sess->ctx,
            keycode,
            utf8,
            (flags & kCGEventFlagMaskShift) != 0,
            (flags & kCGEventFlagMaskCommand) != 0,
            (flags & kCGEventFlagMaskControl) != 0,
            (flags & kCGEventFlagMaskAlternate) != 0
        );
    } else if (type == kCGEventLeftMouseDown && sess->on_mouse_down) {
        CGPoint loc = CGEventGetLocation(event);
        sess->on_mouse_down(sess->ctx, loc.x, loc.y);
    }
    return event;
}

static void km_ax_observer_cb(
    AXObserverRef observer,
    AXUIElementRef element,
    CFStringRef notification,
    void *refcon
) {
    (void)observer; (void)element; (void)notification;
    KmCaptureSession *sess = (KmCaptureSession *)refcon;
    if (sess && sess->on_ax_notify) {
        sess->on_ax_notify(sess->ctx);
    }
}

void km_capture_session_detach_ax(void *session_ptr) {
    KmCaptureSession *sess = (KmCaptureSession *)session_ptr;
    if (!sess) return;
    if (sess->ax_observer) {
        if (sess->ax_source && sess->runloop) {
            CFRunLoopRemoveSource(sess->runloop, sess->ax_source, kCFRunLoopDefaultMode);
        }
        CFRelease(sess->ax_observer);
        sess->ax_observer = NULL;
        sess->ax_source = NULL;
    }
    sess->attached_pid = 0;
}

bool km_capture_session_attach_ax(void *session_ptr, int32_t pid) {
    KmCaptureSession *sess = (KmCaptureSession *)session_ptr;
    if (!sess || pid <= 0) {
        km_capture_session_detach_ax(session_ptr);
        return false;
    }
    if (sess->attached_pid == pid && sess->ax_observer != NULL) {
        return true;
    }
    km_capture_session_detach_ax(session_ptr);

    AXObserverRef obs = NULL;
    if (AXObserverCreate((pid_t)pid, km_ax_observer_cb, &obs) != kAXErrorSuccess || !obs) {
        return false;
    }
    AXUIElementRef appEl = AXUIElementCreateApplication((pid_t)pid);
    if (!appEl) {
        CFRelease(obs);
        return false;
    }

    CFStringRef notes[] = {
        kAXValueChangedNotification,
        kAXWindowCreatedNotification,
        kAXUIElementDestroyedNotification,
        kAXLayoutChangedNotification
    };
    for (size_t i = 0; i < 4; i++) {
        AXObserverAddNotification(obs, appEl, notes[i], sess);
    }
    CFRelease(appEl);

    CFRunLoopSourceRef src = AXObserverGetRunLoopSource(obs);
    if (src && sess->runloop) {
        CFRunLoopAddSource(sess->runloop, src, kCFRunLoopDefaultMode);
    }
    sess->ax_observer = obs;
    sess->ax_source = src;
    sess->attached_pid = pid;
    return true;
}

void *km_capture_session_create(
    void *ctx,
    KmKeyDownFn on_key_down,
    KmMouseDownFn on_mouse_down,
    KmAxNotifyFn on_ax_notify
) {
    KmCaptureSession *sess = (KmCaptureSession *)calloc(1, sizeof(KmCaptureSession));
    if (!sess) return NULL;
    sess->ctx = ctx;
    sess->on_key_down = on_key_down;
    sess->on_mouse_down = on_mouse_down;
    sess->on_ax_notify = on_ax_notify;
    sess->runloop = CFRunLoopGetCurrent();

    CGEventMask mask = CGEventMaskBit(kCGEventKeyDown) | CGEventMaskBit(kCGEventLeftMouseDown);
    CFMachPortRef tap = CGEventTapCreate(
        kCGSessionEventTap,
        kCGHeadInsertEventTap,
        kCGEventTapOptionListenOnly,
        mask,
        km_event_tap_cb,
        sess
    );
    if (!tap) {
        free(sess);
        return NULL;
    }

    CFRunLoopSourceRef source = CFMachPortCreateRunLoopSource(kCFAllocatorDefault, tap, 0);
    if (!source) {
        CFMachPortInvalidate(tap);
        CFRelease(tap);
        free(sess);
        return NULL;
    }

    sess->tap = tap;
    sess->tap_source = source;
    CFRunLoopAddSource(sess->runloop, source, kCFRunLoopDefaultMode);
    CGEventTapEnable(tap, true);
    atomic_store(&g_active_runloop, (uintptr_t)sess->runloop);
    return sess;
}

void km_capture_session_run_once(double max_wait_secs) {
    CFRunLoopRunInMode(kCFRunLoopDefaultMode, max_wait_secs, true);
}

void km_capture_session_wake(void) {
    km_wake_capture_runloop();
}

void km_capture_session_destroy(void *session_ptr) {
    KmCaptureSession *sess = (KmCaptureSession *)session_ptr;
    if (!sess) return;
    atomic_store(&g_active_runloop, 0);
    km_capture_session_detach_ax(sess);
    if (sess->tap_source && sess->runloop) {
        CFRunLoopRemoveSource(sess->runloop, sess->tap_source, kCFRunLoopDefaultMode);
        CFRelease(sess->tap_source);
        sess->tap_source = NULL;
    }
    if (sess->tap) {
        CGEventTapEnable(sess->tap, false);
        CFMachPortInvalidate(sess->tap);
        CFRelease(sess->tap);
        sess->tap = NULL;
    }
    free(sess);
}
