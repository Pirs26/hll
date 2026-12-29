/**
 * Main controller for the Hell Let Loose Artillery Fire Support PWA.
 * Guided 3-step flow: 01 MAP -> 02 SIDE -> 03 GUN -> 04 TACTICAL MAP & FIRE HUD.
 */

import { MAPS, MAPS_BY_KEY } from "./data/maps.js";
import {
  FACTIONS,
  SHELL_TYPES,
  computeFiringSolution,
  distanceToMils,
  gameToGridKeypad,
} from "./ballistics.js";
import { TacticalMapViewport } from "./map-viewport.js";
import { ImpactTimerManager } from "./timer.js";

const STORAGE_KEY = "hll_arty_pwa_v1";

const state = {
  screen: "map", // 'map' | 'side' | 'gun' | 'tactical'
  frontFilter: "ALL",
  searchQuery: "",

  mapKey: null,
  side: null, // 'allies' | 'axis'
  activeGunId: null,
  shellType: "HE", // 'HE' | 'SMOKE'
  target: null, // { gameX, gameY }
  crosshairPreview: null, // live preview when crosshairMode is active
  crosshairMode: false,
  placingCustomGun: false,
  legendOpen: false,

  // Persisted per-map custom guns & saved targets
  customGuns: {}, // { [mapKey]: { allies: [...], axis: [...] } }
  savedTargets: {}, // { [mapKey]: [{ id, name, gameX, gameY }] }

  layers: {
    grid: true,
    strongpoints: true,
    rangeArcs: true,
    enemyGuns: false,
    shellRadii: true,
    probabilityRings: true,
    dangerClose: true,
  },

  wakeLockEnabled: false,
  soundEnabled: true,

  manualFaction: "US",
  manualInput: "",
};

let viewport = null;
let timerManager = null;
let wakeLockSentinel = null;

// ==================== DOM REFS ====================
const screens = {
  map: document.getElementById("view-map"),
  side: document.getElementById("view-side"),
  gun: document.getElementById("view-gun"),
  tactical: document.getElementById("view-tactical"),
};

const els = {
  resumeBanner: document.getElementById("resumeBanner"),
  resumeSummary: document.getElementById("resumeSummary"),
  btnResumeSession: document.getElementById("btnResumeSession"),
  mapSearchInput: document.getElementById("mapSearchInput"),
  frontFilters: document.getElementById("frontFilters"),
  mapGrid: document.getElementById("mapGrid"),

  sideScreenMapName: document.getElementById("sideScreenMapName"),
  sideCards: document.getElementById("sideCards"),

  gunScreenTitle: document.getElementById("gunScreenTitle"),
  gunScreenSub: document.getElementById("gunScreenSub"),
  gunWeaponBanner: document.getElementById("gunWeaponBanner"),
  gunCards: document.getElementById("gunCards"),
  customGunList: document.getElementById("customGunList"),
  btnStartPlaceCustomGun: document.getElementById("btnStartPlaceCustomGun"),

  crumbMap: document.getElementById("crumbMap"),
  crumbSide: document.getElementById("crumbSide"),
  crumbGun: document.getElementById("crumbGun"),

  mapViewport: document.getElementById("mapViewport"),
  btnShellHE: document.getElementById("btnShellHE"),
  btnShellSmoke: document.getElementById("btnShellSmoke"),
  btnToggleLegend: document.getElementById("btnToggleLegend"),
  shellLegendCard: document.getElementById("shellLegendCard"),
  timerStack: document.getElementById("timerStack"),

  btnZoomIn: document.getElementById("btnZoomIn"),
  btnZoomOut: document.getElementById("btnZoomOut"),
  btnZoomReset: document.getElementById("btnZoomReset"),
  zoomReadout: document.getElementById("zoomReadout"),
  btnCrosshairMode: document.getElementById("btnCrosshairMode"),
  btnQuickCustomGun: document.getElementById("btnQuickCustomGun"),
  crosshairBar: document.getElementById("crosshairBar"),
  btnLockCrosshair: document.getElementById("btnLockCrosshair"),

  hudMil: document.getElementById("hudMil"),
  hudBearing: document.getElementById("hudBearing"),
  hudDist: document.getElementById("hudDist"),
  hudGrid: document.getElementById("hudGrid"),
  hudTime: document.getElementById("hudTime"),
  hudRangeBanner: document.getElementById("hudRangeBanner"),
  btnFireTimer: document.getElementById("btnFireTimer"),
  gunStrip: document.getElementById("gunStrip"),
  btnPinTarget: document.getElementById("btnPinTarget"),
  btnSavedTargets: document.getElementById("btnSavedTargets"),
  savedCount: document.getElementById("savedCount"),
  btnShellInfo: document.getElementById("btnShellInfo"),
  btnClearTarget: document.getElementById("btnClearTarget"),

  sheetBackdrop: document.getElementById("sheetBackdrop"),
  sheetManual: document.getElementById("sheetManual"),
  sheetLayers: document.getElementById("sheetLayers"),
  sheetSaved: document.getElementById("sheetSaved"),
  sheetSettings: document.getElementById("sheetSettings"),

  manualFactionTitle: document.getElementById("manualFactionTitle"),
  manualFactionPills: document.getElementById("manualFactionPills"),
  manualDistDisplay: document.getElementById("manualDistDisplay"),
  manualMilDisplay: document.getElementById("manualMilDisplay"),
  manualNumpad: document.getElementById("manualNumpad"),

  chkGrid: document.getElementById("chkGrid"),
  chkStrongpoints: document.getElementById("chkStrongpoints"),
  chkRangeArcs: document.getElementById("chkRangeArcs"),
  chkShellRadii: document.getElementById("chkShellRadii"),
  chkProbRings: document.getElementById("chkProbRings"),
  chkDangerClose: document.getElementById("chkDangerClose"),
  chkEnemyGuns: document.getElementById("chkEnemyGuns"),
  shellDetailsTable: document.getElementById("shellDetailsTable"),

  savedTargetsList: document.getElementById("savedTargetsList"),

  chkWakeLock: document.getElementById("chkWakeLock"),
  chkSound: document.getElementById("chkSound"),
  btnCacheAllMaps: document.getElementById("btnCacheAllMaps"),
  offlineProgress: document.getElementById("offlineProgress"),
};

