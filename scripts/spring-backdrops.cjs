// Regenerate the five original painted backdrops embedded by hero3d.
// Run with Node and @napi-rs/canvas 0.1.95. Playback needs neither.
const {createCanvas, Path2D} = require('@napi-rs/canvas');
const {writeFileSync} = require('node:fs');
const {resolve} = require('node:path');
const result = createCanvas(2304, 3840), output = result.getContext('2d');
let g;
const sin = Math.sin, cos = Math.cos, pi = Math.PI, TAU = 2 * pi, clamp = x => Math.min(1, Math.max(0, x));
const mix = (a, b, t) => a + (b - a) * t;
function at(x, y, k, fn, angle = 0, sy = k) {
  g.save();
  g.translate(x, y);
  g.rotate(angle);
  g.scale(k, sy);
  fn();
  g.restore()
}
function rect(x, y, w, h, c) {
  g.fillStyle = c;
  g.fillRect(x, y, w, h)
}
function oval(x, y, w, h, c, a = 0) {
  g.fillStyle = c;
  g.beginPath();
  g.ellipse(x, y, Math.max(0, w), Math.max(0, h), a, 0, TAU);
  g.fill()
}
function poly(c, ...p) {
  g.beginPath();
  for (let i = 0; i < p.length; i += 2) i ? g.lineTo(p[i], p[i + 1]) : g.moveTo(p[0], p[1]);
  g.closePath();
  g.fillStyle = c;
  g.fill()
}
function stroke(c, w, ...p) {
  g.beginPath();
  for (let i = 0; i < p.length; i += 2) i ? g.lineTo(p[i], p[i + 1]) : g.moveTo(p[0], p[1]);
  g.lineWidth = w;
  g.strokeStyle = c;
  g.stroke()
}
function grad(y, y2, ...cs) {
  const p = g.createLinearGradient(0, y, 0, y2);
  cs.forEach((c, i) => p.addColorStop(i / (cs.length - 1), c));
  return p
}
function path(c, d, line, w = 1) {
  const p = typeof d === 'string' ? new Path2D(d) : d;
  if (c) {
    g.fillStyle = c;
    g.fill(p)
  }
  if (line) {
    g.strokeStyle = line;
    g.lineWidth = w;
    g.stroke(p)
  }
  return p
}
const pen = (c, w, d) => path(null, d, c, w);
function inside(d, draw) {
  g.save();
  g.clip(typeof d === 'string' ? new Path2D(d) : d);
  draw();
  g.restore()
}
function glow(x, y, r, c) {
  const p = g.createRadialGradient(x, y, 0, x, y, r);
  p.addColorStop(0, c);
  p.addColorStop(1, c.slice(0, 7) + '00');
  rect(x - r, y - r, r * 2, r * 2, p)
}
function random(seed) {
  let v = seed >>> 0;
  return (a = 0, b = 1) => {
    v ^= v << 13;
    v ^= v >>> 17;
    v ^= v << 5;
    return a + (b - a) * (v >>> 0) / 4294967296
  }
}
const swatch = (a, b, u) => {
  let c = '#';
  for (let j = 1; j < 7; j += 2)
    c += Math.round(mix(parseInt(a.slice(j, j + 2), 16), parseInt(b.slice(j, j + 2), 16), clamp(u)))
             .toString(16)
             .padStart(2, '0');
  return c
};
function leaf(x, y, dx, dy, r, c) {
  const k = r / (Math.hypot(dx, dy) || 1), a = -dy * k, b = dx * k;
  g.fillStyle = c;
  g.beginPath();
  g.moveTo(x, y);
  g.quadraticCurveTo(x + .38 * dx + a, y + .38 * dy + b, x + dx, y + dy);
  g.quadraticCurveTo(x + .5 * dx - a * 1.3, y + .5 * dy - b * 1.3, x, y);
  g.fill()
}
function sunlight(x, y, scale = 1) {
  at(x, y, scale, () => {
    glow(0, 0, 167, '#fff5bdc9');
    oval(0, 0, 38, 38, '#fffada');
    glow(0, 0, 89, '#fffbdc8c')
  })
}
const moods = {
  dawn: ['#7fbbc4', '#ffe9b7', '#fff0c1', '#93aca2', '#638478', '#304f47', '#b9b35f', '#526432'],
  jade: ['#71b7da', '#e4f5f0', '#f7fec8', '#9ebace', '#639789', '#275a53', '#a7d750', '#407443'],
  reed: ['#779448', '#ebef9a', '#ffffbd', '#b4d063', '#749642', '#27412c', '#b0d553', '#325b28'],
  ember: ['#20234e', '#735282', '#ffae72', '#604978', '#39476d', '#1a2a46', '#677b45', '#263147'],
  dam: ['#192944', '#456783', '#99cdc0', '#49667d', '#2c5063', '#132c3b', '#65906b', '#1d4243'],
};
function cloudbank(r, x, y, w, h, c) {
  for (let i = 0; i < 88; i++) {
    const a = r(-1, 1), b = (1 - a * a), s = r(.19, 1);
    oval(x + w * a, y + b * r(-h, h * .32), r(.06, .34) * w, h * b * s * .46, c, -.062)
  }
}
function peak(x, y, k, c, lit, r) {
  at(x, y, k, () => {
    const silhouette =
        'M-348 284 Q-239 215 -206 173 L-180 164 -116 107 -102 103 -89 76 -64 66 -21 25 -15 24 0 0 10 16 18 18 24 37 60 60 71 82 85 84 141 140 156 144 212 201 320 289V410H-348Z';
    path(c, silhouette);
    inside(silhouette, () => {
      path(
          lit,
          'M-263 201L-34 -23 15 6 43 63 21 47 39 97 7 76 2 59 -14 78 -33 83 -69 132 -66 100 -160 162 -97 98 -232 216Z');
      path('#ffffffb0', 'M-141 121L-77 50 1 -10 33 48 10 33 18 65 -5 32 -30 70 -21 48 -74 93 -68 83Z');
      for (let j = 0; j < 390; j++) {
        const a = r(-170, 170), b = r(0, 238);
        leaf(a, b, r(4, 29) * Math.sign(a), r(6, 76), r(1, 13), j % 2 ? '#f9ffe726' : '#1a486115')
      }
    });
  })
}
function cedar(x, y, h, c, r) {
  const w = h * r(.118, .217), tilt = r(-.08, .08) * h;
  stroke(c, h * .019, x, y, x + tilt, y - h);
  for (let j = 0; j < 31; j++) {
    let f = (j + 1) / 32, b = y - h + f * h * .88, a = x + tilt * (1 - f * .88);
    let len = (.065 + Math.pow(f, .75)) * w * r(.59, 1.22);
    for (let s of [-1, 1]) {
      let end = a + s * len, drop = h * .062 * r(.54, 1.57);
      leaf(a, b - h * .017, end - a, drop, len * .167 + 1, c);
      for (let l = 0; l < 6; l++)
        leaf(mix(a, end, l / 6), b + drop * l / 6, r(.1, .48) * len * s, r(.014, .069) * h, r(.004, .023) * h, c);
    }
  }
}
function ridgeLayer(p, night, r) {
  rect(-240, -100, 1440, 740, grad(-50, 341, ...p.slice(0, 3)));
  for (let i = 0; i < 22; i++)
    cloudbank(r, r(-140, 1110), r(12, 211), r(36, 209), r(7, 29), night ? '#eaccdc09' : '#f7fffd0d');
  if (!night) sunlight(648, 104, 1.04);
  peak(994, 111, 1.07, p[3], p[1], r);
  peak(89, 102, .87, p[3], p[1], r);
  peak(372, 38, .98, p[3], swatch(p[3], p[1], .56), r);
  for (let j = 0; j < 26; j++)
    cloudbank(r, r(-180, 1200), r(133, 257), r(90, 264), r(6, 28), night ? '#a9c1d70d' : '#fffdf511');
  rect(-240, 56, 1440, 314, grad(56, 336, p[1] + '00', p[1] + '9c'));
}
function canopy(x, y, w, h, shade, sun, r) {
  for (let j = 0; j < 98; j++) {
    const a = r() * TAU, b = Math.sqrt(r()), u = x + w * cos(a) * b, v = y + h * sin(a) * b;
    const c = swatch(shade, sun, .33 + .47 * (y - v) / h + .1 * (x - u) / w + r(-.12, .27));
    const size = w * r(.069, .247);
    oval(u, v, size * .67, size * .63, c);
    for (let n = 0; n < 24; n++) {
      let d = r(0, TAU), q = size * r(.54, 1.3);
      leaf(u, v, q * cos(d), q * sin(d), q * r(.13, .41), c);
    }
  }
}
function grove(p, r) {
  for (let j = 0; j < 3; j++) {
    const y = x => 229 + j * 54 + 33 * sin(.011 * x + j * .48) + cos(x * .005 + 1.17) * 19;
    const c = swatch(p[4], p[5], j * .36);
    for (let n = 0; n < 108; n++) {
      let x = r(-193, 1177);
      cedar(x, y(x) + r(3, 46), r(42, 103) + j * 13, swatch(c, p[1], r(.02, .29)), r)
    }
    let pts = [-210, 562];
    for (let x = -210; x <= 1180; x += 8) pts.push(x, y(x) + r(-6, 4));
    poly(c, ...pts, 1188, 580);
    rect(-240, 123, 1440, 369, grad(123, 405, p[2] + '00', p[2] + (j == 2 ? '17' : '77')));
  }
  for (let i = 0; i < 21; i++)
    canopy(i * 71 - 191, r(269, 352), r(57, 110), r(34, 75), p[5], swatch(p[6], p[5], .23), r)
}
function bamboo(x, y, w, h, lean, color, r) {
  at(x, y, 1, () => {
    const b = g.createLinearGradient(-w, 0, w, 0);
    b.addColorStop(0, swatch(color, '#051525', .43));
    b.addColorStop(.48, color);
    b.addColorStop(.8, swatch(color, '#bcd680', .19));
    b.addColorStop(1, color);
    rect(-w, -h, w * 2, h, b);
    for (let a = 0; a < h; a += w * 6.76) {
      path(b, 'M' + (-w) + ' ' + (-a) + 'q-7 -4 0 -8h' + (2 * w) + 'q6 5 0 8Z');
      stroke('#16212c5e', w * .162, -w, -a, w, -a + 1);
      stroke('#ffffc34c', w * .081, -w, -a - 4, w, -a - 3);
      if (r() > .43) twig(0, -a, w * .051, c => swatch(color, '#081719', c * .23), r)
    }
  }, lean);
}
function twig(x, y, k, tone, r) {
  const s = r() > .5 ? 1 : -1;
  at(x, y, k, () => {
    pen(tone(.8), 2.1, 'M0 0 Q58 -60 191 -48');
    for (let n = 0; n < 19; n++) {
      const v = r(.16, 1), a = 169 * v, b = -99 * v + v * v * 49;
      leaf(a, b, r(18, 89), r(-49, 76), r(4, 11), tone(r()));
    }
  }, r(-.22, .13), k * s);
}

