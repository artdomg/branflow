#import <Foundation/Foundation.h>
#import <CoreAudio/CoreAudio.h>
#import <CoreAudio/AudioHardwareTapping.h>
#import <CoreAudio/CATapDescription.h>
#import <AVFoundation/AVFoundation.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

typedef void (*CNAudioCallback)(const float *samples, uint32_t count, double sample_rate, void *user_data);

typedef struct {
    AudioObjectID tap_id;
    AudioDeviceID aggregate_device_id;
    AudioDeviceIOProcID io_proc_id;
    double sample_rate;
    uint32_t channels;
    bool is_float;
    bool is_non_interleaved;
    CNAudioCallback callback;
    void *user_data;
    float *scratch_mono;
    uint32_t scratch_capacity;
    bool running;
} CNSystemTapHandle;

static AudioObjectID cn_translate_pid_to_process_object(pid_t pid) {
    AudioObjectPropertyAddress addr = {
        kAudioHardwarePropertyTranslatePIDToProcessObject,
        kAudioObjectPropertyScopeGlobal,
        kAudioObjectPropertyElementMain
    };
    AudioObjectID process_obj = kAudioObjectUnknown;
    UInt32 data_size = sizeof(AudioObjectID);
    OSStatus err = AudioObjectGetPropertyData(
        kAudioObjectSystemObject,
        &addr,
        sizeof(pid_t),
        &pid,
        &data_size,
        &process_obj
    );
    if (err != noErr) {
        return kAudioObjectUnknown;
    }
    return process_obj;
}

static NSString *cn_default_output_device_uid(void) {
    AudioObjectPropertyAddress dev_addr = {
        kAudioHardwarePropertyDefaultSystemOutputDevice,
        kAudioObjectPropertyScopeGlobal,
        kAudioObjectPropertyElementMain
    };
    AudioDeviceID output_dev = kAudioObjectUnknown;
    UInt32 size = sizeof(AudioDeviceID);
    if (AudioObjectGetPropertyData(kAudioObjectSystemObject, &dev_addr, 0, NULL, &size, &output_dev) != noErr ||
        output_dev == kAudioObjectUnknown) {
        return nil;
    }

    AudioObjectPropertyAddress uid_addr = {
        kAudioDevicePropertyDeviceUID,
        kAudioObjectPropertyScopeGlobal,
        kAudioObjectPropertyElementMain
    };
    CFStringRef uid_ref = NULL;
    size = sizeof(CFStringRef);
    if (AudioObjectGetPropertyData(output_dev, &uid_addr, 0, NULL, &size, &uid_ref) != noErr || uid_ref == NULL) {
        return nil;
    }
    return (__bridge_transfer NSString *)uid_ref;
}

static OSStatus cn_io_proc(
    AudioObjectID inDevice,
    const AudioTimeStamp *inNow,
    const AudioBufferList *inInputData,
    const AudioTimeStamp *inInputTime,
    AudioBufferList *outOutputData,
    const AudioTimeStamp *inOutputTime,
    void *inClientData
) {
    (void)inDevice;
    (void)inNow;
    (void)inInputTime;
    (void)outOutputData;
    (void)inOutputTime;

    CNSystemTapHandle *handle = (CNSystemTapHandle *)inClientData;
    if (!handle || !handle->running || !handle->callback || !inInputData || inInputData->mNumberBuffers == 0) {
        return noErr;
    }

    // Handle float PCM buffers (the standard CoreAudio Process Tap format)
    if (handle->is_float) {
        if (handle->is_non_interleaved && inInputData->mNumberBuffers > 1) {
            const AudioBuffer *buf0 = &inInputData->mBuffers[0];
            uint32_t frames = buf0->mDataByteSize / sizeof(float);
            if (frames == 0 || !buf0->mData) {
                return noErr;
            }
            if (frames > handle->scratch_capacity) {
                frames = handle->scratch_capacity;
            }
            uint32_t nbufs = inInputData->mNumberBuffers;
            float inv = 1.0f / (float)nbufs;
            memset(handle->scratch_mono, 0, frames * sizeof(float));
            for (uint32_t b = 0; b < nbufs; b++) {
                const float *src = (const float *)inInputData->mBuffers[b].mData;
                if (!src) continue;
                uint32_t bframes = inInputData->mBuffers[b].mDataByteSize / sizeof(float);
                uint32_t count = bframes < frames ? bframes : frames;
                for (uint32_t i = 0; i < count; i++) {
                    handle->scratch_mono[i] += src[i] * inv;
                }
            }
            handle->callback(handle->scratch_mono, frames, handle->sample_rate, handle->user_data);
        } else {
            const AudioBuffer *buf = &inInputData->mBuffers[0];
            if (!buf->mData || buf->mDataByteSize == 0) {
                return noErr;
            }
            uint32_t channels = buf->mNumberChannels > 0 ? buf->mNumberChannels : 1;
            uint32_t total_floats = buf->mDataByteSize / sizeof(float);
            uint32_t frames = total_floats / channels;
            if (frames == 0) {
                return noErr;
            }
            const float *src = (const float *)buf->mData;
            if (channels == 1) {
                handle->callback(src, frames, handle->sample_rate, handle->user_data);
            } else {
                if (frames > handle->scratch_capacity) {
                    frames = handle->scratch_capacity;
                }
                float inv = 1.0f / (float)channels;
                for (uint32_t i = 0; i < frames; i++) {
                    float sum = 0.0f;
                    for (uint32_t c = 0; c < channels; c++) {
                        sum += src[i * channels + c];
                    }
                    handle->scratch_mono[i] = sum * inv;
                }
                handle->callback(handle->scratch_mono, frames, handle->sample_rate, handle->user_data);
            }
        }
    }

    return noErr;
}

