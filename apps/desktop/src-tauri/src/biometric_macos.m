#import <AppKit/AppKit.h>
#import <Foundation/Foundation.h>
#import <LocalAuthentication/LocalAuthentication.h>
#import <Security/Security.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>

void keymemo_activate_app(void) {
    if ([NSThread isMainThread]) {
        [[NSApplication sharedApplication] activateIgnoringOtherApps:YES];
    } else {
        dispatch_sync(dispatch_get_main_queue(), ^{
            [[NSApplication sharedApplication] activateIgnoringOtherApps:YES];
        });
    }
}

static void km_copy_err(char *buf, size_t cap, NSString *msg) {
    if (!buf || cap == 0) {
        return;
    }
    const char *utf8 = msg ? [msg UTF8String] : "";
    if (!utf8) {
        utf8 = "";
    }
    strlcpy(buf, utf8, cap);
}

static NSString *km_sec_error_string(OSStatus status) {
    CFStringRef cfMsg = SecCopyErrorMessageString(status, NULL);
    if (cfMsg) {
        NSString *msg = CFBridgingRelease(cfMsg);
        return [NSString stringWithFormat:@"Keychain error (%d): %@", (int)status, msg];
    }
    return [NSString stringWithFormat:@"Keychain error (%d)", (int)status];
}

// Returns:
//   0 = biometric authentication succeeded
//   2 = cancelled by user/system
//  -1 = unavailable or failed
static int km_evaluate_biometrics(const char *reason, char *err_buf, size_t err_cap) {
    @autoreleasepool {
        LAContext *ctx = [[LAContext alloc] init];
        // Hide macOS login password fallback so Cancel cleanly returns to KeyMemo's master passphrase.
        ctx.localizedFallbackTitle = @"";

        NSError *availErr = nil;
        if (![ctx canEvaluatePolicy:LAPolicyDeviceOwnerAuthenticationWithBiometrics error:&availErr]) {
            NSString *desc = availErr.localizedDescription ?: @"当前设备暂不可用触控 ID";
            km_copy_err(err_buf, err_cap, desc);
            return -1;
        }

        NSString *nsReason = (reason && reason[0] != '\0')
            ? [NSString stringWithUTF8String:reason]
            : @"解锁你的 KeyMemo 本地记忆库";

        keymemo_activate_app();

        dispatch_semaphore_t sem = dispatch_semaphore_create(0);
        __block BOOL authed = NO;
        __block NSError *authErr = nil;

        [ctx evaluatePolicy:LAPolicyDeviceOwnerAuthenticationWithBiometrics
            localizedReason:nsReason
                      reply:^(BOOL success, NSError * _Nullable error) {
            authed = success;
            authErr = error;
            dispatch_semaphore_signal(sem);
        }];

        dispatch_semaphore_wait(sem, DISPATCH_TIME_FOREVER);

        if (authed) {
            return 0;
        }

        if (authErr && (authErr.code == LAErrorUserCancel ||
                        authErr.code == LAErrorAppCancel ||
                        authErr.code == LAErrorSystemCancel ||
                        authErr.code == LAErrorUserFallback)) {
            return 2;
        }

        NSString *desc = authErr.localizedDescription ?: @"触控 ID 验证未通过";
        km_copy_err(err_buf, err_cap, desc);
        return -1;
    }
}

int keymemo_biometric_is_available(void) {
    @autoreleasepool {
        LAContext *ctx = [[LAContext alloc] init];
        NSError *err = nil;
        return [ctx canEvaluatePolicy:LAPolicyDeviceOwnerAuthenticationWithBiometrics error:&err] ? 1 : 0;
    }
}

int keymemo_biometric_has_secret(const char *service, const char *account) {
    @autoreleasepool {
        if (!service || !account) {
            return 0;
        }
        NSString *nsService = [NSString stringWithUTF8String:service];
        NSString *nsAccount = [NSString stringWithUTF8String:account];
        if (!nsService || !nsAccount) {
            return 0;
        }
        NSDictionary *query = @{
            (__bridge id)kSecClass: (__bridge id)kSecClassGenericPassword,
            (__bridge id)kSecAttrService: nsService,
            (__bridge id)kSecAttrAccount: nsAccount,
            (__bridge id)kSecReturnAttributes: @YES,
            (__bridge id)kSecMatchLimit: (__bridge id)kSecMatchLimitOne,
        };
        CFTypeRef result = NULL;
        OSStatus status = SecItemCopyMatching((__bridge CFDictionaryRef)query, &result);
        if (result) {
            CFRelease(result);
        }
        return status == errSecSuccess ? 1 : 0;
    }
}

