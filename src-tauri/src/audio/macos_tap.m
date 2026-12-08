#import <Foundation/Foundation.h>
#import <CoreAudio/CoreAudio.h>
#import <CoreAudio/AudioHardwareTapping.h>
#import <CoreAudio/CATapDescription.h>
#import <AVFoundation/AVFoundation.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <sys/sysctl.h>
#include <unistd.h>

typedef void (*CNAudioCallback)(const float *samples, uint32_t count, double sample_rate, void *user_data);

typedef struct {
    AudioObjectID tap_id;
    AudioDeviceID aggregate_device_id;
    AudioDeviceID output_device_id;
    AudioDeviceIOProcID io_proc_id;
    char *output_uid_cstr;
    _Atomic double sample_rate;
    _Atomic uint32_t channels;
    _Atomic uint32_t bits_per_channel;
    _Atomic uint32_t tap_buffer_index;
    _Atomic bool is_float;
    _Atomic bool is_non_interleaved;
    _Atomic bool running;
    _Atomic bool needs_restart;
    _Atomic uint64_t callback_count;
    bool has_agg_listeners;
    bool has_sys_listener;
    bool has_out_alive_listener;
    CNAudioCallback callback;
    void *user_data;
    float *scratch_mono;
    uint32_t scratch_capacity;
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

static AudioDeviceID cn_default_output_device_id(void) {
    AudioObjectPropertyAddress dev_addr = {
        kAudioHardwarePropertyDefaultOutputDevice,
        kAudioObjectPropertyScopeGlobal,
        kAudioObjectPropertyElementMain
    };
    AudioDeviceID output_dev = kAudioObjectUnknown;
    UInt32 size = sizeof(AudioDeviceID);
    if (AudioObjectGetPropertyData(kAudioObjectSystemObject, &dev_addr, 0, NULL, &size, &output_dev) == noErr &&
        output_dev != kAudioObjectUnknown) {
        return output_dev;
    }

    // Fallback to default system output device if default output is unavailable
    AudioObjectPropertyAddress sys_addr = {
        kAudioHardwarePropertyDefaultSystemOutputDevice,
        kAudioObjectPropertyScopeGlobal,
        kAudioObjectPropertyElementMain
    };
    size = sizeof(AudioDeviceID);
    if (AudioObjectGetPropertyData(kAudioObjectSystemObject, &sys_addr, 0, NULL, &size, &output_dev) == noErr) {
        return output_dev;
    }
    return kAudioObjectUnknown;
}

static NSString *cn_device_uid(AudioDeviceID device_id) {
    if (device_id == kAudioObjectUnknown) {
        return nil;
    }
    AudioObjectPropertyAddress uid_addr = {
        kAudioDevicePropertyDeviceUID,
        kAudioObjectPropertyScopeGlobal,
        kAudioObjectPropertyElementMain
    };
    CFStringRef uid_ref = NULL;
    UInt32 size = sizeof(CFStringRef);
    if (AudioObjectGetPropertyData(device_id, &uid_addr, 0, NULL, &size, &uid_ref) != noErr || uid_ref == NULL) {
        return nil;
    }
    return (__bridge_transfer NSString *)uid_ref;
}

static uint32_t cn_device_input_buffer_count(AudioDeviceID device_id) {
    if (device_id == kAudioObjectUnknown) {
        return 0;
    }
    AudioObjectPropertyAddress cfg_addr = {
        kAudioDevicePropertyStreamConfiguration,
        kAudioObjectPropertyScopeInput,
        kAudioObjectPropertyElementMain
    };
    UInt32 data_size = 0;
    if (AudioObjectGetPropertyDataSize(device_id, &cfg_addr, 0, NULL, &data_size) != noErr ||
        data_size < sizeof(AudioBufferList)) {
        return 0;
    }
    AudioBufferList *buf_list = (AudioBufferList *)malloc(data_size);
    if (!buf_list) {
        return 0;
    }
    uint32_t count = 0;
    if (AudioObjectGetPropertyData(device_id, &cfg_addr, 0, NULL, &data_size, buf_list) == noErr) {
        count = buf_list->mNumberBuffers;
    }
    free(buf_list);
    return count;
}

static double cn_device_nominal_sample_rate(AudioDeviceID device_id) {
    if (device_id == kAudioObjectUnknown) {
        return 0.0;
    }
    AudioObjectPropertyAddress sr_addr = {
        kAudioDevicePropertyNominalSampleRate,
        kAudioObjectPropertyScopeGlobal,
        kAudioObjectPropertyElementMain
    };
    Float64 sr = 0.0;
    UInt32 size = sizeof(Float64);
    if (AudioObjectGetPropertyData(device_id, &sr_addr, 0, NULL, &size, &sr) == noErr && sr > 1000.0) {
        return (double)sr;
    }
    return 0.0;
}

/// Refreshes the actual live sample rate and PCM format directly from the aggregate device's
/// input stream & nominal clock (critical for Bluetooth / AirPods 24 kHz or 16 kHz HFP modes).
static void cn_refresh_aggregate_format(CNSystemTapHandle *handle) {
    if (!handle || handle->aggregate_device_id == kAudioObjectUnknown) {
        return;
    }

    double nominal_sr = cn_device_nominal_sample_rate(handle->aggregate_device_id);
    AudioStreamBasicDescription asbd;
    memset(&asbd, 0, sizeof(asbd));
    bool got_asbd = false;

    // Inspect the aggregate device's input streams and pick the tap's stream (last input stream)
    AudioObjectPropertyAddress streams_addr = {
        kAudioDevicePropertyStreams,
        kAudioObjectPropertyScopeInput,
        kAudioObjectPropertyElementMain
    };
    UInt32 streams_size = 0;
    if (AudioObjectGetPropertyDataSize(handle->aggregate_device_id, &streams_addr, 0, NULL, &streams_size) == noErr &&
        streams_size >= sizeof(AudioStreamID)) {
        uint32_t stream_count = streams_size / sizeof(AudioStreamID);
        AudioStreamID *streams = (AudioStreamID *)malloc(streams_size);
        if (streams) {
            if (AudioObjectGetPropertyData(handle->aggregate_device_id, &streams_addr, 0, NULL, &streams_size, streams) == noErr &&
                stream_count > 0) {
                AudioStreamID tap_stream = streams[stream_count - 1];
                UInt32 asbd_size = sizeof(asbd);
                AudioObjectPropertyAddress vfmt_addr = {
                    kAudioStreamPropertyVirtualFormat,
                    kAudioObjectPropertyScopeGlobal,
                    kAudioObjectPropertyElementMain
                };
                if (AudioObjectGetPropertyData(tap_stream, &vfmt_addr, 0, NULL, &asbd_size, &asbd) == noErr) {
                    got_asbd = true;
                }
            }
            free(streams);
        }
    }

    if (!got_asbd) {
        UInt32 asbd_size = sizeof(asbd);
        AudioObjectPropertyAddress fmt_addr = {
            kAudioDevicePropertyStreamFormat,
            kAudioObjectPropertyScopeInput,
            kAudioObjectPropertyElementMain
        };
        if (AudioObjectGetPropertyData(handle->aggregate_device_id, &fmt_addr, 0, NULL, &asbd_size, &asbd) == noErr) {
            got_asbd = true;
        }
    }

    // Prefer the aggregate device's nominal sample rate because CoreAudio clocks cn_io_proc at it
    double resolved_sr = nominal_sr;
    if (resolved_sr <= 1000.0 && got_asbd && asbd.mSampleRate > 1000.0) {
        resolved_sr = asbd.mSampleRate;
    }
    if (resolved_sr > 1000.0) {
        atomic_store_explicit(&handle->sample_rate, resolved_sr, memory_order_relaxed);
    }

    if (got_asbd) {
        if (asbd.mChannelsPerFrame > 0) {
            atomic_store_explicit(&handle->channels, asbd.mChannelsPerFrame, memory_order_relaxed);
        }
        if (asbd.mBitsPerChannel > 0) {
            atomic_store_explicit(&handle->bits_per_channel, asbd.mBitsPerChannel, memory_order_relaxed);
        }
        atomic_store_explicit(&handle->is_float, (asbd.mFormatFlags & kAudioFormatFlagIsFloat) != 0, memory_order_relaxed);
        atomic_store_explicit(&handle->is_non_interleaved, (asbd.mFormatFlags & kAudioFormatFlagIsNonInterleaved) != 0, memory_order_relaxed);
    }
}

static OSStatus cn_agg_property_listener(
    AudioObjectID inObjectID,
    UInt32 inNumberAddresses,
    const AudioObjectPropertyAddress *inAddresses,
    void *inClientData
) {
    (void)inObjectID;
    CNSystemTapHandle *handle = (CNSystemTapHandle *)inClientData;
    if (!handle || !atomic_load_explicit(&handle->running, memory_order_relaxed)) {
        return noErr;
    }
    for (UInt32 i = 0; i < inNumberAddresses; i++) {
        AudioObjectPropertySelector sel = inAddresses[i].mSelector;
        if (sel == kAudioDevicePropertyNominalSampleRate || sel == kAudioDevicePropertyStreamFormat) {
            cn_refresh_aggregate_format(handle);
        } else if (sel == kAudioDevicePropertyDeviceIsAlive) {
            UInt32 alive = 1;
            UInt32 size = sizeof(UInt32);
            AudioObjectPropertyAddress alive_addr = {
                kAudioDevicePropertyDeviceIsAlive,
                kAudioObjectPropertyScopeGlobal,
                kAudioObjectPropertyElementMain
            };
            if (AudioObjectGetPropertyData(inObjectID, &alive_addr, 0, NULL, &size, &alive) != noErr || alive == 0) {
                atomic_store_explicit(&handle->needs_restart, true, memory_order_relaxed);
            }
        }
    }
    return noErr;
}

static OSStatus cn_sys_output_listener(
    AudioObjectID inObjectID,
    UInt32 inNumberAddresses,
    const AudioObjectPropertyAddress *inAddresses,
    void *inClientData
) {
    (void)inObjectID;
    (void)inNumberAddresses;
    (void)inAddresses;
    CNSystemTapHandle *handle = (CNSystemTapHandle *)inClientData;
    if (!handle || !atomic_load_explicit(&handle->running, memory_order_relaxed)) {
        return noErr;
    }
    @autoreleasepool {
        AudioDeviceID new_out = cn_default_output_device_id();
        NSString *new_uid = cn_device_uid(new_out);
        if (new_uid && handle->output_uid_cstr) {
            if (strcmp(new_uid.UTF8String, handle->output_uid_cstr) != 0) {
                atomic_store_explicit(&handle->needs_restart, true, memory_order_relaxed);
            }
        } else if (new_out != handle->output_device_id) {
            atomic_store_explicit(&handle->needs_restart, true, memory_order_relaxed);
        }
    }
    return noErr;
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
    if (!handle || !atomic_load_explicit(&handle->running, memory_order_relaxed) ||
        !handle->callback || !inInputData || inInputData->mNumberBuffers == 0) {
        return noErr;
    }

    atomic_fetch_add_explicit(&handle->callback_count, 1, memory_order_relaxed);

    double sample_rate = atomic_load_explicit(&handle->sample_rate, memory_order_relaxed);
    if (sample_rate <= 1000.0) {
        sample_rate = 48000.0;
    }

    uint32_t start_buf = atomic_load_explicit(&handle->tap_buffer_index, memory_order_relaxed);
    if (start_buf >= inInputData->mNumberBuffers) {
        start_buf = 0;
    }
    uint32_t avail_bufs = inInputData->mNumberBuffers - start_buf;
    bool is_float = atomic_load_explicit(&handle->is_float, memory_order_relaxed);
    bool is_non_interleaved = atomic_load_explicit(&handle->is_non_interleaved, memory_order_relaxed);
    uint32_t bits = atomic_load_explicit(&handle->bits_per_channel, memory_order_relaxed);

    if (is_float) {
        if (is_non_interleaved && avail_bufs > 1) {
            const AudioBuffer *buf0 = &inInputData->mBuffers[start_buf];
            uint32_t frames = buf0->mDataByteSize / sizeof(float);
            if (frames == 0 || !buf0->mData) {
                return noErr;
            }
            if (frames > handle->scratch_capacity) {
                frames = handle->scratch_capacity;
            }
            float inv = 1.0f / (float)avail_bufs;
            memset(handle->scratch_mono, 0, frames * sizeof(float));
            for (uint32_t b = 0; b < avail_bufs; b++) {
                const AudioBuffer *cur = &inInputData->mBuffers[start_buf + b];
                const float *src = (const float *)cur->mData;
                if (!src) continue;
                uint32_t bframes = cur->mDataByteSize / sizeof(float);
                uint32_t count = bframes < frames ? bframes : frames;
                for (uint32_t i = 0; i < count; i++) {
                    handle->scratch_mono[i] += src[i] * inv;
                }
            }
            handle->callback(handle->scratch_mono, frames, sample_rate, handle->user_data);
        } else {
            const AudioBuffer *buf = &inInputData->mBuffers[start_buf];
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
                handle->callback(src, frames, sample_rate, handle->user_data);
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
                handle->callback(handle->scratch_mono, frames, sample_rate, handle->user_data);
            }
        }
    } else if (bits == 16) {
        const AudioBuffer *buf = &inInputData->mBuffers[start_buf];
        if (!buf->mData || buf->mDataByteSize == 0) {
            return noErr;
        }
        uint32_t channels = buf->mNumberChannels > 0 ? buf->mNumberChannels : 1;
        uint32_t total_samples = buf->mDataByteSize / sizeof(int16_t);
        uint32_t frames = total_samples / channels;
        if (frames == 0) {
            return noErr;
        }
        if (frames > handle->scratch_capacity) {
            frames = handle->scratch_capacity;
        }
        const int16_t *src = (const int16_t *)buf->mData;
        float inv = 1.0f / (32768.0f * (float)channels);
        for (uint32_t i = 0; i < frames; i++) {
            float sum = 0.0f;
            for (uint32_t c = 0; c < channels; c++) {
                sum += (float)src[i * channels + c];
            }
            handle->scratch_mono[i] = sum * inv;
        }
        handle->callback(handle->scratch_mono, frames, sample_rate, handle->user_data);
    } else if (bits == 32) {
        const AudioBuffer *buf = &inInputData->mBuffers[start_buf];
        if (!buf->mData || buf->mDataByteSize == 0) {
            return noErr;
        }
        uint32_t channels = buf->mNumberChannels > 0 ? buf->mNumberChannels : 1;
        uint32_t total_samples = buf->mDataByteSize / sizeof(int32_t);
        uint32_t frames = total_samples / channels;
        if (frames == 0) {
            return noErr;
        }
        if (frames > handle->scratch_capacity) {
            frames = handle->scratch_capacity;
        }
        const int32_t *src = (const int32_t *)buf->mData;
        float inv = 1.0f / (2147483648.0f * (float)channels);
        for (uint32_t i = 0; i < frames; i++) {
            float sum = 0.0f;
            for (uint32_t c = 0; c < channels; c++) {
                sum += (float)src[i * channels + c];
            }
            handle->scratch_mono[i] = sum * inv;
        }
        handle->callback(handle->scratch_mono, frames, sample_rate, handle->user_data);
    }

    return noErr;
}

