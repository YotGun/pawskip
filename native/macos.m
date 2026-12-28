#import <Carbon/Carbon.h>
#import <Cocoa/Cocoa.h>
#import <CoreAudio/CoreAudio.h>
#import <IOKit/ps/IOPowerSources.h>
#import <QuartzCore/QuartzCore.h>
#import <ServiceManagement/ServiceManagement.h>
#import <dlfcn.h>
#import <stdatomic.h>
#import <sys/file.h>

typedef struct { const uint8_t *pixels; uint32_t width, height; float x, y; } Frame;
extern int paw_input(int kind, float x, float y);
extern Frame paw_panel(float scale, bool force);
extern Frame paw_play(float scale);
extern Frame paw_ball(float scale);
extern Frame paw_pet(float x, float y, float width, float height, float scale, uint8_t buttons, int look);
extern Frame paw_toy(float scale, bool force);
extern uint32_t paw_watch(uint32_t now, uint32_t flags);
typedef struct { float x, y, w, h; int role, on, value; const uint8_t *label; uint32_t length; } Part;
extern Part paw_part(uint32_t index);

extern void paw_news(const uint8_t *text, uint32_t length);
// The same as in src/watch.rs.
enum {Moved=1,Held=2,Visible=4,Arrow=8,Known=16,Cross=32,Busy=64,Keyed=128,Game=256,Away=512};
enum {Show=1,Toy=2,Clear=4,Hold=8};
// The switches in src/model.rs that this file has to know.
enum {LeavesFullScreen=5,Shortcut=6};
static NSString *const Identity=@"io.github.yotgun.pawskip";
static NSString *const ShowPanel=@"io.github.yotgun.pawskip.show";

static const NSSize pageSize = {480, 756};
// Below one where the panel would be taller than the display.
static CGFloat fit=1;
static NSSize fitted(void) {return NSMakeSize(round(pageSize.width*fit),round(pageSize.height*fit));}
static int command(int op) { return paw_input(op,0,0); }
// The plain check needs a runtime library that Rust does not link.
static BOOL since(NSInteger major) {
    return [NSProcessInfo.processInfo isOperatingSystemAtLeastVersion:(NSOperatingSystemVersion){major,0,0}];
}
#pragma clang diagnostic ignored "-Wunguarded-availability-new"
static bool paused(void) { return command(10)!=0; }

// Everything below that Apple does not document is looked up while the app
// runs, checked, and has a plain replacement. Without any of it the pet still
// works, and the toy floats next to the usual arrow. Building with the feature
// `public-api` leaves all of it out.
static void *optional(const char *name) {
#ifdef PAW_PUBLIC
    (void)name;return NULL;
#else
    return dlsym(RTLD_DEFAULT,name);
#endif
}
#ifdef PAW_PUBLIC
#define PRIVATE(name) ""
#else
#define PRIVATE(name) name
#endif

// WindowServer ordinarily ignores a background application's hide requests.
// Resolve the optional capability at runtime and verify it actually takes effect.
// This property belongs only to this process's display connection.
static BOOL allowBackgroundCursor(void) {
    int (*connection)(void) = optional(PRIVATE("CGSMainConnectionID"));
    int (*property)(int,int,CFStringRef,CFTypeRef) = optional(PRIVATE("CGSSetConnectionProperty"));
    if (!connection || !property) return NO;
    int c=connection();
    CFStringRef key=CFStringCreateWithCString(NULL,PRIVATE("SetsCursorInBackground"),kCFStringEncodingUTF8);
    BOOL done=property(c,c,key,kCFBooleanTrue)==0;
    CFRelease(key);
    return done;
}

