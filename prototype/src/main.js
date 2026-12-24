import { FIXTURES, SCENARIOS, conditionLabel } from "./fixtures.js";
import { renderWeather } from "./renderer.js";
import { GRAPH } from "./graph.js";
import { hourIndexFromPointer } from "./weather.js";

const params = new URLSearchParams(location.search);
const captureMode = params.get("capture") === "1";
const canvas = document.querySelector("#weather-canvas");
const ctx = canvas.getContext("2d", { alpha: false });
const card = document.querySelector("#weather-card");
const wrap = document.querySelector("#canvas-wrap");
const openButton = document.querySelector("#open-card");
const closeButton = document.querySelector("#close-card");
const motionButton = document.querySelector("#motion-toggle");
const fixtureSelect = document.querySelector("#fixture-select");
const description = document.querySelector("#weather-description");
const rows = document.querySelector("#hour-rows");
const caption = document.querySelector("#fixture-caption");
const scenarioButtons = [...document.querySelectorAll("[data-scenario]")];
const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)");

let fixtureIndex = 0;
let selected = 9;
let frame = 0;
let isOpen = true;
let isIntersecting = true;
let contentSkipped = false;
let dragging = false;
let userPaused = reducedMotion.matches;
let rafId = null;
let lastTime = 0;
let accumulator = 0;
let currentScale = 0;

function fixture() { return FIXTURES[fixtureIndex]; }
function hour() { return fixture().hours[selected]; }

function draw() {
  renderWeather(ctx, fixture(), selected, frame);
}

function updateAccessibleData() {
  const h = hour();
  const summary = `${fixture().place}, klokken ${h.time.slice(11, 16)}. ${conditionLabel(h)}. ${Math.round(h.temperature)} grader. ${h.precipitation} millimeter nedbør. Vind ${h.windSpeed} meter per sekund. Solhøyde ${h.solarElevation} grader. Fixture, ikke sanntidsdata.`;
  description.textContent = summary;
  canvas.setAttribute("aria-valuenow", String(selected));
  canvas.setAttribute("aria-valuetext", summary);
  canvas.setAttribute("aria-label", `Velg time, ${fixture().place}`);
  caption.textContent = `${fixture().sourceForecast}; ${fixture().sourceSun}. ${fixture().timezone}, ${fixture().latitude}, ${fixture().longitude}.`;
  rows.replaceChildren(...fixture().hours.map((item, index) => {
    const row = document.createElement("tr");
    row.setAttribute("aria-selected", String(index === selected));
    const values = [item.time.slice(11, 16), `${item.temperature} °C`, `${item.precipitation} mm`, `${Math.round(item.cloudCover * 100)} %`, `${item.solarElevation}°`, `${item.windSpeed} m/s`];
    for (const value of values) {
      const cell = document.createElement("td");
      cell.textContent = value;
      row.append(cell);
    }
    return row;
  }));
  for (const button of scenarioButtons) {
    const scenario = SCENARIOS.find(s => s.id === button.dataset.scenario);
    button.setAttribute("aria-pressed", String(fixture().id === scenario.fixture && selected === scenario.hour));
  }
}

function selectHour(index) {
  const next = Math.max(0, Math.min(fixture().hours.length - 1, Math.round(index)));
  if (next === selected) return;
  selected = next;
  updateAccessibleData();
  draw(); // Immediate feedback while dragging, independent of the animation clock.
}

function setScenario(id) {
  const scenario = SCENARIOS.find(s => s.id === id);
  if (!scenario) return;
  fixtureIndex = FIXTURES.findIndex(f => f.id === scenario.fixture);
  fixtureSelect.value = scenario.fixture;
  selected = scenario.hour;
  updateAccessibleData();
  draw();
}

function shouldAnimate() {
  return isOpen && isIntersecting && !contentSkipped && !document.hidden && !userPaused && !captureMode;
}

function tick(now) {
  rafId = null;
  if (!shouldAnimate()) return;
  if (!lastTime) lastTime = now;
  accumulator += Math.min(100, now - lastTime);
  lastTime = now;
  const slice = 1000 / 12;
  let changed = false;
  while (accumulator >= slice) {
    frame = (frame + 1) % 2400;
    accumulator -= slice;
    changed = true;
  }
  if (changed) draw();
  rafId = requestAnimationFrame(tick);
}

function syncAnimation() {
  motionButton.textContent = userPaused ? "Start animasjon" : "Pause animasjon";
  motionButton.setAttribute("aria-pressed", String(userPaused));
  if (shouldAnimate() && rafId === null) {
    lastTime = 0;
    accumulator = 0;
    rafId = requestAnimationFrame(tick);
  } else if (!shouldAnimate() && rafId !== null) {
    cancelAnimationFrame(rafId);
    rafId = null;
    lastTime = 0;
    accumulator = 0;
  }
}

function setOpen(open) {
  isOpen = open;
  card.hidden = !open;
  openButton.hidden = open;
  if (open) {
    resizeCanvas();
    draw();
    canvas.focus({ preventScroll: true });
  } else {
    openButton.focus({ preventScroll: true });
  }
  syncAnimation();
}

