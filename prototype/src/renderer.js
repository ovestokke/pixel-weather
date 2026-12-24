import { paletteFor } from "./palettes.js";
import { drawText, drawDegree, textWidth } from "./font.js";
import { drawCelestial, drawClouds, drawRain, drawWaterEffects, drawWaterfallEffects } from "./weather.js";
import { drawFjordSky, drawFjordTerrain, drawFjordForeground } from "./motifs/fjord.js";
import { drawHourGraph } from "./graph.js";

export const ART_SIZE = 256;

export function renderWeather(ctx, fixture, selected, frame) {
  const hour = fixture.hours[selected];
  const p = paletteFor(hour);
  ctx.imageSmoothingEnabled = false;
  ctx.clearRect(0, 0, ART_SIZE, ART_SIZE);

  // Depth order: celestial bodies and clouds sit behind the mountain ridges.
  drawFjordSky(ctx, p);
  drawCelestial(ctx, hour, p, frame);
  drawClouds(ctx, hour, p, frame);
  drawFjordTerrain(ctx, p);
  drawWaterEffects(ctx, hour, p, frame);
  drawWaterfallEffects(ctx, p, frame);
  drawFjordForeground(ctx, p, frame);
  drawRain(ctx, hour, p, frame);

  // Readable outlined text instead of a heavy plaque covering the sky.
  // Only the place name is drawn; no condition label or fixture badge.
  drawText(ctx, fixture.name, 9, 9, 2, p.ink, { outline: p.ui });

  // Large temperature with matching shadow on both digits and degree sign.
  const temp = String(Math.round(hour.temperature));
  const tempWidth = textWidth(temp, 5, true);
  const tempX = 243 - tempWidth;
  const shadowOffset = 2;
  drawText(ctx, temp, tempX, 10, 5, p.ink, { large: true, shadow: p.ui, shadowOffset });
  drawDegree(ctx, tempX + tempWidth + 3, 10, 2, p.ink, { shadow: p.ui, shadowOffset });

  drawHourGraph(ctx, fixture, selected, p);
  return p;
}
