// usage: simbridge <simulator UDID>
//
// Development only: lets the same code that drives an iPhone drive an iOS Simulator. Reads one JSON object per line on
// stdin and answers each with one line on stdout:
//   {"id": 1, "ax": "<base64 archived AXPTranslatorRequest>"}  -> {"id": 1, "ax": "<base64 archived AXPTranslatorResponse>"}
//   {"id": 2, "touch": "down" | "move" | "up", "x": 0..1, "y": 0..1} -> {"id": 2}
//   {"id": 3, "button": "home"}                                      -> {"id": 3}
//   {"id": 4, "open": "<bundle id>"}                                 -> {"id": 4, "pid": 123}
//   {"id": 5, "paste": "<text>"}                                     -> {"id": 5}
//   {"id": 6, "key": <HID usage>, "state": "down" | "up"}            -> {"id": 6}
// A request that fails is answered with {"id": n, "error": "..."}.

#import <AppKit/AppKit.h>
#import <Foundation/Foundation.h>
#import <dlfcn.h>
#import <objc/message.h>

@interface NSObject (Simulator)
+ (id)sharedServiceContextForDeveloperDir:(NSString *)folder error:(NSError **)error;
- (id)defaultDeviceSetWithError:(NSError **)error;
- (NSArray *)devices;
- (NSUUID *)UDID;
- (void)sendAccessibilityRequestAsync:(id)request completionQueue:(dispatch_queue_t)queue completionHandler:(void (^)(id))handler;
- (void)launchApplicationAsyncWithID:(NSString *)bundleID options:(NSDictionary *)options completionQueue:(dispatch_queue_t)queue completionHandler:(void (^)(NSError *, int))handler;
- (id)initWithDevice:(id)device error:(NSError **)error;
- (void)sendWithMessage:(void *)message freeWhenDone:(BOOL)free completionQueue:(dispatch_queue_t)queue completion:(void (^)(NSError *))completion;
@end

typedef void *(*MouseMessage)(CGPoint *, CGPoint *, uint32_t target, int type, CGSize size, uint32_t edge);
typedef void *(*ButtonMessage)(int source, int state, int target);
typedef void *(*KeyMessage)(int usage, int state);

static void answer(NSDictionary *message) {
    NSMutableData *line = [[NSJSONSerialization dataWithJSONObject:message options:0 error:nil] mutableCopy];
    [line appendBytes:"\n" length:1];
    @synchronized(NSFileHandle.fileHandleWithStandardOutput) { [NSFileHandle.fileHandleWithStandardOutput writeData:line]; }
}

static void fail(id identifier, NSString *why) { answer(@{@"id" : identifier ?: @0, @"error" : why ?: @"unknown"}); }

static id deviceWithUDID(NSString *udid) {
    NSError *error;
    NSString *developer = NSProcessInfo.processInfo.environment[@"DEVELOPER_DIR"] ?: @"/Applications/Xcode.app/Contents/Developer";
    id context = [NSClassFromString(@"SimServiceContext") sharedServiceContextForDeveloperDir:developer error:&error];
    for (id device in [[context defaultDeviceSetWithError:&error] devices])
        if ([[device UDID].UUIDString isEqualToString:udid]) return device;
    fprintf(stderr, "no simulator %s: %s\n", udid.UTF8String, error.description.UTF8String ?: "");
    exit(1);
}