// Wind chimes and the burned meadow share the bamboo silhouette.
for (const [row, name] of ['dawn', 'jade', 'reed', 'ember', 'dam'].entries()) {
  const plate = createCanvas(2304, 768), r = random(7413), p = moods[name];
  g = plate.getContext('2d');
  g.scale(1.6, 1.6);
  g.translate(240, 51);
  g.lineCap = 'round';
  g.lineJoin = 'round';
  ridgeLayer(p, row >= 3, r);
  grove(p, r);
  if (row === 2 || row === 3) {
    rect(-240, -100, 1440, 740, grad(-10, 417, p[5] + 'bb', p[2] + 'd9', p[4] + '8a'));
    for (let j = 0; j < 81; j++) {
      const c = swatch(p[5], p[4], r(.06, .87));
      bamboo(r(-236, 1178), 458, r(3, 12), 710, r(-.31, .34), c, r);
    }
    glow(541, 177, 487, row === 2 ? '#eeff95ba' : '#ff975d60');
  }
  for (let i = 0; i < 15; i++) {
    const x = r(-240, 1200);
    if (x < 240 || x > 770) canopy(x, r(70, 298), r(63, 163), r(65, 151), p[5], p[6], r)
  }
  output.drawImage(plate, 0, row * 768)
}
writeFileSync(resolve(__dirname, '../src/bin/hero3d/cinema/horizon.png'), result.toBuffer('image/png'));
