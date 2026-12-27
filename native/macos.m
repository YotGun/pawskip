#import <Cocoa/Cocoa.h>
#import <CoreAudio/CoreAudio.h>
#import <IOKit/ps/IOPowerSources.h>
#import <QuartzCore/QuartzCore.h>
#import <ServiceManagement/ServiceManagement.h>
#import <dlfcn.h>

typedef struct { const uint8_t *pixels; uint32_t width, height; float x, y; } Frame;
extern int paw_input(int kind, float x, float y);
extern Frame paw_panel(float scale, bool force);
extern Frame paw_play(float scale);
extern Frame paw_ball(float scale);
extern Frame paw_pet(float x, float y, float width, float height, float scale, uint8_t buttons, int look);
extern Frame paw_toy(float scale, bool force);
extern uint32_t paw_watch(uint32_t now, uint32_t flags);
// The same as in src/watch.rs.
enum {Moved=1,Held=2,Visible=4,Arrow=8,Known=16,Cross=32,Busy=64,Keyed=128,Game=256,Away=512};
enum {Show=1,Toy=2,Clear=4,Hold=8};

static const NSSize pageSize = {480, 756};
static int command(int op) { return paw_input(op,0,0); }
// The plain check needs a runtime library that Rust does not link.
static BOOL since(NSInteger major) {
    return [NSProcessInfo.processInfo isOperatingSystemAtLeastVersion:(NSOperatingSystemVersion){major,0,0}];
}
#pragma clang diagnostic ignored "-Wunguarded-availability-new"
static bool paused(void) { return command(10)!=0; }

// WindowServer ordinarily ignores a background application's hide requests.
// Resolve the optional capability at runtime and verify it actually takes effect.
// This property belongs only to this process's display connection.
static BOOL allowBackgroundCursor(void) {
    int (*connection)(void) = dlsym(RTLD_DEFAULT,"CGSMainConnectionID");
    int (*property)(int,int,CFStringRef,CFTypeRef) = dlsym(RTLD_DEFAULT,"CGSSetConnectionProperty");
    if (!connection || !property) return NO;
    int c=connection();
    return property(c,c,CFSTR("SetsCursorInBackground"),kCFBooleanTrue)==0;
}

#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
static BOOL visibleCursor(void) { return CGCursorIsVisible(); }
static NSCursor *systemCursor(void) {
    // Copying the pointer out of the window server is slow, so do it only when
    // its serial number changes. Without that number, copy it every time.
    static int (*serial)(void);
    static dispatch_once_t once;
    static NSCursor *last;
    static int seen;
    dispatch_once(&once,^{serial=dlsym(RTLD_DEFAULT,"CGSCurrentCursorSeed");});
    if (!serial) return NSCursor.currentSystemCursor;
    int now=serial();
    if (!last || now!=seen) {last=NSCursor.currentSystemCursor;seen=now;}
    return last;
}
#pragma clang diagnostic pop

static BOOL matches(NSCursor *c,NSCursor *standard) {
    return c && NSEqualPoints(c.hotSpot,standard.hotSpot) && NSEqualSizes(c.image.size,standard.image.size);
}

static BOOL commonCursor(NSCursor *c) {
    static NSArray<NSCursor*> *common;
    if (!common) common=@[NSCursor.openHandCursor,NSCursor.closedHandCursor,
        NSCursor.resizeLeftRightCursor,NSCursor.resizeUpDownCursor,NSCursor.resizeLeftCursor,
        NSCursor.resizeRightCursor,NSCursor.resizeUpCursor,NSCursor.resizeDownCursor,
        NSCursor.operationNotAllowedCursor,NSCursor.dragCopyCursor,NSCursor.dragLinkCursor,
        NSCursor.contextualMenuCursor];
    // Some of these share a shape with the crosshair, so rule that out first.
    if (matches(c,NSCursor.crosshairCursor)) return NO;
    for (NSCursor *known in common) if (matches(c,known)) return YES;
    return NO;
}