CNSystemTapHandle *cn_system_tap_start(
    uint32_t target_process_object_id,
    CNAudioCallback callback,
    void *user_data,
    int32_t *out_error_code
) {
    if (out_error_code) {
        *out_error_code = 0;
    }

    @autoreleasepool {
        if (@available(macOS 14.2, *)) {
            CATapDescription *tap_desc = nil;

            if (target_process_object_id != 0 && target_process_object_id != kAudioObjectUnknown) {
                tap_desc = [[CATapDescription alloc] initMonoMixdownOfProcesses:@[@(target_process_object_id)]];
            } else {
                AudioObjectID self_obj = cn_translate_pid_to_process_object(getpid());
                NSArray<NSNumber *> *excluded = (self_obj != kAudioObjectUnknown) ? @[@(self_obj)] : @[];
                tap_desc = [[CATapDescription alloc] initMonoGlobalTapButExcludeProcesses:excluded];
            }

            tap_desc.name = @"BranFlow System Audio Tap";
            tap_desc.muteBehavior = CATapUnmuted;
            tap_desc.privateTap = YES;

            AudioObjectID tap_id = kAudioObjectUnknown;
            OSStatus err = AudioHardwareCreateProcessTap(tap_desc, &tap_id);
            if (err != noErr || tap_id == kAudioObjectUnknown) {
                if (out_error_code) *out_error_code = (int32_t)err;
                return NULL;
            }

            // Query tap format
            AudioStreamBasicDescription asbd;
            memset(&asbd, 0, sizeof(asbd));
            UInt32 asbd_size = sizeof(asbd);
            AudioObjectPropertyAddress fmt_addr = {
                kAudioTapPropertyFormat,
                kAudioObjectPropertyScopeGlobal,
                kAudioObjectPropertyElementMain
            };
            err = AudioObjectGetPropertyData(tap_id, &fmt_addr, 0, NULL, &asbd_size, &asbd);
            if (err != noErr) {
                asbd.mSampleRate = 48000.0;
                asbd.mChannelsPerFrame = 1;
                asbd.mFormatFlags = kAudioFormatFlagIsFloat;
            }

            NSString *tap_uuid = tap_desc.UUID.UUIDString;
            NSString *agg_uid = [NSString stringWithFormat:@"com.branflow.tap.%@", [[NSUUID UUID] UUIDString]];
            NSString *output_uid = cn_default_output_device_uid();

            NSDictionary *tap_entry = @{
                @(kAudioSubTapUIDKey): tap_uuid,
                @(kAudioSubTapDriftCompensationKey): @YES
            };

            NSMutableDictionary *agg_desc = [@{
                @(kAudioAggregateDeviceNameKey): @"BranFlow Audio Tap",
                @(kAudioAggregateDeviceUIDKey): agg_uid,
                @(kAudioAggregateDeviceIsPrivateKey): @YES,
                @(kAudioAggregateDeviceIsStackedKey): @NO,
                @(kAudioAggregateDeviceTapAutoStartKey): @YES,
                @(kAudioAggregateDeviceTapListKey): @[tap_entry]
            } mutableCopy];

            if (output_uid != nil && output_uid.length > 0) {
                agg_desc[@(kAudioAggregateDeviceMainSubDeviceKey)] = output_uid;
                agg_desc[@(kAudioAggregateDeviceSubDeviceListKey)] = @[
                    @{ @(kAudioSubDeviceUIDKey): output_uid }
                ];
            }

            AudioDeviceID agg_device_id = kAudioObjectUnknown;
            err = AudioHardwareCreateAggregateDevice((__bridge CFDictionaryRef)agg_desc, &agg_device_id);
            if (err != noErr || agg_device_id == kAudioObjectUnknown) {
                // Retry tap-only aggregate device without subdevice
                [agg_desc removeObjectForKey:@(kAudioAggregateDeviceMainSubDeviceKey)];
                [agg_desc removeObjectForKey:@(kAudioAggregateDeviceSubDeviceListKey)];
                err = AudioHardwareCreateAggregateDevice((__bridge CFDictionaryRef)agg_desc, &agg_device_id);
                if (err != noErr || agg_device_id == kAudioObjectUnknown) {
                    AudioHardwareDestroyProcessTap(tap_id);
                    if (out_error_code) *out_error_code = (int32_t)err;
                    return NULL;
                }
            }

            CNSystemTapHandle *handle = (CNSystemTapHandle *)calloc(1, sizeof(CNSystemTapHandle));
            if (!handle) {
                AudioHardwareDestroyAggregateDevice(agg_device_id);
                AudioHardwareDestroyProcessTap(tap_id);
                if (out_error_code) *out_error_code = -108;
                return NULL;
            }

            handle->tap_id = tap_id;
            handle->aggregate_device_id = agg_device_id;
            handle->sample_rate = asbd.mSampleRate > 0 ? asbd.mSampleRate : 48000.0;
            handle->channels = asbd.mChannelsPerFrame > 0 ? asbd.mChannelsPerFrame : 1;
            handle->is_float = (asbd.mFormatFlags & kAudioFormatFlagIsFloat) != 0;
            handle->is_non_interleaved = (asbd.mFormatFlags & kAudioFormatFlagIsNonInterleaved) != 0;
            handle->callback = callback;
            handle->user_data = user_data;
            handle->scratch_capacity = 16384;
            handle->scratch_mono = (float *)calloc(handle->scratch_capacity, sizeof(float));
            handle->running = true;

            err = AudioDeviceCreateIOProcID(agg_device_id, cn_io_proc, handle, &handle->io_proc_id);
            if (err != noErr) {
                free(handle->scratch_mono);
                free(handle);
                AudioHardwareDestroyAggregateDevice(agg_device_id);
                AudioHardwareDestroyProcessTap(tap_id);
                if (out_error_code) *out_error_code = (int32_t)err;
                return NULL;
            }

            err = AudioDeviceStart(agg_device_id, handle->io_proc_id);
            if (err != noErr) {
                AudioDeviceDestroyIOProcID(agg_device_id, handle->io_proc_id);
                free(handle->scratch_mono);
                free(handle);
                AudioHardwareDestroyAggregateDevice(agg_device_id);
                AudioHardwareDestroyProcessTap(tap_id);
                if (out_error_code) *out_error_code = (int32_t)err;
                return NULL;
            }

            return handle;
        } else {
            if (out_error_code) *out_error_code = -50;
            return NULL;
        }
    }
}

