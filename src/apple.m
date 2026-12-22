// Native surface only. Decisions live in Rust. No permission prompts or global input.
#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>
#import <ScreenCaptureKit/ScreenCaptureKit.h>
#import <Vision/Vision.h>
#import <ImageIO/ImageIO.h>
#import <unistd.h>
#import <signal.h>

typedef struct {
    uint32_t wid;
    int32_t pid;
    double x,y,w,h;
} Window;
typedef void (*Report)(void *,const char *,double,double,float);

#ifndef NTE_INSPECT_ONLY
int cancelled(void);
static BOOL isGame(NSRunningApplication *app) {
    return [app.bundleIdentifier isEqualToString:@"com.pwrd.yh.ios"] && !app.terminated;
}
#endif
int permissions(void) {
    @autoreleasepool {
#ifdef NTE_INSPECT_ONLY
        return CGPreflightScreenCaptureAccess();
#else
        return CGPreflightScreenCaptureAccess() | (AXIsProcessTrusted()<<1);
#endif
    }
}
// One GUI job at a time. Set summaries only on the calling worker, never
// from a callback which may arrive after a timeout. No text or pixels persist.
static NSString *summary;
void combat_report(const char *text) {
    summary=[NSString stringWithUTF8String:text];
}
static SCWindow *resolve(BOOL readOnly) {
    dispatch_semaphore_t done=dispatch_semaphore_create(0);
    __block SCWindow *found=nil;
    __block NSString *details=nil;
    NSArray *apps=[NSRunningApplication runningApplicationsWithBundleIdentifier:@"com.pwrd.yh.ios"];
    if(!apps.count){summary=@"未找到运行中的国服《异环》。";return nil;}
    [SCShareableContent getShareableContentExcludingDesktopWindows:YES onScreenWindowsOnly:NO
        completionHandler:^(SCShareableContent *content,NSError *err){
        if(err) details=[NSString stringWithFormat:@"窗口枚举失败 %@ %ld",err.domain,(long)err.code];
        else {
            NSMutableArray *items=[NSMutableArray array];
            NSUInteger count=0;
            for(SCWindow *w in content.windows) {
                SCRunningApplication *owner=w.owningApplication;
                if(!owner) continue;
                BOOL matches=NO;
                for(NSRunningApplication *app in apps) {
                    if(app.processIdentifier==owner.processID){matches=YES;break;}
                }
                if(!matches) continue;
                CGRect r=w.frame;
                if(r.size.width<800 || r.size.height<450) continue;
                [items addObject:[NSString stringWithFormat:@"%.0f×%.0f 层%ld %@",r.size.width,r.size.height,(long)w.windowLayer,w.onScreen?@"可见":@"不可见"]];
                if((!readOnly && !w.onScreen) || w.windowLayer) continue;
                count++;
                found=w;
            }
            if(count!=1) found=nil;
            details=[NSString stringWithFormat:@"游戏进程 %lu，合格窗口 %lu。%@",(unsigned long)apps.count,(unsigned long)count,
                items.count?[items componentsJoinedByString:@"，"]:@"没有至少 800×450 的游戏窗口"];
        }
        dispatch_semaphore_signal(done);
    }];
    if(dispatch_semaphore_wait(done,dispatch_time(DISPATCH_TIME_NOW,6*NSEC_PER_SEC))) {
        summary=@"系统窗口枚举超时。";return nil;
    }
    summary=details;
    return found;
}
static CGImageRef capture(Window *target,BOOL readOnly) CF_RETURNS_RETAINED {
    if(!CGPreflightScreenCaptureAccess()){summary=@"系统未授予录屏权限。";return NULL;}
    SCWindow *w=resolve(readOnly);
    if(!w) return NULL;
    CGRect r=w.frame;
    if(!w.onScreen) {
        if(!readOnly)return NULL;
        // No usable event target, even if the window becomes visible later.
        *target=(Window){0};
        summary=[summary stringByAppendingString:@" 后台画面可能停留在旧帧，仅供诊断。"];
    } else {
        *target=(Window){w.windowID,w.owningApplication.processID,r.origin.x,r.origin.y,r.size.width,r.size.height};
    }
    SCContentFilter *filter=[[SCContentFilter alloc] initWithDesktopIndependentWindow:w];
    SCStreamConfiguration *cfg=[SCStreamConfiguration new];
    cfg.showsCursor=NO;
    cfg.ignoreShadowsSingleWindow=YES;
    cfg.width=1920;
    cfg.height=lround(1920*r.size.height/r.size.width);
    if(cfg.height<800 || cfg.height>1500){
        summary=[summary stringByAppendingString:@" 窗口比例不支持。"];return NULL;
    }
    dispatch_semaphore_t done=dispatch_semaphore_create(0);
    __block id frame=nil;
    __block NSError *failure=nil;
    [SCScreenshotManager captureImageWithFilter:filter configuration:cfg completionHandler:^(CGImageRef image,NSError *error){
        failure=error;
        if(!error && image) frame=(__bridge id)image;
        dispatch_semaphore_signal(done);
    }];
    if(dispatch_semaphore_wait(done,dispatch_time(DISPATCH_TIME_NOW,4*NSEC_PER_SEC))){
        summary=[summary stringByAppendingString:@" 截图超时。"];return NULL;
    }
    if(!frame){
        summary=[summary stringByAppendingFormat:@" 截图失败 %@ %ld",failure.domain,(long)failure.code];return NULL;
    }
    return CGImageRetain((__bridge CGImageRef)frame);
}
int observe(const char *path,int readOnly,Window *target,uint8_t *pixels,Report report,void *ctx) {
    @autoreleasepool {
        CGImageRef image=NULL;
        if(path) {
            NSURL *url=[NSURL fileURLWithPath:[NSString stringWithUTF8String:path]];
            CGImageSourceRef src=CGImageSourceCreateWithURL((__bridge CFURLRef)url,NULL);
            if(src) {image=CGImageSourceCreateImageAtIndex(src,0,NULL);CFRelease(src);}
        } else image=capture(target,readOnly!=0);
        if(!image) return -1;
        size_t width=CGImageGetWidth(image),height=CGImageGetHeight(image);
        if(width<800 || height<450 || width>8192 || height>8192){CGImageRelease(image);return -2;}
        CGColorSpaceRef rgb=CGColorSpaceCreateDeviceRGB();
        CGContextRef canvas=CGBitmapContextCreate(pixels,1280,720,8,1280*4,rgb,kCGImageAlphaPremultipliedLast|kCGBitmapByteOrder32Big);
        CGColorSpaceRelease(rgb);
        if(!canvas){CGImageRelease(image);return -3;}
        CGContextDrawImage(canvas,CGRectMake(0,0,1280,720),image);
        CGContextRelease(canvas);
        if(!path){
            uint8_t lo=255,hi=0;
            for(int i=0;i<1280*720;i+=31){
                uint8_t v=pixels[i*4+1];
                lo=MIN(lo,v);hi=MAX(hi,v);
            }
            summary=[summary stringByAppendingFormat:@" 截图 %zu×%zu，亮度跨度 %d。",width,height,hi-lo];
            if(hi-lo<8){CGImageRelease(image);summary=[summary stringByAppendingString:@" 疑似空帧，已停止。"];return -5;}
        }
        if(!report) {
            CGImageRelease(image);
            return path && readOnly ? 0 : -1;
        }
        VNRecognizeTextRequest *request=[VNRecognizeTextRequest new];
        request.recognitionLanguages=@[@"zh-Hans",@"en-US"];
        request.recognitionLevel=VNRequestTextRecognitionLevelAccurate;
        request.usesLanguageCorrection=NO;
        request.minimumTextHeight=0.006;
        VNImageRequestHandler *handler=[[VNImageRequestHandler alloc] initWithCGImage:image options:@{}];
        CGImageRelease(image);
        NSError *ocrError=nil;
        if(![handler performRequests:@[request] error:&ocrError]){
            if(!path)summary=[summary stringByAppendingFormat:@" OCR 失败 %@ %ld。",ocrError.domain ?: @"Vision",(long)ocrError.code];
            return 1;
        }
        if(!path)summary=[summary stringByAppendingFormat:@" OCR %lu 行。",(unsigned long)request.results.count];
        for(VNRecognizedTextObservation *line in request.results) {
            VNRecognizedText *text=[line topCandidates:1].firstObject;
            if(text && text.string.length) report(ctx,text.string.UTF8String,CGRectGetMidX(line.boundingBox),1-CGRectGetMidY(line.boundingBox),text.confidence);
        }
        return 0;
    }
}
#ifdef NTE_INSPECT_ONLY
int send_action(Window w,double x,double y,int key,int background,uint32_t hold) {
    (void)w;(void)x;(void)y;(void)key;(void)background;(void)hold;
    return 0;
}
#else
static BOOL valid(Window w,int background) {
    if(!w.wid || w.pid<=0) return NO;
    NSRunningApplication *app=[NSRunningApplication runningApplicationWithProcessIdentifier:w.pid];
    if(!isGame(app)||(!background && !app.active)||!AXIsProcessTrusted()) return NO;
    NSArray *windows=CFBridgingRelease(CGWindowListCopyWindowInfo(kCGWindowListOptionIncludingWindow,w.wid));
    NSDictionary *info=windows.firstObject;
    CGRect frame;
    if(![info[(id)kCGWindowIsOnscreen] boolValue]||[info[(id)kCGWindowOwnerPID] intValue]!=w.pid||
       !CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)info[(id)kCGWindowBounds],&frame)) return NO;
    return CGRectEqualToRect(frame,CGRectMake(w.x,w.y,w.w,w.h));
}
// -2 = middle click, -1 = left click. Only post to the verified PID, never to the global HID stream.
int send_action(Window w,double x,double y,int key,int background,uint32_t hold) {
    @autoreleasepool {
        if(!valid(w,background)) return 0;
        CGPoint p=CGPointMake(w.x+x*w.w,w.y+y*w.h);
        CGEventRef down=NULL,up=NULL;
        if(key==-2) {
            down=CGEventCreateMouseEvent(NULL,kCGEventOtherMouseDown,p,kCGMouseButtonCenter);
            up=CGEventCreateMouseEvent(NULL,kCGEventOtherMouseUp,p,kCGMouseButtonCenter);
        } else if(key==-1) {
            down=CGEventCreateMouseEvent(NULL,kCGEventLeftMouseDown,p,kCGMouseButtonLeft);
            up=CGEventCreateMouseEvent(NULL,kCGEventLeftMouseUp,p,kCGMouseButtonLeft);
        } else if(key>=0) {
            down=CGEventCreateKeyboardEvent(NULL,key,true);
            up=CGEventCreateKeyboardEvent(NULL,key,false);
        }
        if(cancelled() || !valid(w,background) || !down||!up){if(down) CFRelease(down); if(up) CFRelease(up);return 0;}
        CGEventSetFlags(down,0);CGEventSetFlags(up,0);
        CGEventPostToPid(w.pid,down);
        for(uint32_t n=MIN(hold,200u);n&&!cancelled();){
            uint32_t step=MIN(n,5u);usleep(step*1000);n-=step;
        }
        CGEventPostToPid(w.pid,up);
        CFRelease(down); CFRelease(up);
        return 1;
    }
}