// The arrow with a spinner. It has no public name.
static BOOL busyCursor(NSCursor *c) {
    static NSCursor *busy;
    static dispatch_once_t once;
    dispatch_once(&once,^{
        SEL name=NSSelectorFromString(@"busyButClickableCursor");
        if ([NSCursor respondsToSelector:name]) {
            NSCursor *(*make)(id,SEL)=(void*)[NSCursor methodForSelector:name];
            busy=make(NSCursor.class,name);
        }
    });
    return busy && !matches(busy,NSCursor.arrowCursor) && matches(c,busy);
}
// A press just now that was typing and not a shortcut.
static BOOL justTyped(void) {
    CGEventFlags keys=CGEventSourceFlagsState(kCGEventSourceStateCombinedSessionState);
    return !(keys&kCGEventFlagMaskCommand) &&
        CGEventSourceSecondsSinceLastEventType(kCGEventSourceStateCombinedSessionState,kCGEventKeyDown)<1;
}

// While the toy replaces the arrow, the system calls the pointer hidden no
// matter who hid it. Lifting our own request for a fraction of a millisecond
// tells whether a game hid it too. The arrow is back under cover long before
// the next refresh.
static BOOL hiddenByOthers(void) {
    CGDisplayShowCursor(kCGDirectMainDisplay);
    NSTimeInterval start=CACurrentMediaTime();
    BOOL seen=NO;
    while (!(seen=visibleCursor()) && CACurrentMediaTime()-start<0.006) usleep(150);
    CGDisplayHideCursor(kCGDirectMainDisplay);
    return !seen;
}
static NSTimeInterval quietFor(CGEventType type) {
    return CGEventSourceSecondsSinceLastEventType(kCGEventSourceStateCombinedSessionState,type);
}
// Games by category or from Steam never count as a place to type.
static BOOL gameInFront(void) {
    static pid_t last;
    static BOOL game;
    NSRunningApplication *app=NSWorkspace.sharedWorkspace.frontmostApplication;
    if (!app || app.processIdentifier==last) return game;
    last=app.processIdentifier;
    NSString *kind=app.bundleURL?[[NSBundle bundleWithURL:app.bundleURL] objectForInfoDictionaryKey:@"LSApplicationCategoryType"]:nil;
    return game=[kind containsString:@"games"] ||
        [app.executableURL.path.lowercaseString containsString:@"/steamapps/"];
}
// Walking keys stay down, letters do not.
static BOOL walkingKey(void) {
    static const CGKeyCode keys[]={13,0,1,2};
    for (int i=0;i<4;i++) if (CGEventSourceKeyState(kCGEventSourceStateCombinedSessionState,keys[i])) return YES;
    return NO;
}
static NSTimeInterval mouseQuiet(void) {
    return MIN(quietFor(kCGEventMouseMoved),MIN(quietFor(kCGEventLeftMouseDragged),quietFor(kCGEventRightMouseDragged)));
}

// Starting at login belongs to the system, which also lists it in System
// Settings. macOS 12 has no such service, so it gets a launch agent.
static NSURL *agentFile(void) {
    return [NSURL fileURLWithPath:[@"~/Library/LaunchAgents/io.github.yotgun.pawskip.plist" stringByExpandingTildeInPath]];
}
static BOOL startsAtLogin(void) {
    if (since(13)) return SMAppService.mainAppService.status==SMAppServiceStatusEnabled;
    return [agentFile() checkResourceIsReachableAndReturnError:nil];
}
static void reportStartup(void) {paw_input(18,startsAtLogin(),0);}
static void setStartup(BOOL on) {
    if (since(13)) {
        SMAppService *app=SMAppService.mainAppService;
        NSError *error;
        BOOL done=on?[app registerAndReturnError:&error]:[app unregisterAndReturnError:&error];
        if (!done) NSLog(@"Pawskip: %@",error.localizedDescription);
        // Someone switched it off in System Settings, so only they can allow it.
        if (on && app.status==SMAppServiceStatusRequiresApproval) [SMAppService openSystemSettingsLoginItems];
    } else if (on) {
        NSURL *file=agentFile();
        [NSFileManager.defaultManager createDirectoryAtURL:file.URLByDeletingLastPathComponent
            withIntermediateDirectories:YES attributes:nil error:nil];
        [@{@"Label":@"io.github.yotgun.pawskip",@"RunAtLoad":@YES,
            @"ProgramArguments":@[NSBundle.mainBundle.executablePath,@"--startup"]} writeToURL:file error:nil];
    } else [NSFileManager.defaultManager removeItemAtURL:agentFile() error:nil];
    reportStartup();
}
static BOOL openedByLogin(void) {
    if ([NSProcessInfo.processInfo.arguments containsObject:@"--startup"]) return YES;
    NSAppleEventDescriptor *event=NSAppleEventManager.sharedAppleEventManager.currentAppleEvent;
    return event.eventID==kAEOpenApplication &&
        [event paramDescriptorForKeyword:keyAEPropData].enumCodeValue==keyAELaunchedAsLogInItem;
}

