// Shows the icon that somebody chose for Lumen Studio in the Dock of a Mac while the app isn't running.
// The Dock keeps a picture of its own of what is in it, and takes no notice of the icon of the app. So it
// loads this, which is in the app under `Contents/PlugIns`, and asks it what to draw.
//
// `app_icon.rs` leaves the picture in the preferences of the app, and says so to whoever listens. This only
// reads them, and does nothing else. `package.sh` compiles it, without ARC.

#import <AppKit/AppKit.h>

static NSString *const APP = @"org.ghostlang.lumen-studio";
static NSString *const PICTURE = @"AppIcon";
static NSString *const CHANGED = @"org.ghostlang.lumen-studio.icon";

@interface LumenDockTile : NSObject <NSDockTilePlugIn> {
	NSDockTile *_tile;
}
- (void)draw;
@end

@implementation LumenDockTile

// The Dock calls this with the place of the app, and with nothing once the app is taken out of it.
- (void)setDockTile:(NSDockTile *)tile {
	NSDistributedNotificationCenter *center = [NSDistributedNotificationCenter defaultCenter];
	[center removeObserver:self];
	[tile retain];
	[_tile release];
	_tile = tile;
	if (!tile) return;
	[center addObserver:self
	           selector:@selector(iconChanged:)
	               name:CHANGED
	             object:nil
	 suspensionBehavior:NSNotificationSuspensionBehaviorDeliverImmediately];
	[self draw];
}

- (void)iconChanged:(NSNotification *)notification {
	[self performSelectorOnMainThread:@selector(draw) withObject:nil waitUntilDone:NO];
}

- (void)draw {
	// It is made anew each time, as one that is kept may still know the last picture.
	NSUserDefaults *settings = [[NSUserDefaults alloc] initWithSuiteName:APP];
	[settings synchronize];
	id data = [settings objectForKey:PICTURE];
	NSImage *image = nil;
	if ([data isKindOfClass:[NSData class]]) image = [[NSImage alloc] initWithData:data];
	NSImageView *view = nil;
	if (image) {
		NSSize size = [_tile size];
		view = [[NSImageView alloc] initWithFrame:NSMakeRect(0, 0, size.width, size.height)];
		[view setImageScaling:NSImageScaleProportionallyUpOrDown];
		[view setImage:image];
	}
	// Without one the Dock draws the icon that the app comes with.
	[_tile setContentView:view];
	[_tile display];
	[view release];
	[image release];
	[settings release];
}

- (void)dealloc {
	[[NSDistributedNotificationCenter defaultCenter] removeObserver:self];
	[_tile release];
	[super dealloc];
}

@end