void cn_system_tap_stop(CNSystemTapHandle *handle) {
    if (!handle) return;
    handle->running = false;
    if (handle->aggregate_device_id != kAudioObjectUnknown && handle->io_proc_id != NULL) {
        AudioDeviceStop(handle->aggregate_device_id, handle->io_proc_id);
        AudioDeviceDestroyIOProcID(handle->aggregate_device_id, handle->io_proc_id);
    }
    if (handle->aggregate_device_id != kAudioObjectUnknown) {
        AudioHardwareDestroyAggregateDevice(handle->aggregate_device_id);
    }
    if (handle->tap_id != kAudioObjectUnknown) {
        if (@available(macOS 14.2, *)) {
            AudioHardwareDestroyProcessTap(handle->tap_id);
        }
    }
    if (handle->scratch_mono) {
        free(handle->scratch_mono);
    }
    free(handle);
}

/// Returns a heap-allocated UTF-8 JSON array describing active macOS audio processes.
/// Caller must free with cn_free_cstr().
char *cn_list_audio_processes_json(void) {
    @autoreleasepool {
        NSMutableArray *results = [NSMutableArray array];

        AudioObjectPropertyAddress list_addr = {
            kAudioHardwarePropertyProcessObjectList,
            kAudioObjectPropertyScopeGlobal,
            kAudioObjectPropertyElementMain
        };

        UInt32 data_size = 0;
        OSStatus err = AudioObjectGetPropertyDataSize(kAudioObjectSystemObject, &list_addr, 0, NULL, &data_size);
        if (err == noErr && data_size >= sizeof(AudioObjectID)) {
            uint32_t count = data_size / sizeof(AudioObjectID);
            AudioObjectID *objects = (AudioObjectID *)malloc(data_size);
            if (objects) {
                err = AudioObjectGetPropertyData(kAudioObjectSystemObject, &list_addr, 0, NULL, &data_size, objects);
                if (err == noErr) {
                    pid_t self_pid = getpid();
                    for (uint32_t i = 0; i < count; i++) {
                        AudioObjectID obj = objects[i];

                        pid_t pid = 0;
                        UInt32 pid_size = sizeof(pid_t);
                        AudioObjectPropertyAddress pid_addr = {
                            kAudioProcessPropertyPID,
                            kAudioObjectPropertyScopeGlobal,
                            kAudioObjectPropertyElementMain
                        };
                        if (AudioObjectGetPropertyData(obj, &pid_addr, 0, NULL, &pid_size, &pid) != noErr) {
                            continue;
                        }
                        if (pid == self_pid || pid <= 0) {
                            continue;
                        }

                        UInt32 running_out = 0;
                        UInt32 running_in = 0;
                        UInt32 u32_size = sizeof(UInt32);
                        AudioObjectPropertyAddress out_addr = {
                            kAudioProcessPropertyIsRunningOutput,
                            kAudioObjectPropertyScopeGlobal,
                            kAudioObjectPropertyElementMain
                        };
                        AudioObjectPropertyAddress in_addr = {
                            kAudioProcessPropertyIsRunningInput,
                            kAudioObjectPropertyScopeGlobal,
                            kAudioObjectPropertyElementMain
                        };
                        AudioObjectGetPropertyData(obj, &out_addr, 0, NULL, &u32_size, &running_out);
                        u32_size = sizeof(UInt32);
                        AudioObjectGetPropertyData(obj, &in_addr, 0, NULL, &u32_size, &running_in);

                        if (!running_out && !running_in) {
                            continue;
                        }

                        CFStringRef bid_ref = NULL;
                        UInt32 bid_size = sizeof(CFStringRef);
                        AudioObjectPropertyAddress bid_addr = {
                            kAudioProcessPropertyBundleID,
                            kAudioObjectPropertyScopeGlobal,
                            kAudioObjectPropertyElementMain
                        };
                        NSString *bundle_id = @"";
                        if (AudioObjectGetPropertyData(obj, &bid_addr, 0, NULL, &bid_size, &bid_ref) == noErr && bid_ref != NULL) {
                            bundle_id = (__bridge_transfer NSString *)bid_ref;
                        }

                        [results addObject:@{
                            @"pid": @(pid),
                            @"objectId": @(obj),
                            @"bundleId": bundle_id ?: @"",
                            @"isOutputActive": @(running_out != 0),
                            @"isInputActive": @(running_in != 0)
                        }];
                    }
                }
                free(objects);
            }
        }

        NSError *json_err = nil;
        NSData *json_data = [NSJSONSerialization dataWithJSONObject:results options:0 error:&json_err];
        if (!json_data || json_err) {
            return strdup("[]");
        }
        NSString *json_str = [[NSString alloc] initWithData:json_data encoding:NSUTF8StringEncoding];
        return strdup(json_str.UTF8String ?: "[]");
    }
}

void cn_free_cstr(char *ptr) {
    if (ptr) free(ptr);
}

int32_t cn_mic_permission_status(void) {
    AVAuthorizationStatus status = [AVCaptureDevice authorizationStatusForMediaType:AVMediaTypeAudio];
    switch (status) {
        case AVAuthorizationStatusAuthorized: return 3;
        case AVAuthorizationStatusDenied: return 2;
        case AVAuthorizationStatusRestricted: return 1;
        default: return 0; // NotDetermined
    }
}