#endif
// Only the standalone application can ask for system grants.
#import <stdatomic.h>
extern int start_task(int mode);
static atomic_bool stopFlag=false;
static volatile sig_atomic_t interrupted;
static void requestStop(int sig) {(void)sig;interrupted=1;}
void handle_interrupts(void) {
    signal(SIGINT,requestStop);
    signal(SIGTERM,requestStop);
}
int cancelled(void) {return interrupted || atomic_load(&stopFlag);}
@interface NTEControl:NSObject
@property BOOL running;
@end
@implementation NTEControl
-(void)stop:(id)sender {
    (void)sender;
    atomic_store(&stopFlag,true);
    [NSApp stopModal];
}
-(void)runTask:(int)mode {
    atomic_store(&stopFlag,false);
    summary=nil;
    self.running=YES;
    NSAlert *progress=[NSAlert new];
    progress.messageText=@"NTE Mac · 实验模式";
    progress.informativeText=mode?@"正在检查游戏窗口，最多运行 30 秒。":@"正在只读识别游戏窗口。";
    if(mode==15)progress.informativeText=@"正在只读采样战斗画面，10 秒后显示报告。";
    NSButton *stop=[progress addButtonWithTitle:@"停止"];
    stop.target=self;
    stop.action=@selector(stop:);
    __block int status=-1;
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED,0),^{
        status=start_task(mode);
        dispatch_async(dispatch_get_main_queue(),^{
            self.running=NO;
            if(status==27) {
                progress.informativeText=@"战斗诊断报告 · 只读";
                if(!cancelled())[NSApp stopModal];
                return;
            }
            if(cancelled())return;
            [NSApp stopModal];
            NSDictionary *labels=@{@10:@"活跃度页",@11:@"检测到可领任务",@12:@"检测到候选宝箱",@13:@"检测到邮件领取按钮",@14:@"检测到战斗，未确认锁敌",@15:@"未识别到可执行场景",@16:@"游戏入口，未操作",@17:@"当前页面已停止操作",@18:@"剧情对话",@19:@"地图传送",@20:@"喷泉签到",@21:@"环期领取",@22:@"钓鱼",@23:@"渔获大作战",@24:@"识别到其他任务面板，未执行",@25:@"检测到战斗和锁定标记",@26:@"未能确认锁敌，已停止。请检查中键绑定和游戏画面。"};
            if(!mode && status>100 && status<=131) {
                NSMutableArray *marks=[NSMutableArray array];
                for(int i=0;i<5;i++) if((status-100)&(1<<i)) [marks addObject:@((i+1)*20).stringValue];
                progress.informativeText=[NSString stringWithFormat:@"检测到活跃度 %@ 的已领取标记",[marks componentsJoinedByString:@"、"]];
                return;
            }
            progress.informativeText=labels[@(status)] ?: (status<0?@"已停止。请检查游戏窗口、识别权限或画面变化。":@"已停止。请在游戏内核实进度，发送输入不代表领取成功。");
        });
    });
    [progress runModal];
    atomic_store(&stopFlag,true);
    while(self.running) [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.05]];
    if(![progress.informativeText hasPrefix:@"正在"]){
        NSAlert *result=[NSAlert new];
        result.messageText=progress.informativeText;
        result.informativeText=summary ?: @"";
        if(!mode && status<0) result.messageText=@"只读检测已停止";
        [result runModal];
    }
}
@end
#ifndef NTE_INSPECT_ONLY
static void menu(void){
    NSAlert *panel=[NSAlert new];
    panel.messageText=@"NTE Mac · Alpha";
    panel.informativeText=@"屏幕录制、辅助功能均已通过。可从大世界开始导航，其余模式请先打开对应页面。除只读识别和战斗诊断外均会尝试向异环发送输入，最长 30 秒。存在误操作和账号风险。";
    NSPopUpButton *menu=[[NSPopUpButton alloc] initWithFrame:NSMakeRect(0,0,280,28) pullsDown:NO];
    [menu addItemsWithTitles:@[@"只读识别",@"领取当前页活跃奖励",@"领取全部邮件附件",@"战斗普攻",@"跳过当前对话",@"传送至选中地点",@"喷泉签到选项",@"环期任务领取",@"钓鱼一轮（实验）",@"渔获大作战（实验）",@"单角色战斗 · 技能冷却识别",@"从大世界打开活跃度并领取",@"从大世界打开邮件并领取",@"从大世界打开环期任务并领取",@"战斗 · 自动锁敌与技能（实验）",@"战斗诊断 · 只读 10 秒"]];
    panel.accessoryView=menu;
    [panel addButtonWithTitle:@"运行所选任务"];
    [panel addButtonWithTitle:@"退出"];
    if([panel runModal]==NSAlertFirstButtonReturn) [[NTEControl new] runTask:(int)menu.indexOfSelectedItem];
}

