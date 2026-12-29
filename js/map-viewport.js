/**
 * High-FPS touch & mouse pan/pinch-zoom tactical map viewport for Hell Let Loose.
 *
 * Designed specifically for smooth one-handed & two-finger iPhone Safari usage:
 * - 1-finger pan with pointer capture & zero page bounce
 * - 2-finger pinch-to-zoom anchored precisely at the pinch midpoint (1x..10x)
 * - Mouse wheel zoom anchored at cursor + click-drag pan on desktop
 * - Tap-to-target (<10px travel) OR Center Crosshair Precision Mode (zero finger occlusion)
 * - Crisp SVG overlay in map space (2048x2048 logical units):
 *     * A-J / 1-10 Grid + 3x3 Keypad subgrid when zoomed >= 2.4x
 *     * Active gun 100m min & 1600m max range circles
 *     * Friendly HQ Guns, Enemy HQ Guns (optional), and Custom Buildable Static Guns
 *     * Warfare Strongpoint circles & labels (optional)
 *     * Trajectory line + HE / Smoke shell damage & probability radius rings
 */

import {
  DISPERSION_MAX_METERS,
  MIN_RANGE_METERS,
  MAX_RANGE_METERS,
  SHELL_TYPES,
  gameToNormalized,
  normalizedToGame,
} from "./ballistics.js";

const SVG_NS = "http://www.w3.org/2000/svg";
const MAP_COORD_SIZE = 2048; // Logical SVG coordinate space matching 2048x2048 WebP maps
const MIN_SCALE = 0.85;
const MAX_SCALE = 12;

function el(tag, attrs = {}) {
  const node = document.createElementNS(SVG_NS, tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (v !== undefined && v !== null) node.setAttribute(k, String(v));
  }
  return node;
}

export class TacticalMapViewport {
  constructor(container, callbacks = {}) {
    this.container = container;
    this.callbacks = callbacks;

    this.map = null;
    this.side = "allies";
    this.activeGun = null;
    this.allFriendlyGuns = [];
    this.enemyGuns = [];
    this.target = null; // { gameX, gameY }
    this.savedTargets = [];
    this.shellType = "HE";
    this.layers = {
      grid: true,
      strongpoints: true,
      rangeArcs: true,
      enemyGuns: false,
      shellRadii: true,
      probabilityRings: true,
      dangerClose: true,
    };
    this.crosshairMode = false;
    this.placingCustomGun = false;

    // Viewport transform: screenX = tx + mapX * scale
    this.scale = 1;
    this.fitScale = 1;
    this.tx = 0;
    this.ty = 0;

    // Pointer tracking for 1-finger pan + 2-finger pinch
    this.pointers = new Map();
    this.gestureStart = null;
    this.didDrag = false;
    this.lastTapTime = 0;

    this._buildDOM();
    this._bindEvents();
  }

  _buildDOM() {
    this.container.innerHTML = "";
    this.container.classList.add("map-stage");

    this.world = document.createElement("div");
    this.world.className = "map-world";

    this.img = document.createElement("img");
    this.img.className = "map-image";
    this.img.draggable = false;
    this.img.alt = "Hell Let Loose Tactical Map";

    this.svg = el("svg", {
      class: "map-overlay-svg",
      viewBox: `0 0 ${MAP_COORD_SIZE} ${MAP_COORD_SIZE}`,
      width: MAP_COORD_SIZE,
      height: MAP_COORD_SIZE,
    });

    this.layerGrid = el("g", { class: "layer-grid" });
    this.layerSubGrid = el("g", { class: "layer-subgrid" });
    this.layerRange = el("g", { class: "layer-range" });
    this.layerStrongpoints = el("g", { class: "layer-strongpoints" });
    this.layerTrajectory = el("g", { class: "layer-trajectory" });
    this.layerSaved = el("g", { class: "layer-saved" });
    this.layerGuns = el("g", { class: "layer-guns" });
    this.layerTarget = el("g", { class: "layer-target" });

    this.svg.append(
      this.layerGrid,
      this.layerSubGrid,
      this.layerRange,
      this.layerStrongpoints,
      this.layerTrajectory,
      this.layerSaved,
      this.layerGuns,
      this.layerTarget
    );

    this.world.append(this.img, this.svg);

    // Fixed center crosshair overlay (visible in Crosshair Precision Mode)
    this.crosshairEl = document.createElement("div");
    this.crosshairEl.className = "center-crosshair hidden";
    this.crosshairEl.innerHTML = `
      <div class="crosshair-ring"></div>
      <div class="crosshair-h"></div>
      <div class="crosshair-v"></div>
      <div class="crosshair-dot"></div>
    `;

    // Placement mode banner inside map stage
    this.modeBanner = document.createElement("div");
    this.modeBanner.className = "map-mode-banner hidden";

    // Fixed edge grid headers (A-J along top, 1-10 along left)
    this.gridTopBar = document.createElement("div");
    this.gridTopBar.className = "grid-ruler grid-ruler-top";
    this.gridLeftBar = document.createElement("div");
    this.gridLeftBar.className = "grid-ruler grid-ruler-left";

    this.container.append(
      this.world,
      this.gridTopBar,
      this.gridLeftBar,
      this.crosshairEl,
      this.modeBanner
    );

    this._buildStaticGrid();
  }

