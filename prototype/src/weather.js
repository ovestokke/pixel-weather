export function canShowSun(hour) {
  return !hour.polarNight && hour.solarElevation > 0 && hour.precipitation <= 0 && hour.cloudCover < 0.75;
}

export function hourIndexFromPointer(normalizedX, count = 24) {
  const clamped = Math.max(0, Math.min(1, normalizedX));
  return Math.min(count - 1, Math.floor(clamped * count));
}

// The global light comes from the upper-left. Keeping the disc in the open
// upper-left sky avoids the title, temperature, cliff and waterfall.
export function sunPosition(hour) {
  return {
    x: 90,
    y: Math.max(60, Math.min(102, 100 - Math.round(hour.solarElevation * 1.15))),
  };
}

export const MOON_POSITION = Object.freeze({ x: 104, y: 66 });

export function rainDropPosition(seed, travel) {
  const baseX = Math.floor(hash(seed + 1100) * 280);
  const baseY = Math.floor(hash(seed + 1300) * 200);
  return {
    x: ((baseX - travel) % 280 + 280) % 280 - 20,
    y: ((baseY + travel * 2) % 200 + 200) % 200 - 6,
  };
}

export function hash(n) {
  let x = n | 0;
  x = Math.imul(x ^ (x >>> 16), 0x45d9f3b);
  x = Math.imul(x ^ (x >>> 16), 0x45d9f3b);
  return ((x ^ (x >>> 16)) >>> 0) / 4294967296;
}

function pixelDisc(ctx, cx, cy, radius, color) {
  ctx.fillStyle = color;
  for (let y = -radius; y <= radius; y++) {
    const half = Math.floor(Math.sqrt(radius * radius - y * y));
    ctx.fillRect(cx - half, cy + y, half * 2 + 1, 1);
  }
}

function cloud(ctx, x, y, size, color, shade) {
  // Deliberate stepped clusters, not scaled sprites or soft ellipses.
  ctx.fillStyle = shade;
  ctx.fillRect(x + 3 * size, y + 4 * size, 17 * size, 3 * size);
  ctx.fillRect(x + 7 * size, y + 7 * size, 13 * size, size);
  ctx.fillStyle = color;
  ctx.fillRect(x + 2 * size, y + 3 * size, 17 * size, 3 * size);
  ctx.fillRect(x + 5 * size, y + size, 6 * size, 3 * size);
  ctx.fillRect(x + 10 * size, y, 5 * size, 4 * size);
  ctx.fillRect(x + 15 * size, y + 2 * size, 5 * size, 3 * size);
  ctx.fillRect(x, y + 4 * size, 5 * size, size);
}

export function drawCelestial(ctx, hour, p, frame) {
  if (canShowSun(hour)) {
    const sun = sunPosition(hour);
    pixelDisc(ctx, sun.x, sun.y, 9, p.ink);
    pixelDisc(ctx, sun.x - 2, sun.y - 2, 6, p.horizon);
    return;
  }
  if (hour.solarElevation < -6 && hour.cloudCover < 0.6 && hour.precipitation <= 0) {
    for (let i = 0; i < 25; i++) {
      const x = 9 + Math.floor(hash(i + 31) * 236);
      const y = 8 + Math.floor(hash(i + 99) * 84);
      // Keep the HUD text fields calm, but let stars fill the rest of the sky.
      if ((x < 125 && y < 40) || (x > 180 && y < 52)) continue;
      ctx.fillStyle = (i + Math.floor(frame / 18)) % 7 === 0 ? p.muted : p.snow;
      ctx.fillRect(x, y, i % 6 === 0 ? 2 : 1, 1);
    }
    const moon = MOON_POSITION;
    pixelDisc(ctx, moon.x, moon.y, 8, p.trim);
    ctx.fillStyle = p.snow;
    ctx.fillRect(moon.x - 4, moon.y - 5, 3, 2);
    ctx.fillRect(moon.x + 3, moon.y + 1, 2, 3);
    ctx.fillRect(moon.x - 6, moon.y + 3, 2, 2);
  }
}

