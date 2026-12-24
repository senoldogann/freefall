#import "PhoneIO.h"

#import <objc/message.h>
#import <objc/runtime.h>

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

@protocol LabEventSynthesizing <NSObject>
- (id)synthesizeEvent:(XCSynthesizedEventRecord *)record
           completion:(void (^)(BOOL succeeded, NSError *_Nullable error))completion;
@end

@protocol LabAccessibilityInterface <NSObject>
- (NSArray *)activeApplications;
- (NSDictionary *)defaultParameters;
- (id)requestSnapshotForElement:(id)element
                     attributes:(NSArray *)attributes
                     parameters:(NSDictionary *)parameters
                          error:(NSError **)error;
- (void)notifyWhenNoAnimationsAreActiveForApplication:(id)application reply:(void (^)(void))reply;
- (BOOL)performAction:(id)action onElement:(id)element value:(nullable id)value error:(NSError **)error;
- (void)notifyWhenEventLoopIsIdleForApplication:(id)application
                                          reply:(void (^)(id _Nullable result, NSError *_Nullable error))reply;
@end

@interface XCUIDevice (Lab)
- (id<LabAccessibilityInterface>)accessibilityInterface;
- (id<LabEventSynthesizing>)eventSynthesizer;
@end

@interface NSObject (LabSnapshotAttributes)
+ (NSArray<NSString *> *)sanitizedElementSnapshotHierarchyAttributesForAttributes:(nullable NSArray *)attributes
                                                                          isMacOS:(BOOL)isMacOS;
- (pid_t)processIdentifier;
@end

@interface XCUIAccessibilityAction : NSObject
- (instancetype)initWithAXAction:(int)action;
@end

@protocol LabSnapshotNode <NSObject>
- (id)accessibilityElement;
@end

/// The AXRuntime number of "activate", also used by Apple's Accessibility Inspector.
static const int LabActivateAction = 2010;

@protocol LabDaemonSession <NSObject>
- (void)launchApplicationWithPath:(nullable NSString *)path
                         bundleID:(NSString *)bundleID
                        arguments:(NSArray *)arguments
                      environment:(NSDictionary *)environment
                       completion:(void (^)(BOOL succeeded, NSError *_Nullable error))completion;
@end

@protocol LabDaemonSessionClass <NSObject>
+ (id<LabDaemonSession>)sharedSession;
@end

@implementation PhoneIO

+ (BOOL)launchApplication:(NSString *)bundleID arguments:(NSArray<NSString *> *)arguments error:(NSError **)error {
  id<LabDaemonSession> session =
      [(Class<LabDaemonSessionClass>)NSClassFromString(@"XCTRunnerDaemonSession") sharedSession];
  __block BOOL launched = NO;
  __block NSError *failure = nil;
  dispatch_semaphore_t done = dispatch_semaphore_create(0);
  [session launchApplicationWithPath:nil
                            bundleID:bundleID
                           arguments:arguments
                         environment:@{}
                          completion:^(BOOL succeeded, NSError *launchError) {
                            launched = succeeded && launchError == nil;
                            failure = launchError;
                            dispatch_semaphore_signal(done);
                          }];
  dispatch_semaphore_wait(done, DISPATCH_TIME_FOREVER);
  if (!launched && error != NULL) { *error = failure; }
  return launched;
}