  _buildStaticGrid() {
    this.layerGrid.innerHTML = "";
    this.layerSubGrid.innerHTML = "";

    const step = MAP_COORD_SIZE / 10;
    const subStep = step / 3;

    // 3x3 Keypad subgrid
    for (let i = 1; i < 30; i++) {
      if (i % 3 === 0) continue;
      const pos = i * subStep;
      this.layerSubGrid.append(
        el("line", { x1: pos, y1: 0, x2: pos, y2: MAP_COORD_SIZE, class: "grid-sub-line" }),
        el("line", { x1: 0, y1: pos, x2: MAP_COORD_SIZE, y2: pos, class: "grid-sub-line" })
      );
    }

    // 10x10 Primary A-J / 1-10 Grid
    for (let i = 0; i <= 10; i++) {
      const pos = i * step;
      const isSectorBoundary = i % 2 === 0;
      const cls = isSectorBoundary ? "grid-line grid-sector-line" : "grid-line";
      this.layerGrid.append(
        el("line", { x1: pos, y1: 0, x2: pos, y2: MAP_COORD_SIZE, class: cls }),
        el("line", { x1: 0, y1: pos, x2: MAP_COORD_SIZE, y2: pos, class: cls })
      );
    }

    // Build top & left ruler labels
    const cols = "ABCDEFGHIJ";
    this.topCells = [];
    this.leftCells = [];
    for (let i = 0; i < 10; i++) {
      const tc = document.createElement("span");
      tc.textContent = cols[i];
      this.gridTopBar.appendChild(tc);
      this.topCells.push(tc);

      const lc = document.createElement("span");
      lc.textContent = String(i + 1);
      this.gridLeftBar.appendChild(lc);
      this.leftCells.push(lc);
    }
  }

  _bindEvents() {
    this.container.addEventListener("pointerdown", (e) => this._onPointerDown(e));
    this.container.addEventListener("pointermove", (e) => this._onPointerMove(e));
    this.container.addEventListener("pointerup", (e) => this._onPointerUp(e));
    this.container.addEventListener("pointercancel", (e) => this._onPointerUp(e));
    this.container.addEventListener(
      "wheel",
      (e) => this._onWheel(e),
      { passive: false }
    );

    this.resizeObserver = new ResizeObserver(() => {
      if (this.map) {
        const prevFit = this.fitScale;
        this._computeFitScale();
        if (Math.abs(this.scale - prevFit) < 0.01) {
          this.resetView();
        } else {
          this._clampTransform();
          this._applyTransform();
        }
      }
    });
    this.resizeObserver.observe(this.container);
  }

  setMap(map, { resetView = true } = {}) {
    const changed = !this.map || this.map.key !== map.key;
    this.map = map;
    if (changed) {
      this.img.src = map.image;
    }
    this._computeFitScale();
    if (resetView) {
      this.resetView();
    }
    this.renderOverlays();
  }

