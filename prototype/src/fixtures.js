// Hand-authored visual fixtures. No network request is made by this prototype.
// Symbol names intentionally resemble MET Locationforecast symbol_code values.
const temperatures = [8, 8, 8, 9, 9, 10, 12, 14, 16, 17, 17, 17, 15, 14, 14, 15, 16, 17, 16, 15, 14, 12, 11, 10];
const clouds =       [1, .95, .1, .25, .2, .15, .1, .05, .05, .1, .15, .35, .85, 1, .95, .9, .45, .15, .1, .1, .1, .2, .2, .1];
const rain =         [1.4, .8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1.8, 4.2, 2.6, 0, 0, 0, 0, 0, 0, 0, 0, 0];
// Mid-September at 61.9°N, 6.0°E (NOAA approximation, same coordinates as the
// forecast fixture). The sun crosses the horizon at 06:59 and 20:03 local time.
const elevations =   [-22.3, -24.3, -24.4, -22.4, -18.7, -13.6, -7.5, -0.7, 6.4, 13.3, 19.6, 25.0, 29.0, 31.1, 31.2, 29.1, 25.2, 19.8, 13.4, 6.5, -0.5, -7.4, -13.6, -18.8];
const symbols = [
  "lightrain_night", "rain_night", "clearsky_night", "partlycloudy_night",
  "partlycloudy_night", "partlycloudy_night", "clearsky_night", "clearsky_day",
  "clearsky_day", "clearsky_day", "clearsky_day", "partlycloudy_day",
  "lightrain_day", "heavyrain_day", "rain_day", "cloudy",
  "partlycloudy_day", "clearsky_day", "clearsky_day", "clearsky_day",
  "clearsky_night", "clearsky_night", "clearsky_night", "clearsky_night",
];

export function conditionLabel(hour) {
  const rain = Number(hour.precipitation) || 0;
  const cloud = Number(hour.cloudCover) || 0;
  const elevation = Number(hour.solarElevation) || 0;
  const hourOfDay = Number(String(hour.time || "").slice(11, 13));
  if (hour.polarNight) {
    if (rain >= 3) return "KRAFTIG NATTREGN";
    if (rain > 0) return "REGN I NATT";
    if (cloud >= .75) return "TETT NATTSKY";
    return elevation >= -6 ? "MØRKETID · SKUMRING" : "MØRKETID · KLART";
  }
  if (rain >= 3) return elevation < -6 ? "KRAFTIG NATTREGN" : "KRAFTIG DAGSREGN";
  if (rain > 0) return elevation < -6 ? "REGN I NATT" : elevation < 0 ? "SKUMRINGSREGN" : "LETT REGN";
  if (cloud >= .75) return elevation < -6 ? "TETT NATTSKY" : "TETT SKYDEKKE";
  if (hour.polarDay) {
    if (hourOfDay === 23 || hourOfDay === 0 || hourOfDay === 1) return "MIDNATTSSOL";
    return cloud > .3 ? "POLAR DAG · SKYET" : "POLAR DAG";
  }
  if (elevation < -6) return "KLAR NATT";
  if (elevation < 0) return "SKUMRING";
  if (cloud > .3) return "SKYET OPP";
  return "KLART OG STILLE";
}

function hourlyEntry(fixture, i) {
  const hour = String(i).padStart(2, "0");
  const night = elevations[i] < -6;
  return {
    time: `${fixture.date}T${hour}:00:00${fixture.offset}`,
    temperature: temperatures[i],
    precipitation: rain[i],
    cloudCover: clouds[i],
    windSpeed: [2.1, 2.4, 1.2, 1.5, 1.4, 1.8, 2.2, 2.5, 2.9, 3.1, 3.4, 4.2, 5.8, 7.2, 6.8, 4.9, 3.7, 2.8, 2.4, 2, 1.8, 1.6, 1.3, 1.1][i],
    symbolCode: symbols[i] || (night ? "clearsky_night" : "clearsky_day"),
    solarElevation: elevations[i],
    polarDay: false,
    polarNight: false,
  };
}

function polarEntries(fixture, polarDay) {
  return Array.from({ length: 24 }, (_, i) => ({
    time: `${fixture.date}T${String(i).padStart(2, "0")}:00:00${fixture.offset}`,
    temperature: polarDay ? 9 + Math.round(Math.sin((i - 6) / 24 * Math.PI * 2) * 3) : -16 + Math.round(Math.sin((i - 6) / 24 * Math.PI * 2) * 2),
    precipitation: 0,
    cloudCover: .12,
    windSpeed: 2.5,
    symbolCode: polarDay ? "clearsky_day" : "clearsky_night",
    solarElevation: polarDay ? 12 + Math.round(Math.sin((i - 6) / 24 * Math.PI * 2) * 9) : -18 + Math.round(Math.sin((i - 6) / 24 * Math.PI * 2) * 5),
    polarDay,
    polarNight: !polarDay,
  }));
}