void cn_system_tap_stop(CNSystemTapHandle *handle);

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

            // Query tap format as initial fallback before aggregate device format is resolved
            AudioStreamBasicDescription tap_asbd;
            memset(&tap_asbd, 0, sizeof(tap_asbd));
            UInt32 asbd_size = sizeof(tap_asbd);
            AudioObjectPropertyAddress fmt_addr = {
                kAudioTapPropertyFormat,
                kAudioObjectPropertyScopeGlobal,
                kAudioObjectPropertyElementMain
            };
            err = AudioObjectGetPropertyData(tap_id, &fmt_addr, 0, NULL, &asbd_size, &tap_asbd);
            if (err != noErr) {
                tap_asbd.mSampleRate = 48000.0;
                tap_asbd.mChannelsPerFrame = 1;
                tap_asbd.mBitsPerChannel = 32;
                tap_asbd.mFormatFlags = kAudioFormatFlagIsFloat;
            }

            NSString *tap_uuid = tap_desc.UUID.UUIDString;
            NSString *agg_uid = [NSString stringWithFormat:@"com.branflow.tap.%@", [[NSUUID UUID] UUIDString]];
            AudioDeviceID output_dev = cn_default_output_device_id();
            NSString *output_uid = cn_device_uid(output_dev);
            uint32_t output_input_bufs = cn_device_input_buffer_count(output_dev);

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

            bool attached_subdevice = false;
            if (output_uid != nil && output_uid.length > 0) {
                agg_desc[@(kAudioAggregateDeviceMainSubDeviceKey)] = output_uid;
                agg_desc[@(kAudioAggregateDeviceSubDeviceListKey)] = @[
                    @{ @(kAudioSubDeviceUIDKey): output_uid }
                ];
                attached_subdevice = true;
            }

            AudioDeviceID agg_device_id = kAudioObjectUnknown;
            err = AudioHardwareCreateAggregateDevice((__bridge CFDictionaryRef)agg_desc, &agg_device_id);
            if (err != noErr || agg_device_id == kAudioObjectUnknown) {
                // Retry tap-only aggregate device without subdevice
                [agg_desc removeObjectForKey:@(kAudioAggregateDeviceMainSubDeviceKey)];
                [agg_desc removeObjectForKey:@(kAudioAggregateDeviceSubDeviceListKey)];
                attached_subdevice = false;
                output_input_bufs = 0;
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
            handle->output_device_id = attached_subdevice ? output_dev : kAudioObjectUnknown;
            handle->output_uid_cstr = (output_uid != nil && output_uid.UTF8String != NULL)
                ? strdup(output_uid.UTF8String)
                : NULL;

            // Seed from tap_asbd, then immediately override with the aggregate device's TRUE rate & format!
            atomic_init(&handle->sample_rate, tap_asbd.mSampleRate > 1000.0 ? tap_asbd.mSampleRate : 48000.0);
            atomic_init(&handle->channels, tap_asbd.mChannelsPerFrame > 0 ? tap_asbd.mChannelsPerFrame : 1);
            atomic_init(&handle->bits_per_channel, tap_asbd.mBitsPerChannel > 0 ? tap_asbd.mBitsPerChannel : 32);
            atomic_init(&handle->tap_buffer_index, attached_subdevice ? output_input_bufs : 0);
            atomic_init(&handle->is_float, (tap_asbd.mFormatFlags & kAudioFormatFlagIsFloat) != 0);
            atomic_init(&handle->is_non_interleaved, (tap_asbd.mFormatFlags & kAudioFormatFlagIsNonInterleaved) != 0);
            atomic_init(&handle->running, true);
            atomic_init(&handle->needs_restart, false);
            atomic_init(&handle->callback_count, 0);

            // Critical fix: read the aggregate device's true nominal sample rate & input stream format
            // (e.g., 24000 Hz on AirPods Pro HFP instead of tap_id's stale 48000 Hz!)
            cn_refresh_aggregate_format(handle);

            handle->callback = callback;
            handle->user_data = user_data;
            handle->scratch_capacity = 16384;
            handle->scratch_mono = (float *)calloc(handle->scratch_capacity, sizeof(float));

            // Listen for mid-call sample-rate changes (e.g. AirPods A2DP 48k -> HFP 24k) and device switches
            AudioObjectPropertyAddress sr_addr = {
                kAudioDevicePropertyNominalSampleRate,
                kAudioObjectPropertyScopeGlobal,
                kAudioObjectPropertyElementMain
            };
            AudioObjectPropertyAddress in_fmt_addr = {
                kAudioDevicePropertyStreamFormat,
                kAudioObjectPropertyScopeInput,
                kAudioObjectPropertyElementMain
            };
            AudioObjectPropertyAddress alive_addr = {
                kAudioDevicePropertyDeviceIsAlive,
                kAudioObjectPropertyScopeGlobal,
                kAudioObjectPropertyElementMain
            };
            AudioObjectPropertyAddress def_out_addr = {
                kAudioHardwarePropertyDefaultOutputDevice,
                kAudioObjectPropertyScopeGlobal,
                kAudioObjectPropertyElementMain
            };

            if (AudioObjectAddPropertyListener(agg_device_id, &sr_addr, cn_agg_property_listener, handle) == noErr) {
                AudioObjectAddPropertyListener(agg_device_id, &in_fmt_addr, cn_agg_property_listener, handle);
                AudioObjectAddPropertyListener(agg_device_id, &alive_addr, cn_agg_property_listener, handle);
                handle->has_agg_listeners = true;
            }
            if (handle->output_device_id != kAudioObjectUnknown) {
                if (AudioObjectAddPropertyListener(handle->output_device_id, &alive_addr, cn_agg_property_listener, handle) == noErr) {
                    handle->has_out_alive_listener = true;
                }
            }
            if (AudioObjectAddPropertyListener(kAudioObjectSystemObject, &def_out_addr, cn_sys_output_listener, handle) == noErr) {
                handle->has_sys_listener = true;
            }

            err = AudioDeviceCreateIOProcID(agg_device_id, cn_io_proc, handle, &handle->io_proc_id);
            if (err != noErr) {
                cn_system_tap_stop(handle);
                if (out_error_code) *out_error_code = (int32_t)err;
                return NULL;
            }

            err = AudioDeviceStart(agg_device_id, handle->io_proc_id);
            if (err != noErr) {
                cn_system_tap_stop(handle);
                if (out_error_code) *out_error_code = (int32_t)err;
                return NULL;
            }

            // Re-read format once started in case CoreAudio negotiated a new rate upon start
            cn_refresh_aggregate_format(handle);

            return handle;
        } else {
            if (out_error_code) *out_error_code = -50;
            return NULL;
        }
    }
}

