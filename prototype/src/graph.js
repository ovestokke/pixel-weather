import { drawText } from "./font.js";

export const GRAPH = { x: 26, width: 216, top: 204, bottom: 240, baseline: 236, slot: 9 };

export function drawHourGraph(ctx, fixture, selected, p) {
  ctx.fillStyle = p.ui;
  ctx.fillRect(0, 190, 256, 66);
  ctx.fillStyle = p.uiRaised;
  ctx.fillRect(0, 190, 256, 2);

  const hour = fixture.hours[selected];
  const temperatures = fixture.hours.map(h => Number(h.temperature) || 0);
  const minTemp = Math.min(...temperatures);
  const maxTemp = Math.max(...temperatures);
  const range = Math.max(1, maxTemp - minTemp);
  const maxRain = Math.max(0.5, ...fixture.hours.map(h => Number(h.precipitation) || 0));

  // The header always carries time, temperature, wind and precipitation.
  const temp = Math.round(Number(hour.temperature) || 0);
  const wind = (Number(hour.windSpeed) || 0).toFixed(1).replace(".", ",");
  const mm = (Number(hour.precipitation) || 0).toFixed(1).replace(".", ",");
  drawText(ctx, `${hour.time.slice(11, 16)}  ${temp}°  ${wind} M/S  ${mm} MM`, 128, 196, 1, p.ink, { align: "center" });

  // Subtle column highlight instead of a needle sticking out of short bars.
  ctx.fillStyle = p.uiRaised;
  ctx.fillRect(GRAPH.x + selected * GRAPH.slot, GRAPH.top, 8, GRAPH.baseline - GRAPH.top + 1);

  for (let i = 0; i < fixture.hours.length; i++) {
    const item = fixture.hours[i];
    const x = GRAPH.x + i * GRAPH.slot;
    const tempValue = Number(item.temperature) || 0;
    const rain = Math.max(0, Number(item.precipitation) || 0);
    const normalized = (tempValue - minTemp) / range;
    const height = 5 + Math.round(normalized * 17);
    const y = GRAPH.baseline - height;
    const isSelected = i === selected;

    // Temperature bar: 5px wide. Wet hours use the rain-tinted bar colour.
    ctx.fillStyle = isSelected ? p.accent : rain > 0.05 ? p.rainBar : p.muted;
    ctx.fillRect(x, y, 5, height);

    // Precipitation amount: separate 2px bar, proportional to the day's max.
    if (rain > 0.05) {
      const rainHeight = Math.max(2, Math.round(rain / maxRain * 20));
      ctx.fillStyle = isSelected ? p.ink : p.rain;
      ctx.fillRect(x + 6, GRAPH.baseline - rainHeight, 2, rainHeight);
    }

    if (isSelected) {
      ctx.fillStyle = p.ink;
      ctx.fillRect(x - 1, y - 2, 7, 2);
      ctx.fillRect(x, GRAPH.baseline + 2, 5, 1);
    }
  }

  ctx.fillStyle = p.uiRaised;
  ctx.fillRect(GRAPH.x, GRAPH.baseline + 1, GRAPH.width, 1);

  // Temperature scale on the left makes the bar heights meaningful at a glance.
  drawText(ctx, `${Math.round(maxTemp)}°`, 4, 207, 1, p.muted);
  drawText(ctx, `${Math.round(minTemp)}°`, 4, 228, 1, p.muted);

  for (const index of [0, 6, 12, 18, 23]) {
    const center = GRAPH.x + index * GRAPH.slot + 2;
    const label = String(index).padStart(2, "0");
    drawText(ctx, label, center, 245, 1, index === selected ? p.accent : p.muted, { align: "center" });
  }
}
