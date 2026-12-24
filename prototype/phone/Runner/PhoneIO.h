#import <CoreGraphics/CoreGraphics.h>
#import <XCTest/XCTest.h>

NS_ASSUME_NONNULL_BEGIN

/// Thin adapter over the private XCUIAutomation runtime, checked against Xcode 27.3. Calls go straight to
/// testmanagerd and skip XCTest's element queries, idle waits and per-app automation sessions, which cost seconds.
@interface PhoneIO : NSObject

/// Turns off XCTest's "wait until idle" around every call; the caller decides when a screen is ready.
+ (void)prepare;

/// Starts an app, or brings it to the front as it was left when it already runs.
+ (BOOL)launchApplication:(NSString *)bundleID error:(NSError **)error;
/// Answers before the app is gone; starting it again right away would reach the dying process.
+ (BOOL)terminateApplication:(NSString *)bundleID error:(NSError **)error;

/// Accessibility root of the application in front. SpringBoard for the Home Screen and for system alerts.
+ (nullable NSObject *)frontmostElement;
/// Bundle identifier of the app in front, asked from the daemon. XCUIApplication keeps the old process of an app
/// that was started again behind its back, so its state cannot be trusted here.
+ (nullable NSString *)frontmostBundleID;

/// One round trip: the whole accessibility tree below an element.
+ (nullable id<XCUIElementSnapshot>)snapshotOfElement:(NSObject *)element error:(NSError **)error;

/// One notch up or down on a wheel, slider or stepper, the way VoiceOver does it.
+ (BOOL)adjustNode:(id<XCUIElementSnapshot>)node up:(BOOL)up error:(NSError **)error;

+ (BOOL)tapAtPoint:(CGPoint)point error:(NSError **)error;
/// The finger rests before it lifts, so the page stops where the drag ends.
+ (BOOL)dragFromPoint:(CGPoint)start toPoint:(CGPoint)end error:(NSError **)error;
+ (BOOL)typeText:(NSString *)text error:(NSError **)error;

@end

NS_ASSUME_NONNULL_END
