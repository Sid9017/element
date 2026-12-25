// What the page does for the game: `src/bin/hero3d/page.rs` and `src/save.rs` call these.
addToLibrary({
  el_screen_pixels(axis) {
    const viewport = globalThis.gizletViewport;
    if (viewport) return axis === 0 ? viewport.pixelWidth : viewport.pixelHeight;
    const canvas = document.querySelector("#canvas");
    const size = axis === 0 ? canvas.clientWidth : canvas.clientHeight;
    return Math.max(1, Math.round(size * (globalThis.devicePixelRatio || 1)));
  },
  el_restore_save__deps: ["$FS"],
  el_restore_save() {
    try {
      const progress = globalThis.gizletInput.storage.getItem("io.gizlet.element.progress.v1");
      if (progress !== null) {
        FS.mkdirTree("/save");
        FS.writeFile("/save/progress.txt", progress);
      }
    } catch (error) { console.warn("Could not restore Elements progress", error.message); }
  },
  el_flush_save__deps: ["$FS"],
  el_flush_save() {
    try {
      globalThis.gizletInput.storage.setItem("io.gizlet.element.progress.v1", FS.readFile("/save/progress.txt", { encoding: "utf8" }));
      return 1;
    } catch { return 0; }
  },

  // Puts the files of `assets.data`, which `player.js` has downloaded, where the game looks for them.
  el_unpack_assets__deps: ["$FS"],
  el_unpack_assets() {
    const tar = globalThis.elAssets;
    const text = (at, size) => String.fromCharCode(...tar.subarray(at, at + size)).split("\0")[0];
    for (let at = 0; tar[at]; ) {
      const name = `/${text(at, 100)}`;
      const size = parseInt(text(at + 124, 12), 8);
      FS.mkdirTree(name.slice(0, name.lastIndexOf("/")));
      FS.writeFile(name, tar.subarray(at + 512, at + 512 + size), { canOwn: true });
      at += 512 + Math.ceil(size / 512) * 512;
    }
  },

  // The game gets ready in one go. In between, this gives the browser a moment to show how far it is.
  el_breathe__deps: ["$Asyncify"],
  el_breathe__async: true,
  el_breathe(pieces) {
    return Asyncify.handleAsync(() => new Promise(resolve => {
      globalThis.elPrepared(pieces);
      requestAnimationFrame(() => setTimeout(resolve));
      setTimeout(resolve, 100); // a hidden page draws nothing
    }));
  },

  // Comes back when the browser is about to draw, `fps` times a second or as close to that as the screen allows,
  // with the seconds since the last time.
  $elFrame: { shown: 0, last: 0 },
  el_next_frame__deps: ["$Asyncify", "$elFrame"],
  el_next_frame__async: true,
  el_next_frame(fps) {
    return Asyncify.handleAsync(() => new Promise(resolve => {
      const look = now => {
        elFrame.shown ||= now - 1000 / fps;
        const passed = now - elFrame.shown, refresh = now - elFrame.last;
        elFrame.last = now;
        if (passed + refresh * 0.6 < 1000 / fps) return requestAnimationFrame(look);
        elFrame.shown = now;
        resolve(passed / 1000);
      };
      requestAnimationFrame(look);
    }));
  },

  // The first picture is there.
  el_playing() {
    globalThis.elScreen("Playing");
  },

  // The game cannot go on. It has told the console why.
  el_stopped() {
    globalThis.elStopped();
  },

  // Whether to draw the light tier, as handhelds do. The web version is to show what they show, whatever machine is
  // behind the page. Only `?quality=full` behind its address picks the tier of the desktop versions.
  el_lite() {
    return new URLSearchParams(location.search).get("quality") === "full" ? 0 : 1;
  },
});