// Reports changes of the main volume and of mute on the current output.
static void watchVolume(void) {
    static AudioObjectID device=kAudioObjectUnknown;
    static AudioObjectPropertyListenerBlock changed;
    static float last=-1;
    const AudioObjectPropertyAddress output={kAudioHardwarePropertyDefaultOutputDevice,
        kAudioObjectPropertyScopeGlobal,kAudioObjectPropertyElementMain};
    static const AudioObjectPropertyAddress watched[]={
        {'vmvc',kAudioObjectPropertyScopeOutput,kAudioObjectPropertyElementMain},
        {kAudioDevicePropertyMute,kAudioObjectPropertyScopeOutput,kAudioObjectPropertyElementMain}};
    float (^level)(void)=^float{
        Float32 volume=0;UInt32 mute=0,size=sizeof volume;
        AudioObjectGetPropertyData(device,&watched[0],0,NULL,&size,&volume);
        size=sizeof mute;
        AudioObjectGetPropertyData(device,&watched[1],0,NULL,&size,&mute);
        return mute?-2:volume;
    };
    if (!changed) {
        changed=^(UInt32 __unused n,const AudioObjectPropertyAddress *__unused a) {
            float now=level();
            if (now!=last) {last=now;command(20);}
        };
        AudioObjectAddPropertyListenerBlock(kAudioObjectSystemObject,&output,dispatch_get_main_queue(),
            ^(UInt32 __unused n,const AudioObjectPropertyAddress *__unused a) {watchVolume();});
    } else for (int i=0;i<2;i++)
        AudioObjectRemovePropertyListenerBlock(device,&watched[i],dispatch_get_main_queue(),changed);
    UInt32 size=sizeof device;
    if (AudioObjectGetPropertyData(kAudioObjectSystemObject,&output,0,NULL,&size,&device)) return;
    last=level();
    for (int i=0;i<2;i++)
        AudioObjectAddPropertyListenerBlock(device,&watched[i],dispatch_get_main_queue(),changed);
}

static void displayLayer(CALayer *layer,Frame f,CGFloat scale) {
    if (!f.pixels) return;
    NSData *copy=[NSData dataWithBytes:f.pixels length:(NSUInteger)f.width*f.height*4];
    CGDataProviderRef data=CGDataProviderCreateWithCFData((__bridge CFDataRef)copy);
    CGColorSpaceRef srgb=CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGImageRef image=CGImageCreate(f.width,f.height,8,32,4*f.width,srgb,
        kCGImageAlphaPremultipliedLast | kCGBitmapByteOrder32Big,data,NULL,false,kCGRenderingIntentDefault);
    [CATransaction begin];
    [CATransaction setDisableActions:YES];
    layer.contentsScale=scale;
    layer.contents=(__bridge id)image;
    [CATransaction commit];
    CGImageRelease(image);
    CGColorSpaceRelease(srgb);
    CGDataProviderRelease(data);
}

static void displayFrame(NSWindow *window,Frame f,CGFloat scale) {
    displayLayer(window.contentView.layer,f,scale);
}

@interface SettingsWindow : NSWindow
@end
@implementation SettingsWindow
- (BOOL)canBecomeKeyWindow { return YES; }
- (BOOL)canBecomeMainWindow { return YES; }
- (void)orderOut:(id)sender {
    [super orderOut:sender];
    self.contentView.layer.contents=nil;
    for (CALayer *part in self.contentView.layer.sublayers) part.contents=nil;
    command(13);
}
@end

