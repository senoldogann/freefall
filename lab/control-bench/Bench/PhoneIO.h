#import <CoreGraphics/CoreGraphics.h>
#import <XCTest/XCTest.h>

NS_ASSUME_NONNULL_BEGIN

/// Thin adapter over the private XCUIAutomation runtime (Xcode 27.3). Every call goes straight to
/// testmanagerd and skips XCTest's element queries and idle waits.
@interface PhoneIO : NSObject

/// Turns off XCTest's built-in "wait until the app is idle" before and after every call. The caller
/// decides when a screen is ready, using the notifications below.
+ (void)disableIdleWaits;

/// Starts an app through the daemon. No XCTest automation session is created in the target.
+ (BOOL)launchApplication:(NSString *)bundleID arguments:(NSArray<NSString *> *)arguments error:(NSError **)error;

/// Accessibility elements of the applications that are currently on screen, frontmost first.
+ (NSArray<NSObject *> *)activeApplicationElements;
+ (pid_t)processIdentifierOfElement:(NSObject *)element;
+ (NSDictionary<NSString *, id> *)defaultSnapshotParameters;
/// Attribute names XCTest itself asks for in a full snapshot.
+ (NSArray<NSString *> *)standardSnapshotAttributes;

/// One round trip: the whole accessibility tree of an application.
+ (nullable id<XCUIElementSnapshot>)snapshotOfElement:(NSObject *)element
                                           attributes:(NSArray<NSString *> *)attributes
                                           parameters:(NSDictionary<NSString *, id> *)parameters
                                                error:(NSError **)error;

/// Activates a control through accessibility, the way VoiceOver does. No touch is synthesized, so nothing
/// can move under the finger.
+ (BOOL)activateNode:(id<XCUIElementSnapshot>)node error:(NSError **)error;
+ (BOOL)tapAtPoint:(CGPoint)point holdSeconds:(NSTimeInterval)holdSeconds error:(NSError **)error;
+ (BOOL)dragFromPoint:(CGPoint)start
              toPoint:(CGPoint)end
              seconds:(NSTimeInterval)seconds
                error:(NSError **)error;
+ (BOOL)typeText:(NSString *)text charactersPerSecond:(NSUInteger)speed error:(NSError **)error;

/// Returns YES when the app reported "no animations active" before the deadline.
+ (BOOL)waitForAnimationsToEndInApplication:(XCUIApplication *)application deadline:(NSTimeInterval)deadline;
/// Returns YES when the app's main run loop went idle before the deadline.
+ (BOOL)waitForIdleEventLoopInApplication:(XCUIApplication *)application deadline:(NSTimeInterval)deadline;

@end

NS_ASSUME_NONNULL_END