function fixture(definition, entries) {
  return { kind: "FIXTURE", ...definition, hours: entries };
}

export const FIXTURES = [
  (() => {
    const f = {
      id: "nordfjord", name: "NORDFJORD", place: "Nordfjord, Norge", date: "2026-09-15", offset: "+02:00",
      latitude: 61.9, longitude: 6.0, timezone: "Europe/Oslo",
      sourceForecast: "MET Locationforecast 2.0 · håndlaget fixture",
      sourceSun: "MET Sunrise 3.0 · håndlaget fixture",
      sunrise: "2026-09-15T06:59:00+02:00", sunset: "2026-09-15T20:03:00+02:00",
    };
    return fixture(f, Array.from({ length: 24 }, (_, i) => hourlyEntry(f, i)));
  })(),
  (() => {
    const f = {
      id: "trondheim", name: "TRONDHEIM", place: "Trondheim, Norge", date: "2026-12-24", offset: "+01:00",
      latitude: 63.4305, longitude: 10.3951, timezone: "Europe/Oslo",
      sourceForecast: "MET Locationforecast 2.0 · håndlaget fixture",
      sourceSun: "MET Sunrise 3.0 · håndlaget fixture",
      sunrise: "2026-12-24T10:02:00+01:00", sunset: "2026-12-24T14:33:00+01:00",
    };
    const temperatures = [-8, -9, -9, -8, -7, -6, -6, -5, -4, -3, -2, -1, -1, 0, 0, -1, -2, -3, -4, -5, -6, -7, -7, -8];
    const clouds =       [.06, .08, .1, .12, .18, .22, .28, .34, .42, .5, .46, .38, .42, .36, .44, .52, .46, .38, .3, .24, .18, .12, .08, .06];
    const elevations =   [-49.9, -49.4, -46.5, -41.8, -36.0, -29.5, -22.8, -16.3, -10.3, -5.1, -1.0, 1.8, 3.1, 2.8, .9, -2.5, -7.1, -12.6, -18.9, -25.5, -32.2, -38.5, -43.9, -47.9];
    const winds =        [2.4, 2.1, 1.8, 1.6, 1.5, 1.6, 1.8, 2.0, 2.2, 2.5, 2.8, 3.1, 3.4, 3.2, 3.0, 2.8, 2.6, 2.4, 2.2, 2.0, 1.9, 1.8, 1.6, 1.5];
    const entries = Array.from({ length: 24 }, (_, i) => ({
      time: `${f.date}T${String(i).padStart(2, "0")}:00:00${f.offset}`,
      temperature: temperatures[i],
      precipitation: 0,
      cloudCover: clouds[i],
      windSpeed: winds[i],
      symbolCode: elevations[i] > 0 ? "partlycloudy_day" : elevations[i] >= -6 ? "partlycloudy_day" : clouds[i] > .3 ? "partlycloudy_night" : "clearsky_night",
      solarElevation: elevations[i],
      polarDay: false,
      polarNight: false,
    }));
    return fixture(f, entries);
  })(),
  (() => {
    const f = {
      id: "midnight-sun", name: "TROMSØ", place: "Tromsø, Norge", date: "2026-06-21", offset: "+02:00",
      latitude: 69.6492, longitude: 18.9553, timezone: "Europe/Oslo",
      sourceForecast: "MET Locationforecast 2.0 · håndlaget fixture", sourceSun: "MET Sunrise 3.0 · håndlaget fixture",
      sunrise: null, sunset: null,
    };
    return fixture(f, polarEntries(f, true));
  })(),
  (() => {
    const f = {
      id: "polar-night", name: "SVALBARD", place: "Longyearbyen, Svalbard", date: "2026-12-21", offset: "+01:00",
      latitude: 78.2232, longitude: 15.6267, timezone: "Europe/Oslo",
      sourceForecast: "MET Locationforecast 2.0 · håndlaget fixture", sourceSun: "MET Sunrise 3.0 · håndlaget fixture",
      sunrise: null, sunset: null,
    };
    return fixture(f, polarEntries(f, false));
  })(),
];

export const SCENARIOS = [
  { id: "sun", label: "SOL", fixture: "nordfjord", hour: 9 },
  { id: "day-rain", label: "DAGSREGN", fixture: "nordfjord", hour: 13 },
  { id: "dusk", label: "SKUMRING", fixture: "nordfjord", hour: 20 },
  { id: "night", label: "NATTREGN", fixture: "nordfjord", hour: 0 },
];
