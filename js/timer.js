/**
 * Multi-shell artillery flight impact countdown manager (~24.5s HLL flight time).
 * Supports overlapping rounds in flight and optional subtle Web Audio splash cue.
 */

import { SHELL_FLIGHT_TIME_SEC } from "./ballistics.js";

export class ImpactTimerManager {
  constructor(onUpdate) {
    this.onUpdate = onUpdate;
    this.shells = [];
    this.nextId = 1;
    this.rafId = null;
    this.soundEnabled = true;
    this.audioCtx = null;
  }

  fire({ label = "Target", shellType = "HE", durationSec = SHELL_FLIGHT_TIME_SEC } = {}) {
    const now = performance.now();
    this.shells.push({
      id: this.nextId++,
      label,
      shellType,
      firedAt: now,
      impactAt: now + durationSec * 1000,
      durationMs: durationSec * 1000,
      splashed: false,
      splashedAt: null,
    });
    if (this.shells.length > 8) {
      this.shells.shift();
    }
    this._ensureTick();
    this._emit();
  }

  clearAll() {
    this.shells = [];
    if (this.rafId) {
      cancelAnimationFrame(this.rafId);
      this.rafId = null;
    }
    this._emit();
  }

  _ensureTick() {
    if (this.rafId) return;
    const tick = () => {
      const now = performance.now();
      let anyActive = false;

      for (const s of this.shells) {
        if (!s.splashed && now >= s.impactAt) {
          s.splashed = true;
          s.splashedAt = now;
          this._playImpactCue(s.shellType);
        }
      }

      // Keep splashed items visible for 3 seconds before pruning
      this.shells = this.shells.filter(
        (s) => !s.splashed || now - s.splashedAt < 3000
      );
      anyActive = this.shells.length > 0;
      this._emit();

      if (anyActive) {
        this.rafId = requestAnimationFrame(tick);
      } else {
        this.rafId = null;
      }
    };
    this.rafId = requestAnimationFrame(tick);
  }

  _emit() {
    const now = performance.now();
    const view = this.shells.map((s) => {
      const remainingMs = Math.max(0, s.impactAt - now);
      const progress = Math.min(1, (now - s.firedAt) / s.durationMs);
      return {
        id: s.id,
        label: s.label,
        shellType: s.shellType,
        remainingSec: remainingMs / 1000,
        progress,
        splashed: s.splashed,
      };
    });
    this.onUpdate(view);
  }

  _playImpactCue(shellType) {
    if (!this.soundEnabled) return;
    try {
      const AudioCtx = window.AudioContext || window.webkitAudioContext;
      if (!AudioCtx) return;
      if (!this.audioCtx) this.audioCtx = new AudioCtx();
      if (this.audioCtx.state === "suspended") {
        this.audioCtx.resume().catch(() => {});
      }
      const ctx = this.audioCtx;
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = shellType === "SMOKE" ? "sine" : "triangle";
      osc.frequency.setValueAtTime(shellType === "SMOKE" ? 520 : 190, ctx.currentTime);
      osc.frequency.exponentialRampToValueAtTime(
        shellType === "SMOKE" ? 310 : 58,
        ctx.currentTime + 0.24
      );
      gain.gain.setValueAtTime(0.16, ctx.currentTime);
      gain.gain.exponentialRampToValueAtTime(0.001, ctx.currentTime + 0.26);
      osc.connect(gain);
      gain.connect(ctx.destination);
      osc.start();
      osc.stop(ctx.currentTime + 0.27);
    } catch {
      // Ignore audio errors on muted/locked devices
    }
  }
}
