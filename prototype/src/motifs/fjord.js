import { hash } from "../weather.js";

function polygon(ctx, points, color) {
  ctx.fillStyle = color;
  const minY = Math.max(0, Math.min(...points.map(p => p[1])));
  const maxY = Math.min(189, Math.max(...points.map(p => p[1])));
  for (let y = minY; y <= maxY; y++) {
    const intersections = [];
    for (let i = 0; i < points.length; i++) {
      const a = points[i], b = points[(i + 1) % points.length];
      if ((a[1] <= y && b[1] > y) || (b[1] <= y && a[1] > y)) {
        intersections.push(Math.round(a[0] + (y - a[1]) * (b[0] - a[0]) / (b[1] - a[1])));
      }
    }
    intersections.sort((a, b) => a - b);
    for (let i = 0; i + 1 < intersections.length; i += 2) {
      ctx.fillRect(intersections[i], y, intersections[i + 1] - intersections[i] + 1, 1);
    }
  }
}

const BAYER4 = [
  [0, 8, 2, 10],
  [12, 4, 14, 6],
  [3, 11, 1, 9],
  [15, 7, 13, 5],
];

function ditherBand(ctx, y0, y1, a, b) {
  const height = y1 - y0 + 2;
  for (let y = y0; y <= y1; y++) {
    for (let x = 0; x < 256; x++) {
      const t = (y - y0 + 1) / height;
      const threshold = (BAYER4[y & 3][x & 3] + 0.5) / 16;
      ctx.fillStyle = threshold < t ? b : a;
      ctx.fillRect(x, y, 1, 1);
    }
  }
}

export function drawFjordSky(ctx, p) {
  ctx.fillStyle = p.skyTop; ctx.fillRect(0, 0, 256, 54);
  ctx.fillStyle = p.skyMid; ctx.fillRect(0, 54, 256, 42);
  ctx.fillStyle = p.skyLow; ctx.fillRect(0, 96, 256, 26);
  ctx.fillStyle = p.horizon; ctx.fillRect(0, 114, 256, 20);
  ditherBand(ctx, 48, 60, p.skyTop, p.skyMid);
  ditherBand(ctx, 91, 102, p.skyMid, p.skyLow);
  ditherBand(ctx, 112, 121, p.skyLow, p.horizon);
}

export function drawFjordTerrain(ctx, p) {
  // A third, pale ridge establishes distance before the two steep fjord walls.
  polygon(ctx, [[56,121],[82,102],[99,96],[126,64],[142,79],[156,70],[188,121]], p.far);
  polygon(ctx, [[126,64],[142,79],[156,70],[188,121],[151,111]], p.farShade);
  polygon(ctx, [[113,83],[126,64],[132,79],[127,77],[122,88]], p.snow);
  polygon(ctx, [[146,86],[156,70],[164,87],[156,82],[153,91]], p.snow);

  polygon(ctx, [[0,47],[17,57],[31,75],[47,64],[64,87],[78,103],[105,122],[0,126]], p.rock);
  polygon(ctx, [[0,47],[17,57],[31,75],[25,92],[43,108],[63,122],[0,126]], p.rockShade);
  polygon(ctx, [[31,75],[47,64],[52,76],[46,73],[42,83],[38,78]], p.snow);
  polygon(ctx, [[59,83],[64,87],[78,103],[70,99]], p.snow);

  polygon(ctx, [[136,122],[158,96],[174,80],[190,47],[205,58],[216,39],[232,68],[245,56],[256,69],[256,133]], p.rock);
  polygon(ctx, [[190,47],[205,58],[216,39],[232,68],[222,89],[213,106],[191,124],[164,128]], p.rockShade);
  polygon(ctx, [[184,61],[190,47],[199,55],[194,56],[191,66]], p.snow);
  polygon(ctx, [[205,58],[216,39],[225,55],[218,50],[214,61],[211,57]], p.snow);
  polygon(ctx, [[228,62],[232,68],[245,56],[250,65],[243,63],[238,73]], p.snow);
  // Rock strata are short clusters, not an all-over noise texture.
  ctx.fillStyle = p.farShade;
  ctx.fillRect(9, 85, 14, 2); ctx.fillRect(14, 88, 19, 1);
  ctx.fillRect(169, 101, 15, 2); ctx.fillRect(178, 96, 17, 2);
  ctx.fillRect(221, 91, 20, 2); ctx.fillRect(226, 95, 13, 1);

  ctx.fillStyle = p.water; ctx.fillRect(0, 121, 256, 69);
  // Broken, perspective-scaled ripples instead of ruler-straight lines across the fjord.
  for (let i = 0; i < 42; i++) {
    const y = 124 + Math.floor(hash(i + 40) * 63);
    const x = Math.floor(hash(i + 70) * 250);
    const role = i % 5 === 0 ? p.waterLight : p.waterDeep;
    const length = 3 + Math.floor(hash(i + 90) * 13);
    ctx.fillStyle = role;
    ctx.fillRect(x, y, length, 1);
    if (i % 6 === 0) ctx.fillRect(x + 4, y + 1, Math.max(2, length - 6), 1);
  }
  // A few darker calm-water clusters sit under the peaks and right cliff.
  ctx.fillStyle = p.waterDeep;
  ctx.fillRect(86, 156, 37, 1); ctx.fillRect(154, 159, 27, 1);
  ctx.fillRect(58, 181, 43, 2); ctx.fillRect(176, 184, 30, 1);
  ctx.fillRect(132, 146, 24, 1);
  // A narrow stepped waterfall on the right wall and its broken reflection.
  ctx.fillStyle = p.snow;
  ctx.fillRect(203, 72, 2, 10); ctx.fillRect(201, 82, 2, 8); ctx.fillRect(199, 90, 3, 9);
  ctx.fillRect(197, 99, 3, 9); ctx.fillRect(194, 108, 4, 13); ctx.fillRect(190, 121, 9, 2);
  ctx.fillStyle = p.foam;
  ctx.fillRect(189, 128, 11, 1); ctx.fillRect(191, 132, 8, 1); ctx.fillRect(187, 137, 14, 1);
}