bool cn_system_tap_needs_restart(CNSystemTapHandle *handle) {
    if (!handle) return false;
    return atomic_load_explicit(&handle->needs_restart, memory_order_relaxed);
}

uint64_t cn_system_tap_callback_count(CNSystemTapHandle *handle) {
    if (!handle) return 0;
    return atomic_load_explicit(&handle->callback_count, memory_order_relaxed);
}

double cn_system_tap_current_sample_rate(CNSystemTapHandle *handle) {
    if (!handle) return 0.0;
    return atomic_load_explicit(&handle->sample_rate, memory_order_relaxed);
}

void cn_system_tap_stop(CNSystemTapHandle *handle) {
    if (!handle) return;
    atomic_store_explicit(&handle->running, false, memory_order_relaxed);

    if (handle->has_sys_listener) {
        AudioObjectPropertyAddress def_out_addr = {
            kAudioHardwarePropertyDefaultOutputDevice,
            kAudioObjectPropertyScopeGlobal,
            kAudioObjectPropertyElementMain
        };
        AudioObjectRemovePropertyListener(kAudioObjectSystemObject, &def_out_addr, cn_sys_output_listener, handle);
        handle->has_sys_listener = false;
    }
    if (handle->has_out_alive_listener && handle->output_device_id != kAudioObjectUnknown) {
        AudioObjectPropertyAddress alive_addr = {
            kAudioDevicePropertyDeviceIsAlive,
            kAudioObjectPropertyScopeGlobal,
            kAudioObjectPropertyElementMain
        };
        AudioObjectRemovePropertyListener(handle->output_device_id, &alive_addr, cn_agg_property_listener, handle);
        handle->has_out_alive_listener = false;
    }
    if (handle->has_agg_listeners && handle->aggregate_device_id != kAudioObjectUnknown) {
        AudioObjectPropertyAddress sr_addr = {
            kAudioDevicePropertyNominalSampleRate,
            kAudioObjectPropertyScopeGlobal,
            kAudioObjectPropertyElementMain
        };
        AudioObjectPropertyAddress in_fmt_addr = {
            kAudioDevicePropertyStreamFormat,
            kAudioObjectPropertyScopeInput,
            kAudioObjectPropertyElementMain
        };
        AudioObjectPropertyAddress alive_addr = {
            kAudioDevicePropertyDeviceIsAlive,
            kAudioObjectPropertyScopeGlobal,
            kAudioObjectPropertyElementMain
        };
        AudioObjectRemovePropertyListener(handle->aggregate_device_id, &sr_addr, cn_agg_property_listener, handle);
        AudioObjectRemovePropertyListener(handle->aggregate_device_id, &in_fmt_addr, cn_agg_property_listener, handle);
        AudioObjectRemovePropertyListener(handle->aggregate_device_id, &alive_addr, cn_agg_property_listener, handle);
        handle->has_agg_listeners = false;
    }

    if (handle->aggregate_device_id != kAudioObjectUnknown && handle->io_proc_id != NULL) {
        AudioDeviceStop(handle->aggregate_device_id, handle->io_proc_id);
        AudioDeviceDestroyIOProcID(handle->aggregate_device_id, handle->io_proc_id);
        handle->io_proc_id = NULL;
    }
    if (handle->aggregate_device_id != kAudioObjectUnknown) {
        AudioHardwareDestroyAggregateDevice(handle->aggregate_device_id);
        handle->aggregate_device_id = kAudioObjectUnknown;
    }
    if (handle->tap_id != kAudioObjectUnknown) {
        if (@available(macOS 14.2, *)) {
            AudioHardwareDestroyProcessTap(handle->tap_id);
        }
        handle->tap_id = kAudioObjectUnknown;
    }
    if (handle->output_uid_cstr) {
        free(handle->output_uid_cstr);
        handle->output_uid_cstr = NULL;
    }
    if (handle->scratch_mono) {
        free(handle->scratch_mono);
        handle->scratch_mono = NULL;
    }
    free(handle);
}

