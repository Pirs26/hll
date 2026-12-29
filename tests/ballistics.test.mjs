import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import {
  FACTIONS,
  SHELL_TYPES,
  computeBearingDeg,
  computeFiringSolution,
  distanceToMils,
  gameToGridKeypad,
  gameToNormalized,
  impactProbabilityWithin,
  normalizedToGame,
} from "../js/ballistics.js";
import { MAPS, MAPS_BY_KEY } from "../js/data/maps.js";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, "..");

test("faction MIL lookup tables match exact boundaries and midpoints", () => {
  // US & Germany share 978..622
  assert.equal(distanceToMils(100, "US"), 978);
  assert.equal(distanceToMils(1600, "US"), 622);
  assert.equal(distanceToMils(1000, "GER"), 764);
  assert.equal(distanceToMils(150, "US"), 966);
  assert.equal(distanceToMils(99, "US"), null);
  assert.equal(distanceToMils(1601, "US"), null);

  // Soviet Union: 1120..800
  assert.equal(distanceToMils(100, "RUS"), 1120);
  assert.equal(distanceToMils(1000, "RUS"), 928);
  assert.equal(distanceToMils(1600, "RUS"), 800);

  // Great Britain & Canada: 533..267
  assert.equal(distanceToMils(100, "GB"), 533);
  assert.equal(distanceToMils(1000, "GB"), 373);
  assert.equal(distanceToMils(1600, "CAN"), 267);
});

test("compass bearings match Hell Let Loose N/E/S/W orientation", () => {
  const origin = { gameX: 0, gameY: 0 };
  assert.equal(computeBearingDeg(origin, { gameX: 0, gameY: 50000 }), 0);
  assert.equal(computeBearingDeg(origin, { gameX: 50000, gameY: 0 }), 90);
  assert.equal(computeBearingDeg(origin, { gameX: 0, gameY: -50000 }), 180);
  assert.equal(computeBearingDeg(origin, { gameX: -50000, gameY: 0 }), 270);
  assert.equal(computeBearingDeg(origin, { gameX: 50000, gameY: 50000 }), 45);
});

test("shell damage & dispersion probability radii match datamined HLL model", () => {
  assert.equal(impactProbabilityWithin(3), 0);
  assert.equal(impactProbabilityWithin(16.5), 0.5);
  assert.equal(impactProbabilityWithin(30), 1);
  assert.equal(Math.round(impactProbabilityWithin(20) * 100), 63);
  assert.equal(Math.round(impactProbabilityWithin(25) * 100), 81);

  assert.equal(SHELL_TYPES.HE.aimPointStats.killChancePct, 63);
  assert.equal(SHELL_TYPES.HE.aimPointStats.woundChancePct, 81);
  assert.equal(SHELL_TYPES.HE.aimPointStats.dangerCloseMeters, 50);
  assert.equal(SHELL_TYPES.SMOKE.aimPointStats.killChancePct, 0);
  assert.equal(SHELL_TYPES.SMOKE.aimPointStats.p50RadiusMeters, 16.5);
});

test("grid + keypad conversion and coordinate round-trip across 1984m / 2000m / 2016m maps", () => {
  for (const key of ["FOY", "EBR", "CAR"]) {
    const map = MAPS_BY_KEY[key];
    assert.ok(map, `Map ${key} should exist`);

    // Top-left corner -> A1-7, bottom-right corner -> J10-3
    const tl = normalizedToGame(0.01, 0.01, map);
    assert.equal(gameToGridKeypad(tl.gameX, tl.gameY, map).formatted, "A1-7");

    const br = normalizedToGame(0.99, 0.99, map);
    assert.equal(gameToGridKeypad(br.gameX, br.gameY, map).formatted, "J10-3");

    // Round-trip accuracy
    const sample = { gameX: 34567.8, gameY: -41234.5 };
    const { nx, ny } = gameToNormalized(sample.gameX, sample.gameY, map);
    const back = normalizedToGame(nx, ny, map);
    assert.ok(Math.abs(back.gameX - sample.gameX) < 1e-6);
    assert.ok(Math.abs(back.gameY - sample.gameY) < 1e-6);
  }
});

test("all 21 maps have valid factions, both sides' HQ guns, strongpoints, and WebP assets", () => {
  assert.equal(MAPS.length, 21);

  for (const map of MAPS) {
    assert.ok(fs.existsSync(path.join(ROOT, map.image)), `Missing ${map.image}`);
    assert.ok(fs.existsSync(path.join(ROOT, map.thumb)), `Missing ${map.thumb}`);
    assert.ok(map.strongpoints.length >= 10, `${map.key} missing strongpoints`);

    for (const sideKey of ["allies", "axis"]) {
      const side = map.sides[sideKey];
      assert.ok(FACTIONS[side.faction], `${map.key}.${sideKey} invalid faction ${side.faction}`);
      assert.ok(side.guns.length >= 3, `${map.key}.${sideKey} should have >=3 HQ guns`);

      for (const gun of side.guns) {
        const { nx, ny } = gameToNormalized(gun.gameX, gun.gameY, map);
        assert.ok(nx >= 0 && nx <= 1 && ny >= 0 && ny <= 1, `${map.key} gun ${gun.id} out of bounds`);

        // Firing at map center should produce a valid solution
        const sol = computeFiringSolution(gun, { gameX: 0, gameY: 0 }, side.faction, "HE");
        assert.ok(sol.inRange, `${map.key} gun ${gun.id} cannot reach map center`);
        assert.ok(sol.mils >= 267 && sol.mils <= 1120);
      }
    }
  }
});

test("manifest.json and shared assets/maps.json are valid and synchronized", () => {
  const manifest = JSON.parse(fs.readFileSync(path.join(ROOT, "manifest.json"), "utf8"));
  assert.equal(manifest.display, "standalone");
  for (const icon of manifest.icons) {
    assert.ok(fs.existsSync(path.join(ROOT, icon.src.replace(/^\.\//, ""))));
  }

  const sharedMaps = JSON.parse(fs.readFileSync(path.join(ROOT, "assets/maps.json"), "utf8"));
  assert.equal(sharedMaps.length, MAPS.length);
});
