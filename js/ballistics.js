/**
 * Pure Hell Let Loose artillery ballistics, coordinate transform, and shell radius math.
 * Zero DOM dependencies — shared by browser app and Node automated tests.
 */

export const GAME_UNITS_PER_METER = 100.0;
export const MIN_RANGE_METERS = 100;
export const MAX_RANGE_METERS = 1600;
export const SHELL_FLIGHT_TIME_SEC = 24.5;

// HLL datamine (WPN_*Howitzer.MinMaxDispersion = {300, 3000} cm):
// Impact offset is uniform random radius in [3m, 30m] at uniform random azimuth [0, 360 deg).
export const DISPERSION_MIN_METERS = 3.0;
export const DISPERSION_MAX_METERS = 30.0;
export const DISPERSION_P50_METERS =
  DISPERSION_MIN_METERS + 0.5 * (DISPERSION_MAX_METERS - DISPERSION_MIN_METERS); // 16.5m

export const FACTIONS = {
  US: {
    key: "US",
    name: "United States",
    gunName: "M114 155mm Howitzer",
    side: "allies",
    minDist: 100,
    maxDist: 1600,
    table: [
      { dist: 100, mil: 978 },
      { dist: 200, mil: 954 },
      { dist: 300, mil: 930 },
      { dist: 400, mil: 907 },
      { dist: 500, mil: 883 },
      { dist: 600, mil: 859 },
      { dist: 700, mil: 836 },
      { dist: 800, mil: 812 },
      { dist: 900, mil: 788 },
      { dist: 1000, mil: 764 },
      { dist: 1100, mil: 741 },
      { dist: 1200, mil: 717 },
      { dist: 1300, mil: 693 },
      { dist: 1400, mil: 670 },
      { dist: 1500, mil: 646 },
      { dist: 1600, mil: 622 },
    ],
  },
  GER: {
    key: "GER",
    name: "Germany",
    gunName: "15cm sFH 18 Howitzer",
    side: "axis",
    minDist: 100,
    maxDist: 1600,
    table: [
      { dist: 100, mil: 978 },
      { dist: 200, mil: 954 },
      { dist: 300, mil: 930 },
      { dist: 400, mil: 907 },
      { dist: 500, mil: 883 },
      { dist: 600, mil: 859 },
      { dist: 700, mil: 836 },
      { dist: 800, mil: 812 },
      { dist: 900, mil: 788 },
      { dist: 1000, mil: 764 },
      { dist: 1100, mil: 741 },
      { dist: 1200, mil: 717 },
      { dist: 1300, mil: 693 },
      { dist: 1400, mil: 670 },
      { dist: 1500, mil: 646 },
      { dist: 1600, mil: 622 },
    ],
  },
  RUS: {
    key: "RUS",
    name: "Soviet Union",
    gunName: "ML-20 152mm Howitzer",
    side: "allies",
    minDist: 100,
    maxDist: 1600,
    table: [
      { dist: 100, mil: 1120 },
      { dist: 200, mil: 1099 },
      { dist: 300, mil: 1077 },
      { dist: 400, mil: 1056 },
      { dist: 500, mil: 1035 },
      { dist: 600, mil: 1013 },
      { dist: 700, mil: 992 },
      { dist: 800, mil: 971 },
      { dist: 900, mil: 949 },
      { dist: 1000, mil: 928 },
      { dist: 1100, mil: 907 },
      { dist: 1200, mil: 885 },
      { dist: 1300, mil: 864 },
      { dist: 1400, mil: 843 },
      { dist: 1500, mil: 821 },
      { dist: 1600, mil: 800 },
    ],
  },
  GB: {
    key: "GB",
    name: "Great Britain",
    gunName: "BL 5.5-inch Medium Gun",
    side: "allies",
    minDist: 100,
    maxDist: 1600,
    table: [
      { dist: 100, mil: 533 },
      { dist: 200, mil: 516 },
      { dist: 300, mil: 498 },
      { dist: 400, mil: 480 },
      { dist: 500, mil: 462 },
      { dist: 600, mil: 444 },
      { dist: 700, mil: 427 },
      { dist: 800, mil: 409 },
      { dist: 900, mil: 391 },
      { dist: 1000, mil: 373 },
      { dist: 1100, mil: 356 },
      { dist: 1200, mil: 338 },
      { dist: 1300, mil: 320 },
      { dist: 1400, mil: 302 },
      { dist: 1500, mil: 284 },
      { dist: 1600, mil: 267 },
    ],
  },
  CAN: {
    key: "CAN",
    name: "Canada",
    gunName: "BL 5.5-inch Medium Gun",
    side: "allies",
    minDist: 100,
    maxDist: 1600,
    table: [
      { dist: 100, mil: 533 },
      { dist: 200, mil: 516 },
      { dist: 300, mil: 498 },
      { dist: 400, mil: 480 },
      { dist: 500, mil: 462 },
      { dist: 600, mil: 444 },
      { dist: 700, mil: 427 },
      { dist: 800, mil: 409 },
      { dist: 900, mil: 391 },
      { dist: 1000, mil: 373 },
      { dist: 1100, mil: 356 },
      { dist: 1200, mil: 338 },
      { dist: 1300, mil: 320 },
      { dist: 1400, mil: 302 },
      { dist: 1500, mil: 284 },
      { dist: 1600, mil: 267 },
    ],
  },
};

