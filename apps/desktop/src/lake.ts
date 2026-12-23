// Procedural mountain & lake woodblock landscape (Warm Paper sunrise / Dusk Blue moonrise).
// Static canvas only repaints when container dimensions or light/dark theme change.
export function paintLake(canvas: HTMLCanvasElement, night: boolean): void {
  const ratio = Math.min(2, window.devicePixelRatio || 1);
  const w = Math.round(canvas.clientWidth * ratio);
  const h = Math.round(canvas.clientHeight * ratio);
  if (!w || !h) return;

  const cache = `${w}-${h}-${night ? 1 : 0}`;
  if (canvas.dataset.paint === cache) return;
  canvas.dataset.paint = cache;

  canvas.width = w;
  canvas.height = h;
  const c = canvas.getContext("2d", { willReadFrequently: true });
  if (!c) return;

  const cover = canvas.classList.contains("cover");
  const W = 1200;
  const H = (h / w) * W;
  const sceneH = cover ? Math.min(H, 1050) : Math.min(H, 270);
  const Y = H - sceneH;
  c.scale(w / W, w / W);

  let seed = 714;
  const rand = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const hue = (a: string, b: string) => (night ? b : a);
  const base = hue("#faf8f2", "#1c2127");

  const gradient = (
    x: number,
    y: number,
    a: number,
    b: number,
    colors: [number, string][]
  ) => {
    const g = c.createLinearGradient(x, y, a, b);
    for (const [k, color] of colors) g.addColorStop(k, color);
    return g;
  };
  const rect = (x: number, y: number, r: number, s: number, color: string | CanvasGradient) => {
    c.fillStyle = color;
    c.fillRect(x, y, r, s);
  };
  const disk = (x: number, y: number, r: number, color: string) => {
    c.fillStyle = color;
    c.beginPath();
    c.arc(x, y, r, 0, 2 * Math.PI);
    c.fill();
  };
  const line = (x: number, y: number, a: number, b: number, col: string, size: number) => {
    c.strokeStyle = col;
    c.lineWidth = size;
    c.beginPath();
    c.moveTo(x, y);
    c.lineTo(a, b);
    c.stroke();
  };

  const horizon = Y + sceneH * (cover ? 0.77 : 0.76);
  const sx = cover ? 915 : 867;
  const sy = Y + sceneH * (cover ? 0.34 : 0.362);
  const radius = Math.min(cover ? 63 : 36, sceneH * 0.155);

  rect(
    0,
    0,
    W,
    H,
    gradient(0, 0, 0, horizon, [
      [0, base],
      [0.44, hue("#fcf2de", "#262f3a")],
      [0.8, hue("#ffdfbf", "#434457")],
      [1, hue("#fbd8bd", "#605567")],
    ])
  );

  if (night) {
    for (let i = 0; i < (cover ? 135 : 27); i++) {
      const x = rand() * W;
      const y = rand() * horizon;
      disk(x, y, rand() * 0.8 + 0.28, `rgba(252,235,196,${rand() * 0.6 + 0.16})`);
    }
  }

  disk(sx, sy, radius, hue("#e46741", "#ffdfaa"));
  for (let i = 0; i < 48; i++) {
    const x = sx + rand() * 540 - 230;
    const y = sy + rand() * radius * 1.75 - radius * 0.35;
    rect(x, y, 15 + rand() * 110, rand() * 1.9, hue("#fff8eb4e", "#e3e0ca0b"));
  }

  rect(
    0,
    horizon,
    W,
    H - horizon,
    gradient(0, horizon, 0, H, [
      [0, hue("#f6dfc9", "#645768")],
      [1, hue("#bccccc", "#192834")],
    ])
  );

  for (let i = 0; i < 1250; i++) {
    const t = rand();
    const y = horizon + t * (H - horizon);
    if (i < 920) {
      rect(rand() * W, y, 2 + rand() * 45, 0.21 + rand() * 0.88, hue("#fff9eb9d", "#e9e8f01d"));
    } else {
      rect(
        sx + (rand() - 0.5) * (radius + 100 * t),
        y,
        rand() * 28,
        0.3 + rand() * 0.95,
        hue("#f8975783", "#f9cc8391")
      );
    }
  }

  const ridge = (
    points: [number, number][],
    col: string,
    top: number,
    fuzz: number,
    pines = 0
  ) => {
    let k = 1;
    const height = (x: number) => {
      while (k < points.length - 1 && points[k][0] < x) k++;
      const [ax, ay] = points[k - 1];
      const [bx, by] = points[k];
      const t = (x - ax) / (bx - ax);
      return (
        Y +
        sceneH * (ay + (by - ay) * (t * 0.55 + 0.45 * (0.5 - 0.5 * Math.cos(t * Math.PI)))) +
        fuzz *
          (Math.sin(x * 0.036) +
            Math.cos(x * 0.087) * 0.44 +
            Math.sin(x * 0.34) * 0.27 +
            Math.cos(x * 0.65) * 0.19 +
            (rand() - 0.5) * 0.86)
      );
    };

    const vals: [number, number][] = [];
    const lastX = points[points.length - 1][0];
    for (let x = points[0][0]; x <= lastX; x += 0.6) {
      const y = height(x);
      if (y > top) continue;
      vals.push([x, y]);
      if (!pines || rand() > 0.43) continue;
      const dz = (0.18 + rand() * 0.85) * pines;
      line(x, y + 1, x, y - dz, col, 0.6);
      for (let i = 0; i < dz; i += 1.3) {
        line(x, y - dz + i, x + (rand() - 0.5) * i * 0.78, y - dz + i + rand() * dz * 0.14, col, 0.8);
      }
    }
    if (!vals.length) return;
    c.fillStyle = col;
    c.beginPath();
    c.moveTo(vals[0][0], top);
    for (const [x, y] of vals) c.lineTo(x, y);
    c.lineTo(vals[vals.length - 1][0], top);
    c.closePath();
    c.fill();

    for (let i = 0; i < vals.length / 2; i++) {
      const [x, y] = vals[Math.floor(rand() * vals.length)];
      const depth = Math.min((H - top) * 0.96, (top - y) * 0.58);
      c.globalAlpha = rand() * 0.19;
      rect(x, top + rand() * depth, 4 + rand() * 18, 0.4 + rand() * 0.8, col);
    }
    c.globalAlpha = 1;
  };

  const t = sceneH / 205;
  ridge(
    [[0, 0.44], [153, 0.39], [374, 0.61], [437, 0.55], [550, 0.58], [696, 0.33], [732, 0.42], [760, 0.39], [824, 0.55], [903, 0.43], [946, 0.48], [1034, 0.3], [1140, 0.33], [1200, 0.29]],
    hue("#dfb6a1", "#67596b"),
    horizon,
    2.5 * t
  );
  ridge(
    [[0, 0.47], [172, 0.52], [420, 0.48], [535, 0.55], [637, 0.43], [753, 0.58], [831, 0.65], [986, 0.41], [1036, 0.44], [1104, 0.33], [1200, 0.47]],
    hue("#ae9995", "#454860"),
    horizon,
    1.4 * t
  );
  ridge(
    [[0, 0.55], [224, 0.47], [370, 0.65], [447, 0.62], [577, 0.5], [698, 0.68], [764, 0.7], [806, 0.76], [850, 0.79], [988, 0.58], [1045, 0.61], [1160, 0.48], [1200, 0.44]],
    hue("#818a90", "#343c52"),
    horizon,
    1.6 * t
  );

  rect(
    0,
    horizon - sceneH * 0.23,
    W,
    sceneH * 0.235,
    gradient(0, horizon - sceneH * 0.23, 0, horizon, [
      [0, hue("#f7eee200", "#95768700")],
      [1, hue("#f6e2cdde", "#927480ad")],
    ])
  );

  ridge(
    [[0, 0.52], [203, 0.58], [275, 0.61], [384, 0.65], [524, 0.73], [554, 0.71], [645, 0.767], [739, 0.782], [772, 0.817]],
    hue("#586e75", "#263444"),
    horizon + sceneH * 0.054,
    1.2 * t,
    4 * t
  );
  ridge(
    [[895, 0.79], [981, 0.702], [1005, 0.667], [1043, 0.68], [1130, 0.49], [1200, 0.454]],
    hue("#495f66", "#222d40"),
    horizon + sceneH * 0.016,
    1.3 * t,
    4.6 * t
  );
  ridge(
    [[998, 0.869], [1045, 0.807], [1089, 0.782], [1130, 0.733], [1200, 0.585]],
    hue("#293f48", "#141f2e"),
    horizon + sceneH * 0.105,
    1.4 * t,
    9 * t
  );

  if (cover) {
    ridge(
      [[0, 0.57], [80, 0.6], [172, 0.71], [243, 0.74], [320, 0.8], [402, 0.847], [523, 0.891]],
      hue("#384f58", "#192433"),
      horizon + sceneH * 0.119,
      1.3 * t,
      10 * t
    );
    ridge(
      [[0, 0.68], [138, 0.823], [304, 0.936], [460, 0.957]],
      hue("#1d3540", "#121c29"),
      horizon + sceneH * 0.19,
      1.5 * t,
      12 * t
    );
    ridge(
      [[665, 1.025], [816, 0.983], [935, 0.896], [1043, 0.88], [1123, 0.8], [1200, 0.71]],
      hue("#203841", "#101b29"),
      H,
      1.9 * t,
      10 * t
    );
  }

  const bird = (x: number, y: number, r: number) => {
    c.save();
    c.translate(x, y);
    c.scale(r, r);
    c.rotate(-0.16);
    c.fillStyle = hue("#423331", "#e1d2b9");
    c.beginPath();
    c.moveTo(0, 0);
    c.bezierCurveTo(-5, -5, -9, -4, -14, -5);
    c.bezierCurveTo(-7, -5, -5, -7, 0, -2);
    c.bezierCurveTo(2, -6, 7, -8, 13, -8);
    c.bezierCurveTo(9, -7, 6, -7, 0, 0);
    c.fill();
    c.restore();
  };
  bird(sx + 84, sy - radius * 0.68, 0.83);
  bird(sx + 112, sy - radius * 0.89, 0.52);
  bird(sx + 100, sy - radius * 0.32, 0.35);

  if (!cover) {
    rect(
      0,
      0,
      W,
      H,
      gradient(0, 0, W, 0, [
        [0, base],
        [0.25, base],
        [0.37, `${base}f5`],
        [0.52, `${base}a4`],
        [0.68, `${base}00`],
      ])
    );
  } else {
    rect(
      0,
      0,
      W,
      H,
      gradient(0, 0, 0, H, [
        [0, `${base}88`],
        [0.54, `${base}1f`],
        [0.78, `${base}00`],
      ])
    );
  }

  const img = c.getImageData(0, 0, w, h);
  const data = img.data;
  for (let j = 0; j < data.length; j += 4) {
    const x = ((j / 4) % w) / w;
    const noise =
      (rand() + rand() - 1) * (night ? 8 : 11) * (cover ? 1 : Math.max(0, Math.min(1, (x - 0.23) * 3)));
    data[j] += noise;
    data[j + 1] += noise;
    data[j + 2] += noise;
  }
  c.putImageData(img, 0, 0);
}