/// Returns true when the current default output device is Bluetooth (AirPods/headset) or wired headphones,
/// meaning acoustic speaker-to-mic bleed cannot occur and the mic echo gate should stay disengaged.
bool cn_is_default_output_headphones(void) {
    AudioDeviceID dev = cn_default_output_device_id();
    if (dev == kAudioObjectUnknown) {
        return false;
    }
    UInt32 transport = 0;
    UInt32 size = sizeof(UInt32);
    AudioObjectPropertyAddress tr_addr = {
        kAudioDevicePropertyTransportType,
        kAudioObjectPropertyScopeGlobal,
        kAudioObjectPropertyElementMain
    };
    if (AudioObjectGetPropertyData(dev, &tr_addr, 0, NULL, &size, &transport) == noErr) {
        if (transport == kAudioDeviceTransportTypeBluetooth ||
            transport == kAudioDeviceTransportTypeBluetoothLE) {
            return true;
        }
    }

    // Wired 3.5mm headphones on built-in output report data source 'hdpn' (0x6864706E)
    UInt32 data_source = 0;
    size = sizeof(UInt32);
    AudioObjectPropertyAddress ds_addr = {
        kAudioDevicePropertyDataSource,
        kAudioObjectPropertyScopeOutput,
        kAudioObjectPropertyElementMain
    };
    if (AudioObjectGetPropertyData(dev, &ds_addr, 0, NULL, &size, &data_source) == noErr) {
        if (data_source == 'hdpn') {
            return true;
        }
    }
    return false;
}

