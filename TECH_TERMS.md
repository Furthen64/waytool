# TECH_TERMS.md — a beginner's map of the words in this repo

Read this **top to bottom**. It starts with the big picture (what a desktop even is), then goes down through identity, communication, permissions, desktop-specific helpers, input/geometry, and finally code-level words.

If a word has more than one meaning, there's a cheat sheet near the end. You do **not** need the lower levels to use `waytool`; they're there for when you read the source.

---

## Level 0 — The setting: what a "desktop" is

### Linux graphics, in one breath
The **kernel** owns the hardware. A program called the **compositor** is the one that actually puts windows on the screen and decides where keyboard/mouse events go. A **desktop environment** (GNOME, KDE Plasma, COSMIC) is the compositor plus a shell, panels, settings, icons, etc. Apps sit on top and ask the compositor/desktop for things.

### Wayland
The modern protocol apps use to talk to the compositor. An app says "here's a surface with pixels, please show it" and receives events ("a key was pressed"). It's the replacement for X11.

### Compositor
The program that combines all app windows into the final image on screen. Examples: **gnome-shell**, **KWin** (KDE), **Mutter** (GNOME's compositor part), **sway**, **niri**, **labwc**, **Hyprland**. It is the authority on windows, monitors, and input.

### "The desktop owns things"
Three separate ideas hide behind this phrase:

1. **The compositor owns the screen and input.** Apps cannot just read the framebuffer or inject keystrokes into each other. They must be given a sanctioned way to do so. That's why this repo needs portals or virtual-input protocols at all.
2. **A D-Bus name is owned by one connection at a time** (see Level 2). `org.gnome.Shell` can only be owned by gnome-shell itself — the GNOME extension deliberately lives on that connection so callers can trust who answered. Similarly, the KWin bridge relies on the daemon owning `com.mxshift.Waytool.KWin`.
3. **Files and sockets are owned by a user (uid)** with permissions. The daemon requires its socket directory to belong to you and be private (`0700`), and rejects connections from other users.

### X11 / XWayland
The older display system. `xdotool` (the tool `waytool` replaces) worked by poking X11 directly; Wayland deliberately doesn't allow that. **XWayland** is a compatibility layer that lets old X11 apps run on Wayland. X11 apps often lack a Wayland `app_id`, so the code falls back to `wm_class`.

### wlroots
A library for building Wayland compositors. sway, niri and labwc are built with it; they share a set of common protocols this repo can use.

---

## Level 1 — Sessions and identity

### User / UID
Each person on the machine has a numeric **user ID** (uid). Processes carry the uid of whoever started them. Ownership and permissions are based on it. `waytool` only serves clients with the same uid as the daemon.

### Login session / graphical session
When you log in, the system creates a **session** for you: a bundle of processes and state. "The graphical session" is the one attached to your screen/keyboard rather than a text console. `systemd-logind` tracks it and gives it an ID.

### GNOME session
The graphical session when your desktop is GNOME: the collection of processes that make up your logged-in desktop — `gnome-session`, `gnome-shell` (the shell + compositor), settings daemons, your apps, and so on. It starts at login and ends at logout. The waytool daemon can run inside it as a **systemd user unit**; the GNOME extension runs inside `gnome-shell` itself.

### `LockedHint` / screen lock
`logind` records whether your graphical session is locked (`LockedHint`). The daemon reads this to **refuse input while the screen is locked**, so your keystrokes can't reach the unlock prompt. GNOME also *ends* screen-sharing sessions when it locks — one reason the consent dialog can reappear after you unlock.

### `$XDG_RUNTIME_DIR`
A private, per-user scratch directory (usually `/run/user/<uid>`), mode `0700`, wiped at logout. Runtime sockets live here. The daemon's socket is `$XDG_RUNTIME_DIR/waytool.sock` — deliberately in a directory only you can enter.

### Flatpak / sandbox
A packaging system that runs apps in a restricted sandbox. Sandboxed apps must use portals to get at the screen. The GNOME extension checks that a caller is *not* sandboxed before answering, and the extension's own comment is honest that this is a guard against sandboxed apps, not against code you already run as yourself.

---

## Level 2 — How programs talk to each other

### D-Bus
A **message bus** used on Linux desktops for inter-process communication. Think of it as a shared switchboard: a program registers an object, and other programs call methods on it or listen for signals. It comes with tools like `busctl` and `gdbus` you can use to poke at it.

### Session bus vs system bus
- **Session bus:** one per logged-in user session. Your apps and the desktop talk here. The daemon and the GNOME extension use it.
- **System bus:** machine-wide, for system services. The daemon uses it to ask `logind` whether the screen is locked.

### Bus name
An address like `org.gnome.Shell` or `com.mxshift.Waytool.Daemon1`. Only one connection may **own** a well-known name at a time, which makes it a usable identity check. "Owning" a name is not the same as owning a file — it's exclusive registration on the bus.

### Object path, interface, method, signal, property
D-Bus's vocabulary:
- **Object path** (`/com/mxshift/Waytool`): a named object inside a program.
- **Interface** (`com.mxshift.Waytool.Daemon1`): the set of methods/signals/properties that object offers — like a class or API definition.
- **Method**: a call with arguments and a reply (`GetWindows`, `Screenshot`).
- **Signal**: an unsolicited notification ("something happened", e.g. portal `Closed`).
- **Property**: a named value you can read or watch (`ActiveState` on a systemd unit).

### Peer-to-peer D-Bus
D-Bus can run *without* the central bus daemon, directly over a **unix socket** between two processes. `waytool` uses this for CLI commands: each command connects to the daemon's socket and makes one D-Bus call. No switchboard, just two processes.

### Unix domain socket
A file-like endpoint for local communication (as opposed to a network port). It has a path on disk, respects filesystem permissions, and only local processes can use it. Here: `$XDG_RUNTIME_DIR/waytool.sock`.

### File descriptor (fd)
A small integer that represents an open resource — a file, a socket, a PipeWire stream. Passing an fd to another process (possible over D-Bus on Unix) passes *access to the resource*, not a copy of the data. The code uses fds for screenshots, libei connections, and even process identity checks (`pidfd`).

### PipeWire
The Linux multimedia server. Screen captures appear as **nodes** with numeric IDs. `OpenPipeWireRemote` hands the app an fd through which it can read those nodes' frames. Closing the fd tears down what was created on it.

---

## Level 3 — Asking permission: portals

### Portal
A freedesktop.org API for sandboxed apps to request capabilities (open a file, share the screen, etc.) through the desktop, with a consent prompt. The system service is `xdg-desktop-portal`; the desktop provides a **backend** that implements the actual UI.

### Portal backend
The desktop-specific implementation: `xdg-desktop-portal-gnome`, `xdg-desktop-portal-kde`, etc. It's the thing that actually draws the dialog on screen. Multiple desktops can be installed at once, and a backend may not work under the compositor you're currently running — one reason `waytool` asks the compositor first when choosing a backend.

### Portal session
The object created by `CreateSession` that represents one grant of access. It has methods (`SelectDevices`, `SelectSources`, `Start`, `Close`) and emits a `Closed` signal. It is **not** a login session. Access ends when the session is closed or the desktop ends it.

### RemoteDesktop portal / ScreenCast portal
The two portals used here: **ScreenCast** gives you monitor streams (pixels); **RemoteDesktop** gives you permission to send keyboard/pointer input. `waytool` creates one session and starts both.

### Consent dialog / "screen-sharing consent"
The dialog the portal backend shows when `Start` is called: you pick which monitors to share and approve. It's the user's explicit authorization. Approving returns **streams**; declining means no streams and the command fails with a clear error. `waytool` asks **once per daemon start** because the daemon holds the session open — every CLI command reuses it.

### Stream
One captured monitor, represented by a PipeWire node ID plus its position and size in global logical coordinates. `waytool streams` lists them; `waytool screenshot` grabs a frame from each. Under the native Wayland backend, "streams" are just the compositor's outputs and no dialog is involved.

### Restore token / `PersistMode`
A portal feature that can let an app regain a grant without asking again. `waytool` explicitly uses `PersistMode::DoNot` — no token — because GNOME doesn't restore screencast streams from one anyway. So there's no saved permission sitting around.

### libei / EIS
**libei** is a library for the **EIS** (Emulation Input System) protocol: a standardized way for an approved client to inject keyboard, pointer and text events into a session. `ConnectToEIS` returns an fd for this channel. `waytool` uses it instead of the portal's older `Notify*` input calls because GNOME interprets pointer coordinates differently from the spec. `ei_text` is the part that types characters the keyboard layout has no key for (emoji, etc.).

---

## Level 4 — Desktop-specific helpers `waytool` can use

### GNOME Shell extension
A small JavaScript program loaded into `gnome-shell` itself. Because it runs *inside* the shell, it can read window details GNOME's public `Introspect` API restricts to a few allowlisted apps. It exports a D-Bus object that answers window/focus/text requests — but only from a process whose binary is named `waytool` and isn't sandboxed. Installed by `gnome-extension/install.sh`; must reload GNOME (log out/in) to take effect.

### Quick Settings toggle
The "Waytool" switch GNOME's extension adds to the top-right menu. It starts/stops the daemon's systemd user unit and shows its state (Off / Waiting for consent / On / Stopping / Failed).

### systemd user unit / service
A text file (`waytool.service`) that describes how to run a program under `systemd --user` for your login session. It can auto-start it, restart it, and track readiness. `waytool` signals `READY=1` only once its session and socket are up; while the consent dialog is open, the unit stays "activating" — which is what the toggle shows as "Waiting for consent".

### KWin script
KDE's equivalent idea: a JavaScript snippet loaded into **KWin** (Plasma's compositor/window manager) to list and focus windows, since Plasma's window state lives inside KWin. The daemon loads it on demand and talks to it over a private D-Bus connection.

