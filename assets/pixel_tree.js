(function (global) {
  function drawPixelTree(ctx, x, y, p) {
    ctx.save();
    ctx.translate(x, y);
    ctx.imageSmoothingEnabled = false;

    const colors = {
      trunk: "#5d3a1a",
      trunkDark: "#4a2e15",
      leaf: "#1f4f2b",
      leafDark: "#16361e",
      leafLight: "#2e6a3a",
    };

    function px(pxX, pxY, color) {
      ctx.fillStyle = color;
      ctx.fillRect(pxX * p, pxY * p, p, p);
    }

    // deterministic noise to avoid per-frame flicker
    function noise01(ix, iy) {
      const s = Math.sin(ix * 12.9898 + iy * 78.233) * 43758.5453;
      return s - Math.floor(s);
    }

    // --- 1. Main Trunk ---
    for (let yy = 15; yy < 52; yy++) {
      px(30, yy, colors.trunk);
      px(31, yy, colors.trunk);
      px(32, yy, colors.trunkDark);
    }

    // --- 2. Roots ---
    const roots = [
      [29, 52], [28, 53], [27, 54], [26, 54],
      [33, 52], [34, 53], [35, 54], [36, 54],
      [30, 52], [31, 52], [32, 52],
    ];
    roots.forEach(r => px(r[0], r[1], colors.trunkDark));

    // --- 3. Thickened & Lengthened Branches ---
    function drawThickBranch(startX, startY, segments, isLeft) {
      segments.forEach(seg => {
        const xx = isLeft ? startX - seg.dx : startX + seg.dx;
        const yy = startY + seg.dy;
        px(xx, yy, colors.trunk);
        px(xx, yy + 1, colors.trunkDark);
        px(isLeft ? xx + 1 : xx - 1, yy, colors.trunk);
      });
    }

    const leftPath = [
      { dx: 1, dy: 12 }, { dx: 2, dy: 11 }, { dx: 3, dy: 10 },
      { dx: 4, dy: 10 }, { dx: 5, dy: 9 }, { dx: 6, dy: 9 },
      { dx: 7, dy: 8 }, { dx: 8, dy: 8 }, { dx: 9, dy: 8 },
    ];
    const rightPath = [
      { dx: 1, dy: 12 }, { dx: 2, dy: 11 }, { dx: 3, dy: 10 },
      { dx: 4, dy: 10 }, { dx: 5, dy: 9 }, { dx: 6, dy: 9 },
      { dx: 7, dy: 8 }, { dx: 8, dy: 8 }, { dx: 9, dy: 8 },
    ];

    drawThickBranch(30, 15, leftPath, true);
    drawThickBranch(32, 15, rightPath, false);

    // --- 4. Leaf Balls ---
    function drawLeafBall(cx, cy) {
      const r = 7;
      for (let yy = -r; yy <= r; yy++) {
        for (let xx = -r; xx <= r; xx++) {
          if (xx * xx + yy * yy <= r * r) {
            let c = colors.leaf;
            if (xx + yy > 4) c = colors.leafDark;
            if (xx + yy < -4) c = colors.leafLight;
            if (noise01(cx + xx, cy + yy) > 0.85) c = colors.leafDark;
            px(cx + xx, cy + yy, c);
          }
        }
      }
    }

    drawLeafBall(31, 10);
    drawLeafBall(20, 22);
    drawLeafBall(42, 22);

    ctx.restore();
  }

  global.drawPixelTree = drawPixelTree;
})(typeof window !== "undefined" ? window : globalThis);