/**
 * Computes the probability (0..1) that an artillery shell lands within `radiusMeters`
 * of the aim point, using HLL's datamined uniform radial offset R ~ U(3m, 30m).
 */
export function impactProbabilityWithin(radiusMeters) {
  if (radiusMeters <= DISPERSION_MIN_METERS) return 0;
  if (radiusMeters >= DISPERSION_MAX_METERS) return 1;
  return (
    (radiusMeters - DISPERSION_MIN_METERS) /
    (DISPERSION_MAX_METERS - DISPERSION_MIN_METERS)
  );
}

/**
 * Hell Let Loose artillery shell profiles with datamined damage/effect radii
 * and impact dispersion probability envelopes.
 *
 * HE damage falloff (HLLApplyExplosionDamageWithFalloff):
 * - 500 max dmg, linear falloff (exp 1.0) to 0 at 25m
 * - 100 HP infantry dies at <= 20m from impact point
 * - Wounds / bleeding between 20m and 25m
 * - 5m inner blast core destroys soft vehicles/spawns & kills instantly
 * - Combined worst-case friendly danger zone = 30m max scatter + 20m kill = 50m
 */
export const SHELL_TYPES = {
  HE: {
    id: "HE",
    shortName: "HE",
    name: "High Explosive (HE)",
    munitionsCost: 3,
    flightTimeSec: SHELL_FLIGHT_TIME_SEC,
    summary: "Lethal splash up to 20m, wounds to 25m. Keep friendlies >50m from aim point.",
    // Rings rendered from outer to inner on the map
    rings: [
      {
        id: "danger_close",
        category: "damage",
        label: "Danger Close (Max Lethal Reach)",
        shortLabel: "Danger 50m",
        radiusMeters: 50,
        stroke: "rgba(239, 68, 68, 0.45)",
        fill: "rgba(239, 68, 68, 0.04)",
        dash: "4 4",
        strokeWidth: 1.2,
        note: "30m scatter + 20m kill radius",
      },
      {
        id: "disp_100",
        category: "probability",
        label: "100% Impact Zone (Max Dispersion)",
        shortLabel: "100% Land · 30m",
        radiusMeters: 30,
        probabilityPct: 100,
        stroke: "#f0b429",
        fill: "rgba(240, 180, 41, 0.06)",
        dash: "6 4",
        strokeWidth: 1.8,
        note: "All shells land 3–30m from aim",
      },
      {
        id: "he_damage",
        category: "damage",
        label: "HE Damage / Wound Radius",
        shortLabel: "Wound · 25m",
        radiusMeters: 25,
        stroke: "#f97316",
        fill: "rgba(249, 115, 22, 0.08)",
        dash: "3 3",
        strokeWidth: 1.4,
        note: "Linear damage falloff to 0 at 25m (81% hit chance at aim)",
      },
      {
        id: "he_kill",
        category: "damage",
        label: "HE Infantry Kill Radius",
        shortLabel: "Kill · 20m",
        radiusMeters: 20,
        stroke: "#ef4444",
        fill: "rgba(239, 68, 68, 0.14)",
        dash: "",
        strokeWidth: 1.8,
        note: "100+ HP lethal splash (63% kill chance at aim)",
      },
      {
        id: "disp_50",
        category: "probability",
        label: "50% Impact Probability Ring",
        shortLabel: "50% Land · 16.5m",
        radiusMeters: 16.5,
        probabilityPct: 50,
        stroke: "#38bdf8",
        fill: "none",
        dash: "4 3",
        strokeWidth: 1.5,
        note: "Half of all shells land within 16.5m",
      },
      {
        id: "he_blast",
        category: "damage",
        label: "Blast Core / Direct Splash",
        shortLabel: "Core · 5m",
        radiusMeters: 5,
        stroke: "#fecaca",
        fill: "rgba(239, 68, 68, 0.32)",
        dash: "",
        strokeWidth: 1.5,
        note: "Destroys trucks, garrisons & OPs (7% direct hit at aim)",
      },
    ],
    aimPointStats: {
      killChancePct: Math.round(impactProbabilityWithin(20) * 100),
      woundChancePct: Math.round(impactProbabilityWithin(25) * 100),
      coreChancePct: Math.round(impactProbabilityWithin(5) * 100),
      p50RadiusMeters: DISPERSION_P50_METERS,
      p100RadiusMeters: DISPERSION_MAX_METERS,
      dangerCloseMeters: 50,
    },
  },

  SMOKE: {
    id: "SMOKE",
    shortName: "SMOKE",
    name: "Smoke Screen Shell",
    munitionsCost: 5,
    flightTimeSec: SHELL_FLIGHT_TIME_SEC,
    summary: "Non-lethal (0m splash damage). ~20m dense smoke cloud; drifts eastward with wind.",
    rings: [
      {
        id: "smoke_envelope",
        category: "damage",
        label: "Max Smoke Barrage Envelope",
        shortLabel: "Screen · 50m",
        radiusMeters: 50,
        stroke: "rgba(203, 213, 225, 0.35)",
        fill: "rgba(203, 213, 225, 0.05)",
        dash: "4 4",
        strokeWidth: 1.2,
        note: "30m scatter + 20m smoke cloud",
      },
      {
        id: "disp_100",
        category: "probability",
        label: "100% Impact Zone (Max Dispersion)",
        shortLabel: "100% Land · 30m",
        radiusMeters: 30,
        probabilityPct: 100,
        stroke: "#f0b429",
        fill: "rgba(240, 180, 41, 0.05)",
        dash: "6 4",
        strokeWidth: 1.8,
        note: "All shells land 3–30m from aim",
      },
      {
        id: "smoke_cloud",
        category: "damage",
        label: "Dense Smoke Cloud Radius",
        shortLabel: "Smoke · 20m",
        radiusMeters: 20,
        stroke: "#cbd5e1",
        fill: "rgba(203, 213, 225, 0.18)",
        dash: "",
        strokeWidth: 1.8,
        note: "0m splash damage; ~40m diameter visual screen",
      },
      {
        id: "disp_50",
        category: "probability",
        label: "50% Impact Probability Ring",
        shortLabel: "50% Land · 16.5m",
        radiusMeters: 16.5,
        probabilityPct: 50,
        stroke: "#38bdf8",
        fill: "none",
        dash: "4 3",
        strokeWidth: 1.5,
        note: "Half of all shells land within 16.5m",
      },
    ],
    aimPointStats: {
      killChancePct: 0,
      woundChancePct: 0,
      smokeCoverChancePct: Math.round(impactProbabilityWithin(20) * 100),
      p50RadiusMeters: DISPERSION_P50_METERS,
      p100RadiusMeters: DISPERSION_MAX_METERS,
      dangerCloseMeters: 0,
    },
  },
};

