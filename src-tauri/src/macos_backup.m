#import <AppKit/AppKit.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>

typedef void (*InvisPodBackupCompletion)(void *context, int status);

void invispod_save_encrypted_backup(void *nativeWindow, const char *filename,
                                    const unsigned char *bytes, size_t length,
                                    void *context, InvisPodBackupCompletion completion) {
  NSWindow *window = (__bridge NSWindow *)nativeWindow;
  NSString *suggestedName = [NSString stringWithUTF8String:filename];
  if (window == nil || window.attachedSheet != nil || suggestedName == nil) {
    completion(context, -1);
    return;
  }

  NSData *encrypted = [NSData dataWithBytes:bytes length:length];
  NSSavePanel *panel = [NSSavePanel savePanel];
  panel.title = @"Export encrypted backup";
  panel.nameFieldStringValue = suggestedName;
  panel.allowedContentTypes = @[[UTType typeWithFilenameExtension:@"kpbak"
                                                  conformingToType:UTTypeData]];
  panel.canCreateDirectories = YES;
  panel.extensionHidden = NO;

  [panel beginSheetModalForWindow:window completionHandler:^(NSModalResponse response) {
    if (response != NSModalResponseOK) {
      completion(context, 0);
      return;
    }

    NSURL *target = panel.URL;
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_UTILITY, 0), ^{
      BOOL saved = target != nil &&
          [encrypted writeToURL:target options:NSDataWritingAtomic error:NULL];
      [target stopAccessingSecurityScopedResource];
      completion(context, saved ? 1 : -1);
    });
  }];
}