  setState({
    side,
    activeGun,
    allFriendlyGuns,
    enemyGuns,
    target,
    savedTargets,
    shellType,
    layers,
    crosshairMode,
    placingCustomGun,
  }) {
    if (side !== undefined) this.side = side;
    if (activeGun !== undefined) this.activeGun = activeGun;
    if (allFriendlyGuns !== undefined) this.allFriendlyGuns = allFriendlyGuns;
    if (enemyGuns !== undefined) this.enemyGuns = enemyGuns;
    if (target !== undefined) this.target = target;
    if (savedTargets !== undefined) this.savedTargets = savedTargets;
    if (shellType !== undefined) this.shellType = shellType;
    if (layers !== undefined) this.layers = { ...this.layers, ...layers };
    if (crosshairMode !== undefined) {
      this.crosshairMode = crosshairMode;
      this.crosshairEl.classList.toggle("hidden", !crosshairMode);
      if (crosshairMode) {
        this._emitCrosshairHover();
      }
    }
    if (placingCustomGun !== undefined) {
      this.placingCustomGun = placingCustomGun;
      this.modeBanner.classList.toggle("hidden", !placingCustomGun);
      if (placingCustomGun) {
        this.modeBanner.textContent = "TAP MAP TO PLACE CUSTOM STATIC GUN";
      }
    }
    this.renderOverlays();
  }

  _computeFitScale() {
    const rect = this.container.getBoundingClientRect();
    if (!rect.width || !rect.height) return;
    this.fitScale = Math.min(rect.width, rect.height) / MAP_COORD_SIZE;
  }

  resetView() {
    const rect = this.container.getBoundingClientRect();
    if (!rect.width || !rect.height) return;
    this._computeFitScale();
    this.scale = this.fitScale;
    this.tx = (rect.width - MAP_COORD_SIZE * this.scale) / 2;
    this.ty = (rect.height - MAP_COORD_SIZE * this.scale) / 2;
    this._applyTransform();
    this._emitZoom();
    if (this.crosshairMode) this._emitCrosshairHover();
  }

  zoomBy(factor, anchorScreenX, anchorScreenY) {
    const rect = this.container.getBoundingClientRect();
    const cx = anchorScreenX ?? rect.width / 2;
    const cy = anchorScreenY ?? rect.height / 2;

    const minS = this.fitScale * MIN_SCALE;
    const maxS = this.fitScale * MAX_SCALE;
    const nextScale = Math.min(maxS, Math.max(minS, this.scale * factor));
    if (nextScale === this.scale) return;

    const mapX = (cx - this.tx) / this.scale;
    const mapY = (cy - this.ty) / this.scale;
    this.scale = nextScale;
    this.tx = cx - mapX * this.scale;
    this.ty = cy - mapY * this.scale;

    this._clampTransform();
    this._applyTransform();
    this._emitZoom();
    if (this.crosshairMode) this._emitCrosshairHover();
  }

  focusOnGamePoint(gameX, gameY, targetZoomMultiplier = 2.6) {
    if (!this.map) return;
    const rect = this.container.getBoundingClientRect();
    const { nx, ny } = gameToNormalized(gameX, gameY, this.map);
    const mapX = nx * MAP_COORD_SIZE;
    const mapY = ny * MAP_COORD_SIZE;

    const desiredScale = Math.min(
      this.fitScale * MAX_SCALE,
      Math.max(this.scale, this.fitScale * targetZoomMultiplier)
    );
    this.scale = desiredScale;
    this.tx = rect.width / 2 - mapX * this.scale;
    this.ty = rect.height / 2 - mapY * this.scale;
    this._clampTransform();
    this._applyTransform();
    this._emitZoom();
  }

  getCenterGameCoords() {
    if (!this.map) return null;
    const rect = this.container.getBoundingClientRect();
    return this._screenToGame(rect.width / 2, rect.height / 2);
  }

  _screenToGame(localX, localY) {
    if (!this.map) return null;
    const mapX = (localX - this.tx) / this.scale;
    const mapY = (localY - this.ty) / this.scale;
    const nx = mapX / MAP_COORD_SIZE;
    const ny = mapY / MAP_COORD_SIZE;
    if (nx < 0 || nx > 1 || ny < 0 || ny > 1) return null;
    return normalizedToGame(nx, ny, this.map);
  }

