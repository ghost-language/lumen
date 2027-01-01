// Does with the plug-in what the Dock does, for `package_test.sh`: loads the bundle, gives it a place, and
// says what it draws there. It is given the bundle and whether there should be a picture.

#import <AppKit/AppKit.h>

// Only what the plug-in uses of a place in the Dock, so that none is needed.
@interface Place : NSObject {
@public
	NSView *_view;
	int _drawn;
}
@end

@implementation Place
- (NSSize)size {
	return NSMakeSize(128, 128);
}
- (void)setContentView:(NSView *)view {
	[view retain];
	[_view release];
	_view = view;
}
- (void)display {
	_drawn++;
}
@end

static int fail(const char *why) {
	fprintf(stderr, "the plug-in for the Dock %s\n", why);
	return 1;
}

int main(int count, char **words) {
	NSAutoreleasePool *pool = [NSAutoreleasePool new];
	if (count != 3) return fail("needs its place, and `picture` or `none`");
	BOOL wants = strcmp(words[2], "picture") == 0;
	[NSApplication sharedApplication];
	NSBundle *bundle = [NSBundle bundleWithPath:[NSString stringWithUTF8String:words[1]]];
	Class made = [bundle principalClass];
	if (!made) return fail("can't be loaded");
	if (![made conformsToProtocol:@protocol(NSDockTilePlugIn)]) return fail("isn't one");
	Place *place = [Place new];
	id plugin = [made new];
	[plugin setDockTile:(NSDockTile *)place];
	if (place->_drawn != 1) return fail("doesn't draw at once");
	NSImageView *view = (NSImageView *)place->_view;
	if ((view != nil) != wants) return fail(wants ? "shows no picture" : "shows one that nobody chose");
	if (wants && [[view image] size].width <= 0) return fail("has an empty picture");
	// The Dock does this when the app is taken out of it.
	[plugin setDockTile:nil];
	[plugin release];
	[pool drain];
	return 0;
}
