// Has a Mac show an icon for Lumen Studio while it isn't running, or its own one again without a file:
//
//     osascript -l JavaScript keep.js "/Applications/Lumen Studio.app" [icon.png]
//
// `app_icon.rs` runs it, as only `unsafe` code can ask AppKit from there. The Dock hears of the icon from
// `DockTile.m`, which knows the same names. Everything else shows what the app has, as if somebody had
// pasted an icon in *Get Info*.
ObjC.import("AppKit");
function run([app, file]) {
    const data = file ? $.NSData.dataWithContentsOfFile(file) : $();
    const icon = file ? $.NSImage.alloc.initWithData(data) : $();
    if (file && icon.isNil()) throw new Error("the picture can't be read");

    const name = "org.ghostlang.lumen-studio";
    const settings = $.NSUserDefaults.alloc.initWithSuiteName(name);
    if (file) settings.setObjectForKey(data, "AppIcon");
    else settings.removeObjectForKey("AppIcon");
    settings.synchronize;
    $.NSDistributedNotificationCenter.defaultCenter
        .postNotificationNameObjectUserInfoDeliverImmediately(name + ".icon", $(), $(), true);

    const workspace = $.NSWorkspace.sharedWorkspace;
    if (!workspace.setIconForFileOptions(icon, app, 0)) throw new Error("the app can't be changed");
    workspace.noteFileSystemChanged(app);
}