  _clampTransform() {
    const rect = this.container.getBoundingClientRect();
    const mapPx = MAP_COORD_SIZE * this.scale;
    const margin = Math.min(rect.width, rect.height) * 0.25;

    if (mapPx <= rect.width) {
      this.tx = (rect.width - mapPx) / 2;
    } else {
      const minTx = rect.width - mapPx - margin;
      const maxTx = margin;
      this.tx = Math.min(maxTx, Math.max(minTx, this.tx));
    }

    if (mapPx <= rect.height) {
      this.ty = (rect.height - mapPx) / 2;
    } else {
      const minTy = rect.height - mapPx - margin;
      const maxTy = margin;
      this.ty = Math.min(maxTy, Math.max(minTy, this.ty));
    }
  }

  _applyTransform() {
    this.world.style.transform = `translate3d(${this.tx}px, ${this.ty}px, 0) scale(${this.scale})`;

    // Toggle 3x3 keypad subgrid visibility based on relative zoom
    const relZoom = this.scale / Math.max(this.fitScale, 0.0001);
    const showSub = this.layers.grid && relZoom >= 2.3;
    this.layerSubGrid.style.opacity = showSub ? "0.42" : "0";
    this.layerGrid.style.opacity = this.layers.grid ? "1" : "0";

    // Update fixed edge grid rulers (A-J along top, 1-10 along left)
    this.gridTopBar.style.opacity = this.layers.grid ? "1" : "0";
    this.gridLeftBar.style.opacity = this.layers.grid ? "1" : "0";
    if (this.layers.grid) {
      const mapPx = MAP_COORD_SIZE * this.scale;
      const cellPx = mapPx / 10;
      this.gridTopBar.style.transform = `translate3d(${this.tx}px, 0, 0)`;
      this.gridTopBar.style.width = `${mapPx}px`;
      this.gridLeftBar.style.transform = `translate3d(0, ${this.ty}px, 0)`;
      this.gridLeftBar.style.height = `${mapPx}px`;
      for (const c of this.topCells) c.style.width = `${cellPx}px`;
      for (const c of this.leftCells) c.style.height = `${cellPx}px`;
    }
  }

  _emitZoom() {
    const relZoom = this.scale / Math.max(this.fitScale, 0.0001);
    this.callbacks.onZoomChange?.(relZoom);
  }

  _emitCrosshairHover() {
    if (!this.crosshairMode || !this.map) return;
    const coords = this.getCenterGameCoords();
    if (coords) {
      this.callbacks.onCrosshairMove?.(coords);
    }
  }

  _onPointerDown(e) {
    if (e.button !== undefined && e.button !== 0 && e.pointerType === "mouse") return;
    this.container.setPointerCapture?.(e.pointerId);
    const rect = this.container.getBoundingClientRect();
    const pt = { x: e.clientX - rect.left, y: e.clientY - rect.top };
    this.pointers.set(e.pointerId, pt);

    if (this.pointers.size === 1) {
      this.didDrag = false;
      this.gestureStart = {
        mode: "pan",
        x: pt.x,
        y: pt.y,
        tx: this.tx,
        ty: this.ty,
      };
    } else if (this.pointers.size === 2) {
      this.didDrag = true;
      const [p1, p2] = [...this.pointers.values()];
      this.gestureStart = {
        mode: "pinch",
        dist: Math.hypot(p2.x - p1.x, p2.y - p1.y) || 1,
        midX: (p1.x + p2.x) / 2,
        midY: (p1.y + p2.y) / 2,
        scale: this.scale,
        tx: this.tx,
        ty: this.ty,
      };
    }
  }