export function resolveFactionKey(factionOrTeam) {
  if (!factionOrTeam) return "US";
  const upper = String(factionOrTeam).toUpperCase().trim();
  if (FACTIONS[upper]) return upper;
  if (upper.includes("GER") || upper.includes("AXIS") || upper.includes("AFRIKA")) return "GER";
  if (upper.includes("SOVIET") || upper.includes("RUS")) return "RUS";
  if (upper.includes("CAN")) return "CAN";
  if (upper.includes("BRIT") || upper.includes("GB") || upper.includes("ALLIES")) return "GB";
  return "US";
}

/**
 * Piecewise linear interpolation across HLL's 100m artillery elevation table.
 * Returns rounded integer MIL, or null if out of [100m, 1600m].
 */
export function distanceToMils(distanceMeters, factionOrTeam) {
  if (typeof distanceMeters !== "number" || Number.isNaN(distanceMeters)) {
    return null;
  }
  const key = resolveFactionKey(factionOrTeam);
  const faction = FACTIONS[key];
  if (!faction) return null;
  if (distanceMeters < faction.minDist || distanceMeters > faction.maxDist) {
    return null;
  }

  const { table } = faction;
  for (let i = 0; i < table.length - 1; i++) {
    const a = table[i];
    const b = table[i + 1];
    if (distanceMeters >= a.dist && distanceMeters <= b.dist) {
      const ratio = (distanceMeters - a.dist) / (b.dist - a.dist);
      return Math.round(a.mil + (b.mil - a.mil) * ratio);
    }
  }
  return null;
}