int keymemo_biometric_store_secret(
    const char *service,
    const char *account,
    const char *label,
    const char *reason,
    int require_auth,
    const uint8_t *secret,
    size_t secret_len,
    char *err_buf,
    size_t err_cap
) {
    @autoreleasepool {
        if (!service || !account || !secret || secret_len == 0) {
            km_copy_err(err_buf, err_cap, @"无效的密钥参数");
            return -1;
        }

        if (require_auth != 0) {
            int auth_rc = km_evaluate_biometrics(reason, err_buf, err_cap);
            if (auth_rc != 0) {
                return auth_rc;
            }
        }

        NSString *nsService = [NSString stringWithUTF8String:service];
        NSString *nsAccount = [NSString stringWithUTF8String:account];
        NSString *nsLabel = (label && label[0] != '\0')
            ? [NSString stringWithUTF8String:label]
            : @"KeyMemo 触控 ID 解锁";

        NSDictionary *deleteQuery = @{
            (__bridge id)kSecClass: (__bridge id)kSecClassGenericPassword,
            (__bridge id)kSecAttrService: nsService,
            (__bridge id)kSecAttrAccount: nsAccount,
        };
        SecItemDelete((__bridge CFDictionaryRef)deleteQuery);

        NSMutableData *mutableData = [NSMutableData dataWithBytes:secret length:secret_len];
        NSDictionary *addQuery = @{
            (__bridge id)kSecClass: (__bridge id)kSecClassGenericPassword,
            (__bridge id)kSecAttrService: nsService,
            (__bridge id)kSecAttrAccount: nsAccount,
            (__bridge id)kSecAttrLabel: nsLabel,
            (__bridge id)kSecAttrAccessible: (__bridge id)kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
            (__bridge id)kSecValueData: mutableData,
        };
        OSStatus status = SecItemAdd((__bridge CFDictionaryRef)addQuery, NULL);
        memset_s(mutableData.mutableBytes, mutableData.length, 0, mutableData.length);

        if (status != errSecSuccess) {
            km_copy_err(err_buf, err_cap, km_sec_error_string(status));
            return -1;
        }
        return 0;
    }
}

int keymemo_biometric_retrieve_secret(
    const char *service,
    const char *account,
    const char *reason,
    uint8_t *out_buf,
    size_t out_cap,
    size_t *out_len,
    char *err_buf,
    size_t err_cap
) {
    @autoreleasepool {
        if (!service || !account || !out_buf || !out_len || out_cap == 0) {
            km_copy_err(err_buf, err_cap, @"无效的缓冲区参数");
            return -1;
        }
        *out_len = 0;

        if (!keymemo_biometric_has_secret(service, account)) {
            km_copy_err(err_buf, err_cap, @"尚未启用触控 ID 解锁");
            return -2;
        }

        int auth_rc = km_evaluate_biometrics(reason, err_buf, err_cap);
        if (auth_rc != 0) {
            return auth_rc;
        }

        NSString *nsService = [NSString stringWithUTF8String:service];
        NSString *nsAccount = [NSString stringWithUTF8String:account];
        NSDictionary *query = @{
            (__bridge id)kSecClass: (__bridge id)kSecClassGenericPassword,
            (__bridge id)kSecAttrService: nsService,
            (__bridge id)kSecAttrAccount: nsAccount,
            (__bridge id)kSecReturnData: @YES,
            (__bridge id)kSecMatchLimit: (__bridge id)kSecMatchLimitOne,
        };

        CFTypeRef result = NULL;
        OSStatus status = SecItemCopyMatching((__bridge CFDictionaryRef)query, &result);
        if (status == errSecUserCanceled || status == errSecAuthFailed) {
            if (result) CFRelease(result);
            return 2;
        }
        if (status == errSecItemNotFound) {
            if (result) CFRelease(result);
            km_copy_err(err_buf, err_cap, @"尚未启用触控 ID 解锁");
            return -2;
        }
        if (status != errSecSuccess || !result) {
            if (result) CFRelease(result);
            km_copy_err(err_buf, err_cap, km_sec_error_string(status));
            return -1;
        }

        NSData *data = CFBridgingRelease(result);
        if (data.length == 0 || data.length > out_cap) {
            km_copy_err(err_buf, err_cap, @"钥匙串中的口令长度异常");
            return -1;
        }

        memcpy(out_buf, data.bytes, data.length);
        *out_len = data.length;
        return 0;
    }
}

int keymemo_biometric_delete_secret(const char *service, const char *account) {
    @autoreleasepool {
        if (!service || !account) {
            return 0;
        }
        NSString *nsService = [NSString stringWithUTF8String:service];
        NSString *nsAccount = [NSString stringWithUTF8String:account];
        NSDictionary *query = @{
            (__bridge id)kSecClass: (__bridge id)kSecClassGenericPassword,
            (__bridge id)kSecAttrService: nsService,
            (__bridge id)kSecAttrAccount: nsAccount,
        };
        OSStatus status = SecItemDelete((__bridge CFDictionaryRef)query);
        if (status == errSecSuccess || status == errSecItemNotFound) {
            return 0;
        }
        return -1;
    }
}
