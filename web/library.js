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

  // Whether to draw the light tier: on phones and tablets, which the full one drains and heats, and on computers
  // whose graphics chip is too slow for it. `?quality=lite` or `full` behind the address of the page decides instead.
  el_lite__deps: ["el_screen_pixels", "$chipTakes"],
  el_lite() {
    const wanted = new URLSearchParams(location.search).get("quality");
    if (wanted) return wanted === "lite" ? 1 : 0;
    if (!matchMedia("(any-pointer: fine)").matches) return 1;
    // An Apple M1 takes 5 ms for the trial, and for a frame of the full tier 2.3 ms and 1.2 ms per million pixels.
    const million = _el_screen_pixels(0) * _el_screen_pixels(1) / 1e6;
    const enough = 12 / (2.3 + 1.2 * million) * 5;
    return chipTakes(enough) > enough ? 1 : 0;
  },

  // Milliseconds that the graphics chip takes for a picture about as costly as a frame of the game. Chips that rest
  // start slowly, so it gets several tries, until one takes no longer than `enough`.
  $chipTakes(enough) {
    const gl = document.createElement("canvas").getContext("webgl2");
    if (!gl) return Infinity;
    const program = gl.createProgram();
    for (const [kind, source] of [[gl.VERTEX_SHADER, `out vec2 at;
      void main() {
        at = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2.0;
        gl_Position = vec4(at * 2.0 - 1.0, 0.0, 1.0);
      }`], [gl.FRAGMENT_SHADER, `precision highp float;
      uniform sampler2D noise;
      in vec2 at;
      out vec4 color;
      void main() {
        color = vec4(0.0);
        for (int k = 0; k < 64; k++) {
          vec4 tap = texture(noise, at * 3.0 + color.xy * 0.37 + float(k) * 0.13);
          color = mix(color, sqrt(tap * tap.wzyx) + 0.1 * sin(color * 7.0 + tap), 0.3);
        }
      }`]]) {
      const shader = gl.createShader(kind);
      gl.shaderSource(shader, `#version 300 es\n${source}`);
      gl.compileShader(shader);
      gl.attachShader(program, shader);
    }
    gl.linkProgram(program);
    gl.useProgram(program);
    gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
    const noise = new Uint8Array(256 * 256 * 4).map(() => Math.random() * 256);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 256, 256, 0, gl.RGBA, gl.UNSIGNED_BYTE, noise);
    gl.generateMipmap(gl.TEXTURE_2D);
    const picture = gl.createRenderbuffer();
    gl.bindRenderbuffer(gl.RENDERBUFFER, picture);
    gl.renderbufferStorage(gl.RENDERBUFFER, gl.RGBA8, 1024, 1024);
    gl.bindFramebuffer(gl.FRAMEBUFFER, gl.createFramebuffer());
    gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.RENDERBUFFER, picture);
    gl.viewport(0, 0, 1024, 1024);
    let best = Infinity;
    for (const end = performance.now() + 200; best > enough && performance.now() < end;) {
      const start = performance.now();
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4)); // waits for the picture
      best = Math.min(best, performance.now() - start);
    }
    return best;
  }
});