static void showPermissions(void) {
    int mask=permissions();
    NSAlert *info=[NSAlert new];
    info.messageText=@"NTE Mac · 权限检查";
    info.informativeText=[NSString stringWithFormat:
        @"屏幕录制　%@\n辅助功能　%@\n\n屏幕录制用于识别异环窗口，辅助功能用于发送按键和点击。系统授权的范围可能覆盖其他应用。此处不会启动游戏或发送输入。\n\n授权后请退出并重新打开本应用检查状态。",
        (mask&1)?@"已通过":@"未通过",(mask&2)?@"已通过":@"未通过"];
    if(mask!=3) [info addButtonWithTitle:@"申请缺少的权限"];
    [info addButtonWithTitle:@"关闭"];
    if([info runModal]==NSAlertFirstButtonReturn && mask!=3){
        if(!(mask&1)) CGRequestScreenCaptureAccess();
        if(!(mask&2)) AXIsProcessTrustedWithOptions((__bridge CFDictionaryRef)@{(__bridge NSString *)kAXTrustedCheckOptionPrompt:@YES});
    }
}
#else
// Query geometry only for the target PID. Never collect window titles.
static NSString *gameGeometry(void) {
    NSArray *apps=[NSRunningApplication runningApplicationsWithBundleIdentifier:@"com.pwrd.yh.ios"];
    if(!apps.count) return @"国服《异环》未运行。";
    NSMutableArray *sizes=[NSMutableArray array];
    NSArray *list=CFBridgingRelease(CGWindowListCopyWindowInfo(kCGWindowListOptionAll,kCGNullWindowID));
    for(NSRunningApplication *app in apps) {
        for(NSDictionary *info in list) {
            if([info[(id)kCGWindowOwnerPID] intValue]!=app.processIdentifier)continue;
            CGRect rect;
            if(!CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)info[(id)kCGWindowBounds],&rect))continue;
            if(rect.size.width<800 || rect.size.height<450)continue;
            [sizes addObject:[NSString stringWithFormat:@"%.0f×%.0f 层%d %@",rect.size.width,rect.size.height,
                [info[(id)kCGWindowLayer] intValue],[info[(id)kCGWindowIsOnscreen] boolValue]?@"可见":@"不可见"]];
        }
    }
    return [NSString stringWithFormat:@"游戏进程 %lu，窗口 %@。",(unsigned long)apps.count,
        sizes.count?[sizes componentsJoinedByString:@"，"]:@"未找到"];
}
#endif
int app_panel(void) {
    @autoreleasepool {
#ifdef NTE_INSPECT_ONLY
        NSString *identifier=@"io.github.nanhudev.nte-mac.inspect";
#else
        NSString *identifier=@"io.github.nanhudev.nte-mac";
#endif
        if(![NSBundle.mainBundle.bundleIdentifier isEqualToString:identifier])return 0;
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyRegular];
        [NSApp finishLaunching];
        [NSApp activate];
        int mask=permissions();
#ifdef NTE_INSPECT_ONLY
        NSAlert *panel=[NSAlert new];
        panel.messageText=@"NTE Mac 只读诊断";
        panel.informativeText=[NSString stringWithFormat:@"%@\n录屏权限%@。仅识别游戏，不保存画面，不操作游戏。",gameGeometry(),mask?@"已通过":@"未通过"];
        [panel addButtonWithTitle:mask?@"只读识别":@"申请录屏权限"];
        if(mask)[panel addButtonWithTitle:@"战斗诊断 10 秒"];
        [panel addButtonWithTitle:@"关闭"];
        NSModalResponse response=[panel runModal];
        if(mask && response==NSAlertSecondButtonReturn) [[NTEControl new] runTask:15];
        if(response==NSAlertFirstButtonReturn) {
            if(mask) [[NTEControl new] runTask:0];
            else CGRequestScreenCaptureAccess();
        }
#else
        if(mask==3) menu();
        else if(mask&1) {
            NSAlert *a=[NSAlert new];
            a.messageText=@"仅录屏权限有效";
            [a addButtonWithTitle:@"只读识别"];
            [a addButtonWithTitle:@"战斗诊断 10 秒"];
            [a addButtonWithTitle:@"检查权限"];
            NSModalResponse response=[a runModal];
            if(response==NSAlertFirstButtonReturn) [[NTEControl new] runTask:0];
            else if(response==NSAlertSecondButtonReturn) [[NTEControl new] runTask:15];
            else showPermissions();
        } else showPermissions();
#endif
        return 1;
    }
}
