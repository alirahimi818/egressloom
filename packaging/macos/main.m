#import <AppKit/AppKit.h>

int main(void) {
    @autoreleasepool {
        NSURL *page = [NSBundle.mainBundle.resourceURL URLByAppendingPathComponent:@"panel/index.html"];
        return [NSWorkspace.sharedWorkspace openURL:page] ? 0 : 1;
    }
}