int main(int argc, const char **argv) {
    @autoreleasepool {
        if (argc != 2) { fprintf(stderr, "usage: simbridge <simulator UDID>\n"); return 2; }
        dlopen("/Library/Developer/PrivateFrameworks/CoreSimulator.framework/CoreSimulator", RTLD_NOW);
        dlopen("/System/Library/PrivateFrameworks/AccessibilityPlatformTranslation.framework/AccessibilityPlatformTranslation", RTLD_NOW);
        void *kit = dlopen("/Applications/Xcode.app/Contents/SharedFrameworks/SimulatorKit.framework/SimulatorKit", RTLD_NOW);
        if (!kit) fprintf(stderr, "no SimulatorKit: %s\n", dlerror());
        MouseMessage mouse = kit ? (MouseMessage)dlsym(kit, "IndigoHIDMessageForMouseNSEvent") : NULL;
        ButtonMessage button = kit ? (ButtonMessage)dlsym(kit, "IndigoHIDMessageForButton") : NULL;
        KeyMessage key = kit ? (KeyMessage)dlsym(kit, "IndigoHIDMessageForKeyboardArbitrary") : NULL;

        id device = deviceWithUDID(@(argv[1]));
        NSError *error;
        id hid = [[NSClassFromString(@"SimulatorKit.SimDeviceLegacyHIDClient") alloc] initWithDevice:device error:&error];
        if (!hid) fprintf(stderr, "no touch: %s\n", error.description.UTF8String ?: "class missing");
        dispatch_queue_t queue = dispatch_queue_create("simbridge", DISPATCH_QUEUE_CONCURRENT);
        Class request = NSClassFromString(@"AXPTranslatorRequest");

        char *line = NULL;
        size_t capacity = 0;
        while (getline(&line, &capacity, stdin) > 0) { @autoreleasepool {
            NSDictionary *message = [NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:line length:strlen(line)] options:0 error:&error];
            id identifier = message[@"id"];
            void (^sent)(NSError *) = ^(NSError *problem) { problem ? fail(identifier, problem.localizedDescription) : answer(@{@"id" : identifier}); };
            if (message[@"ax"]) {
                NSData *archive = [[NSData alloc] initWithBase64EncodedString:message[@"ax"] options:0];
                NSKeyedUnarchiver *reader = [[NSKeyedUnarchiver alloc] initForReadingFromData:archive error:&error];
                reader.requiresSecureCoding = NO;
                id asked = [reader decodeObjectForKey:NSKeyedArchiveRootObjectKey];
                if (![asked isKindOfClass:request]) { fail(identifier, @"not a request"); continue; }
                [device sendAccessibilityRequestAsync:asked completionQueue:queue completionHandler:^(id response) {
                    NSError *problem;
                    NSData *data = response ? [NSKeyedArchiver archivedDataWithRootObject:response requiringSecureCoding:NO error:&problem] : nil;
                    data ? answer(@{@"id" : identifier, @"ax" : [data base64EncodedStringWithOptions:0]}) : fail(identifier, problem.description ?: @"no response");
                }];
            } else if (message[@"touch"]) {
                NSString *phase = message[@"touch"];
                CGPoint point = CGPointMake([message[@"x"] doubleValue], [message[@"y"] doubleValue]);
                int type = [phase isEqual:@"down"] ? NSEventTypeLeftMouseDown : [phase isEqual:@"up"] ? NSEventTypeLeftMouseUp : NSEventTypeLeftMouseDragged;
                [hid sendWithMessage:mouse(&point, NULL, 0x32, type, CGSizeMake(1, 1), 0) freeWhenDone:YES completionQueue:queue completion:sent];
            } else if (message[@"button"]) {
                [hid sendWithMessage:button(0, 1, 0x33) freeWhenDone:YES completionQueue:queue completion:^(NSError *problem) {}];
                usleep(60000);
                [hid sendWithMessage:button(0, 2, 0x33) freeWhenDone:YES completionQueue:queue completion:sent];
            } else if (message[@"key"]) {
                [hid sendWithMessage:key([message[@"key"] intValue], [message[@"state"] isEqual:@"down"] ? 1 : 2) freeWhenDone:YES completionQueue:queue completion:sent];
            } else if (message[@"open"]) {
                [device launchApplicationAsyncWithID:message[@"open"] options:@{} completionQueue:queue completionHandler:^(NSError *problem, int pid) {
                    problem ? fail(identifier, problem.localizedDescription) : answer(@{@"id" : identifier, @"pid" : @(pid)});
                }];
            } else {
                fail(identifier, @"unknown request");
            }
        } }
    }
    return 0;
}