// ==================== PERSISTENCE ====================
function loadPersistedState() {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return;
    const saved = JSON.parse(raw);
    if (saved.mapKey && MAPS_BY_KEY[saved.mapKey]) state.mapKey = saved.mapKey;
    if (saved.side === "allies" || saved.side === "axis") state.side = saved.side;
    if (saved.activeGunId) state.activeGunId = saved.activeGunId;
    if (saved.shellType === "HE" || saved.shellType === "SMOKE") state.shellType = saved.shellType;
    if (saved.customGuns && typeof saved.customGuns === "object") state.customGuns = saved.customGuns;
    if (saved.savedTargets && typeof saved.savedTargets === "object") state.savedTargets = saved.savedTargets;
    if (saved.layers && typeof saved.layers === "object") {
      state.layers = { ...state.layers, ...saved.layers };
    }
    if (typeof saved.soundEnabled === "boolean") state.soundEnabled = saved.soundEnabled;
  } catch {
    // Ignore corrupt localStorage
  }
}

function persistState() {
  try {
    localStorage.setItem(
      STORAGE_KEY,
      JSON.stringify({
        mapKey: state.mapKey,
        side: state.side,
        activeGunId: state.activeGunId,
        shellType: state.shellType,
        customGuns: state.customGuns,
        savedTargets: state.savedTargets,
        layers: state.layers,
        soundEnabled: state.soundEnabled,
      })
    );
  } catch {
    // Ignore storage quota errors
  }
}

// ==================== HELPERS ====================
function getActiveMap() {
  return state.mapKey ? MAPS_BY_KEY[state.mapKey] : null;
}

function getSideConfig(map = getActiveMap(), side = state.side) {
  if (!map || !side) return null;
  return map.sides[side];
}

function getCustomGunsFor(mapKey, side) {
  return state.customGuns[mapKey]?.[side] || [];
}

function getAllFriendlyGuns(map = getActiveMap(), side = state.side) {
  const cfg = getSideConfig(map, side);
  if (!cfg) return [];
  return [...cfg.guns, ...getCustomGunsFor(map.key, side)];
}

function getEnemyGuns(map = getActiveMap(), side = state.side) {
  if (!map || !side) return [];
  const other = side === "allies" ? "axis" : "allies";
  return map.sides[other].guns;
}

function getActiveGun() {
  const guns = getAllFriendlyGuns();
  if (!guns.length) return null;
  return guns.find((g) => g.id === state.activeGunId) || guns[0];
}

function getSavedTargetsForMap(mapKey = state.mapKey) {
  return state.savedTargets[mapKey] || [];
}

function showScreen(name) {
  state.screen = name;
  for (const [key, node] of Object.entries(screens)) {
    node.classList.toggle("active", key === name);
  }
  if (name === "map") renderMapScreen();
  else if (name === "side") renderSideScreen();
  else if (name === "gun") renderGunScreen();
  else if (name === "tactical") enterTacticalScreen();
}