function resizeCanvas() {
  if (captureMode || !isOpen) return;
  const available = Math.min(768, wrap.clientWidth || 256);
  const scale = Math.max(1, Math.floor(available / 256));
  if (scale === currentScale) return;
  currentScale = scale;
  canvas.style.width = `${256 * scale}px`;
  canvas.style.height = `${256 * scale}px`;
  draw();
}

function pointerToHour(event) {
  const rect = canvas.getBoundingClientRect();
  const artX = (event.clientX - rect.left) * 256 / rect.width;
  return hourIndexFromPointer((artX - GRAPH.x) / GRAPH.width, fixture().hours.length);
}

function pointerArtY(event) {
  const rect = canvas.getBoundingClientRect();
  return (event.clientY - rect.top) * 256 / rect.height;
}

canvas.addEventListener("pointerdown", event => {
  if (pointerArtY(event) < 190) return;
  dragging = true;
  canvas.style.cursor = "ew-resize";
  canvas.setPointerCapture(event.pointerId);
  event.preventDefault();
  canvas.focus({ preventScroll: true });
  selectHour(pointerToHour(event));
});
canvas.addEventListener("pointermove", event => {
  if (!dragging) canvas.style.cursor = pointerArtY(event) >= 190 ? "ew-resize" : "default";
  if (dragging) selectHour(pointerToHour(event));
});
canvas.addEventListener("pointerleave", () => {
  if (!dragging) canvas.style.cursor = "default";
});
function endDrag(event) {
  if (!dragging) return;
  dragging = false;
  canvas.style.cursor = pointerArtY(event) >= 190 ? "ew-resize" : "default";
  if (canvas.hasPointerCapture(event.pointerId)) canvas.releasePointerCapture(event.pointerId);
  // Deliberately no pause/resume here: the existing animation loop keeps running.
}
canvas.addEventListener("pointerup", endDrag);
canvas.addEventListener("pointercancel", endDrag);
canvas.addEventListener("lostpointercapture", () => { dragging = false; });
canvas.addEventListener("keydown", event => {
  let next = selected;
  if (event.key === "ArrowLeft" || event.key === "ArrowDown") next--;
  else if (event.key === "ArrowRight" || event.key === "ArrowUp") next++;
  else if (event.key === "Home") next = 0;
  else if (event.key === "End") next = fixture().hours.length - 1;
  else if (event.key === "PageUp") next += 6;
  else if (event.key === "PageDown") next -= 6;
  else return;
  event.preventDefault();
  selectHour(next);
});

for (const button of scenarioButtons) button.addEventListener("click", () => setScenario(button.dataset.scenario));
fixtureSelect.addEventListener("change", () => {
  fixtureIndex = FIXTURES.findIndex(f => f.id === fixtureSelect.value);
  selected = fixture().id === "midnight-sun" ? 0 : (fixture().id === "polar-night" || fixture().id === "trondheim") ? 12 : 9;
  updateAccessibleData();
  draw();
});
motionButton.addEventListener("click", () => { userPaused = !userPaused; syncAnimation(); });
reducedMotion.addEventListener("change", event => { userPaused = event.matches; syncAnimation(); });
closeButton.addEventListener("click", () => setOpen(false));
openButton.addEventListener("click", () => setOpen(true));
document.addEventListener("visibilitychange", syncAnimation);
card.addEventListener("contentvisibilityautostatechange", event => { contentSkipped = event.skipped; syncAnimation(); });

const intersectionObserver = new IntersectionObserver(entries => {
  isIntersecting = entries[0]?.isIntersecting ?? true;
  syncAnimation();
}, { rootMargin: "0px" });
intersectionObserver.observe(card);
new ResizeObserver(resizeCanvas).observe(wrap);

// Deterministic hooks used by the local capture script and browser smoke tests.
window.pixelWeather = Object.freeze({
  setScenario,
  setHour: selectHour,
  renderFrame(value) { frame = Math.max(0, Math.floor(value)); draw(); },
  setOpen,
  getState() { return { fixture: fixture().id, selected, frame, isOpen, isIntersecting, userPaused, running: rafId !== null, scale: currentScale }; },
  getCanvasColors() {
    const data = ctx.getImageData(0, 0, 256, 256).data;
    const colors = new Set();
    for (let i = 0; i < data.length; i += 4) colors.add(`${data[i]},${data[i + 1]},${data[i + 2]},${data[i + 3]}`);
    return [...colors];
  },
});

if (captureMode) {
  document.body.classList.add("capture");
  currentScale = 3;
  const scenario = params.get("scenario");
  if (scenario) setScenario(scenario);
  const fixtureParam = params.get("fixture");
  if (!scenario && fixtureParam) {
    const index = FIXTURES.findIndex(f => f.id === fixtureParam);
    if (index >= 0) {
      fixtureIndex = index;
      fixtureSelect.value = fixtureParam;
      const requestedHour = Number(params.get("hour") ?? 12);
      selected = Number.isFinite(requestedHour) ? Math.max(0, Math.min(23, Math.round(requestedHour))) : 12;
      updateAccessibleData();
    }
  }
  frame = Number(params.get("frame") || 0);
} else {
  updateAccessibleData();
}
resizeCanvas();
draw();
syncAnimation();