@interface Page : NSView
@end
@implementation Page
// The panel leaves the screen while the pet, the Dock icon and the menu bar
// icon stay. Hiding the application hands the keyboard back to the last one.
- (void)hide {[self.window orderOut:nil];[NSApp hide:nil];}
- (void)perform:(int)action {
    if (action==2) [self hide];
    if (action==3) [NSApp terminate:nil];
    if (action==4||action==5) setStartup(action==4);
}
- (BOOL)isFlipped {return YES;}
- (BOOL)acceptsFirstResponder {return YES;}
- (BOOL)acceptsFirstMouse:(NSEvent *)event {return YES;}
- (void)mouse:(NSEvent*)event op:(int)op {
    NSPoint pt=[self convertPoint:event.locationInWindow fromView:nil];
    int action=paw_input(op,pt.x,pt.y);
    if (action==1) [self.window performWindowDragWithEvent:event];
    [self perform:action];
}
- (void)mouseDown:(NSEvent*)event {[self mouse:event op:1];}
- (void)mouseDragged:(NSEvent*)event {[self mouse:event op:0];}
- (void)mouseUp:(NSEvent*)event {[self mouse:event op:2];}
- (void)keyDown:(NSEvent*)event {
    switch (event.keyCode) {
        case 53: [self hide];break;
        case 48: command((event.modifierFlags&NSEventModifierFlagShift)?4:3);break;
        case 36: case 49: [self perform:command(5)];break;
        case 123: case 125: command(6);break;
        case 124: case 126: command(7);break;
        default: [super keyDown:event];
    }
}
- (BOOL)performKeyEquivalent:(NSEvent*)event {
    if (event.modifierFlags&NSEventModifierFlagCommand) {
        if ([event.charactersIgnoringModifiers isEqualToString:@"q"]) {[NSApp terminate:nil];return YES;}
        if ([event.charactersIgnoringModifiers isEqualToString:@"w"]) {[self perform:command(16)];return YES;}
    }
    return [super performKeyEquivalent:event];
}
@end

static void prepare(NSWindow *window) {
    window.releasedWhenClosed=NO;
    window.backgroundColor=NSColor.clearColor;
    window.opaque=NO;
    // The artwork is sRGB. Matching it here leaves color management to the
    // graphics processor instead of converting every frame.
    window.colorSpace=NSColorSpace.sRGBColorSpace;
    window.contentView.layer=[CALayer layer];
    window.contentView.wantsLayer=YES;

    window.contentView.layer.contentsGravity=kCAGravityResize;
    window.animationBehavior=NSWindowAnimationBehaviorNone;
    window.restorable=NO;
}

static NSPanel *overlay(NSInteger level) {
    NSPanel *w=[[NSPanel alloc] initWithContentRect:NSMakeRect(0,0,32,32)
        styleMask:NSWindowStyleMaskBorderless|NSWindowStyleMaskNonactivatingPanel
        backing:NSBackingStoreBuffered defer:NO];
    prepare(w);
    w.hasShadow=NO;
    w.level=level;
    w.ignoresMouseEvents=YES;
    w.hidesOnDeactivate=NO;
    w.canHide=NO;
    w.excludedFromWindowsMenu=YES;
    w.collectionBehavior=NSWindowCollectionBehaviorCanJoinAllSpaces |
        NSWindowCollectionBehaviorStationary | NSWindowCollectionBehaviorFullScreenAuxiliary |
        NSWindowCollectionBehaviorIgnoresCycle;
    return w;
}

@interface PawDelegate : NSObject <NSApplicationDelegate,NSMenuDelegate> {
    NSStatusItem *status;
    NSMenuItem *pauseItem;
    SettingsWindow *page;
    // One clear window covers the display and holds the pet and the toy as
    // layers. Moving a layer is far cheaper than moving a window, and both
    // always reach the screen in the same frame.
    NSPanel *stage;
    CALayer *pet,*toy,*playPet,*playToy;
    NSTimer *timer;
    // Follows the refresh rate of the display under the pointer.
    id link;
    NSScreen *linkScreen;
    BOOL hiding,canHide,suspended,testing,sawCursor,covered;
    uint8_t clicked;
    int missed;
    NSTimeInterval lastPeek,lastStroll,lastFree;
    NSArray *wakers;
    CGFloat lastScale, panelScale;
    NSScreen *previousScreen;
    NSPoint lastMouse;
    NSInteger testTicks;
}
@end