// ==================== STEP 1: MAP SELECTION ====================
function renderMapScreen() {
  // Show Resume Banner if user previously had a full Map -> Side -> Gun selection
  const activeMap = getActiveMap();
  const activeGun = getActiveGun();
  if (activeMap && state.side && activeGun) {
    const sideCfg = getSideConfig(activeMap, state.side);
    els.resumeSummary.textContent = `${activeMap.name} · ${sideCfg.name} · ${activeGun.label}`;
    els.resumeBanner.classList.remove("hidden");
  } else {
    els.resumeBanner.classList.add("hidden");
  }

  const q = state.searchQuery.trim().toLowerCase();
  const filtered = MAPS.filter((m) => {
    if (state.frontFilter !== "ALL" && m.front !== state.frontFilter) return false;
    if (!q) return true;
    return (
      m.name.toLowerCase().includes(q) ||
      m.front.toLowerCase().includes(q) ||
      m.sides.allies.name.toLowerCase().includes(q) ||
      m.sides.axis.name.toLowerCase().includes(q)
    );
  });

  els.mapGrid.innerHTML = "";
  for (const m of filtered) {
    const card = document.createElement("button");
    card.className = "map-card";
    card.style.setProperty("--thumb-url", `url("./${m.thumb}")`);
    card.innerHTML = `
      <div class="map-card-content">
        <span class="map-card-front">${m.front}</span>
        <div class="map-card-name">${m.name}</div>
        <div class="map-card-teams">${m.sides.allies.name} vs ${m.sides.axis.name}</div>
      </div>
    `;
    card.addEventListener("click", () => {
      const mapChanged = state.mapKey !== m.key;
      state.mapKey = m.key;
      if (mapChanged) {
        state.target = null;
        state.crosshairPreview = null;
        state.activeGunId = null;
      }
      persistState();
      showScreen("side");
    });
    els.mapGrid.appendChild(card);
  }
}

// ==================== STEP 2: SIDE SELECTION ====================
function renderSideScreen() {
  const map = getActiveMap();
  if (!map) {
    showScreen("map");
    return;
  }

  els.sideScreenMapName.textContent = map.name;
  els.sideCards.innerHTML = "";

  for (const sideKey of ["allies", "axis"]) {
    const cfg = map.sides[sideKey];
    const faction = FACTIONS[cfg.faction];
    const minMil = faction.table[faction.table.length - 1].mil;
    const maxMil = faction.table[0].mil;

    const btn = document.createElement("button");
    btn.className = `side-card side-${sideKey}`;
    btn.innerHTML = `
      <span class="side-badge">${sideKey === "allies" ? "ALLIED FORCES" : "AXIS FORCES"}</span>
      <div class="side-name">${cfg.name}</div>
      <div class="side-meta">
        <span>Weapon: <strong>${faction.gunName}</strong></span>
        <span>Ballistics: <strong>${maxMil}–${minMil} MIL (100–1600m)</strong></span>
        <span>HQ Artillery: <strong>${cfg.guns.length} Static Guns</strong></span>
      </div>
      <span class="side-cta">DEPLOY AS ${cfg.name} ›</span>
    `;
    btn.addEventListener("click", () => {
      const sideChanged = state.side !== sideKey;
      state.side = sideKey;
      state.manualFaction = cfg.faction;
      if (sideChanged) {
        state.activeGunId = cfg.guns[0]?.id || null;
      }
      persistState();
      showScreen("gun");
    });
    els.sideCards.appendChild(btn);
  }
}

// ==================== STEP 3: GUN SELECTION ====================
function renderGunScreen() {
  const map = getActiveMap();
  const sideCfg = getSideConfig(map, state.side);
  if (!map || !sideCfg) {
    showScreen("map");
    return;
  }

  const faction = FACTIONS[sideCfg.faction];
  const minMil = faction.table[faction.table.length - 1].mil;
  const maxMil = faction.table[0].mil;

  els.gunScreenSub.textContent = `${map.name.toUpperCase()} · ${sideCfg.name}`;
  els.gunScreenTitle.textContent = "SELECT ARTILLERY GUN";
  els.gunWeaponBanner.innerHTML = `
    <div>
      <div class="weapon-banner-title">${faction.gunName}</div>
      <div class="weapon-banner-sub">${sideCfg.name} · Range 100m – 1,600m</div>
    </div>
    <div class="weapon-banner-scale">${maxMil}–${minMil} MIL</div>
  `;

  els.gunCards.innerHTML = "";
  for (const gun of sideCfg.guns) {
    const grid = gameToGridKeypad(gun.gameX, gun.gameY, map);
    const btn = document.createElement("button");
    btn.className = "gun-card";
    btn.innerHTML = `
      <div class="gun-card-left">
        <div class="gun-num-badge ${state.side}">${gun.shortLabel}</div>
        <div>
          <div class="gun-card-title">${gun.label}</div>
          <div class="gun-card-grid">GRID ${grid.formatted} · HQ BATTERY</div>
        </div>
      </div>
      <span class="side-cta">SELECT ›</span>
    `;
    btn.addEventListener("click", () => {
      state.activeGunId = gun.id;
      state.placingCustomGun = false;
      persistState();
      showScreen("tactical");
    });
    els.gunCards.appendChild(btn);
  }

  // Render any previously placed custom static guns for this map & side
  const customs = getCustomGunsFor(map.key, state.side);
  els.customGunList.innerHTML = "";
  for (const cg of customs) {
    const grid = gameToGridKeypad(cg.gameX, cg.gameY, map);
    const row = document.createElement("div");
    row.className = "gun-card";
    row.innerHTML = `
      <div class="gun-card-left" style="flex:1">
        <div class="gun-num-badge custom">${cg.shortLabel}</div>
        <div>
          <div class="gun-card-title">${cg.label}</div>
          <div class="gun-card-grid">GRID ${grid.formatted} · BUILDABLE GUN</div>
        </div>
      </div>
      <div class="gun-card-actions">
        <button class="gun-delete-btn" data-del="${cg.id}" title="Remove Custom Gun">✕</button>
        <span class="side-cta">SELECT ›</span>
      </div>
    `;
    row.addEventListener("click", (e) => {
      if (e.target.closest("[data-del]")) {
        deleteCustomGun(cg.id);
        renderGunScreen();
        return;
      }
      state.activeGunId = cg.id;
      state.placingCustomGun = false;
      persistState();
      showScreen("tactical");
    });
    els.customGunList.appendChild(row);
  }
}

