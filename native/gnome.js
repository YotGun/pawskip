// The pet inside GNOME Shell. On Wayland no program may see the pointer or
// draw above everything, but an extension may. Pawskip writes this file and
// draws the pet. This part only shows the pictures and tells what the pointer
// does. It talks to nobody but the running Pawskip of the same user.
//@IMPORTS@

const Runtime = GLib.get_user_runtime_dir();
const Door = `${Runtime}/pawskip-shell.sock`;
const Pages = `${Runtime}/pawskip-pages`;

function tryAll(...ways) {
    for (const way of ways) {
        try {
            return way();
        } catch (e) {
            // An older or newer GNOME does it another way.
        }
    }
    return null;
}

class Picture {
    constructor(box) {
        this.actor = new Clutter.Actor({reactive: false, visible: false});
        this.size = [0, 0];
        box.add_child(this.actor);
    }

    show(pages, at, wide, high, scale) {
        const bytes = GLib.Bytes.new_from_bytes(pages, at, wide * high * 4);
        if (!this.content || this.size[0] !== wide || this.size[1] !== high) {
            this.content = St.ImageContent.new_with_preferred_size(wide, high);
            this.actor.set_content(this.content);
            this.size = [wide, high];
        }
        const format = Cogl.PixelFormat.RGBA_8888_PRE;
        tryAll(
            () => {
                const context = global.stage.context.get_backend().get_cogl_context();
                this.content.set_bytes(context, bytes, format, wide, high, wide * 4);
                return true;
            },
            () => this.content.set_bytes(bytes, format, wide, high, wide * 4));
        this.actor.set_size(wide / scale, high / scale);
        this.actor.show();
    }

    hide() {
        this.actor.hide();
    }
}

class Pawskip {
    constructor() {
        this.tracker = tryAll(
            () => global.backend.get_cursor_tracker(),
            () => Meta.CursorTracker.get_for_display(global.display));
        this.idle = tryAll(
            () => global.backend.get_core_idle_monitor(),
            () => Meta.IdleMonitor.get_core());
        this.seat = tryAll(
            () => global.stage.context.get_backend().get_default_seat(),
            () => Clutter.get_default_backend().get_default_seat());
        this.links = [];
        this.shape = 0;
        this.kept = false;
        this.link(this.tracker, 'cursor-changed', () => this.changed());
        // The tracker only tells about movement in newer versions.
        tryAll(() => this.link(this.tracker, 'position-invalidated', () => this.moved()));
        this.link(this.tracker, 'visibility-changed', () => {
            // Older versions show the arrow again with the next movement.
            if (this.hidden && this.old && this.tracker.get_pointer_visible())
                this.tracker.set_pointer_visible(false);
        });
        this.link(global.display, 'accelerator-activated', (_display, action) => {
            if (action === this.action)
                this.say('key');
        });
        // Only the files of this user are here, so nobody else can answer.
        this.watch = Gio.File.new_for_path(Door).monitor_file(Gio.FileMonitorFlags.NONE, null);
        this.link(this.watch, 'changed', (_watch, _file, _other, event) => {
            if (event === Gio.FileMonitorEvent.CREATED)
                this.connect();
        });
        this.connect();
    }

    link(object, signal, work) {
        this.links.push([object, object.connect(signal, work)]);
    }

    connect() {
        if (this.line)
            return;
        const client = new Gio.SocketClient();
        client.connect_async(Gio.UnixSocketAddress.new(Door), null, (_client, result) => {
            const line = tryAll(() => client.connect_finish(result));
            if (!line || this.line || this.gone)
                return;
            this.line = line;
            this.out = line.get_output_stream();
            this.input = new Gio.DataInputStream({base_stream: line.get_input_stream()});
            this.stop = new Gio.Cancellable();
            this.box = new Clutter.Actor({reactive: false});
            // The stage itself, because it is above menus, the overview and
            // everything that other extensions add.
            global.stage.add_child(this.box);
            this.pet = new Picture(this.box);
            this.toy = new Picture(this.box);
            this.pending = 0;
            this.user = 0;
            this.used = GLib.get_monotonic_time();
            this.pushed = false;
            this.place = [0, 0, 0];
            this.say(`hello ${Config.PACKAGE_VERSION}`);
            this.changed();
            this.read();
        });
    }