// Deprecated without a successor. If it ever goes away the app still starts,
// and pointers count as visible.
static BOOL visibleCursor(void) {
    static boolean_t (*visible)(void);
    static dispatch_once_t once;
    dispatch_once(&once,^{visible=dlsym(RTLD_DEFAULT,"CGCursorIsVisible");});
    return visible?visible()!=0:YES;
}
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
static NSCursor *systemCursor(void) {
    // Copying the pointer out of the window server is slow, so do it only when
    // its serial number changes. Without that number, twenty times a second
    // have to do.
    static int (*serial)(void);
    static dispatch_once_t once;
    static NSCursor *last;
    static int seen;
    static NSTimeInterval copied;
    dispatch_once(&once,^{serial=optional(PRIVATE("CGSCurrentCursorSeed"));});
    if (![NSCursor respondsToSelector:@selector(currentSystemCursor)]) return nil;
    NSTimeInterval time=CACurrentMediaTime();
    int now=serial?serial():0;
    if (serial?(!last || now!=seen):time-copied>0.05) {
        last=NSCursor.currentSystemCursor;seen=now;copied=time;
    }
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
        SEL name=NSSelectorFromString(@PRIVATE("busyButClickableCursor"));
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
// the next refresh. All of this waits for the window server, so it has its own
// thread and never holds up a frame.
enum {Idle,Looking,SeesPointer,SeesNothing};
static _Atomic int glimpse;
static dispatch_queue_t glimpses(void) {
    static dispatch_queue_t queue;
    static dispatch_once_t once;
    dispatch_once(&once,^{queue=dispatch_queue_create("pawskip.pointer",
        dispatch_queue_attr_make_with_qos_class(DISPATCH_QUEUE_SERIAL,QOS_CLASS_USER_INTERACTIVE,0));});
    return queue;
}
static void lookUnderToy(void) {
    int idle=Idle;
    if (!atomic_compare_exchange_strong(&glimpse,&idle,Looking)) return;
    dispatch_async(glimpses(),^{
        CGDisplayShowCursor(kCGDirectMainDisplay);
        NSTimeInterval start=CACurrentMediaTime();
        BOOL seen=NO;
        while (!(seen=visibleCursor()) && CACurrentMediaTime()-start<0.006) usleep(100);
        CGDisplayHideCursor(kCGDirectMainDisplay);
        atomic_store(&glimpse,seen?SeesPointer:SeesNothing);
    });
}
// Lets a look that is under way finish, so that hiding and showing stay paired.
static void showPointer(void) {
    dispatch_sync(glimpses(),^{CGDisplayShowCursor(kCGDirectMainDisplay);});
    atomic_store(&glimpse,Idle);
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
static BOOL anyKey(const CGKeyCode *keys,int count) {
    for (int i=0;i<count;i++) if (CGEventSourceKeyState(kCGEventSourceStateCombinedSessionState,keys[i])) return YES;
    return NO;
}
// Walking keys stay down, letters do not. These are places on the keyboard and
// not letters, so they are also right for ZQSD, Dvorak and Colemak.
static BOOL walkingKey(void) {
    static const CGKeyCode keys[]={kVK_ANSI_W,kVK_ANSI_A,kVK_ANSI_S,kVK_ANSI_D};
    return anyKey(keys,4);
}
// These move through text as well, so they only count in full screen.
static BOOL arrowKey(void) {
    static const CGKeyCode keys[]={kVK_LeftArrow,kVK_RightArrow,kVK_UpArrow,kVK_DownArrow};
    return anyKey(keys,4);
}
// Whether one app fills the display. A full screen space has no desktop under
// it, and a game without a frame covers the menu bar as well.
static BOOL fullScreen(NSScreen *screen) {
    static NSTimeInterval last;
    static NSScreen *place;
    static BOOL full;
    NSTimeInterval now=CACurrentMediaTime();
    if (screen==place && now-last<0.5) return full;
    last=now;place=screen;
    CGRect area=CGDisplayBounds([screen.deviceDescription[@"NSScreenNumber"] unsignedIntValue]);
    pid_t front=NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier;
    NSArray *windows=CFBridgingRelease(CGWindowListCopyWindowInfo(kCGWindowListOptionOnScreenOnly,kCGNullWindowID));
    if (!windows.count) return full=NO;
    BOOL desktop=NO,cover=NO;
    int below=CGWindowLevelForKey(kCGDesktopIconWindowLevelKey);
    for (NSDictionary *window in windows) {
        CGRect frame;
        if (!CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)window[(id)kCGWindowBounds],&frame)) continue;
        int level=[window[(id)kCGWindowLayer] intValue];
        if (level<=below && CGRectIntersectsRect(CGRectInset(frame,1,1),area)) desktop=YES;
        pid_t owner=[window[(id)kCGWindowOwnerPID] intValue];
        if (level>=0 && owner==front && owner!=getpid() && CGRectContainsRect(CGRectInset(frame,-1,-1),area)) cover=YES;
    }
    return full=!desktop || cover;
}
static NSTimeInterval mouseQuiet(void) {
    return MIN(quietFor(kCGEventMouseMoved),MIN(quietFor(kCGEventLeftMouseDragged),quietFor(kCGEventRightMouseDragged)));
}