function addCustomGun(coords) {
  const map = getActiveMap();
  if (!map || !state.side) return;
  if (!state.customGuns[map.key]) state.customGuns[map.key] = { allies: [], axis: [] };
  const list = state.customGuns[map.key][state.side];
  const nextNum = list.length + 1;
  const gun = {
    id: `CUSTOM_${Date.now()}`,
    shortLabel: `C${nextNum}`,
    label: `Custom Gun ${nextNum}`,
    gameX: Math.round(coords.gameX),
    gameY: Math.round(coords.gameY),
    isCustom: true,
  };
  list.push(gun);
  state.activeGunId = gun.id;
  state.placingCustomGun = false;
  persistState();
  syncViewport();
  renderFiringHUD();
}

function deleteCustomGun(gunId) {
  const map = getActiveMap();
  if (!map || !state.side || !state.customGuns[map.key]) return;
  state.customGuns[map.key][state.side] = state.customGuns[map.key][state.side].filter(
    (g) => g.id !== gunId
  );
  if (state.activeGunId === gunId) {
    state.activeGunId = getAllFriendlyGuns()[0]?.id || null;
  }
  persistState();
}

// ==================== STEP 4: TACTICAL MAP & FIRING HUD ====================
function enterTacticalScreen() {
  const map = getActiveMap();
  const sideCfg = getSideConfig(map, state.side);
  const gun = getActiveGun();
  if (!map || !sideCfg || !gun) {
    showScreen("map");
    return;
  }
  state.activeGunId = gun.id;

  if (!viewport) {
    viewport = new TacticalMapViewport(els.mapViewport, {
      onTargetTap: (coords) => {
        state.target = coords;
        syncViewport();
        renderFiringHUD();
      },
      onCrosshairMove: (coords) => {
        state.crosshairPreview = coords;
        renderFiringHUD();
      },
      onSelectGun: (gunId) => {
        state.activeGunId = gunId;
        persistState();
        syncViewport();
        renderFiringHUD();
      },
      onPlaceCustomGun: (coords) => {
        addCustomGun(coords);
      },
      onZoomChange: (relZoom) => {
        els.zoomReadout.textContent = `${relZoom.toFixed(1)}×`;
      },
    });
  }

  viewport.setMap(map, { resetView: true });
  renderShellToggle();
  renderShellLegend();
  syncViewport();
  renderFiringHUD();
}

function syncViewport() {
  if (!viewport) return;
  const map = getActiveMap();
  const gun = getActiveGun();
  viewport.setState({
    side: state.side,
    activeGun: gun,
    allFriendlyGuns: getAllFriendlyGuns(),
    enemyGuns: getEnemyGuns(),
    target: state.target,
    savedTargets: getSavedTargetsForMap(),
    shellType: state.shellType,
    layers: state.layers,
    crosshairMode: state.crosshairMode,
    placingCustomGun: state.placingCustomGun,
  });

  els.btnCrosshairMode.classList.toggle("active", state.crosshairMode);
  els.crosshairBar.classList.toggle("hidden", !state.crosshairMode);
  els.btnQuickCustomGun.classList.toggle("active", state.placingCustomGun);

  // Update breadcrumbs
  const sideCfg = getSideConfig(map, state.side);
  if (map && sideCfg && gun) {
    els.crumbMap.textContent = map.name;
    els.crumbSide.textContent = sideCfg.name;
    els.crumbSide.className = `crumb-btn side-${state.side}`;
    els.crumbGun.textContent = gun.shortLabel;
  }
}

function renderShellToggle() {
  els.btnShellHE.classList.toggle("active", state.shellType === "HE");
  els.btnShellSmoke.classList.toggle("active", state.shellType === "SMOKE");
}

