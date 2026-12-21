#import <AppKit/AppKit.h>

// Sparkle is present only in update-enabled release bundles. Resolve its
// SPUStandardUpdaterController at runtime so Nix builds need no framework.
@protocol LumenUpdater
- (instancetype)initWithStartingUpdater:(BOOL)start
                       updaterDelegate:(id)delegate
                    userDriverDelegate:(id)driver;
- (void)checkForUpdates:(id)sender;
@end

static id<LumenUpdater> controller;

__attribute__((constructor))
static void registerUpdater(void) {
    @autoreleasepool {
        NSBundle *app = NSBundle.mainBundle;
        if (![app objectForInfoDictionaryKey:@"SUPublicEDKey"]) return;

        [NSNotificationCenter.defaultCenter
            addObserverForName:NSApplicationDidFinishLaunchingNotification
                        object:nil queue:nil usingBlock:^(NSNotification *note) {
            NSURL *url = [app.privateFrameworksURL URLByAppendingPathComponent:@"Sparkle.framework"];
            NSBundle *framework = [NSBundle bundleWithURL:url];
            Class updater = [framework classNamed:@"SPUStandardUpdaterController"];
            if (!updater) {
                NSLog(@"Lumen could not load Sparkle");
                return;
            }
            controller = [[updater alloc] initWithStartingUpdater:YES
                                                updaterDelegate:nil userDriverDelegate:nil];
            NSMenu *menu = NSApp.mainMenu.itemArray.firstObject.submenu;
            NSMenuItem *item = [menu insertItemWithTitle:@"Check for Updates…"
                                                  action:@selector(checkForUpdates:)
                                           keyEquivalent:@"" atIndex:MIN(1, menu.numberOfItems)];
            item.target = controller;
        }];
    }
}
