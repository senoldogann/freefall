#import <Foundation/Foundation.h>

/// XCTest films the screen during UI tests and keeps the film when a test does not end by itself, which is how this
/// runner always ends. Both keys are read from the runner's own defaults before the first test starts.
@interface RecordingOff : NSObject
@end

@implementation RecordingOff

+ (void)load {
  [NSUserDefaults.standardUserDefaults registerDefaults:@{
    @"DisableDiagnosticScreenRecordings" : @YES,
    @"DisableDiagnosticScreenshots" : @YES,
  }];
}

@end