/**
 * Compass bearing in degrees [0..359] from gunPos to targetPos in HLL UE coords
 * (+X = East, +Y = North).
 */
export function computeBearingDeg(gunPos, targetPos) {
  const dx = targetPos.gameX - gunPos.gameX;
  const dy = targetPos.gameY - gunPos.gameY;
  if (dx === 0 && dy === 0) return 0;
  let deg = (Math.atan2(dx, dy) * 180) / Math.PI;
  if (deg < 0) deg += 360;
  const rounded = Math.round(deg) % 360;
  return rounded;
}

export function computeFiringSolution(gunPos, targetPos, factionOrTeam, shellTypeId = "HE") {
  const dx = targetPos.gameX - gunPos.gameX;
  const dy = targetPos.gameY - gunPos.gameY;
  const exactMeters = Math.hypot(dx, dy) / GAME_UNITS_PER_METER;
  const distanceMeters = Math.floor(exactMeters);
  const mils = distanceToMils(distanceMeters, factionOrTeam);
  const bearingDeg = computeBearingDeg(gunPos, targetPos);
  const shell = SHELL_TYPES[shellTypeId] || SHELL_TYPES.HE;

  let rangeStatus = "in_range";
  if (distanceMeters < MIN_RANGE_METERS) rangeStatus = "too_close";
  else if (distanceMeters > MAX_RANGE_METERS) rangeStatus = "too_far";

  return {
    distanceMeters,
    exactMeters,
    mils,
    bearingDeg,
    inRange: mils !== null,
    rangeStatus,
    flightTimeSec: shell.flightTimeSec,
    shellType: shell.id,
  };
}

export function getMapBounds(map) {
  const wUnits = (map.widthMeters || 2000) * GAME_UNITS_PER_METER;
  const hUnits = (map.heightMeters || 2000) * GAME_UNITS_PER_METER;
  return {
    widthUnits: wUnits,
    heightUnits: hUnits,
    left: -wUnits / 2,
    right: wUnits / 2,
    top: hUnits / 2,
    bottom: -hUnits / 2,
  };
}

/**
 * Converts Unreal Engine game coordinates (cm) to normalized image space [0..1, 0..1]
 * where (0,0) is top-left (North-West) and (1,1) is bottom-right (South-East).
 */
export function gameToNormalized(gameX, gameY, map) {
  const b = getMapBounds(map);
  return {
    nx: (gameX - b.left) / b.widthUnits,
    ny: (b.top - gameY) / b.heightUnits,
  };
}

export function normalizedToGame(nx, ny, map) {
  const b = getMapBounds(map);
  return {
    gameX: b.left + nx * b.widthUnits,
    gameY: b.top - ny * b.heightUnits,
  };
}

/**
 * Converts HLL game coordinates to A1..J10 grid square + standard numpad keypad (1..9).
 * Keypad layout:
 *   7 8 9
 *   4 5 6
 *   1 2 3
 */
export function gameToGridKeypad(gameX, gameY, map) {
  const { nx, ny } = gameToNormalized(gameX, gameY, map);
  if (nx < 0 || nx > 1 || ny < 0 || ny > 1) {
    return { grid: "---", keypad: null, formatted: "---" };
  }

  const cols = "ABCDEFGHIJ";
  const colF = Math.min(9.9999, Math.max(0, nx * 10));
  const rowF = Math.min(9.9999, Math.max(0, ny * 10));

  const colIdx = Math.floor(colF);
  const rowIdx = Math.floor(rowF);

  const subCol = Math.min(2, Math.floor((colF - colIdx) * 3)); // 0,1,2 left->right
  const subRow = Math.min(2, Math.floor((rowF - rowIdx) * 3)); // 0,1,2 top->bottom
  const keypad = (2 - subRow) * 3 + (subCol + 1);

  const grid = `${cols[colIdx]}${rowIdx + 1}`;
  return {
    grid,
    keypad,
    formatted: `${grid}-${keypad}`,
  };
}