/// Returns a heap-allocated string "<uid>:<nominal_sample_rate>" identifying the current default
/// input device and its active sample rate so Rust can detect Bluetooth/mic changes automatically.
/// Caller must free with cn_free_cstr().
char *cn_default_input_device_signature(void) {
    @autoreleasepool {
        AudioObjectPropertyAddress dev_addr = {
            kAudioHardwarePropertyDefaultInputDevice,
            kAudioObjectPropertyScopeGlobal,
            kAudioObjectPropertyElementMain
        };
        AudioDeviceID input_dev = kAudioObjectUnknown;
        UInt32 size = sizeof(AudioDeviceID);
        if (AudioObjectGetPropertyData(kAudioObjectSystemObject, &dev_addr, 0, NULL, &size, &input_dev) != noErr ||
            input_dev == kAudioObjectUnknown) {
            return strdup("");
        }
        NSString *uid = cn_device_uid(input_dev) ?: @"";
        double sr = cn_device_nominal_sample_rate(input_dev);
        NSString *sig = [NSString stringWithFormat:@"%@:%.0f", uid, sr];
        return strdup(sig.UTF8String ?: "");
    }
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

int32_t cn_request_mic_permission(void) {
    AVAuthorizationStatus status = [AVCaptureDevice authorizationStatusForMediaType:AVMediaTypeAudio];
    if (status == AVAuthorizationStatusAuthorized) {
        return 3;
    }
    if (status == AVAuthorizationStatusDenied) {
        return 2;
    }
    if (status == AVAuthorizationStatusRestricted) {
        return 1;
    }
    if ([NSThread isMainThread]) {
        [AVCaptureDevice requestAccessForMediaType:AVMediaTypeAudio completionHandler:^(BOOL ok) {
            (void)ok;
        }];
        return 0;
    }
    dispatch_semaphore_t sem = dispatch_semaphore_create(0);
    __block BOOL granted = NO;
    [AVCaptureDevice requestAccessForMediaType:AVMediaTypeAudio completionHandler:^(BOOL ok) {
        granted = ok;
        dispatch_semaphore_signal(sem);
    }];
    dispatch_semaphore_wait(sem, dispatch_time(DISPATCH_TIME_NOW, (int64_t)(30 * NSEC_PER_SEC)));
    return granted ? 3 : 2;
}

uint64_t cn_system_memory_bytes(void) {
    uint64_t mem = 0;
    size_t size = sizeof(mem);
    if (sysctlbyname("hw.memsize", &mem, &size, NULL, 0) == 0) {
        return mem;
    }
    return 0;
}

char *cn_system_chip_name(void) {
    size_t size = 0;
    if (sysctlbyname("machdep.cpu.brand_string", NULL, &size, NULL, 0) != 0 || size == 0) {
        return strdup("");
    }
    char *buf = (char *)calloc(size + 1, 1);
    if (!buf) {
        return strdup("");
    }
    if (sysctlbyname("machdep.cpu.brand_string", buf, &size, NULL, 0) != 0) {
        free(buf);
        return strdup("");
    }
    return buf;
}
