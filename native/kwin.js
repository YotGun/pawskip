// Runs inside KWin while Pawskip runs. On Wayland only KWin knows where the
// pointer is, so this passes the place on to Pawskip and to nobody else.
const six = workspace.windowList !== undefined;
const rest = new QTimer();
const slow = new QTimer();
let last = "";
let moved = false;

function inside(r, p) {
    return p.x >= r.x && p.y >= r.y && p.x < r.x + r.width && p.y < r.y + r.height;
}

function areas(p) {
    if (six) {
        const on = workspace.screenAt(p) || workspace.activeScreen;
        return [on.geometry, workspace.clientArea(KWin.MaximizeArea, on, workspace.currentDesktop)];
    }
    let all = [];
    for (let i = 0; i < workspace.numScreens; i++) {
        const screen = workspace.clientArea(KWin.ScreenArea, i, workspace.currentDesktop);
        if (i === 0 || inside(screen, p))
            all = [screen, workspace.clientArea(KWin.MaximizeArea, i, workspace.currentDesktop)];
    }
    return all;
}

function tell() {
    const p = workspace.cursorPos;
    const [screen, work] = areas(p);
    const front = six ? workspace.activeWindow : workspace.activeClient;
    let covers = 0;
    let name = "";
    if (front) {
        const at = front.frameGeometry;
        const middle = {x: at.x + at.width / 2, y: at.y + at.height / 2};
        covers = front.fullScreen && !front.minimized && inside(screen, middle) ? 1 : 0;
        name = String(front.resourceClass).replace(/\s/g, "_");
    }
    const text = [p.x, p.y, screen.x, screen.y, screen.width, screen.height,
        work.y + work.height, covers, name].join(" ");
    if (text !== last) {
        last = text;
        callDBus("@NAME@", "/", "io.github.yotgun.pawskip", "at", text);
    }
}

// At once, and then not more often than a display can show.
rest.singleShot = true;
rest.interval = 6;
rest.timeout.connect(() => {
    if (moved) {
        moved = false;
        tell();
        rest.start();
    }
});
workspace.cursorPosChanged.connect(() => {
    moved = true;
    if (!rest.active) {
        moved = false;
        tell();
        rest.start();
    }
});
slow.interval = 300;
slow.timeout.connect(tell);
slow.start();
tell();
