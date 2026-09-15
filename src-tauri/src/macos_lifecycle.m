#import <AppKit/AppKit.h>

typedef void (*InvisPodLifecycleCallback)(const char *reason);

static NSMutableArray *InvisPodLifecycleObservers;
static InvisPodLifecycleCallback InvisPodLifecycleHandler;

void invispod_register_macos_lifecycle_observers(InvisPodLifecycleCallback callback) {
  if (InvisPodLifecycleObservers != nil || callback == NULL) {
    return;
  }

  InvisPodLifecycleHandler = callback;
  InvisPodLifecycleObservers = [NSMutableArray array];
  NSNotificationCenter *center = [[NSWorkspace sharedWorkspace] notificationCenter];
  NSArray<NSArray *> *registrations = @[
    @[NSWorkspaceWillSleepNotification, @"Mac is going to sleep."],
    @[NSWorkspaceScreensDidSleepNotification, @"Mac displays went to sleep."],
    @[NSWorkspaceSessionDidResignActiveNotification, @"Mac session became inactive."]
  ];

  for (NSArray *registration in registrations) {
    NSNotificationName name = registration[0];
    NSString *reason = registration[1];
    id observer = [center addObserverForName:name
                                      object:nil
                                       queue:[NSOperationQueue mainQueue]
                                  usingBlock:^(__unused NSNotification *notification) {
      callback(reason.UTF8String);
    }];
    [InvisPodLifecycleObservers addObject:observer];
  }
}

void invispod_trigger_macos_lifecycle_test(void) {
  if (InvisPodLifecycleHandler == NULL) {
    return;
  }
  dispatch_async(dispatch_get_main_queue(), ^{
    InvisPodLifecycleHandler("Synthetic macOS session-lock event received.");
  });
}