// Starting at login belongs to the system, which also lists it in System
// Settings. macOS 12 has no such service, so it gets a launch agent.
static NSURL *agentFile(void) {
    return [NSURL fileURLWithPath:[@"~/Library/LaunchAgents/io.github.yotgun.pawskip.plist" stringByExpandingTildeInPath]];
}
static void writeAgent(void) {
    NSURL *file=agentFile();
    [NSFileManager.defaultManager createDirectoryAtURL:file.URLByDeletingLastPathComponent
        withIntermediateDirectories:YES attributes:nil error:nil];
    [@{@"Label":Identity,@"RunAtLoad":@YES,
        @"ProgramArguments":@[NSBundle.mainBundle.executablePath,@"--startup"]} writeToURL:file error:nil];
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
    } else if (on) writeAgent();
    else [NSFileManager.defaultManager removeItemAtURL:agentFile() error:nil];
    reportStartup();
}
static BOOL openedByLogin(void) {
    if ([NSProcessInfo.processInfo.arguments containsObject:@"--startup"]) return YES;
    NSAppleEventDescriptor *event=NSAppleEventManager.sharedAppleEventManager.currentAppleEvent;
    return event.eventID==kAEOpenApplication &&
        [event paramDescriptorForKeyword:keyAEPropData].enumCodeValue==keyAELaunchedAsLogInItem;
}

// Reports changes of the main volume and of mute on the current output.
static void watchVolume(BOOL on) {
    static AudioObjectID device=kAudioObjectUnknown;
    static AudioObjectPropertyListenerBlock moved;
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
            // Louder, quieter, muted or back again.
            if (now!=last) paw_input(20,now<0?3:last<0?4:now>last?1:2,0);
            last=now;
        };
        moved=^(UInt32 __unused n,const AudioObjectPropertyAddress *__unused a) {watchVolume(YES);};
        AudioObjectAddPropertyListenerBlock(kAudioObjectSystemObject,&output,dispatch_get_main_queue(),moved);
    } else for (int i=0;i<2;i++)
        AudioObjectRemovePropertyListenerBlock(device,&watched[i],dispatch_get_main_queue(),changed);
    if (!on) {
        AudioObjectRemovePropertyListenerBlock(kAudioObjectSystemObject,&output,dispatch_get_main_queue(),moved);
        return;
    }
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