### AT-SPI2 / accessibility bus
The Linux accessibility framework. Apps expose a tree of UI elements with **roles**, **names** and rectangles. `waytool ui-tree` / `ui-find` use it so you can say "find the button named OK" instead of guessing pixel coordinates. Works for GTK, Qt, Firefox, Chromium — not for games or emulators. Also used by the test script to click "Approve" in the portal dialog.

### Compositor IPC
Some compositors expose a private control socket: sway (`SWAYSOCK`), niri (`NIRI_SOCKET`), Hyprland. `waytool` queries these for window information instead of needing a shell extension.

### `wlr-foreign-toplevel-management`
A Wayland protocol that lists top-level windows on wlroots compositors like labwc — but **without positions**. So `waytool` can find/focus windows there but can't click relative to them.

---

## Level 5 — Input and geometry details

### XKB / keysym
**XKB** is the keyboard-layout system. A **keysym** is a symbolic name for a character or key (`Return`, `a`, `F1`, `space`). `waytool key` takes keysym names or aliases (`Enter`, `Esc`).

### keymap / level / modifier
A **keymap** maps keys to characters; **levels** are the variants a key has (e.g. `a` / `A` / `ä`), reached with **modifiers** like Shift or AltGr. `waytool type` presses the right modifiers for each character automatically.

