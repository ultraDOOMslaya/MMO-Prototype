(function (global) {
  const TILE_SIZE = 16;
  const SCALE = 1.5;

  function makeGrassTile() {
    const base = document.createElement("canvas");
    base.width = TILE_SIZE;
    base.height = TILE_SIZE;

    const tCtx = base.getContext("2d");
    tCtx.imageSmoothingEnabled = false;

    const colors = {
      base: "#90cf5e",
      light: "#b7e48d",
      dark: "#76a943",
    };

    // Draw the tiny, seamless 16x16 texture
    function drawBaseTexture() {
      tCtx.fillStyle = colors.base;
      tCtx.fillRect(0, 0, TILE_SIZE, TILE_SIZE);

      tCtx.fillStyle = colors.dark;
      // Draw small shadow clusters for texture depth
      // These are carefully placed to avoid seams
      tCtx.fillRect(2, 3, 1, 2);
      tCtx.fillRect(3, 4, 2, 1);
      tCtx.fillRect(10, 10, 1, 1);
      tCtx.fillRect(11, 11, 1, 2);
      tCtx.fillRect(13, 2, 2, 1);
      tCtx.fillRect(0, 14, 1, 2); // Edge wrap

      tCtx.fillStyle = colors.light;
      // Draw tiny highlights
      tCtx.fillRect(5, 5, 1, 1);
      tCtx.fillRect(12, 4, 1, 1);
      tCtx.fillRect(7, 13, 1, 1);
      tCtx.fillRect(15, 7, 1, 1); // Edge wrap
    }

    drawBaseTexture();

    const scaled = document.createElement("canvas");
    scaled.width = Math.round(TILE_SIZE * SCALE);
    scaled.height = Math.round(TILE_SIZE * SCALE);
    const sCtx = scaled.getContext("2d");
    sCtx.imageSmoothingEnabled = false;
    sCtx.drawImage(base, 0, 0, scaled.width, scaled.height);
    return scaled;
  }

  let cachedPattern = null;

  function fillPixelGrass(ctx, width, height) {
    ctx.save();
    ctx.imageSmoothingEnabled = false;

    if (!cachedPattern) {
      const tile = makeGrassTile();
      cachedPattern = ctx.createPattern(tile, "repeat");
    }

    ctx.fillStyle = cachedPattern;
    ctx.fillRect(0, 0, width, height);
    ctx.restore();
  }

  global.fillPixelGrass = fillPixelGrass;
})(typeof window !== "undefined" ? window : globalThis);
