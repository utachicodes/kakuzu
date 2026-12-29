#import <AppKit/AppKit.h>
#import <WebKit/WebKit.h>

static NSTask *server;

@interface KakuzuWindow : NSObject <NSApplicationDelegate, WKNavigationDelegate, WKUIDelegate>
@property NSURL *home;
@property WKWebView *web;
@property NSWindow *window;
@property int tries;
@end

@implementation KakuzuWindow
- (BOOL)applicationShouldTerminateAfterLastWindowClosed:(NSApplication *)app { return YES; }
- (void)applicationWillTerminate:(NSNotification *)n { [server terminate]; [server waitUntilExit]; }
- (void)load { [self.web loadRequest:[NSURLRequest requestWithURL:self.home]]; }

// The server may need a moment to start.
- (void)webView:(WKWebView *)w didFailProvisionalNavigation:(WKNavigation *)n withError:(NSError *)e {
    if (self.tries++ < 100) [self performSelector:@selector(load) withObject:nil afterDelay:0.05];
}
// Links to other sites open in the browser.
- (void)webView:(WKWebView *)w decidePolicyForNavigationAction:(WKNavigationAction *)a decisionHandler:(void (^)(WKNavigationActionPolicy))done {
    NSURL *u = a.request.URL;
    BOOL ours = [u.host isEqual:self.home.host] && [u.port isEqual:self.home.port];
    if (!ours && a.navigationType == WKNavigationTypeLinkActivated) { [NSWorkspace.sharedWorkspace openURL:u]; done(WKNavigationActionPolicyCancel); return; }
    done(ours ? WKNavigationActionPolicyAllow : WKNavigationActionPolicyCancel);
}
- (void)webView:(WKWebView *)w runOpenPanelWithParameters:(WKOpenPanelParameters *)p initiatedByFrame:(WKFrameInfo *)f completionHandler:(void (^)(NSArray<NSURL *> *))done {
    NSOpenPanel *panel = NSOpenPanel.openPanel;
    panel.allowsMultipleSelection = p.allowsMultipleSelection;
    [panel beginSheetModalForWindow:self.window completionHandler:^(NSModalResponse r) { done(r == NSModalResponseOK ? panel.URLs : nil); }];
}
- (void)webView:(WKWebView *)w didFinishNavigation:(WKNavigation *)n {
    static BOOL first = YES;
    const char *dir = getenv("WINDOW_TEST");
    if (!dir || !first) return;
    first = NO;
    [self step:0 dir:@(dir)];
}

// Self-test: signs up, saves a note, and takes a picture of each page.
- (void)step:(int)i dir:(NSString *)dir {
    NSArray *steps = @[
        @"location.href='/signup'",
        @"document.querySelector('[name=email]').value='ada@example.com';document.querySelectorAll('[type=password]').forEach(p=>p.value='correct horse battery');document.querySelector('main form,form').requestSubmit()",
        @"location.href='/notes'",
        @"var d=document.querySelector('.kakuzu-page').shadowRoot;d.querySelector('[name=title]').value='From a window';d.querySelector('[name=body]').value='**Saved** in a native window.';d.querySelector('form[action=\"/notes\"]').requestSubmit()",
        @"scrollTo(0,700);document.body.innerText",
    ];
    if (i == (int)steps.count) return;
    [self.web evaluateJavaScript:steps[i] completionHandler:^(id r, NSError *e) {
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC * 3 / 2), dispatch_get_main_queue(), ^{
            fprintf(stderr, "step %d at %s%s\n", i, self.web.URL.absoluteString.UTF8String, e ? e.description.UTF8String : "");
            if (i == 4) fprintf(stderr, "PAGE\n%s\nEND\n", [r description].UTF8String);
            if (getenv("WINDOW_QUIET")) { [self step:i + 1 dir:dir]; return; }
            [self.web takeSnapshotWithConfiguration:nil completionHandler:^(NSImage *im, NSError *e2) {
                NSBitmapImageRep *b = [NSBitmapImageRep imageRepWithData:im.TIFFRepresentation];
                [[b representationUsingType:NSBitmapImageFileTypePNG properties:@{}] writeToFile:[dir stringByAppendingFormat:@"/%d.png", i] atomically:YES];
                [self step:i + 1 dir:dir];
            }];
        });
    }];
}
@end

static NSMenu *submenu(NSMenu *bar, NSString *title) {
    NSMenuItem *item = [bar addItemWithTitle:title action:nil keyEquivalent:@""];
    item.submenu = [[NSMenu alloc] initWithTitle:title];
    return item.submenu;
}

void kakuzu_window_open(const unsigned char *title, size_t title_len, const unsigned char *url, size_t url_len) {
    if (!NSThread.isMainThread) return;
    @autoreleasepool {
        NSString *name = [[NSString alloc] initWithBytes:title length:title_len encoding:NSUTF8StringEncoding];
        NSApplication *app = NSApplication.sharedApplication;
        app.activationPolicy = NSApplicationActivationPolicyRegular;
        static KakuzuWindow *k;
        k = [KakuzuWindow new];
        k.home = [NSURL URLWithString:[[NSString alloc] initWithBytes:url length:url_len encoding:NSUTF8StringEncoding]];
        app.delegate = k;

        server = [NSTask new];
        server.executableURL = NSBundle.mainBundle.executableURL;
        server.arguments = @[@"serve"];
        NSError *e = nil;
        if (![server launchAndReturnError:&e]) { fprintf(stderr, "window: %s\n", e.description.UTF8String); return; }

        NSMenu *bar = [NSMenu new];
        NSMenu *m = submenu(bar, name);
        [m addItemWithTitle:[@"Quit " stringByAppendingString:name] action:@selector(terminate:) keyEquivalent:@"q"];
        m = submenu(bar, @"Edit");
        [m addItemWithTitle:@"Undo" action:@selector(undo:) keyEquivalent:@"z"];
        [m addItemWithTitle:@"Cut" action:@selector(cut:) keyEquivalent:@"x"];
        [m addItemWithTitle:@"Copy" action:@selector(copy:) keyEquivalent:@"c"];
        [m addItemWithTitle:@"Paste" action:@selector(paste:) keyEquivalent:@"v"];
        [m addItemWithTitle:@"Select All" action:@selector(selectAll:) keyEquivalent:@"a"];
        app.mainMenu = bar;

        WKWebViewConfiguration *c = [WKWebViewConfiguration new];
        // The experiment leaves nothing behind on the computer.
        c.websiteDataStore = WKWebsiteDataStore.nonPersistentDataStore;
        // Kakuzu gives WebKit its localhost cookies by this name.
        c.applicationNameForUserAgent = @"Version/27.0 Safari/605.1.15";
        k.web = [[WKWebView alloc] initWithFrame:NSMakeRect(0, 0, 900, 700) configuration:c];
        k.web.navigationDelegate = k;
        k.web.UIDelegate = k;
        k.web.allowsBackForwardNavigationGestures = YES;

        k.window = [[NSWindow alloc] initWithContentRect:k.web.frame styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskClosable | NSWindowStyleMaskMiniaturizable | NSWindowStyleMaskResizable backing:NSBackingStoreBuffered defer:NO];
        k.window.title = name;
        k.window.contentView = k.web;
        [k.window center];
        [k.window makeKeyAndOrderFront:nil];
        [k load];
        [app run];
    }
}
