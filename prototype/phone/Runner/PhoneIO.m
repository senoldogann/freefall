#import "PhoneIO.h"

#import <objc/runtime.h>

static const NSTimeInterval DaemonDeadlineSeconds = 15;
static const NSTimeInterval TapHoldSeconds = 0.02;
static const NSTimeInterval DragSeconds = 0.18;
static const NSTimeInterval DragRestSeconds = 0.12;
/// WebDriverAgent's default. Faster typing loses characters on some phones.
static const unsigned long long TypingCharactersPerSecond = 60;

// Runtime interfaces that ship without headers. Only what is called here is declared.

@interface XCPointerEventPath : NSObject
- (instancetype)initForTouchAtPoint:(CGPoint)point offset:(double)offset;
- (instancetype)initForTextInput;
- (void)liftUpAtOffset:(double)offset;
- (void)moveToPoint:(CGPoint)point atOffset:(double)offset;
- (void)typeText:(NSString *)text
        atOffset:(double)offset
     typingSpeed:(unsigned long long)speed
    shouldRedact:(BOOL)redact;
@end

@interface XCSynthesizedEventRecord : NSObject
- (instancetype)initWithName:(NSString *)name;
- (void)addPointerEventPath:(XCPointerEventPath *)path;
@end

typedef void (^FreefallCompletion)(BOOL succeeded, NSError *_Nullable error);

@protocol FreefallEventSynthesizer <NSObject>
- (id)synthesizeEvent:(XCSynthesizedEventRecord *)record completion:(FreefallCompletion)completion;
@end

@protocol FreefallAccessibility <NSObject>
- (NSArray<NSObject *> *)activeApplications;
- (NSDictionary *)defaultParameters;
- (id)requestSnapshotForElement:(id)element
                     attributes:(NSArray *)attributes
                     parameters:(NSDictionary *)parameters
                          error:(NSError **)error;
- (BOOL)performAction:(id)action onElement:(id)element value:(nullable id)value error:(NSError **)error;
@end

@protocol FreefallSnapshotNode <NSObject>
- (id)accessibilityElement;
@end

@protocol FreefallActionClass <NSObject>
+ (id)incrementActionForPlatform:(long long)platform;
+ (id)decrementActionForPlatform:(long long)platform;
@end

@protocol FreefallApplicationSpecifier <NSObject>
- (NSString *)bundleIdentifier;
@end

@protocol FreefallDaemonSession <NSObject>
- (void)launchApplicationWithPath:(nullable NSString *)path
                         bundleID:(NSString *)bundleID
                        arguments:(NSArray *)arguments
                      environment:(NSDictionary *)environment
                       completion:(FreefallCompletion)completion;
- (void)terminateApplicationWithBundleID:(NSString *)bundleID pid:(int)pid completion:(FreefallCompletion)completion;
- (void)requestApplicationSpecifierForPID:(int)pid
                                    reply:(void (^)(id<FreefallApplicationSpecifier> _Nullable, NSError *_Nullable))reply;
@end

@protocol FreefallDaemonSessionClass <NSObject>
+ (id<FreefallDaemonSession>)sharedSession;
@end

@interface XCUIDevice (Freefall)
- (id<FreefallAccessibility>)accessibilityInterface;
- (id<FreefallEventSynthesizer>)eventSynthesizer;
- (long long)platform;
@end

@interface NSObject (FreefallAccessibilityElement)
- (pid_t)processIdentifier;
@end

/// Runs an asynchronous daemon call and waits for its answer.
static BOOL WaitFor(void (^start)(FreefallCompletion completion), NSError **error) {
  __block BOOL succeeded = NO;
  __block NSError *failure = nil;
  dispatch_semaphore_t done = dispatch_semaphore_create(0);
  start(^(BOOL result, NSError *callError) {
    succeeded = result && callError == nil;
    failure = callError;
    dispatch_semaphore_signal(done);
  });
  BOOL answered = dispatch_semaphore_wait(done, dispatch_time(DISPATCH_TIME_NOW, (int64_t)(DaemonDeadlineSeconds * NSEC_PER_SEC))) == 0;
  if (!succeeded && error != NULL) {
    NSString *reason = answered ? @"testmanagerd answered no without a reason" : @"testmanagerd did not answer in time";
    *error = failure ?: [NSError errorWithDomain:@"Freefall.PhoneIO" code:1 userInfo:@{NSLocalizedDescriptionKey : reason}];
  }
  return succeeded;
}

static BOOL Synthesize(XCPointerEventPath *path, NSString *name, NSError **error) {
  XCSynthesizedEventRecord *record =
      [(XCSynthesizedEventRecord *)[NSClassFromString(@"XCSynthesizedEventRecord") alloc] initWithName:name];
  [record addPointerEventPath:path];
  return WaitFor(^(FreefallCompletion completion) {
    [XCUIDevice.sharedDevice.eventSynthesizer synthesizeEvent:record completion:completion];
  }, error);
}

static id<FreefallDaemonSession> Daemon(void) {
  return [(Class<FreefallDaemonSessionClass>)NSClassFromString(@"XCTRunnerDaemonSession") sharedSession];
}

@implementation PhoneIO