  _onPointerMove(e) {
    if (!this.pointers.has(e.pointerId) || !this.gestureStart) return;
    const rect = this.container.getBoundingClientRect();
    const pt = { x: e.clientX - rect.left, y: e.clientY - rect.top };
    this.pointers.set(e.pointerId, pt);

    if (this.pointers.size === 1 && this.gestureStart.mode === "pan") {
      const dx = pt.x - this.gestureStart.x;
      const dy = pt.y - this.gestureStart.y;
      if (Math.hypot(dx, dy) > 8) {
        this.didDrag = true;
      }
      if (this.didDrag) {
        this.tx = this.gestureStart.tx + dx;
        this.ty = this.gestureStart.ty + dy;
        this._clampTransform();
        this._applyTransform();
        if (this.crosshairMode) this._emitCrosshairHover();
      }
    } else if (this.pointers.size === 2 && this.gestureStart.mode === "pinch") {
      const [p1, p2] = [...this.pointers.values()];
      const curDist = Math.hypot(p2.x - p1.x, p2.y - p1.y) || 1;
      const curMidX = (p1.x + p2.x) / 2;
      const curMidY = (p1.y + p2.y) / 2;

      const minS = this.fitScale * MIN_SCALE;
      const maxS = this.fitScale * MAX_SCALE;
      const nextScale = Math.min(
        maxS,
        Math.max(minS, this.gestureStart.scale * (curDist / this.gestureStart.dist))
      );

      const anchorMapX = (this.gestureStart.midX - this.gestureStart.tx) / this.gestureStart.scale;
      const anchorMapY = (this.gestureStart.midY - this.gestureStart.ty) / this.gestureStart.scale;

      this.scale = nextScale;
      this.tx = curMidX - anchorMapX * nextScale;
      this.ty = curMidY - anchorMapY * nextScale;
      this._clampTransform();
      this._applyTransform();
      this._emitZoom();
      if (this.crosshairMode) this._emitCrosshairHover();
    }
  }

  _onPointerUp(e) {
    const rect = this.container.getBoundingClientRect();
    const endX = e.clientX - rect.left;
    const endY = e.clientY - rect.top;

    const wasTap =
      !this.didDrag &&
      this.pointers.size === 1 &&
      this.gestureStart?.mode === "pan";

    this.pointers.delete(e.pointerId);

    if (this.pointers.size === 1) {
      // Seamlessly continue panning with remaining finger after pinch
      const [rem] = [...this.pointers.values()];
      this.gestureStart = {
        mode: "pan",
        x: rem.x,
        y: rem.y,
        tx: this.tx,
        ty: this.ty,
      };
      this.didDrag = true;
      return;
    }

    this.gestureStart = null;

    if (wasTap && this.map) {
      // Check if user tapped directly on one of the friendly guns
      const clickedGun = this._findFriendlyGunAtScreen(endX, endY);
      if (clickedGun && !this.placingCustomGun) {
        this.callbacks.onSelectGun?.(clickedGun.id);
        return;
      }

      const coords = this._screenToGame(endX, endY);
      if (!coords) return;

      if (this.placingCustomGun) {
        this.callbacks.onPlaceCustomGun?.(coords);
        return;
      }

      if (!this.crosshairMode) {
        this.callbacks.onTargetTap?.(coords);
      } else {
        // In Crosshair Mode, a tap pans that spot under the crosshair for fast refinement
        const mapX = (endX - this.tx) / this.scale;
        const mapY = (endY - this.ty) / this.scale;
        this.tx = rect.width / 2 - mapX * this.scale;
        this.ty = rect.height / 2 - mapY * this.scale;
        this._clampTransform();
        this._applyTransform();
        this._emitCrosshairHover();
      }
    }
  }

  _onWheel(e) {
    e.preventDefault();
    const rect = this.container.getBoundingClientRect();
    const factor = e.deltaY < 0 ? 1.18 : 1 / 1.18;
    this.zoomBy(factor, e.clientX - rect.left, e.clientY - rect.top);
  }

  _findFriendlyGunAtScreen(localX, localY) {
    if (!this.map || !this.allFriendlyGuns.length) return null;
    const hitRadiusPx = 22;
    let closest = null;
    let bestDist = hitRadiusPx;
    for (const gun of this.allFriendlyGuns) {
      const { nx, ny } = gameToNormalized(gun.gameX, gun.gameY, this.map);
      const sx = this.tx + nx * MAP_COORD_SIZE * this.scale;
      const sy = this.ty + ny * MAP_COORD_SIZE * this.scale;
      const d = Math.hypot(localX - sx, localY - sy);
      if (d < bestDist) {
        bestDist = d;
        closest = gun;
      }
    }
    return closest;
  }