### evdev keycode
The low-level numeric code for a physical key (from `linux/input-event-codes.h`), independent of layout. `waytool key-code` sends one directly.

### key chord
Holding modifiers while pressing another key, e.g. `Ctrl+F4`: down Ctrl → down/up F4 → up Ctrl. `waytool key-chord` exists because some programs distinguish this from two separate presses.

### Logical vs physical pixels / scale
A monitor with **scale 2** has twice as many real pixels as logical coordinate units. Screenshots are in **physical pixels**; window and monitor rects are in **logical pixels**. Divide by the scale to go from one to the other. GNOME's "physical layout" mode makes them 1:1, which the code accounts for.

### Frame vs client rect
A window's **frame** is its visible outer box including titlebar and borders; the **client rect** is the app's actual drawing area inside them. `click-in` measures from the frame by default; `--client` switches to the client area.

### Screenshot-pixel coordinates
`click-at X Y --stream N` means pixel (X, Y) of stream N's screenshot — what you read off the PNG. The daemon maps that back to a global logical point using the stream's libei region and monitor scale, so clicking what you see works on scaled monitors.

---

## Level 6 — Code-level words (light)

### daemon / client
The **daemon** (`waytool daemon`) is one long-lived process holding the input/capture session and serving requests. Every other command is a **client**: a short-lived process that connects, makes one call, prints the result, exits. This split is the whole reason the consent dialog appears only once.

### async / Tokio
Rust's way of handling many things at once without blocking: tasks pause at `await` and let others run. **Tokio** is the runtime used here. It lets the daemon serve many clients and watch sessions/outputs simultaneously on one thread.

### Mutex / Arc
A **Mutex** is a lock: only one task may hold it at a time. The daemon uses one to serialize input (so two clients' keystrokes never interleave) and another for captures. An **Arc** is a shared reference counted handle, letting several tasks safely point at the same session object.

### memfd
An anonymous in-memory "file" with no name on disk. The daemon sends screenshot pixels to the CLI through an memfd file descriptor — fast, and nothing touches the filesystem.

### FFI / `unsafe`
Rust calling C libraries (`libc`, Wayland libraries) requires `unsafe` blocks because Rust can't verify the C code's behavior. The `unsafe` calls here are small and specific (poll, clock_gettime, memfd_create, getuid).

---

## Same word, different meanings

| Word | Meanings in this repo |
|---|---|
| **session** | your **login/graphical session** (logind); the **D-Bus session bus**; a **portal session** (screen-sharing grant); GNOME session (the whole desktop at login) |
| **desktop** | the **desktop environment** (GNOME/Plasma/COSMIC); "the desktop" as shorthand for **gnome-shell / KWin / the compositor** that owns the screen |
| **stream** | a captured monitor (**PipeWire stream**); the CLI concept of a stream index; an input event stream (libei) |
| **bus** | the D-Bus message bus; the accessibility ("a11y") bus; unrelated to a "bus name" being owned |
| **fd** | any open file descriptor: socket, PipeWire connection, memfd, pidfd |

## How one command travels (putting it together)

```
you → waytool click-in firefox 40 60
        │
        ├─ client connects to $XDG_RUNTIME_DIR/waytool.sock (unix socket, same uid only)
        │
        └─ daemon receives a peer-to-peer D-Bus call
              ├─ asks its backend to focus the window (GNOME extension / KWin / compositor IPC)
              ├─ refuses if the screen is locked (logind LockedHint)
              └─ sends the click via libei (portal session) or virtual pointer (Wayland)
                    → compositor delivers it to Firefox
```

The session, consent dialog and all the desktop-specific pieces exist to make that last arrow possible **without giving every command direct access to your screen and keyboard**, and without asking you to approve it every time.

## Where to read more in the repo

- `src/backend.rs` — choosing portal vs native Wayland
- `src/portal.rs` — establishing the session and the consent flow
- `src/daemon.rs` — the client/server loop, lock and display watchers
- `src/extension.js` (under `gnome-extension/`) — the GNOME Shell side
- `kwin/waytool.js` — the KDE side
- `README.md` — the practical "how to use it" guide