+ (void)prepare {
  static dispatch_once_t once;
  dispatch_once(&once, ^{
    Class process = NSClassFromString(@"XCUIApplicationProcess");
    for (NSString *name in @[
           @"waitForQuiescenceIncludingAnimationsIdle:isPreEvent:",
           @"waitForQuiescenceIncludingAnimationsIdle:usingActivity:isPreEvent:",
         ]) {
      Method method = class_getInstanceMethod(process, NSSelectorFromString(name));
      NSAssert(method != NULL, @"XCUIApplicationProcess no longer has %@; check the Xcode version", name);
      method_setImplementation(method, imp_implementationWithBlock(^(id application){}));
    }
  });
}

+ (BOOL)launchApplication:(NSString *)bundleID error:(NSError **)error {
  return WaitFor(^(FreefallCompletion completion) {
    [Daemon() launchApplicationWithPath:nil bundleID:bundleID arguments:@[] environment:@{} completion:completion];
  }, error);
}

+ (BOOL)terminateApplication:(NSString *)bundleID error:(NSError **)error {
  return WaitFor(^(FreefallCompletion completion) {
    [Daemon() terminateApplicationWithBundleID:bundleID pid:0 completion:completion];
  }, error);
}

+ (NSObject *)frontmostElement {
  return XCUIDevice.sharedDevice.accessibilityInterface.activeApplications.firstObject;
}

+ (NSString *)frontmostBundleID {
  NSObject *front = [self frontmostElement];
  if (front == nil) { return nil; }
  __block NSString *bundleID = nil;
  dispatch_semaphore_t done = dispatch_semaphore_create(0);
  [Daemon() requestApplicationSpecifierForPID:[front processIdentifier]
                                        reply:^(id<FreefallApplicationSpecifier> specifier, NSError *error) {
                                          bundleID = specifier.bundleIdentifier;
                                          dispatch_semaphore_signal(done);
                                        }];
  dispatch_semaphore_wait(done, dispatch_time(DISPATCH_TIME_NOW, (int64_t)(DaemonDeadlineSeconds * NSEC_PER_SEC)));
  return bundleID;
}

+ (id<XCUIElementSnapshot>)snapshotOfElement:(NSObject *)element error:(NSError **)error {
  // XCTest asks for 22 attributes. These are the ones a Node is made of; on an iPhone 17 Pro Max a page of 292
  // elements takes 88 ms instead of 137 ms this way.
  static NSArray *attributes;
  static dispatch_once_t once;
  dispatch_once(&once, ^{
    attributes = @[
      @"XC_kAXXCAttributeElementType", @"XC_kAXXCAttributeElementBaseType", @"XC_kAXXCAttributeAutomationType",
      @"XC_kAXXCAttributeTraits", @"XC_kAXXCAttributeFrame", @"XC_kAXXCAttributeLabel", @"XC_kAXXCAttributeIdentifier",
      @"XC_kAXXCAttributeTruncatedValue", @"XC_kAXXCAttributePlaceholderValue",
    ];
  });
  id<FreefallAccessibility> accessibility = XCUIDevice.sharedDevice.accessibilityInterface;
  id result = [accessibility requestSnapshotForElement:element
                                            attributes:attributes
                                            parameters:[accessibility defaultParameters]
                                                 error:error];
  if (result == nil || [result conformsToProtocol:@protocol(XCUIElementSnapshot)]) { return result; }
  return [result valueForKey:@"_rootElementSnapshot"];
}

+ (BOOL)adjustNode:(id<XCUIElementSnapshot>)node up:(BOOL)up error:(NSError **)error {
  Class<FreefallActionClass> actions = (Class<FreefallActionClass>)NSClassFromString(@"XCUIAccessibilityAction");
  XCUIDevice *device = XCUIDevice.sharedDevice;
  id action = up ? [actions incrementActionForPlatform:device.platform] : [actions decrementActionForPlatform:device.platform];
  return [device.accessibilityInterface performAction:action
                                            onElement:[(id<FreefallSnapshotNode>)node accessibilityElement]
                                                value:nil
                                                error:error];
}

+ (BOOL)tapAtPoint:(CGPoint)point error:(NSError **)error {
  XCPointerEventPath *path =
      [(XCPointerEventPath *)[NSClassFromString(@"XCPointerEventPath") alloc] initForTouchAtPoint:point offset:0];
  [path liftUpAtOffset:TapHoldSeconds];
  return Synthesize(path, @"tap", error);
}

+ (BOOL)dragFromPoint:(CGPoint)start toPoint:(CGPoint)end error:(NSError **)error {
  XCPointerEventPath *path =
      [(XCPointerEventPath *)[NSClassFromString(@"XCPointerEventPath") alloc] initForTouchAtPoint:start offset:0];
  [path moveToPoint:end atOffset:DragSeconds];
  [path liftUpAtOffset:DragSeconds + DragRestSeconds];
  return Synthesize(path, @"drag", error);
}

+ (BOOL)typeText:(NSString *)text error:(NSError **)error {
  XCPointerEventPath *path =
      [(XCPointerEventPath *)[NSClassFromString(@"XCPointerEventPath") alloc] initForTextInput];
  [path typeText:text atOffset:0 typingSpeed:TypingCharactersPerSecond shouldRedact:YES];
  return Synthesize(path, @"type", error);
}

@end