    leave() {
        if (!this.line)
            return;
        this.stop.cancel();
        tryAll(() => this.line.close(null));
        this.line = null;
        this.arrow(true);
        this.keys(false);
        this.wake = false;
        this.beat(0);
        this.redirect(false);
        this.box.destroy();
        this.box = null;
        this.pages = null;
    }

    say(text) {
        if (this.line && !tryAll(() => this.out.write_all(`${text}\n`, null)))
            this.leave();
    }

    read() {
        const input = this.input;
        input.read_line_async(GLib.PRIORITY_DEFAULT, this.stop, (_input, result) => {
            const line = tryAll(() => input.read_line_finish_utf8(result)[0]);
            if (input !== this.input || !this.line)
                return;
            if (line === null) {
                this.leave();
                return;
            }
            const [word, ...rest] = line.split(' ');
            this.obey(word, rest.map(Number));
            this.read();
        });
    }

    obey(word, [a, b, c, d, e, f]) {
        switch (word) {
        case 'look':
            this.report();
            break;
        case 'beat':
            this.beat(a);
            break;
        case 'wake':
            this.wake = a === 1;
            break;
        case 'pages':
            this.pages = tryAll(() => GLib.MappedFile.new(Pages, false).get_bytes());
            break;
        case 'pet':
            if (c > 0 && this.pages)
                this.pet.show(this.pages, f, c, d, e);
            this.pet.actor.set_position(a, b);
            break;
        case 'toy':
            // It hangs on the pointer, so it is never late.
            if (c > 0 && this.pages)
                this.toy.show(this.pages, f, c, d, e);
            this.away = [a, b];
            this.follow();
            break;
        case 'nopet':
            this.pet.hide();
            break;
        case 'notoy':
            this.toy.hide();
            break;
        case 'arrow':
            this.arrow(a === 1);
            break;
        case 'keys':
            this.keys(a === 1);
            break;
        }
    }

    follow() {
        if (!this.away)
            return;
        const [x, y] = global.get_pointer();
        this.toy.actor.set_position(x + this.away[0], y + this.away[1]);
    }

    moved() {
        if (!this.line)
            return;
        // Also when it pushes against an edge and stays where it is.
        this.pushed = true;
        if (this.toy.actor.visible)
            this.follow();
        if (this.wake) {
            this.wake = false;
            this.say('moved');
        }
    }

    // Answers right before the picture after `count` more refreshes.
    beat(count) {
        const laters = tryAll(() => global.compositor.get_laters());
        const drop = id => laters ? laters.remove(id) : Meta.later_remove(id);
        if (this.later)
            drop(this.later);
        this.later = 0;
        if (count <= 0)
            return;
        let left = count;
        const work = () => {
            if (--left > 0) {
                global.stage.queue_redraw();
                return GLib.SOURCE_CONTINUE;
            }
            this.later = 0;
            this.say('beat');
            this.report();
            return GLib.SOURCE_REMOVE;
        };
        const kind = Meta.LaterType.BEFORE_REDRAW;
        this.later = laters ? laters.add(kind, work) : Meta.later_add(kind, work);
        global.stage.queue_redraw();
    }