function renderShellLegend() {
  const shell = SHELL_TYPES[state.shellType];
  const rows = shell.rings
    .map(
      (r) => `
      <div class="legend-row">
        <span class="legend-swatch" style="color:${r.stroke}; background:${r.fill}"></span>
        <div class="legend-text">
          <span>${r.shortLabel}</span>
          <span>${r.radiusMeters}m</span>
        </div>
      </div>
    `
    )
    .join("");

  const statsLine =
    shell.id === "HE"
      ? `Aim-pt: ${shell.aimPointStats.killChancePct}% kill · ${shell.aimPointStats.woundChancePct}% wound · 50% in ${shell.aimPointStats.p50RadiusMeters}m`
      : `0m splash dmg · ${shell.aimPointStats.smokeCoverChancePct}% cover at aim · drifts East`;

  els.shellLegendCard.innerHTML = `${rows}<div class="legend-summary">${statsLine}</div>`;
}

function renderFiringHUD() {
  const map = getActiveMap();
  const sideCfg = getSideConfig(map, state.side);
  const gun = getActiveGun();
  if (!map || !sideCfg || !gun) return;

  const activePoint =
    state.crosshairMode && state.crosshairPreview ? state.crosshairPreview : state.target;

  const milBox = els.hudMil.closest(".hud-metric-mil");

  if (!activePoint) {
    els.hudMil.textContent = "---";
    els.hudBearing.textContent = "---";
    els.hudDist.textContent = "---";
    els.hudGrid.textContent = "---";
    els.hudTime.textContent = "24.5s";
    milBox.classList.remove("out-of-range");
    els.hudRangeBanner.classList.add("hidden");
    els.btnFireTimer.disabled = true;
    els.btnPinTarget.disabled = true;
    els.btnClearTarget.disabled = true;
  } else {
    const sol = computeFiringSolution(gun, activePoint, sideCfg.faction, state.shellType);
    const grid = gameToGridKeypad(activePoint.gameX, activePoint.gameY, map);

    els.hudBearing.textContent = `${String(sol.bearingDeg).padStart(3, "0")}°`;
    els.hudDist.textContent = `${sol.distanceMeters}m`;
    els.hudGrid.textContent = grid.formatted;
    els.hudTime.textContent = `${sol.flightTimeSec.toFixed(1)}s`;

    if (sol.inRange) {
      els.hudMil.textContent = String(sol.mils);
      milBox.classList.remove("out-of-range");
      els.hudRangeBanner.classList.add("hidden");
      els.btnFireTimer.disabled = false;
    } else {
      els.hudMil.textContent = "OUT";
      milBox.classList.add("out-of-range");
      els.hudRangeBanner.textContent =
        sol.rangeStatus === "too_close"
          ? `TARGET TOO CLOSE (${sol.distanceMeters}m < 100m MIN RANGE)`
          : `TARGET OUT OF RANGE (${sol.distanceMeters}m > 1,600m MAX RANGE)`;
      els.hudRangeBanner.classList.remove("hidden");
      els.btnFireTimer.disabled = true;
    }

    els.btnPinTarget.disabled = !state.target;
    els.btnClearTarget.disabled = !state.target;
  }

  // Render All-Guns Comparison Strip
  const friendlyGuns = getAllFriendlyGuns();
  els.gunStrip.innerHTML = "";
  for (const g of friendlyGuns) {
    const btn = document.createElement("button");
    btn.className = `gun-pill ${g.id === gun.id ? "active" : ""}`;
    let valHtml = `<span class="gun-pill-vals">---</span>`;
    if (activePoint) {
      const s = computeFiringSolution(g, activePoint, sideCfg.faction, state.shellType);
      valHtml = s.inRange
        ? `<span class="gun-pill-vals">${s.mils} · ${s.bearingDeg}°</span>`
        : `<span class="gun-pill-vals out">OUT</span>`;
    }
    btn.innerHTML = `<span class="gun-pill-name">${g.shortLabel}</span>${valHtml}`;
    btn.addEventListener("click", () => {
      state.activeGunId = g.id;
      persistState();
      syncViewport();
      renderFiringHUD();
    });
    els.gunStrip.appendChild(btn);
  }

  els.savedCount.textContent = String(getSavedTargetsForMap().length);
}

// ==================== TIMERS ====================
function renderTimerStack(shells) {
  els.timerStack.innerHTML = "";
  for (const s of shells) {
    const div = document.createElement("div");
    div.className = `timer-pill ${s.splashed ? "splashed" : ""}`;
    div.innerHTML = `
      <div class="timer-pill-row">
        <span>${s.shellType} · ${s.label}</span>
        <strong>${s.splashed ? "SPLASH!" : `${s.remainingSec.toFixed(1)}s`}</strong>
      </div>
      <div class="timer-bar"><div class="timer-bar-fill" style="width:${Math.round(s.progress * 100)}%"></div></div>
    `;
    els.timerStack.appendChild(div);
  }
}

// ==================== SHEETS & MODALS ====================
function openSheet(sheetEl) {
  closeAllSheets();
  els.sheetBackdrop.classList.remove("hidden");
  sheetEl.classList.remove("hidden");
}