@implementation PawDelegate
- (void)show:(id)sender {
    command(9);
    reportStartup();
    [NSApp activateIgnoringOtherApps:YES];
    [page makeKeyAndOrderFront:nil];
    [page makeFirstResponder:page.contentView];
    panelScale=page.backingScaleFactor;
    [self drawPage:YES];
}
// The still panel is uploaded only when it changes. Its pet and toy are two
// small layers on top.
- (void)drawPage:(BOOL)force {
    [CATransaction begin];
    [CATransaction setDisableActions:YES];
    displayFrame(page,paw_panel(panelScale,force),panelScale);
    Frame f=paw_play(panelScale);
    if (f.pixels) {
        [self place:playPet frame:f];
        [self place:playToy frame:paw_ball(panelScale)];
    }
    [CATransaction commit];
}
- (void)place:(CALayer*)layer frame:(Frame)f {
    displayLayer(layer,f,panelScale);
    if (f.pixels) layer.bounds=CGRectMake(0,0,f.width/panelScale,f.height/panelScale);
    // Art is placed from the top, while plain layers count from the bottom.
    CGFloat top=f.y/panelScale;
    BOOL flipped=page.contentView.layer.contentsAreFlipped;
    layer.position=CGPointMake(f.x/panelScale,flipped?top:pageSize.height-top-layer.bounds.size.height);
}
- (void)toggle:(id)sender {command(8);[self tick];}
- (void)menuWillOpen:(NSMenu*)menu {
    pauseItem.title=paused()?@"Resume":@"Pause";
}
- (BOOL)applicationShouldHandleReopen:(NSApplication *)app hasVisibleWindows:(BOOL)flag {
    [self show:nil];return YES;
}
- (void)applicationDidFinishLaunching:(NSNotification *)note {
    testing=[NSProcessInfo.processInfo.arguments containsObject:@"--smoke-test"];
    canHide=allowBackgroundCursor();
    status=[NSStatusBar.systemStatusBar statusItemWithLength:NSSquareStatusItemLength];
    NSImage *icon=[NSImage imageWithSystemSymbolName:@"pawprint.fill" accessibilityDescription:@"Pawskip"];
    icon.template=YES;
    status.button.image=icon;
    status.button.toolTip=@"Pawskip";
    NSMenu *menu=[[NSMenu alloc] initWithTitle:@"Pawskip"];
    menu.delegate=self;
    [menu addItemWithTitle:@"Open Pawskip" action:@selector(show:) keyEquivalent:@""].target=self;
    pauseItem=[menu addItemWithTitle:@"Pause" action:@selector(toggle:) keyEquivalent:@""];
    pauseItem.target=self;
    [menu addItem:NSMenuItem.separatorItem];
    [menu addItemWithTitle:@"Quit Pawskip" action:@selector(terminate:) keyEquivalent:@"q"].target=NSApp;
    status.menu=menu;
    // A Dock application also owns the menu bar while it is in front.
    NSMenu *bar=[NSMenu new],*own=[NSMenu new];
    [own addItemWithTitle:@"Open Pawskip" action:@selector(show:) keyEquivalent:@"o"].target=self;
    [own addItemWithTitle:@"Hide Pawskip" action:@selector(hide:) keyEquivalent:@"h"].target=NSApp;
    [own addItem:NSMenuItem.separatorItem];
    [own addItemWithTitle:@"Quit Pawskip" action:@selector(terminate:) keyEquivalent:@"q"].target=NSApp;
    [bar addItemWithTitle:@"" action:nil keyEquivalent:@""].submenu=own;
    NSApp.mainMenu=bar;
    page=[[SettingsWindow alloc] initWithContentRect:(NSRect){NSZeroPoint,pageSize}
        styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
    page.title=@"Pawskip";
    page.contentView=[[Page alloc] initWithFrame:(NSRect){NSZeroPoint,pageSize}];
    prepare(page);
    page.hasShadow=YES;
    playPet=[CALayer layer];playToy=[CALayer layer];
    for (CALayer *part in @[playPet,playToy]) {
        part.anchorPoint=CGPointZero;
        [page.contentView.layer addSublayer:part];
    }
    page.collectionBehavior=NSWindowCollectionBehaviorMoveToActiveSpace;
    [page center];
    // Above menus, the Dock, notifications and files on the move, and just
    // below the screen saver.
    stage=overlay(NSScreenSaverWindowLevel-1);
    pet=[CALayer layer];toy=[CALayer layer];
    for (CALayer *part in @[pet,toy]) {
        part.anchorPoint=CGPointZero;
        part.hidden=YES;
        [stage.contentView.layer addSublayer:part];
    }
    NSNotificationCenter *center=NSWorkspace.sharedWorkspace.notificationCenter;
    for (NSNotificationName name in @[NSWorkspaceScreensDidSleepNotification,NSWorkspaceSessionDidResignActiveNotification]) {
        [center addObserver:self selector:@selector(sleep:) name:name object:nil];
    }
    for (NSNotificationName name in @[NSWorkspaceScreensDidWakeNotification,NSWorkspaceSessionDidBecomeActiveNotification]) {
        [center addObserver:self selector:@selector(wake:) name:name object:nil];
    }
    reportStartup();
    [self power];
    [NSNotificationCenter.defaultCenter addObserver:self selector:@selector(power) name:NSProcessInfoPowerStateDidChangeNotification object:nil];
    CFRunLoopSourceRef plug=IOPSCreateLimitedPowerNotification(plugged,(__bridge void*)self);
    if (plug) {CFRunLoopAddSource(CFRunLoopGetMain(),plug,kCFRunLoopCommonModes);CFRelease(plug);}
    if (!testing && !openedByLogin()) [self show:nil];
    else {panelScale=page.backingScaleFactor;[self drawPage:YES];}
    [self schedule:0];
    watchVolume();
    [NSNotificationCenter.defaultCenter addObserver:self selector:@selector(screens:)
        name:NSApplicationDidChangeScreenParametersNotification object:nil];
    // Short taps can start and end between two polls, so listen for them too.
    [NSEvent addGlobalMonitorForEventsMatchingMask:NSEventMaskLeftMouseDown|NSEventMaskRightMouseDown|
        NSEventMaskOtherMouseDown handler:^(NSEvent *e) {
        if (e.buttonNumber>2) return;
        self->clicked|=1<<e.buttonNumber;
        [self tick];
    }];
    [NSEvent addGlobalMonitorForEventsMatchingMask:NSEventMaskScrollWheel handler:^(NSEvent *e) {
        if (!self->stage.visible) return;
        CGFloat y=e.scrollingDeltaY*(e.hasPreciseScrollingDeltas?1:12);
        if (fabs(y)>0.5) paw_input(19,0,y);
    }];
}
- (void)refresh:(id)sender { @autoreleasepool { [self tick]; } }
- (void)screens:(NSNotification*)note {
    // The display that drove the link may be gone.
    [link invalidate];link=nil;previousScreen=nil;
    [self schedule:0.05];
}
// No interval means every refresh of the display.
- (void)schedule:(NSTimeInterval)interval {
    NSScreen *screen=previousScreen?:NSScreen.mainScreen;
    if (since(14)) {
        CADisplayLink *beat=link;
        if (interval==0 && screen) {
            if (!beat || linkScreen!=screen) {
                [beat invalidate];
                link=beat=[screen displayLinkWithTarget:self selector:@selector(refresh:)];
                [beat addToRunLoop:NSRunLoop.mainRunLoop forMode:NSRunLoopCommonModes];
                linkScreen=screen;
            }
            float top=screen.maximumFramesPerSecond, cap=command(23);
            if (cap>0) top=MIN(top,cap);
            if (beat.preferredFrameRateRange.preferred!=top)
                beat.preferredFrameRateRange=CAFrameRateRangeMake(MIN(30,top),top,top);
            beat.paused=NO;
            [timer invalidate];timer=nil;
            return;
        }
        beat.paused=YES;
    }
    int cap=command(23);
    if (interval==0) interval=1./(cap>0?cap:MAX(60,screen.maximumFramesPerSecond));
    if (timer && fabs(timer.timeInterval-interval)<0.0001) return;
    [timer invalidate];
    timer=[NSTimer timerWithTimeInterval:interval repeats:YES block:^(NSTimer *__unused unused) {
        @autoreleasepool { [self tick]; }
    }];
    timer.tolerance=interval*0.15;
    [NSRunLoop.mainRunLoop addTimer:timer forMode:NSRunLoopCommonModes];
}
// A pet in deep sleep only checks now and then, so the mouse has to wake it.
- (void)listen:(BOOL)on {
    if (on==(wakers!=nil)) return;
    if (!on) {
        for (id waker in wakers) [NSEvent removeMonitor:waker];
        wakers=nil;
        return;
    }
    NSEventMask mask=NSEventMaskMouseMoved|NSEventMaskLeftMouseDragged|NSEventMaskRightMouseDragged;
    id away=[NSEvent addGlobalMonitorForEventsMatchingMask:mask handler:^(NSEvent *__unused e) {[self tick];}];
    id here=[NSEvent addLocalMonitorForEventsMatchingMask:mask handler:^(NSEvent *e) {[self tick];return e;}];
    wakers=[NSArray arrayWithObjects:here,away,nil];
}
static void plugged(void *pet) {[(__bridge PawDelegate*)pet power];}
// Laptops on battery get fewer frames, and even fewer in low power mode.
- (void)power {
    BOOL low=NSProcessInfo.processInfo.lowPowerModeEnabled;
    paw_input(22,low?2:IOPSGetTimeRemainingEstimate()!=kIOPSTimeRemainingUnlimited,0);
}
- (void)sleep:(NSNotification*)note {suspended=YES;[self listen:NO];[self clear];[self schedule:0.5];}
- (void)wake:(NSNotification*)note {suspended=NO;[self schedule:0];}
- (void)restore {
    if (hiding) {CGDisplayShowCursor(kCGDirectMainDisplay);hiding=NO;}
    covered=NO;missed=0;
    toy.hidden=YES;
}
- (void)clear {
    [self restore];
    if (!pet.hidden) {pet.hidden=YES;command(12);}
    if (stage.visible) [stage orderOut:nil];
}
- (void)applicationWillTerminate:(NSNotification*)note {[timer invalidate];[self clear];}
- (void)tick {
    // Everything one tick changes reaches the screen together.
    [CATransaction begin];
    [CATransaction setDisableActions:YES];
    [self step];
    [CATransaction commit];
}
- (void)step {
    if (suspended) return;
    NSPoint mouse=NSEvent.mouseLocation;
    BOOL moved=!NSEqualPoints(mouse,lastMouse);
    lastMouse=mouse;
    NSScreen *screen=previousScreen;
    BOOL crossed=NO;
    if (!screen || !NSPointInRect(mouse,screen.frame) || ![NSScreen.screens containsObject:screen]) {
        for (NSScreen *candidate in NSScreen.screens) if (NSPointInRect(mouse,candidate.frame)) {screen=candidate;break;}
        crossed=previousScreen && screen!=previousScreen;
        previousScreen=screen;
    }
    BOOL over=NO;
    if (page.visible) {
        NSPoint local=[page convertPointFromScreen:mouse];
        over=NSPointInRect(mouse,page.frame) && (page.keyWindow ||
            [NSWindow windowNumberAtPoint:mouse belowWindowWithWindowNumber:0]==page.windowNumber);
        paw_input(0,local.x,pageSize.height-local.y);
        CGFloat scale=page.backingScaleFactor;
        BOOL resized=scale!=panelScale;
        panelScale=scale;
        if (page.occlusionState&NSWindowOcclusionStateVisible) [self drawPage:resized];
    }
    if (testing && ++testTicks>15) {
        BOOL shown=stage.visible && !pet.hidden;
        NSLog(@"Pawskip smoke: arrow=%d toy=%d hide=%d",matches(systemCursor(),NSCursor.arrowCursor),!toy.hidden,hiding);
        [self clear];
        NSLog(@"Pawskip smoke: panel=%d pet=%d cursor restored=%d",page.contentView.layer.contents!=nil,shown,!hiding && visibleCursor());
        [NSApp terminate:nil];return;
    }
    BOOL panelRests=!page.visible || command(21);
    if (paused() || over || !screen) {
        [self clear];
        paw_watch(0,Away);
        [self listen:NO];
        [self schedule:page.visible?(!panelRests || moved?0:command(21)>1?0.1:1./30.):0.16];
        return;
    }
    if (crossed) {
        // Take everything off the old display first, or the pet would show up
        // at its old place on the new one until the next refresh.
        pet.hidden=YES;toy.hidden=YES;
        [stage orderOut:nil];
        command(17);
        [self schedule:0];
        return;
    }
    // Poll gently once the pet has dozed off.
    BOOL deep=panelRests && command(15)>1 && !moved;
    [self listen:deep];
    [self schedule:deep?0.25:command(15) && panelRests && !moved?1./30.:0];
    NSRect display=screen.frame;
    CGFloat scale=screen.backingScaleFactor;
    NSCursor *cursor=systemCursor();
    if (cursor) sawCursor=YES;
    if (testing && testTicks>=5 && testTicks<9) cursor=NSCursor.IBeamCursor;
    if (testing && testTicks>=9 && testTicks<12) cursor=NSCursor.crosshairCursor;
    BOOL arrow=matches(cursor,NSCursor.arrowCursor);
    BOOL text=matches(cursor,NSCursor.IBeamCursor)||matches(cursor,NSCursor.IBeamCursorForVerticalLayout);
    BOOL hand=matches(cursor,NSCursor.pointingHandCursor);
    BOOL busy=!arrow && busyCursor(cursor);
    BOOL cross=matches(cursor,NSCursor.crosshairCursor);
    uint8_t now=NSEvent.pressedMouseButtons&7, buttons=now|clicked;
    clicked=0;
    NSTimeInterval time=CACurrentMediaTime();
    // Mouse events without movement mean that the pointer is locked.
    BOOL nudged=!moved && mouseQuiet()<0.05;
    if (!nudged) lastFree=time;
    BOOL locked=time-lastFree>0.15;
    // Pointers vanish after a click or a key. Otherwise a rare look will do.
    BOOL likely=locked || MIN(quietFor(kCGEventLeftMouseDown),quietFor(kCGEventKeyDown))<1.5;
    if (hiding && (covered?moved:missed || time-lastPeek>(likely?0.3:1.5))) {
        // Two looks in a row, since the pointer can be busy changing.
        lastPeek=time;
        missed=hiddenByOthers()?missed+1:0;
        covered=missed>1;
        if (covered) missed=0;
    }
    BOOL visible=cursor && (hiding?!covered:visibleCursor());
    // The system pointer may not be readable at all on some machines.
    if (!sawCursor) visible=hiding?!covered:visibleCursor();
    uint32_t flags=(moved?Moved:0)|(now?Held:0)|(visible?Visible:0)|(arrow?Arrow:0)|(cross?Cross:0)|(busy?Busy:0);
    if (text||hand||busy||!sawCursor||commonCursor(cursor)) flags|=Known;
    if (!visible) {
        if (!walkingKey()) lastStroll=time;
        if (locked || time-lastStroll>0.6 || gameInFront()) flags|=Game;
        if (justTyped()) flags|=Keyed;
    } else lastStroll=time;
    uint32_t answer=paw_watch((uint32_t)(uint64_t)(time*1000),flags);
    // Text, links, resizing, dragging and denied drops keep the exact system
    // pointer while the pet stands clear. Crosshairs, screen capture tools and
    // hidden pointers clear both layers.
    if (!(answer&Show)) {
        [self clear];
        // Leave the machine to the game.
        [self listen:NO];
        if (panelRests) [self schedule:1./15.];
        if (testing && testTicks==9) NSLog(@"Pawskip smoke: crosshair clears overlays=%d",toy.hidden && pet.hidden && !hiding);
        return;
    }
    BOOL hold=(answer&Hold)!=0, clear=(answer&Clear)!=0;
    arrow=(answer&Toy)!=0;
    Frame f=paw_pet(mouse.x-display.origin.x,NSMaxY(display)-mouse.y,display.size.width,
        display.size.height,scale,buttons,(clear?1:0)|(busy?2:0));
    if (f.pixels) {
        displayLayer(pet,f,scale);
        pet.bounds=CGRectMake(0,0,f.width/scale,f.height/scale);
        pet.hidden=NO;
    }
    // A frame without pixels only moves the last drawing.
    if (f.width) {
        pet.position=CGPointMake(round(f.x*scale)/scale,
            display.size.height-(round(f.y*scale)+f.height)/scale);
    }
    if (!hold) {
        if (!arrow || command(11)==5) [self restore];
        else {
            BOOL resized=scale!=lastScale;
            lastScale=scale;
            if (hiding && visibleCursor()) {
                // Another session took over. Balance our hide count first.
                [self restore];
            }
            if (canHide && !hiding) {
                hiding=CGDisplayHideCursor(kCGDirectMainDisplay)==kCGErrorSuccess;
                if (!hiding || visibleCursor()) {[self restore];canHide=NO;}
            }
            Frame t=paw_toy(scale,resized || !toy.contents);
            if (t.pixels) {
                displayLayer(toy,t,scale);
                toy.bounds=CGRectMake(0,0,32,32);
            }
            CGFloat dx=hiding?0:15;
            toy.position=CGPointMake(mouse.x-display.origin.x-16+dx+t.x,mouse.y-display.origin.y-16-dx-t.y);
            toy.hidden=NO;
        }
    }
    if (testing && testTicks==5) NSLog(@"Pawskip smoke: text uses system cursor=%d",!hiding && toy.hidden);
    if (!NSEqualRects(stage.frame,display)) [stage setFrame:display display:NO];
    if (!stage.visible && !(pet.hidden && toy.hidden)) [stage orderFrontRegardless];
}
@end

void paw_run(void) {
    @autoreleasepool {
        NSApplication *app=NSApplication.sharedApplication;
        [app setActivationPolicy:NSApplicationActivationPolicyRegular];
        PawDelegate *delegate=[PawDelegate new];
        app.delegate=delegate;
        [app run];
        (void)delegate;
    }
}