  _gameToSvg(gameX, gameY) {
    const { nx, ny } = gameToNormalized(gameX, gameY, this.map);
    return { x: nx * MAP_COORD_SIZE, y: ny * MAP_COORD_SIZE };
  }

  _metersToSvg(meters) {
    const widthM = this.map?.widthMeters || 2000;
    return (meters / widthM) * MAP_COORD_SIZE;
  }

  renderOverlays() {
    if (!this.map) return;
    this._applyTransform();
    this._renderStrongpoints();
    this._renderRangeArcs();
    this._renderSavedTargets();
    this._renderGuns();
    this._renderTargetAndTrajectory();
  }

  _renderStrongpoints() {
    this.layerStrongpoints.innerHTML = "";
    if (!this.layers.strongpoints || !this.map.strongpoints) return;

    for (const sp of this.map.strongpoints) {
      const p = this._gameToSvg(sp.gameX, sp.gameY);
      const r = this._metersToSvg((sp.radius || 5000) / 100);
      const teamClass =
        sp.team === "ger" ? "sp-axis" : sp.team === "neu" ? "sp-neutral" : "sp-allies";

      const g = el("g", { class: `strongpoint ${teamClass}` });
      g.append(
        el("circle", { cx: p.x, cy: p.y, r, class: "sp-circle" }),
        el("circle", { cx: p.x, cy: p.y, r: 6, class: "sp-center" })
      );

      if (sp.label) {
        const text = el("text", {
          x: p.x,
          y: p.y + r + 18,
          class: "sp-label",
          "text-anchor": "middle",
        });
        text.textContent = sp.label;
        g.append(text);
      }
      this.layerStrongpoints.append(g);
    }
  }

  _renderRangeArcs() {
    this.layerRange.innerHTML = "";
    if (!this.layers.rangeArcs || !this.activeGun) return;

    const p = this._gameToSvg(this.activeGun.gameX, this.activeGun.gameY);
    const minR = this._metersToSvg(MIN_RANGE_METERS);
    const maxR = this._metersToSvg(MAX_RANGE_METERS);

    this.layerRange.append(
      el("circle", {
        cx: p.x,
        cy: p.y,
        r: minR,
        class: "range-arc range-min",
      }),
      el("circle", {
        cx: p.x,
        cy: p.y,
        r: maxR,
        class: "range-arc range-max",
      })
    );
  }

  _renderSavedTargets() {
    this.layerSaved.innerHTML = "";
    if (!this.savedTargets?.length) return;

    for (const st of this.savedTargets) {
      const p = this._gameToSvg(st.gameX, st.gameY);
      const g = el("g", { class: "saved-pin" });
      g.append(
        el("circle", { cx: p.x, cy: p.y, r: 9, class: "saved-pin-ring" }),
        el("circle", { cx: p.x, cy: p.y, r: 3.5, class: "saved-pin-dot" })
      );
      const lbl = el("text", {
        x: p.x,
        y: p.y - 14,
        class: "saved-pin-label",
        "text-anchor": "middle",
      });
      lbl.textContent = st.name;
      g.append(lbl);
      this.layerSaved.append(g);
    }
  }

