// Hands accessibility requests to an iPhone simulator, as the service of an iPhone takes them: eyes <udid>. Each request and each answer is an archive of Apple's own (AXPTranslatorRequest,
// AXPTranslatorResponse) after its length in four bytes, the least first.
#import <Foundation/Foundation.h>
#import <dlfcn.h>
#import <objc/message.h>

@protocol Simulators
+ (id)sharedServiceContextForDeveloperDir:(NSString *)directory error:(NSError **)error;
- (id)defaultDeviceSetWithError:(NSError **)error;
- (NSDictionary *)devicesByUDID;
- (void)sendAccessibilityRequestAsync:(id)request completionQueue:(dispatch_queue_t)queue completionHandler:(void (^)(id))handler;
@end

static NSData *readExactly(NSFileHandle *input, NSUInteger length) {
    NSMutableData *all = [NSMutableData dataWithCapacity:length];
    while (all.length < length) {
        NSData *part = [input readDataUpToLength:length - all.length error:nil];
        if (part.length == 0) return nil;
        [all appendData:part];
    }
    return all;
}

int main(int count, char **arguments) {
    @autoreleasepool {
        if (count != 2) { fprintf(stderr, "usage: eyes <udid of a simulator>\n"); return 2; }
        dlopen("/Library/Developer/PrivateFrameworks/CoreSimulator.framework/CoreSimulator", RTLD_NOW);
        dlopen("/System/Library/PrivateFrameworks/AccessibilityPlatformTranslation.framework/AccessibilityPlatformTranslation", RTLD_NOW);
        NSError *error = nil;
        Class<Simulators> service = (Class<Simulators>)NSClassFromString(@"SimServiceContext");
        id<Simulators> context = [service sharedServiceContextForDeveloperDir:@"/Applications/Xcode.app/Contents/Developer" error:&error];
        id<Simulators> set = [context defaultDeviceSetWithError:&error];
        id<Simulators> device = [set devicesByUDID][[[NSUUID alloc] initWithUUIDString:@(arguments[1])]];
        if (!device) { fprintf(stderr, "no such simulator: %s\n", error.description.UTF8String ?: "not in the usual set"); return 1; }
        NSFileHandle *input = NSFileHandle.fileHandleWithStandardInput, *output = NSFileHandle.fileHandleWithStandardOutput;
        dispatch_queue_t queue = dispatch_queue_create("answers", DISPATCH_QUEUE_SERIAL);
        while (YES) {
            @autoreleasepool {
                uint32_t length = 0, number = 0;
                NSData *head = readExactly(input, 8);
                if (!head) return 0;
                [head getBytes:&number range:NSMakeRange(0, 4)];
                [head getBytes:&length range:NSMakeRange(4, 4)];
                NSData *archive = readExactly(input, length);
                if (!archive) return 0;
                NSKeyedUnarchiver *reader = [[NSKeyedUnarchiver alloc] initForReadingFromData:archive error:&error];
                reader.requiresSecureCoding = NO;
                id request = [reader decodeObjectForKey:NSKeyedArchiveRootObjectKey];
                [device sendAccessibilityRequestAsync:request completionQueue:queue completionHandler:^(id response) {
                    NSData *answer = response ? [NSKeyedArchiver archivedDataWithRootObject:response requiringSecureCoding:NO error:nil] : [NSData data];
                    uint32_t sizes[2] = { number, (uint32_t)answer.length };
                    NSMutableData *all = [NSMutableData dataWithBytes:sizes length:8];
                    [all appendData:answer];
                    [output writeData:all error:nil];
                }];
            }
        }
    }
}
