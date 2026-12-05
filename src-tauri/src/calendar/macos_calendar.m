#import <Foundation/Foundation.h>
#import <EventKit/EventKit.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

// Status codes returned to Rust:
// 0 = not_determined
// 1 = authorized (full access)
// 2 = denied
// 3 = restricted
// 4 = write_only
static int32_t bf_map_auth_status(EKAuthorizationStatus status) {
    if (@available(macOS 14.0, *)) {
        switch (status) {
            case EKAuthorizationStatusNotDetermined:
                return 0;
            case EKAuthorizationStatusFullAccess:
                return 1;
            case EKAuthorizationStatusDenied:
                return 2;
            case EKAuthorizationStatusRestricted:
                return 3;
            case EKAuthorizationStatusWriteOnly:
                return 4;
            default:
                return 2;
        }
    } else {
        #pragma clang diagnostic push
        #pragma clang diagnostic ignored "-Wdeprecated-declarations"
        switch (status) {
            case EKAuthorizationStatusNotDetermined:
                return 0;
            case EKAuthorizationStatusAuthorized:
                return 1;
            case EKAuthorizationStatusDenied:
                return 2;
            case EKAuthorizationStatusRestricted:
                return 3;
            default:
                return 2;
        }
        #pragma clang diagnostic pop
    }
}

int32_t bf_calendar_auth_status(void) {
    @autoreleasepool {
        EKAuthorizationStatus status = [EKEventStore authorizationStatusForEntityType:EKEntityTypeEvent];
        return bf_map_auth_status(status);
    }
}

int32_t bf_calendar_request_access(void) {
    @autoreleasepool {
        EKAuthorizationStatus current = [EKEventStore authorizationStatusForEntityType:EKEntityTypeEvent];
        int32_t mapped = bf_map_auth_status(current);
        if (mapped == 1 || mapped == 2 || mapped == 3) {
            return mapped;
        }

        __block BOOL grantedResult = NO;
        dispatch_semaphore_t sem = dispatch_semaphore_create(0);

        dispatch_async(dispatch_get_main_queue(), ^{
            EKEventStore *store = [[EKEventStore alloc] init];
            if (@available(macOS 14.0, *)) {
                [store requestFullAccessToEventsWithCompletion:^(BOOL granted, NSError * _Nullable error) {
                    if (error) {
                        NSLog(@"[BranFlow][Calendar] requestFullAccessToEvents error: %@", error.localizedDescription);
                    }
                    grantedResult = granted;
                    dispatch_semaphore_signal(sem);
                }];
            } else {
                #pragma clang diagnostic push
                #pragma clang diagnostic ignored "-Wdeprecated-declarations"
                [store requestAccessToEntityType:EKEntityTypeEvent completion:^(BOOL granted, NSError * _Nullable error) {
                    if (error) {
                        NSLog(@"[BranFlow][Calendar] requestAccessToEntityType error: %@", error.localizedDescription);
                    }
                    grantedResult = granted;
                    dispatch_semaphore_signal(sem);
                }];
                #pragma clang diagnostic pop
            }
        });

        dispatch_time_t timeout = dispatch_time(DISPATCH_TIME_NOW, (int64_t)(30 * NSEC_PER_SEC));
        dispatch_semaphore_wait(sem, timeout);

        if (grantedResult) {
            return 1;
        }
        return bf_calendar_auth_status();
    }
}

char *bf_calendar_fetch_events(double start_epoch, double end_epoch) {
    @autoreleasepool {
        if (bf_calendar_auth_status() != 1) {
            return strdup("[]");
        }

        EKEventStore *store = [[EKEventStore alloc] init];
        NSDate *startDate = [NSDate dateWithTimeIntervalSince1970:start_epoch];
        NSDate *endDate = [NSDate dateWithTimeIntervalSince1970:end_epoch];

        NSPredicate *predicate = [store predicateForEventsWithStartDate:startDate
                                                                endDate:endDate
                                                              calendars:nil];
        NSArray<EKEvent *> *events = [store eventsMatchingPredicate:predicate];

        NSMutableArray<NSDictionary *> *out = [NSMutableArray arrayWithCapacity:events.count];

        for (EKEvent *ev in events) {
            if (!ev || !ev.startDate || !ev.endDate) {
                continue;
            }
            if (ev.status == EKEventStatusCanceled) {
                continue;
            }

            // Skip events explicitly declined by the current user
            BOOL declined = NO;
            NSMutableArray<NSString *> *attendeeNames = [NSMutableArray array];
            if (ev.attendees) {
                for (EKParticipant *p in ev.attendees) {
                    if (p.isCurrentUser) {
                        if (p.participantStatus == EKParticipantStatusDeclined) {
                            declined = YES;
                            break;
                        }
                        continue;
                    }
                    NSString *name = p.name;
                    if (!name || name.length == 0) {
                        NSString *rawUrl = p.URL.absoluteString ?: @"";
                        if ([rawUrl.lowercaseString hasPrefix:@"mailto:"]) {
                            name = [rawUrl substringFromIndex:7];
                        } else {
                            name = rawUrl;
                        }
                    }
                    if (name && name.length > 0 && attendeeNames.count < 12) {
                        [attendeeNames addObject:name];
                    }
                }
            }
            if (declined) {
                continue;
            }

            NSString *evId = ev.eventIdentifier ?: ev.calendarItemIdentifier ?: @"";
            NSString *title = ev.title ?: @"";
            NSString *calName = ev.calendar.title ?: @"";
            NSString *location = ev.location ?: @"";
            NSString *notes = ev.notes ?: @"";
            NSString *urlStr = ev.URL.absoluteString ?: @"";

            NSDictionary *item = @{
                @"id": evId,
                @"title": title,
                @"startEpoch": @((long long)llround([ev.startDate timeIntervalSince1970])),
                @"endEpoch": @((long long)llround([ev.endDate timeIntervalSince1970])),
                @"calendarName": calName,
                @"location": location,
                @"notes": notes,
                @"url": urlStr,
                @"attendees": attendeeNames,
                @"isAllDay": @(ev.isAllDay)
            };
            [out addObject:item];
        }

        NSError *jsonErr = nil;
        NSData *jsonData = [NSJSONSerialization dataWithJSONObject:out options:0 error:&jsonErr];
        if (jsonErr || !jsonData) {
            return strdup("[]");
        }
        NSString *jsonStr = [[NSString alloc] initWithData:jsonData encoding:NSUTF8StringEncoding];
        if (!jsonStr) {
            return strdup("[]");
        }
        return strdup([jsonStr UTF8String]);
    }
}

void bf_calendar_free_string(char *ptr) {
    if (ptr) {
        free(ptr);
    }
}