  _renderGuns() {
    this.layerGuns.innerHTML = "";
    const friendlyClass = this.side === "axis" ? "gun-axis" : "gun-allies";
    const enemyClass = this.side === "axis" ? "gun-allies" : "gun-axis";

    if (this.layers.enemyGuns && this.enemyGuns?.length) {
      for (const eg of this.enemyGuns) {
        const p = this._gameToSvg(eg.gameX, eg.gameY);
        const g = el("g", { class: `gun-marker gun-enemy ${enemyClass}` });
        g.append(
          el("circle", { cx: p.x, cy: p.y, r: 12, class: "gun-halo" }),
          el("circle", { cx: p.x, cy: p.y, r: 6, class: "gun-dot" })
        );
        this.layerGuns.append(g);
      }
    }

    for (const gun of this.allFriendlyGuns) {
      const p = this._gameToSvg(gun.gameX, gun.gameY);
      const isActive = this.activeGun && gun.id === this.activeGun.id;
      const cls = [
        "gun-marker",
        friendlyClass,
        isActive ? "gun-active" : "",
        gun.isCustom ? "gun-custom" : "",
      ]
        .filter(Boolean)
        .join(" ");

      const g = el("g", { class: cls });
      g.append(
        el("circle", { cx: p.x, cy: p.y, r: isActive ? 22 : 14, class: "gun-halo" }),
        el("circle", { cx: p.x, cy: p.y, r: isActive ? 10 : 7, class: "gun-dot" })
      );

      // Barrel direction tick toward active target
      if (isActive && this.target) {
        const t = this._gameToSvg(this.target.gameX, this.target.gameY);
        const angle = Math.atan2(t.y - p.y, t.x - p.x);
        const bx = p.x + Math.cos(angle) * 28;
        const by = p.y + Math.sin(angle) * 28;
        g.append(
          el("line", { x1: p.x, y1: p.y, x2: bx, y2: by, class: "gun-barrel" })
        );
      }

      const txt = el("text", {
        x: p.x,
        y: p.y - (isActive ? 26 : 18),
        class: "gun-label",
        "text-anchor": "middle",
      });
      txt.textContent = gun.shortLabel;
      g.append(txt);

      this.layerGuns.append(g);
    }
  }

  _renderTargetAndTrajectory() {
    this.layerTrajectory.innerHTML = "";
    this.layerTarget.innerHTML = "";
    if (!this.target) return;

    const tp = this._gameToSvg(this.target.gameX, this.target.gameY);

    // Firing trajectory line from active gun to dispersion ring edge
    if (this.activeGun) {
      const gp = this._gameToSvg(this.activeGun.gameX, this.activeGun.gameY);
      const dx = tp.x - gp.x;
      const dy = tp.y - gp.y;
      const totalDist = Math.hypot(dx, dy);
      const dispPx = this._metersToSvg(DISPERSION_MAX_METERS);
      const stopDist = Math.max(0, totalDist - dispPx);
      const angle = Math.atan2(dy, dx);
      const ex = gp.x + Math.cos(angle) * stopDist;
      const ey = gp.y + Math.sin(angle) * stopDist;

      this.layerTrajectory.append(
        el("line", {
          x1: gp.x,
          y1: gp.y,
          x2: ex,
          y2: ey,
          class: "trajectory-line-shadow",
        }),
        el("line", {
          x1: gp.x,
          y1: gp.y,
          x2: ex,
          y2: ey,
          class: "trajectory-line",
        })
      );
    }

    // Shell damage & probability rings (outer to inner)
    const shell = SHELL_TYPES[this.shellType] || SHELL_TYPES.HE;
    for (const ring of shell.rings) {
      if (ring.id === "danger_close" || ring.id === "smoke_envelope") {
        if (!this.layers.dangerClose) continue;
      } else if (ring.category === "damage") {
        if (!this.layers.shellRadii) continue;
      } else if (ring.category === "probability") {
        if (!this.layers.probabilityRings) continue;
      }

      const rPx = this._metersToSvg(ring.radiusMeters);
      this.layerTarget.append(
        el("circle", {
          cx: tp.x,
          cy: tp.y,
          r: rPx,
          fill: ring.fill,
          stroke: ring.stroke,
          "stroke-width": ring.strokeWidth * 1.4,
          "stroke-dasharray": ring.dash || undefined,
          class: `shell-ring shell-ring-${ring.id}`,
        })
      );
    }

    // Center tactical crosshair pin
    const crossSize = 14;
    this.layerTarget.append(
      el("line", {
        x1: tp.x - crossSize,
        y1: tp.y,
        x2: tp.x + crossSize,
        y2: tp.y,
        class: "target-cross",
      }),
      el("line", {
        x1: tp.x,
        y1: tp.y - crossSize,
        x2: tp.x,
        y2: tp.y + crossSize,
        class: "target-cross",
      }),
      el("circle", { cx: tp.x, cy: tp.y, r: 3.5, class: "target-dot" })
    );
  }
}