function closeAllSheets() {
  els.sheetBackdrop.classList.add("hidden");
  for (const s of [els.sheetManual, els.sheetLayers, els.sheetSaved, els.sheetSettings]) {
    s.classList.add("hidden");
  }
}

function renderManualCalc() {
  const f = FACTIONS[state.manualFaction] || FACTIONS.US;
  els.manualFactionTitle.textContent = `${f.name.toUpperCase()} — ${f.gunName}`;

  for (const btn of els.manualFactionPills.querySelectorAll("button")) {
    const bf = btn.dataset.faction;
    const isMatch =
      bf === state.manualFaction ||
      (bf === "US" && state.manualFaction === "GER") ||
      (bf === "GB" && state.manualFaction === "CAN");
    btn.classList.toggle("active", isMatch);
  }

  const dist = parseInt(state.manualInput || "0", 10);
  els.manualDistDisplay.innerHTML = `${dist}<small>m</small>`;
  const mils = distanceToMils(dist, state.manualFaction);
  els.manualMilDisplay.innerHTML =
    mils !== null ? `${mils}<small>MIL</small>` : `---<small>OUT</small>`;
}

function renderShellDetailsSheet() {
  els.chkGrid.checked = state.layers.grid;
  els.chkStrongpoints.checked = state.layers.strongpoints;
  els.chkRangeArcs.checked = state.layers.rangeArcs;
  els.chkShellRadii.checked = state.layers.shellRadii;
  els.chkProbRings.checked = state.layers.probabilityRings;
  els.chkDangerClose.checked = state.layers.dangerClose;
  els.chkEnemyGuns.checked = state.layers.enemyGuns;

  els.shellDetailsTable.innerHTML = Object.values(SHELL_TYPES)
    .map((shell) => {
      const specs = shell.rings
        .map(
          (r) => `
          <div class="shell-spec-row">
            <div>
              <span style="color:${r.stroke}; font-weight:700">●</span> ${r.label}
              <small>${r.note}</small>
            </div>
            <span class="shell-spec-radius">${r.radiusMeters} m</span>
          </div>
        `
        )
        .join("");
      return `
        <div class="shell-card-info">
          <h4>${shell.name} (${shell.munitionsCost} MUNITIONS · ${shell.flightTimeSec}s)</h4>
          ${specs}
        </div>
      `;
    })
    .join("");
}

function renderSavedTargetsSheet() {
  const map = getActiveMap();
  const sideCfg = getSideConfig(map, state.side);
  const gun = getActiveGun();
  const list = getSavedTargetsForMap();

  if (!list.length) {
    els.savedTargetsList.innerHTML =
      `<p class="offline-desc">No pinned targets on ${map?.name || "this map"} yet. Tap a spot on the map and press <strong>★ PIN TARGET</strong>.</p>`;
    return;
  }

  els.savedTargetsList.innerHTML = "";
  for (const st of list) {
    const sol = gun && sideCfg ? computeFiringSolution(gun, st, sideCfg.faction, state.shellType) : null;
    const grid = map ? gameToGridKeypad(st.gameX, st.gameY, map) : { formatted: "---" };

    const row = document.createElement("div");
    row.className = "saved-item";
    row.innerHTML = `
      <button class="saved-item-btn">
        <div class="saved-item-name">${st.name}</div>
        <div class="saved-item-meta">${grid.formatted} · ${sol?.inRange ? `${sol.mils} MIL · ${sol.bearingDeg}° · ${sol.distanceMeters}m` : "OUT OF RANGE"}</div>
      </button>
      <button class="gun-delete-btn" title="Delete Target">✕</button>
    `;
    row.querySelector(".saved-item-btn").addEventListener("click", () => {
      state.target = { gameX: st.gameX, gameY: st.gameY };
      state.crosshairMode = false;
      closeAllSheets();
      syncViewport();
      viewport?.focusOnGamePoint(st.gameX, st.gameY, 2.8);
      renderFiringHUD();
    });
    row.querySelector(".gun-delete-btn").addEventListener("click", () => {
      state.savedTargets[map.key] = getSavedTargetsForMap().filter((x) => x.id !== st.id);
      persistState();
      syncViewport();
      renderFiringHUD();
      renderSavedTargetsSheet();
    });
    els.savedTargetsList.appendChild(row);
  }
}

// ==================== WAKE LOCK & SERVICE WORKER ====================
async function setWakeLock(enable) {
  state.wakeLockEnabled = enable;
  if (!("wakeLock" in navigator)) return;
  try {
    if (enable) {
      wakeLockSentinel = await navigator.wakeLock.request("screen");
    } else if (wakeLockSentinel) {
      await wakeLockSentinel.release();
      wakeLockSentinel = null;
    }
  } catch {
    // Ignore wake lock failures (e.g. Low Power Mode)
  }
}