+ (void)disableIdleWaits {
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

+ (NSArray<NSObject *> *)activeApplicationElements {
  return [XCUIDevice.sharedDevice.accessibilityInterface activeApplications];
}

+ (pid_t)processIdentifierOfElement:(NSObject *)element {
  return [element processIdentifier];
}

+ (NSDictionary<NSString *, id> *)defaultSnapshotParameters {
  return [XCUIDevice.sharedDevice.accessibilityInterface defaultParameters];
}

+ (NSArray<NSString *> *)standardSnapshotAttributes {
  Class snapshotClass = NSClassFromString(@"XCElementSnapshot");
  id names = [snapshotClass sanitizedElementSnapshotHierarchyAttributesForAttributes:nil isMacOS:NO];
  return [names isKindOfClass:NSSet.class] ? [(NSSet *)names allObjects] : names;
}

+ (id<XCUIElementSnapshot>)snapshotOfElement:(NSObject *)element
                                  attributes:(NSArray<NSString *> *)attributes
                                  parameters:(NSDictionary<NSString *, id> *)parameters
                                       error:(NSError **)error {
  id result = [XCUIDevice.sharedDevice.accessibilityInterface requestSnapshotForElement:element
                                                                             attributes:attributes
                                                                             parameters:parameters
                                                                                  error:error];
  if (result == nil || [result conformsToProtocol:@protocol(XCUIElementSnapshot)]) { return result; }
  return [result valueForKey:@"_rootElementSnapshot"];
}

+ (BOOL)sendPath:(XCPointerEventPath *)path name:(NSString *)name error:(NSError **)error {
  XCSynthesizedEventRecord *record =
      [(XCSynthesizedEventRecord *)[NSClassFromString(@"XCSynthesizedEventRecord") alloc] initWithName:name];
  [record addPointerEventPath:path];
  __block NSError *failure = nil;
  __block BOOL succeeded = NO;
  dispatch_semaphore_t done = dispatch_semaphore_create(0);
  [XCUIDevice.sharedDevice.eventSynthesizer synthesizeEvent:record
                                                 completion:^(BOOL result, NSError *_Nullable eventError) {
                                                   succeeded = result && eventError == nil;
                                                   failure = eventError;
                                                   dispatch_semaphore_signal(done);
                                                 }];
  dispatch_semaphore_wait(done, DISPATCH_TIME_FOREVER);
  if (!succeeded && error != NULL) { *error = failure; }
  return succeeded;
}

+ (BOOL)activateNode:(id<XCUIElementSnapshot>)node error:(NSError **)error {
  id action = [(XCUIAccessibilityAction *)[NSClassFromString(@"XCUIAccessibilityAction") alloc]
      initWithAXAction:LabActivateAction];
  id element = [(id<LabSnapshotNode>)node accessibilityElement];
  return [XCUIDevice.sharedDevice.accessibilityInterface performAction:action onElement:element value:nil error:error];
}

+ (BOOL)tapAtPoint:(CGPoint)point holdSeconds:(NSTimeInterval)holdSeconds error:(NSError **)error {
  XCPointerEventPath *path =
      [(XCPointerEventPath *)[NSClassFromString(@"XCPointerEventPath") alloc] initForTouchAtPoint:point offset:0];
  [path liftUpAtOffset:holdSeconds];
  return [self sendPath:path name:@"tap" error:error];
}

+ (BOOL)dragFromPoint:(CGPoint)start
              toPoint:(CGPoint)end
              seconds:(NSTimeInterval)seconds
                error:(NSError **)error {
  XCPointerEventPath *path =
      [(XCPointerEventPath *)[NSClassFromString(@"XCPointerEventPath") alloc] initForTouchAtPoint:start offset:0];
  [path moveToPoint:end atOffset:seconds];
  [path liftUpAtOffset:seconds];
  return [self sendPath:path name:@"drag" error:error];
}

+ (BOOL)typeText:(NSString *)text charactersPerSecond:(NSUInteger)speed error:(NSError **)error {
  XCPointerEventPath *path =
      [(XCPointerEventPath *)[NSClassFromString(@"XCPointerEventPath") alloc] initForTextInput];
  [path typeText:text atOffset:0 typingSpeed:speed shouldRedact:NO];
  return [self sendPath:path name:@"type" error:error];
}

static BOOL LabWait(dispatch_semaphore_t done, NSTimeInterval deadline) {
  return dispatch_semaphore_wait(done, dispatch_time(DISPATCH_TIME_NOW, (int64_t)(deadline * NSEC_PER_SEC))) == 0;
}

+ (BOOL)waitForAnimationsToEndInApplication:(XCUIApplication *)application deadline:(NSTimeInterval)deadline {
  dispatch_semaphore_t done = dispatch_semaphore_create(0);
  [XCUIDevice.sharedDevice.accessibilityInterface
      notifyWhenNoAnimationsAreActiveForApplication:application
                                              reply:^{ dispatch_semaphore_signal(done); }];
  return LabWait(done, deadline);
}

+ (BOOL)waitForIdleEventLoopInApplication:(XCUIApplication *)application deadline:(NSTimeInterval)deadline {
  dispatch_semaphore_t done = dispatch_semaphore_create(0);
  __block BOOL idle = NO;
  [XCUIDevice.sharedDevice.accessibilityInterface
      notifyWhenEventLoopIsIdleForApplication:application
                                        reply:^(id result, NSError *error) {
                                          idle = error == nil;
                                          dispatch_semaphore_signal(done);
                                        }];
  return LabWait(done, deadline) && idle;
}

@end