export function drawClouds(ctx, hour, p, frame) {
  const drift = Math.floor(frame / 18);
  if (hour.cloudCover < 0.75 && hour.precipitation <= 0) {
    if (hour.cloudCover > 0.15) cloud(ctx, ((20 + drift) % 280) - 20, 39, 1, p.cloud, p.cloudShade);
    if (hour.cloudCover > 0.3) cloud(ctx, ((111 + drift) % 300) - 20, 68, 1, p.cloud, p.cloudShade);
    if (hour.cloudCover > 0.5) cloud(ctx, ((196 + drift) % 320) - 22, 52, 2, p.cloudShade, p.rock);
    if (hour.cloudCover > 0.65) cloud(ctx, ((300 + drift) % 320) - 20, 20, 1, p.cloud, p.cloudShade);
    return;
  }
  cloud(ctx, ((-12 + drift) % 280) - 20, 26, 2, p.cloud, p.cloudShade);
  cloud(ctx, ((74 + drift) % 300) - 20, 51, 2, p.cloudShade, p.rock);
  cloud(ctx, ((164 + drift) % 310) - 20, 20, 2, p.cloud, p.cloudShade);
  cloud(ctx, ((210 + drift) % 320) - 20, 76, 1, p.cloudShade, p.rockShade);
}

export function drawWaterEffects(ctx, hour, p, frame) {
  const step = Math.floor(frame / 2);
  // Short horizontal clusters create a moving, reflective surface without alpha.
  for (let i = 0; i < 48; i++) {
    const y = 126 + Math.floor(hash(i + 200) * 62);
    const width = 2 + Math.floor(hash(i + 400) * 11);
    const speed = i % 3 === 0 ? 1 : -1;
    const x = ((Math.floor(hash(i + 600) * 256) + step * speed) % 270 + 270) % 270 - 7;
    ctx.fillStyle = i % 5 === 0 ? p.foam : p.waterLight;
    ctx.fillRect(x, y, width, 1);
    if (i % 4 === 0) ctx.fillRect(x + 3, y + 1, Math.max(2, width - 5), 1);
  }
  if (canShowSun(hour)) {
    // Broken reflection under the sun, narrow near the horizon and broader nearby.
    const sun = sunPosition(hour);
    for (let y = 126; y < 188; y += 4) {
      const spread = 3 + Math.floor((y - 120) / 8);
      const wobble = Math.floor(hash(y + step) * 7) - 3;
      const width = 3 + ((y + step) % Math.max(4, spread));
      ctx.fillStyle = y % 8 === 0 ? p.foam : p.horizon;
      ctx.fillRect(sun.x + wobble - Math.floor(width / 2), y, width, 2);
    }
  }
  if (hour.precipitation > 0) {
    for (let i = 0; i < 17; i++) {
      const cx = 13 + Math.floor(hash(i + 800) * 229);
      const cy = 137 + Math.floor(hash(i + 900) * 48);
      const phase = (Math.floor(frame / 3) + i) % 5;
      if (phase === 4) continue;
      const rx = 2 + phase * 2;
      const ry = phase < 2 ? 1 : 2;
      ctx.fillStyle = phase < 2 ? p.foam : p.waterLight;
      ctx.fillRect(cx - rx + 2, cy - ry, rx * 2 - 4, 1);
      ctx.fillRect(cx - rx + 2, cy + ry, rx * 2 - 4, 1);
      ctx.fillRect(cx - rx, cy, 2, 1);
      ctx.fillRect(cx + rx - 1, cy, 2, 1);
    }
  }
}

export function drawRain(ctx, hour, p, frame) {
  if (hour.precipitation <= 0) return;
  const count = Math.min(76, 30 + Math.round(hour.precipitation * 10));
  const travel = frame * 3;
  ctx.fillStyle = p.rain;
  for (let i = 0; i < count; i++) {
    const { x, y } = rainDropPosition(i, travel);
    const length = i % 4 === 0 ? 5 : 3;
    // The head falls down-left; every tail pixel extends up-right along the
    // same diagonal, so motion and streak orientation now agree.
    for (let j = 0; j < length; j++) ctx.fillRect(x + j, y - j * 2, 1, 2);
  }
}

export function drawWaterfallEffects(ctx, p, frame) {
  const step = Math.floor(frame / 4) % 3;
  ctx.fillStyle = p.foam;
  ctx.fillRect(203 - step, 75 + step * 4, 1, 4);
  ctx.fillRect(200, 89 + step * 3, 1, 3);
  ctx.fillRect(198 - step, 106 + step * 2, 2, 3);
  ctx.fillRect(194, 117 + step, 2, 3);
  ctx.fillRect(190 + step * 3, 129, 3, 1);
  ctx.fillRect(187 + step * 2, 133, 4, 1);
  ctx.fillRect(189 + step * 2, 137, 3, 1);
}