function pine(ctx, x, base, height, p, lightSide = false) {
  const top = base - height;
  ctx.fillStyle = p.pine;
  ctx.fillRect(x, top + 3, 2, height - 3);
  polygon(ctx, [[x + 1,top],[x - 3,top + 7],[x + 5,top + 7]], p.pine);
  polygon(ctx, [[x + 1,top + 4],[x - 5,top + 12],[x + 7,top + 12]], p.pine);
  polygon(ctx, [[x + 1,top + 8],[x - 7,base],[x + 9,base]], p.pine);
  if (lightSide) {
    ctx.fillStyle = p.pineLight;
    ctx.fillRect(x, top + 4, 1, 4); ctx.fillRect(x - 2, top + 8, 2, 1); ctx.fillRect(x - 4, top + 12, 3, 1);
  }
}

export function drawFjordForeground(ctx, p, frame) {
  polygon(ctx, [[0,130],[25,132],[45,137],[67,139],[88,147],[92,152],[69,158],[45,161],[27,174],[0,180]], p.shore);
  polygon(ctx, [[0,169],[27,164],[43,164],[29,175],[0,184]], p.pine);
  // A wider right-bank headland gives every right-side spruce real land below it.
  polygon(ctx, [[214,190],[222,171],[233,161],[247,156],[256,151],[256,190],[210,190]], p.shore);
  ctx.fillStyle = p.shore;
  ctx.fillRect(214, 179, 9, 2); ctx.fillRect(219, 166, 8, 2); ctx.fillRect(229, 158, 9, 2);

  // Cabin shadow and a short jetty anchor the red hut to the bank.
  ctx.fillStyle = p.rockShade; ctx.fillRect(38, 140, 39, 4);
  ctx.fillStyle = p.roof; ctx.fillRect(72, 145, 29, 3); ctx.fillRect(77, 148, 2, 6); ctx.fillRect(96, 148, 2, 5);
  ctx.fillStyle = p.cabinLight; ctx.fillRect(74, 145, 26, 1);

  ctx.fillStyle = p.cabin; ctx.fillRect(39, 122, 32, 20);
  ctx.fillStyle = p.cabinLight; ctx.fillRect(39, 122, 3, 20); ctx.fillRect(42, 124, 2, 16);
  polygon(ctx, [[34,123],[54,109],[77,123]], p.roof);
  polygon(ctx, [[39,121],[54,110],[60,114],[45,122]], p.cabinLight);
  ctx.fillStyle = p.roof; ctx.fillRect(63, 108, 4, 9); ctx.fillRect(62, 107, 6, 2);
  ctx.fillStyle = p.trim;
  ctx.fillRect(45, 126, 8, 8); ctx.fillRect(60, 126, 7, 8);
  ctx.fillStyle = p.window;
  ctx.fillRect(46, 127, 6, 6); ctx.fillRect(61, 127, 5, 6);
  ctx.fillStyle = p.roof;
  ctx.fillRect(48, 127, 1, 6); ctx.fillRect(46, 129, 6, 1); ctx.fillRect(63, 127, 1, 6); ctx.fillRect(61, 129, 5, 1);
  ctx.fillRect(54, 130, 5, 12); ctx.fillStyle = p.trim; ctx.fillRect(57, 135, 1, 1);
  // One smoke pixel cluster moves slowly and disappears in heavy rain is handled by palette, not alpha.
  if (frame % 32 < 24) {
    ctx.fillStyle = p.cloudShade;
    const sway = Math.floor(frame / 8) % 3;
    ctx.fillRect(65 + sway, 103, 2, 2); ctx.fillRect(67 + sway, 100, 3, 2);
  }

  pine(ctx, 13, 140, 40, p, true); pine(ctx, 28, 137, 29, p);
  // All of these trunks stand on the right headland polygon above.
  pine(ctx, 226, 170, 27, p); pine(ctx, 237, 166, 36, p, true); pine(ctx, 249, 163, 42, p);
  pine(ctx, 239, 184, 27, p); pine(ctx, 251, 188, 32, p);

  // Sparse foreground sedges, deliberately kept out of the central water corridor.
  ctx.fillStyle = p.pine;
  for (let i = 0; i < 14; i++) {
    const x = 2 + i * 3;
    const h = 5 + (i * 7) % 12;
    ctx.fillRect(x, 188 - h, 1, h);
    if (i % 3 === 0) ctx.fillRect(x + 1, 184 - h, 2, 1);
  }
  ctx.fillStyle = p.foam; ctx.fillRect(3, 188, 23, 1); ctx.fillRect(218, 188, 24, 1);
}