function registerServiceWorker() {
  if (!("serviceWorker" in navigator)) return;
  navigator.serviceWorker.register("./sw.js").catch(() => {});
  navigator.serviceWorker.addEventListener("message", (e) => {
    const msg = e.data;
    if (!msg) return;
    if (msg.type === "CACHE_PROGRESS") {
      els.offlineProgress.classList.remove("hidden");
      els.offlineProgress.textContent = `Caching offline maps: ${msg.done} / ${msg.total}...`;
    } else if (msg.type === "CACHE_DONE") {
      els.offlineProgress.classList.remove("hidden");
      els.offlineProgress.textContent = `All ${msg.total} tactical maps cached for offline use.`;
      els.btnCacheAllMaps.disabled = false;
    }
  });
}

// ==================== EVENT WIRING ====================
function bindEvents() {
  // Wizard Step 1
  els.btnResumeSession.addEventListener("click", () => showScreen("tactical"));
  els.mapSearchInput.addEventListener("input", (e) => {
    state.searchQuery = e.target.value;
    renderMapScreen();
  });
  els.frontFilters.addEventListener("click", (e) => {
    const btn = e.target.closest(".filter-pill");
    if (!btn) return;
    state.frontFilter = btn.dataset.front;
    for (const b of els.frontFilters.querySelectorAll(".filter-pill")) {
      b.classList.toggle("active", b === btn);
    }
    renderMapScreen();
  });

  // Wizard Navigation
  document.getElementById("btnBackToMap").addEventListener("click", () => showScreen("map"));
  document.getElementById("btnBackToSide").addEventListener("click", () => showScreen("side"));
  els.btnStartPlaceCustomGun.addEventListener("click", () => {
    state.placingCustomGun = true;
    showScreen("tactical");
  });

  // Tactical Breadcrumbs (jump straight to Step 1, 2, or 3)
  els.crumbMap.addEventListener("click", () => showScreen("map"));
  els.crumbSide.addEventListener("click", () => showScreen("side"));
  els.crumbGun.addEventListener("click", () => showScreen("gun"));

  // Shell Type Toggle & Legend
  for (const btn of [els.btnShellHE, els.btnShellSmoke]) {
    btn.addEventListener("click", () => {
      state.shellType = btn.dataset.shell;
      persistState();
      renderShellToggle();
      renderShellLegend();
      syncViewport();
      renderFiringHUD();
    });
  }
  els.btnToggleLegend.addEventListener("click", () => {
    state.legendOpen = !state.legendOpen;
    els.shellLegendCard.classList.toggle("hidden", !state.legendOpen);
    els.btnToggleLegend.setAttribute("aria-expanded", String(state.legendOpen));
    els.btnToggleLegend.textContent = state.legendOpen ? "RADII & PROB ▴" : "RADII & PROB ▾";
  });

  // Map Zoom & Targeting Controls
  els.btnZoomIn.addEventListener("click", () => viewport?.zoomBy(1.45));
  els.btnZoomOut.addEventListener("click", () => viewport?.zoomBy(1 / 1.45));
  els.btnZoomReset.addEventListener("click", () => viewport?.resetView());
  els.btnCrosshairMode.addEventListener("click", () => {
    state.crosshairMode = !state.crosshairMode;
    if (state.crosshairMode && viewport) {
      state.crosshairPreview = viewport.getCenterGameCoords();
    } else {
      state.crosshairPreview = null;
    }
    syncViewport();
    renderFiringHUD();
  });
  els.btnLockCrosshair.addEventListener("click", () => {
    const center = viewport?.getCenterGameCoords();
    if (center) {
      state.target = center;
      state.crosshairMode = false;
      state.crosshairPreview = null;
      syncViewport();
      renderFiringHUD();
    }
  });
  els.btnQuickCustomGun.addEventListener("click", () => {
    state.placingCustomGun = !state.placingCustomGun;
    syncViewport();
  });

  // Fire Impact Timer
  els.btnFireTimer.addEventListener("click", () => {
    const map = getActiveMap();
    const activePoint =
      state.crosshairMode && state.crosshairPreview ? state.crosshairPreview : state.target;
    if (!map || !activePoint) return;
    const grid = gameToGridKeypad(activePoint.gameX, activePoint.gameY, map);
    timerManager.fire({
      label: grid.formatted,
      shellType: state.shellType,
    });
  });

  // HUD Footer Actions
  els.btnPinTarget.addEventListener("click", () => {
    const map = getActiveMap();
    if (!map || !state.target) return;
    const grid = gameToGridKeypad(state.target.gameX, state.target.gameY, map);
    const name = window.prompt("Target label (e.g. Mid Point, Garrison):", `Target ${grid.formatted}`);
    if (!name || !name.trim()) return;
    if (!state.savedTargets[map.key]) state.savedTargets[map.key] = [];
    state.savedTargets[map.key].push({
      id: `T_${Date.now()}`,
      name: name.trim().slice(0, 24),
      gameX: state.target.gameX,
      gameY: state.target.gameY,
    });
    persistState();
    syncViewport();
    renderFiringHUD();
  });

  els.btnClearTarget.addEventListener("click", () => {
    state.target = null;
    syncViewport();
    renderFiringHUD();
  });

  // Sheets Open/Close
  document.getElementById("btnManualCalc").addEventListener("click", () => {
    const sideCfg = getSideConfig();
    if (sideCfg) state.manualFaction = sideCfg.faction;
    renderManualCalc();
    openSheet(els.sheetManual);
  });

  for (const id of ["btnLayers", "btnShellInfo"]) {
    document.getElementById(id).addEventListener("click", () => {
      renderShellDetailsSheet();
      openSheet(els.sheetLayers);
    });
  }

  els.btnSavedTargets.addEventListener("click", () => {
    renderSavedTargetsSheet();
    openSheet(els.sheetSaved);
  });

  for (const id of ["btnSettings", "btnOpenSettingsFromWizard"]) {
    document.getElementById(id).addEventListener("click", () => {
      els.chkWakeLock.checked = state.wakeLockEnabled;
      els.chkSound.checked = state.soundEnabled;
      openSheet(els.sheetSettings);
    });
  }

  els.sheetBackdrop.addEventListener("click", closeAllSheets);
  for (const btn of document.querySelectorAll("[data-close-sheet]")) {
    btn.addEventListener("click", closeAllSheets);
  }

  // Manual Calculator Controls
  els.manualFactionPills.addEventListener("click", (e) => {
    const btn = e.target.closest("button");
    if (!btn) return;
    state.manualFaction = btn.dataset.faction;
    renderManualCalc();
  });

  els.sheetManual.querySelectorAll(".step-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      const delta = parseInt(btn.dataset.delta, 10);
      const cur = parseInt(state.manualInput || "0", 10);
      const next = Math.max(0, Math.min(2000, cur + delta));
      state.manualInput = next === 0 ? "" : String(next);
      renderManualCalc();
    });
  });

  els.manualNumpad.addEventListener("click", (e) => {
    const btn = e.target.closest("button");
    if (!btn) return;
    const k = btn.dataset.key;
    if (k === "C") state.manualInput = "";
    else if (k === "BS") state.manualInput = state.manualInput.slice(0, -1);
    else if (state.manualInput.length < 4) state.manualInput += k;
    renderManualCalc();
  });

  // Layer Toggles
  const layerMap = [
    [els.chkGrid, "grid"],
    [els.chkStrongpoints, "strongpoints"],
    [els.chkRangeArcs, "rangeArcs"],
    [els.chkShellRadii, "shellRadii"],
    [els.chkProbRings, "probabilityRings"],
    [els.chkDangerClose, "dangerClose"],
    [els.chkEnemyGuns, "enemyGuns"],
  ];
  for (const [checkbox, key] of layerMap) {
    checkbox.addEventListener("change", () => {
      state.layers[key] = checkbox.checked;
      persistState();
      syncViewport();
    });
  }

  // Settings Toggles
  els.chkWakeLock.addEventListener("change", () => setWakeLock(els.chkWakeLock.checked));
  els.chkSound.addEventListener("change", () => {
    state.soundEnabled = els.chkSound.checked;
    timerManager.soundEnabled = state.soundEnabled;
    persistState();
  });

  els.btnCacheAllMaps.addEventListener("click", async () => {
    const mapUrls = MAPS.flatMap((m) => [`./${m.image}`, `./${m.thumb}`]);
    els.btnCacheAllMaps.disabled = true;
    els.offlineProgress.classList.remove("hidden");
    els.offlineProgress.textContent = "Starting offline cache download...";

    if (navigator.serviceWorker?.controller) {
      navigator.serviceWorker.controller.postMessage({
        type: "CACHE_ALL_MAPS",
        urls: mapUrls,
      });
    } else if ("caches" in window) {
      // Fallback direct cache population if SW is still activating
      const cache = await caches.open("hll-arty-maps-v1");
      let done = 0;
      for (const u of mapUrls) {
        try {
          await cache.add(u);
        } catch {
          // Ignore individual failures
        }
        done++;
        els.offlineProgress.textContent = `Caching offline maps: ${done} / ${mapUrls.length}...`;
      }
      els.offlineProgress.textContent = `Cached ${MAPS.length} tactical maps for offline use.`;
      els.btnCacheAllMaps.disabled = false;
    }
  });

  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "visible" && state.wakeLockEnabled) {
      setWakeLock(true);
    }
  });
}

// ==================== BOOT ====================
function init() {
  loadPersistedState();
  timerManager = new ImpactTimerManager(renderTimerStack);
  timerManager.soundEnabled = state.soundEnabled;
  bindEvents();
  registerServiceWorker();
  // Always start on Step 1 (Map Selection) with 1-tap Resume banner if previous battery exists
  showScreen("map");
}

init();