// Asks GitHub for the latest version. Only runs when someone presses the button.
static void findUpdate(void) {
    NSURL *url=[NSURL URLWithString:@"https://api.github.com/repos/YotGun/pawskip/releases/latest"];
    NSURLRequest *request=[NSURLRequest requestWithURL:url cachePolicy:NSURLRequestReloadIgnoringLocalCacheData timeoutInterval:15];
    NSURLSession *session=[NSURLSession sessionWithConfiguration:NSURLSessionConfiguration.ephemeralSessionConfiguration];
    [[session dataTaskWithRequest:request completionHandler:^(NSData *data,NSURLResponse *__unused answer,NSError *error) {
        dispatch_async(dispatch_get_main_queue(),^{
            if (error || !data.length) command(32);
            else paw_news(data.bytes,(uint32_t)MIN(data.length,1u<<20));
        });
    }] resume];
    [session finishTasksAndInvalidate];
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

// One control of the panel for VoiceOver and other assistive programs. The
// drawing has no real buttons, so these stand in for them.
@class Page;
@interface PagePart : NSAccessibilityElement
@property (weak) Page *page;
@property uint32_t index;
@end
@interface Page : NSView {
    NSMutableArray<PagePart*> *parts;
}
- (void)perform:(int)action;
@end
@implementation PagePart
- (Part)part {return paw_part(self.index);}
- (BOOL)isAccessibilityElement {return YES;}
- (id)accessibilityParent {return self.page;}
- (NSAccessibilityRole)accessibilityRole {
    switch ([self part].role) {
        case 1: return NSAccessibilityRadioButtonRole;
        case 2: return NSAccessibilityCheckBoxRole;
        case 3: return NSAccessibilitySliderRole;
        default: return NSAccessibilityButtonRole;
    }
}
- (NSAccessibilitySubrole)accessibilitySubrole {return [self part].role==2?NSAccessibilitySwitchSubrole:nil;}
- (NSString*)accessibilityLabel {
    Part p=[self part];
    return [[NSString alloc] initWithBytes:p.label length:p.length encoding:NSUTF8StringEncoding];
}
- (id)accessibilityValue {
    Part p=[self part];
    return p.role==0?nil:@(p.role==3?p.value:p.on);
}
- (NSRect)accessibilityFrame {
    Part p=[self part];
    return NSAccessibilityFrameInView(self.page,NSMakeRect(p.x*fit,p.y*fit,p.w*fit,p.h*fit));
}
- (BOOL)isAccessibilityEnabled {return YES;}
- (BOOL)isAccessibilityFocused {return command(28)==(int)self.index;}
- (void)setAccessibilityFocused:(BOOL)on {if (on) paw_input(27,self.index,0);}
- (BOOL)accessibilityPerformPress {
    [self.page perform:paw_input(25,self.index,0)];
    NSAccessibilityPostNotification(self.page,NSAccessibilityLayoutChangedNotification);
    return YES;
}
- (BOOL)change:(int)way {
    if ([self part].role!=3) return NO;
    paw_input(26,self.index,way);
    NSAccessibilityPostNotification(self,NSAccessibilityValueChangedNotification);
    return YES;
}
- (BOOL)accessibilityPerformIncrement {return [self change:1];}
- (BOOL)accessibilityPerformDecrement {return [self change:-1];}
@end
@implementation Page
- (BOOL)isAccessibilityElement {return YES;}
- (NSAccessibilityRole)accessibilityRole {return NSAccessibilityGroupRole;}
- (NSString*)accessibilityLabel {return @"Pawskip";}
- (NSArray*)accessibilityChildren {
    if (!parts) parts=[NSMutableArray new];
    uint32_t count=0;
    while (paw_part(count).w>0) if (++count>parts.count) {
        PagePart *part=[PagePart new];
        part.page=self;part.index=count-1;
        [parts addObject:part];
    }
    return [parts subarrayWithRange:NSMakeRange(0,count)];
}
- (id)accessibilityFocusedUIElement {
    int at=command(28);
    NSArray *all=[self accessibilityChildren];
    return at>=0 && at<(int)all.count?all[at]:self;
}
- (id)accessibilityHitTest:(NSPoint)point {
    for (PagePart *part in [self accessibilityChildren]) if (NSPointInRect(point,part.accessibilityFrame)) return part;
    return self;
}
- (void)tellFocus {
    id part=[self accessibilityFocusedUIElement];
    if (part!=self) NSAccessibilityPostNotification(part,NSAccessibilityFocusedUIElementChangedNotification);
}
// The panel leaves the screen while the pet, the Dock icon and the menu bar
// icon stay. Hiding the application hands the keyboard back to the last one.
- (void)hide {[self.window orderOut:nil];[NSApp hide:nil];}
- (void)perform:(int)action {
    if (action==2) [self hide];
    if (action==3) [NSApp terminate:nil];
    if (action==4||action==5) setStartup(action==4);
    if (action==6) findUpdate();
    if (action==7) [NSWorkspace.sharedWorkspace openURL:[NSURL URLWithString:@"https://github.com/YotGun/pawskip/releases/latest"]];
}
- (BOOL)isFlipped {return YES;}
- (BOOL)acceptsFirstResponder {return YES;}
- (BOOL)acceptsFirstMouse:(NSEvent *)event {return YES;}
- (void)mouse:(NSEvent*)event op:(int)op {
    NSPoint pt=[self convertPoint:event.locationInWindow fromView:nil];
    int action=paw_input(op,pt.x/fit,pt.y/fit);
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
        default: [super keyDown:event];return;
    }
    [self tellFocus];
}
- (BOOL)performKeyEquivalent:(NSEvent*)event {
    if (event.modifierFlags&NSEventModifierFlagCommand) {
        // Caps lock makes these capitals.
        NSString *key=event.charactersIgnoringModifiers.lowercaseString;
        if ([key isEqualToString:@"q"]) {[NSApp terminate:nil];return YES;}
        if ([key isEqualToString:@"w"]) {[self perform:command(16)];return YES;}
        if ([key isEqualToString:@"h"] && !(event.modifierFlags&NSEventModifierFlagOption)) {[self hide];return YES;}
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
    // always reach the screen in the same frame. The spare one takes over on
    // the next display, so that nothing blinks on the way.
    NSPanel *stage,*spare,*leaving;
    CALayer *pet,*toy,*playPet,*playToy;
    NSTimer *timer;
    // Follows the refresh rate of the display under the pointer.
    id link;
    NSScreen *linkScreen;
    BOOL hiding,able,canHide,suspended,testing,sawCursor,covered,crossed,hand,reopen;
    uint8_t clicked;
    int missed;
    NSTimeInterval lastPeek,lastStroll,lastFree,lastMove,lastFront,lastFloor,hideAgain,hideWait;
    NSArray *wakers,*monitors;
    EventHotKeyRef shortcut;
    CGFloat lastScale, panelScale;
    NSScreen *previousScreen;
    NSPoint lastMouse;
    NSInteger testTicks;
}
@end

@implementation PawDelegate
// Nothing of the panel exists until someone wants to see it.
- (void)makePage {
    if (page) return;
    page=[[SettingsWindow alloc] initWithContentRect:(NSRect){NSZeroPoint,pageSize}
        styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:YES];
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
}
- (void)show:(id)sender {
    [self makePage];
    if (!page.visible) [self fitPage];
    command(9);
    reportStartup();
    [NSApp activateIgnoringOtherApps:YES];
    [page makeKeyAndOrderFront:nil];
    [page makeFirstResponder:page.contentView];
    panelScale=page.backingScaleFactor*fit;
    [self drawPage:YES];
}
// Large text settings leave little room, and the display that the panel was
// last on may be gone.
- (void)fitPage {
    NSScreen *screen=page.screen?:NSScreen.mainScreen;
    if (!screen) return;
    CGFloat now=MAX(0.5,MIN(1,(NSHeight(screen.visibleFrame)-8)/pageSize.height));
    BOOL seen=NO;
    for (NSScreen *one in NSScreen.screens) seen|=NSIntersectsRect(one.frame,page.frame);
    if (now==fit && seen) return;
    fit=now;
    [page setContentSize:fitted()];
    [page center];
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
    CGFloat pixels=panelScale/fit;
    displayLayer(layer,f,pixels);
    if (f.pixels) layer.bounds=CGRectMake(0,0,f.width/pixels,f.height/pixels);
    // Art is placed from the top, while plain layers count from the bottom.
    CGFloat top=f.y/pixels;
    BOOL flipped=page.contentView.layer.contentsAreFlipped;
    layer.position=CGPointMake(f.x/pixels,flipped?top:fitted().height-top-layer.bounds.size.height);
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
    able=canHide=allowBackgroundCursor();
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
    [own addItemWithTitle:@"Hide Pawskip" action:@selector(hidePanel:) keyEquivalent:@"h"].target=self;
    [own addItem:NSMenuItem.separatorItem];
    [own addItemWithTitle:@"Quit Pawskip" action:@selector(terminate:) keyEquivalent:@"q"].target=NSApp;
    [bar addItemWithTitle:@"" action:nil keyEquivalent:@""].submenu=own;
    NSApp.mainMenu=bar;
    // Above menus, the Dock, notifications and files on the move, and just
    // below the screen saver.
    stage=overlay(NSScreenSaverWindowLevel-1);
    spare=overlay(NSScreenSaverWindowLevel-1);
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
    [center addObserver:self selector:@selector(front:) name:NSWorkspaceDidActivateApplicationNotification object:nil];
    [center addObserver:self selector:@selector(space:) name:NSWorkspaceActiveSpaceDidChangeNotification object:nil];
    [center addObserver:self selector:@selector(wishes) name:NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification object:nil];
    [NSApp addObserver:self forKeyPath:@"effectiveAppearance" options:0 context:NULL];
    [self wishes];
    // The app may have moved since startup was switched on. Newer systems keep
    // track of that by themselves.
    if (!since(13) && startsAtLogin()) writeAgent();
    reportStartup();
    [self power];
    [NSNotificationCenter.defaultCenter addObserver:self selector:@selector(power) name:NSProcessInfoPowerStateDidChangeNotification object:nil];
    CFRunLoopSourceRef plug=IOPSCreateLimitedPowerNotification(plugged,(__bridge void*)self);
    if (plug) {CFRunLoopAddSource(CFRunLoopGetMain(),plug,kCFRunLoopCommonModes);CFRelease(plug);}
    if (!testing && !openedByLogin()) [self show:nil];
    else if (testing) {[self makePage];[self fitPage];panelScale=page.backingScaleFactor*fit;[self drawPage:YES];}
    [self schedule:0];
    watchVolume(YES);
    // Another copy that was started asks this one to show itself.
    [NSDistributedNotificationCenter.defaultCenter addObserver:self selector:@selector(show:) name:ShowPanel object:nil
        suspensionBehavior:NSNotificationSuspensionBehaviorDeliverImmediately];
    const EventTypeSpec press={kEventClassKeyboard,kEventHotKeyPressed};
    InstallApplicationEventHandler(&pressed,1,&press,(__bridge void*)self,NULL);
    [NSNotificationCenter.defaultCenter addObserver:self selector:@selector(screens:)
        name:NSApplicationDidChangeScreenParametersNotification object:nil];
    // Short taps can start and end between two polls, so listen for them too.
    id clicks=[NSEvent addGlobalMonitorForEventsMatchingMask:NSEventMaskLeftMouseDown|NSEventMaskRightMouseDown|
        NSEventMaskOtherMouseDown handler:^(NSEvent *e) {
        if (e.buttonNumber>2) return;
        self->clicked|=1<<e.buttonNumber;
        [self tick];
    }];
    id wheel=[NSEvent addGlobalMonitorForEventsMatchingMask:NSEventMaskScrollWheel handler:^(NSEvent *e) {
        if (!self->stage.visible) return;
        CGFloat x=e.scrollingDeltaX,y=e.scrollingDeltaY;
        // A slow notch of a wheel is a tenth of a line, and still a notch.
        if (!e.hasPreciseScrollingDeltas) {
            x=x?copysign(fmax(fabs(x),1),x)*12:0;
            y=y?copysign(fmax(fabs(y),1),y)*12:0;
        }
        if (fabs(x)>0.5 || fabs(y)>0.5) paw_input(19,x,y);
        // A pet in deep sleep would only notice a moment later.
        if (self->wakers) [self tick];
    }];
    monitors=[NSArray arrayWithObjects:clicks,wheel,nil];
}
static OSStatus pressed(EventHandlerCallRef __unused next,EventRef __unused event,void *pet) {
    [(__bridge PawDelegate*)pet toggle:nil];
    return noErr;
}
// Pauses from every app. Another program may own these keys already, and then
// they stay with it.
- (void)listenForShortcut {
    BOOL want=paw_input(31,Shortcut,0)!=0;
    if (want==(shortcut!=NULL)) return;
    if (shortcut) {UnregisterEventHotKey(shortcut);shortcut=NULL;return;}
    static NSTimeInterval refused=-60;
    if (CACurrentMediaTime()-refused<30) return;
    const EventHotKeyID name={'Paws',1};
    if (RegisterEventHotKey(kVK_ANSI_P,controlKey|optionKey,name,GetApplicationEventTarget(),0,&shortcut)) {
        shortcut=NULL;refused=CACurrentMediaTime();
    }
}
- (void)front:(NSNotification*)note {lastFront=CACurrentMediaTime();}
// The window server says no now and then, for example while Mission Control is
// open. A new space is a good time to ask again.
- (void)space:(NSNotification*)note {hideAgain=0;hideWait=0;lastFront=CACurrentMediaTime();}
- (void)wishes {
    NSWorkspace *all=NSWorkspace.sharedWorkspace;
    NSAppearanceName look=[NSApp.effectiveAppearance bestMatchFromAppearancesWithNames:@[NSAppearanceNameAqua,NSAppearanceNameDarkAqua]];
    paw_input(29,(all.accessibilityDisplayShouldReduceMotion?1:0)|([look isEqualToString:NSAppearanceNameDarkAqua]?2:0)|
        (all.accessibilityDisplayShouldIncreaseContrast?4:0),0);
}
- (void)observeValueForKeyPath:(NSString*)path ofObject:(id)object change:(NSDictionary*)change context:(void*)context {[self wishes];}
- (void)hidePanel:(id)sender {[(Page*)page.contentView hide];}
// The Dock and other apps can hide this one too. That has to free the panel
// like the X does, and bring it back afterwards.
- (void)applicationWillHide:(NSNotification*)note {if (page.visible) {reopen=YES;[page orderOut:nil];}}
- (void)applicationDidUnhide:(NSNotification*)note {if (reopen) [self show:nil];reopen=NO;}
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
- (void)wake:(NSNotification*)note {suspended=NO;hideAgain=0;hideWait=0;[self schedule:0];}
- (void)restore {
    if (hiding) {showPointer();hiding=NO;}
    covered=NO;missed=0;
    toy.hidden=YES;
}
- (void)clear {
    [self restore];
    if (!pet.hidden) {pet.hidden=YES;command(12);}
    if (stage.visible) [stage orderOut:nil];
    [leaving orderOut:nil];leaving=nil;
}
- (void)applicationWillTerminate:(NSNotification*)note {
    suspended=YES;
    [timer invalidate];timer=nil;
    [link invalidate];link=nil;
    [self listen:NO];
    for (id monitor in monitors) [NSEvent removeMonitor:monitor];
    monitors=nil;
    if (shortcut) {UnregisterEventHotKey(shortcut);shortcut=NULL;}
    watchVolume(NO);
    [NSApp removeObserver:self forKeyPath:@"effectiveAppearance"];
    [NSWorkspace.sharedWorkspace.notificationCenter removeObserver:self];
    [NSDistributedNotificationCenter.defaultCenter removeObserver:self];
    [NSNotificationCenter.defaultCenter removeObserver:self];
    [self clear];
}
- (void)tick {
    // Everything one tick changes reaches the screen together.
    [CATransaction begin];
    [CATransaction setDisableActions:YES];
    [self step];
    [CATransaction commit];
    
    [self listenForShortcut];
}
// The pet moves to the window on the new display within one transaction, and
// the empty old window goes away on the next tick.
- (void)crossTo:(NSRect)display {
    [leaving orderOut:nil];
    leaving=stage;stage=spare;spare=leaving;
    [stage setFrame:display display:NO];
    [stage orderFrontRegardless];
    pet.hidden=YES;toy.hidden=YES;
    for (CALayer *part in @[pet,toy]) [stage.contentView.layer addSublayer:part];
    command(17);
}
- (void)step {
    if (suspended) return;
    NSPoint mouse=NSEvent.mouseLocation;
    BOOL moved=!NSEqualPoints(mouse,lastMouse);
    lastMouse=mouse;
    if (leaving) {[leaving orderOut:nil];leaving=nil;}
    NSScreen *screen=previousScreen;
    if (!screen || !NSPointInRect(mouse,screen.frame) || ![NSScreen.screens containsObject:screen]) {
        for (NSScreen *candidate in NSScreen.screens) if (NSPointInRect(mouse,candidate.frame)) {screen=candidate;break;}
        crossed|=previousScreen && screen!=previousScreen;
        previousScreen=screen;
    }
    BOOL over=NO;
    if (page.visible) {
        NSPoint local=[page convertPointFromScreen:mouse];
        over=NSPointInRect(mouse,page.frame) && (page.keyWindow ||
            [NSWindow windowNumberAtPoint:mouse belowWindowWithWindowNumber:0]==page.windowNumber);
        paw_input(0,local.x/fit,(fitted().height-local.y)/fit);
        CGFloat scale=page.backingScaleFactor*fit;
        BOOL resized=scale!=panelScale;
        panelScale=scale;
        if (page.occlusionState&NSWindowOcclusionStateVisible) [self drawPage:resized];
    }
    BOOL press=over && command(24);
    if (press!=hand) {hand=press;[press?NSCursor.pointingHandCursor:NSCursor.arrowCursor set];}
    if (testing && ++testTicks>15) {
        BOOL shown=stage.visible && !pet.hidden;
        NSLog(@"Pawskip smoke: arrow=%d toy=%d hide=%d",matches(systemCursor(),NSCursor.arrowCursor),!toy.hidden,hiding);
        // What VoiceOver gets to read. Pressing anything here would change real
        // settings, so this only looks.
        NSArray<PagePart*> *all=[page.contentView accessibilityChildren];
        int named=0;
        for (PagePart *part in all) named+=part.accessibilityLabel.length>0 && part.accessibilityFrame.size.width>0;
        NSLog(@"Pawskip smoke: controls=%lu named=%d",all.count,named);
        [self clear];
        NSLog(@"Pawskip smoke: panel=%d pet=%d cursor restored=%d",page.contentView.layer.contents!=nil,shown,!hiding && visibleCursor());
        [NSApp terminate:nil];return;
    }
    BOOL panelRests=!page.visible || command(21);
    BOOL away=screen && !testing && paw_input(31,LeavesFullScreen,0) && fullScreen(screen);
    if (paused() || over || !screen || away) {
        clicked=0;
        [self clear];
        paw_watch(0,Away);
        [self listen:NO];
        [self schedule:page.visible?(!panelRests || moved?0:command(21)>1?0.1:1./30.):0.16];
        return;
    }
    NSRect display=screen.frame;
    if (crossed) {crossed=NO;lastFloor=0;[self crossTo:display];}
    // Poll gently once the pet has dozed off.
    BOOL deep=panelRests && command(15)>1 && !moved;
    [self listen:deep];
    [self schedule:deep?0.25:command(15) && panelRests && !moved?1./30.:0];
    CGFloat scale=screen.backingScaleFactor;
    NSCursor *cursor=systemCursor();
    if (cursor) sawCursor=YES;
    if (testing && testTicks>=5 && testTicks<9) cursor=NSCursor.IBeamCursor;
    if (testing && testTicks>=9 && testTicks<12) cursor=NSCursor.crosshairCursor;
    BOOL arrow=matches(cursor,NSCursor.arrowCursor);
    BOOL text=matches(cursor,NSCursor.IBeamCursor)||matches(cursor,NSCursor.IBeamCursorForVerticalLayout);
    BOOL onLink=matches(cursor,NSCursor.pointingHandCursor);
    BOOL busy=!arrow && busyCursor(cursor);
    BOOL cross=matches(cursor,NSCursor.crosshairCursor);
    uint8_t now=NSEvent.pressedMouseButtons&7, buttons=now|clicked;
    clicked=0;
    NSTimeInterval time=CACurrentMediaTime();
    // Mouse events without movement mean that the pointer is locked.
    BOOL nudged=!moved && mouseQuiet()<0.05;
    if (!nudged) lastFree=time;
    BOOL locked=time-lastFree>0.15;
    if (moved) lastMove=time;
    if (time-lastFloor>1) {
        // The upper edge of a Dock at the bottom, for sitting on it.
        lastFloor=time;
        CGFloat dock=NSMinY(screen.visibleFrame)-NSMinY(display);
        paw_input(30,0,dock>8?display.size.height-dock:0);
    }
    int seen=hiding?atomic_load(&glimpse):Idle;
    if (seen>Looking) {
        // Two looks in a row, since the pointer can be busy changing.
        atomic_store(&glimpse,Idle);
        missed=seen==SeesNothing?missed+1:0;
        covered=missed>1;
        if (covered) missed=0;
    } else if (seen==Idle && hiding) {
        // Pointers vanish after a click, a key or a change of apps, or when a
        // game locks them. Videos hide them a while after the last movement.
        // Without any such reason there is hardly anything to look for.
        NSTimeInterval quiet=time-lastMove;
        BOOL likely=MIN(quietFor(kCGEventLeftMouseDown),quietFor(kCGEventKeyDown))<1.5 || time-lastFront<2;
        NSTimeInterval gap=covered?(moved?0.03:1e9):missed?0:locked?0.08:likely?0.25:quiet<1?4:MIN(MAX(1,quiet*0.5),20);
        if (time-lastPeek>=gap) {lastPeek=time;lookUnderToy();}
    }
    BOOL visible=cursor && (hiding?!covered:visibleCursor());
    // The system pointer may not be readable at all on some machines.
    if (!sawCursor) visible=hiding?!covered:visibleCursor();
    uint32_t flags=(moved?Moved:0)|(now?Held:0)|(visible?Visible:0)|(arrow?Arrow:0)|(cross?Cross:0)|(busy?Busy:0);
    if (text||onLink||busy||!sawCursor||commonCursor(cursor)) flags|=Known;
    if (!visible) {
        if (!walkingKey() && !(arrowKey() && fullScreen(screen))) lastStroll=time;
        if (locked || time-lastStroll>0.6 || gameInFront()) flags|=Game;
    } else lastStroll=time;
    BOOL typed=justTyped();
    if (typed && !visible) flags|=Keyed;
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
        display.size.height,scale,buttons,(clear?1:0)|(busy?2:0)|(onLink?4:0)|(typed?8:0));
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
            if (hiding && atomic_load(&glimpse)==Idle && visibleCursor()) {
                // Another session took over. Balance our hide count first.
                [self restore];
            }
            if (able && !canHide && time>=hideAgain) canHide=YES;
            if (canHide && !hiding) {
                hiding=CGDisplayHideCursor(kCGDirectMainDisplay)==kCGErrorSuccess;
                if (!hiding || visibleCursor()) {
                    // Refused. Ask again soon, and then less and less often.
                    [self restore];
                    canHide=NO;
                    hideWait=MIN(60,MAX(0.5,hideWait*2));
                    hideAgain=time+hideWait;
                } else hideWait=0;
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

// Two copies would fight over the pointer. The first one keeps this file locked
// for as long as it runs, however it ends.
static BOOL alreadyRunning(void) {
    NSURL *folder=[NSURL fileURLWithPath:[@"~/Library/Application Support/Pawskip" stringByExpandingTildeInPath]];
    [NSFileManager.defaultManager createDirectoryAtURL:folder withIntermediateDirectories:YES attributes:nil error:nil];
    int file=open([folder URLByAppendingPathComponent:@"running"].fileSystemRepresentation,O_CREAT|O_RDWR|O_CLOEXEC,0600);
    if (file<0) return NO;
    if (flock(file,LOCK_EX|LOCK_NB)==0) return NO;
    BOOL busy=errno==EWOULDBLOCK;
    close(file);
    return busy;
}

void paw_run(void) {
    @autoreleasepool {
        NSArray *arguments=NSProcessInfo.processInfo.arguments;
        if (![arguments containsObject:@"--smoke-test"] && alreadyRunning()) {
            if (![arguments containsObject:@"--startup"])
                [NSDistributedNotificationCenter.defaultCenter postNotificationName:ShowPanel object:nil
                    userInfo:nil deliverImmediately:YES];
            return;
        }
        NSApplication *app=NSApplication.sharedApplication;
        [app setActivationPolicy:NSApplicationActivationPolicyRegular];
        PawDelegate *delegate=[PawDelegate new];
        app.delegate=delegate;
        [app run];
        (void)delegate;
    }
}
