<img src="assets/icon.svg" width="64" height="64" alt="">

# Hell Let Loose — Artillery Fire Support Calculator

A tactical **Hell Let Loose** artillery calculator available in two synchronized versions sharing the exact same 21-map dataset and ballistic engine:

1. **iPhone / Mobile PWA (`index.html`)** — Zero-build static HTML/CSS/JS web app ready for **GitHub Pages** and iOS Safari **Add to Home Screen** with full offline support.
2. **Pure Rust Native Windows Desktop App (`rust-windows/`)** — Hardware-accelerated `eframe`/`egui` native Windows `.exe` with zero WebView or Electron overhead.

---

## Key Features

- **Guided 3-Step HLL Deployment Flow:** **01 Map** (all 21 maps across Western, Eastern, and North African fronts) → **02 Side** (Allies or Axis with exact faction ballistics) → **03 Gun** (all static HQ guns on both sides — 3, 5 on Smolensk, or 9 on Juno Beach & Lake Balaton — plus **Custom Buildable Static Guns** for Update 19/19.1).
- **Smooth Pan & Pinch-Zoom Map Targeting:** 1-finger pan, 2-finger pinch-to-zoom (or mouse scroll-wheel zoom anchored at cursor), tap/click-to-target, and **Precision Crosshair Mode** so your finger never blocks the target.
- **Exact Faction Ballistics (100m–1,600m):**
  - **US / Germany:** `978 – 622 MIL` (M114 155mm / 15cm sFH 18)
  - **Soviet Union:** `1120 – 800 MIL` (ML-20 152mm)
  - **Great Britain / Canada:** `533 – 267 MIL` (BL 5.5-inch Medium Gun)
- **All Shell Types — Damage & Impact Probability Radii:**
  - **HE (3 Munitions):** `5m` Blast Core (7% direct), `16.5m` 50% Impact Ring, `20m` Guaranteed Infantry Kill (63% at aim), `25m` Wound Falloff (81% at aim), `30m` 100% Max Dispersion (`3–30m` datamined spread), and `50m` Danger Close Reach.
  - **Smoke (5 Munitions):** `0m` splash damage, `16.5m` 50% Impact Ring, `20m` Dense Smoke Cloud (drifts East), `30m` 100% Max Dispersion, and `50m` Max Smoke Barrage Envelope.
- **Live All-Guns Strip, Saved Targets, Manual Calculator & 24.5s Multi-Shell Impact Timer.**

---

## Using on iPhone (GitHub Pages PWA)

1. Push this repo to GitHub and enable **Settings → Pages → Deploy from branch (`master` / root)**.
2. Open `https://pirs26.github.io/hll/` in **Safari** on your iPhone.
3. Tap **Share → Add to Home Screen** to launch full-screen like a native app.
4. Open **Settings (⚙) → Download All 21 Maps for Offline** to cache all maps (~26 MB WebP) for offline play.

### Running the Web App Locally

```powershell
python -m http.server 8080
```
Open `http://localhost:8080` (or `http://<your-pc-ip>:8080` from your iPhone on the same Wi-Fi).

---

## Building & Running the Pure Rust Windows App

Requires Rust (`cargo` / `rustc`).

```powershell
cd rust-windows
cargo run --release
```

The release binary is produced at `rust-windows/target/release/hll-arty-windows.exe`. When distributing the `.exe` outside the repo, place the `assets/` folder beside it.

---

## Running Automated Tests

```powershell
# JavaScript ballistics, coordinate & 21-map integrity tests
node --test tests/ballistics.test.mjs

# Rust ballistics & 21-map integrity tests
cd rust-windows
cargo test
```

---

## Attribution & Non-Commercial Notice

- Ballistic lookup tables and map coordinate metadata were adapted from the MIT-licensed community repository [`l1tku/hll-arty-map-calculator`](https://github.com/l1tku/hll-arty-map-calculator).
- Official *Hell Let Loose* tactical map images belong to **Team17 / Expression Games / Black Matter** and are included strictly for personal, educational, and non-commercial fan use.