    report() {
        if (!this.line)
            return;
        const [x, y, mods] = global.get_pointer();
        if (this.toy.actor.visible)
            this.follow();
        const now = GLib.get_monotonic_time();
        const front = global.display.focus_window;
        const user = front ? front.get_user_time() : 0;
        // Something was used since the last look, and it was not the mouse
        // itself. Pressing a key counts as working with the window, turning
        // the wheel does not. The time is only as exact as a millisecond.
        const used = now - this.idle.get_idletime() * 1000;
        const active = used - this.used > 2000;
        if (active)
            this.used = used;
        const still = x === this.place[0] && y === this.place[1] &&
            mods === this.place[2] && !this.pushed;
        this.pushed = false;
        let [typed, turned] = [0, 0];
        if (active && still) {
            if (user !== this.user && front === this.front) {
                typed = 1;
                this.pending = now + 1000000;
            } else if (now < this.pending) {
                // Letting go of that key.
                this.pending = 0;
            } else if (front) {
                turned = 1;
            }
        }
        this.user = user;
        this.front = front;
        this.place = [x, y, mods];

        const display = global.display;
        const at = display.get_current_monitor();
        const screen = display.get_monitor_geometry(at);
        const work = Main.layoutManager.getWorkAreaForMonitor(at);
        const covers = !!front && !front.minimized && front.is_fullscreen() &&
            front.get_monitor() === at;
        this.redirect(covers && (this.pet.actor.visible || this.toy.actor.visible));
        // Older settings measure in pixels, newer ones in points.
        const unit = St.ThemeContext.get_for_stage(global.stage).scale_factor;
        const density = Math.max(unit, display.get_monitor_scale(at));
        const ledge = work.y + work.height;
        const name = front ? front.get_wm_class() ?? '' : '';
        this.say(['s', x, y, mods, typed, turned,
            screen.x, screen.y, screen.width, screen.height,
            ledge < screen.y + screen.height ? ledge : 0,
            unit, density, covers ? 1 : 0, this.shape,
            name.replace(/\s/g, '_')].join(' '));
    }

    // A window that covers the display may skip the shell and the pet with it.
    redirect(on) {
        if (on === this.kept)
            return;
        this.kept = on;
        tryAll(
            () => {
                global.compositor[on ? 'disable_unredirect' : 'enable_unredirect']();
                return true;
            },
            () => Meta[`${on ? 'disable' : 'enable'}_unredirect_for_display`](global.display));
    }

    // Sends what the pointer looks like, and Pawskip knows what it means.
    changed() {
        if (!this.line)
            return;
        const shape = ++this.shape;
        const texture = this.tracker.get_sprite();
        if (!texture) {
            this.say(`shape ${shape} 0 0 -`);
            return;
        }
        const hot = this.tracker.get_hot();
        const stream = Gio.MemoryOutputStream.new_resizable();
        const done = (_source, result) => {
            const ok = tryAll(() => {
                Shell.Screenshot.composite_to_stream_finish(result);
                stream.close(null);
                return true;
            });
            const data = ok ? stream.steal_as_bytes().toArray() : new Uint8Array();
            this.say(`shape ${shape} ${hot[0]} ${hot[1]} ${GLib.base64_encode(data) || '-'}`);
        };
        const [w, h] = [texture.get_width(), texture.get_height()];
        tryAll(() => {
            Shell.Screenshot.composite_to_stream(texture, 0, 0, w, h, 1, null, 0, 0, 1, stream, done);
            return true;
        });
    }

    arrow(on) {
        if (on === !this.hidden)
            return;
        this.hidden = !on;
        // Windows have to keep hearing about a pointer that nobody sees, so
        // this begins before it is hidden and ends after it is back.
        if (!on)
            tryAll(() => this.seat.inhibit_unfocus());
        if (this.tracker.inhibit_cursor_visibility) {
            if (on)
                this.tracker.uninhibit_cursor_visibility();
            else
                this.tracker.inhibit_cursor_visibility();
        } else {
            this.old = true;
            this.tracker.set_pointer_visible(on);
        }
        if (on)
            tryAll(() => this.seat.uninhibit_unfocus());
    }

    keys(on) {
        const none = Meta.KeyBindingAction.NONE;
        const had = this.action !== undefined && this.action !== none;
        if (had) {
            global.display.ungrab_accelerator(this.action);
            this.action = undefined;
        }
        if (!on)
            return;
        this.action = global.display.grab_accelerator('<Control><Alt>p', Meta.KeyBindingFlags.NONE);
        const ok = this.action !== none;
        if (ok) {
            const name = Meta.external_binding_name_for_action(this.action);
            Main.wm.allowKeybinding(name, Shell.ActionMode.ALL);
        }
        this.say(`keys ${ok ? 1 : 0}`);
    }

    destroy() {
        this.gone = true;
        this.leave();
        for (const [object, id] of this.links)
            object.disconnect(id);
        this.links = [];
        this.watch.cancel();
    }
}

//@EXTENSION@
