"""
Prepares all 21 Hell Let Loose tactical maps, thumbnails, PWA icons, and
normalized map/gun coordinate data (js/data/maps.js) for the iPhone PWA.

Source data & map images:
- Code/coordinate data: MIT-licensed l1tku/hll-arty-map-calculator
- Tactical map textures: Copyright Team17 / Expression Games / Black Matter,
  used strictly for personal, educational, and non-commercial fan purposes.
"""

from __future__ import annotations

import concurrent.futures
import io
import json
import math
import subprocess
import urllib.request
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
MAPS_DIR = ROOT / "assets" / "maps"
THUMBS_DIR = ROOT / "assets" / "thumbs"
ICONS_DIR = ROOT / "assets" / "icons"
DATA_OUT = ROOT / "js" / "data" / "maps.js"
JSON_OUT = ROOT / "assets" / "maps.json"

BASE_RAW_URL = "https://raw.githubusercontent.com/l1tku/hll-arty-map-calculator/main/"
USER_AGENT = "hll-arty-iphone-pwa-builder/1.0"

FRONT_BY_KEY = {
    "CAR": "Western Front",
    "DRI": "Western Front",
    "EBR": "Western Front",
    "FOY": "Western Front",
    "H4": "Western Front",
    "HUR": "Western Front",
    "JUN": "Western Front",
    "MOR": "Western Front",
    "OMA": "Western Front",
    "PHL": "Western Front",
    "REM": "Western Front",
    "SMM": "Western Front",
    "SME": "Western Front",
    "UTA": "Western Front",
    "BAL": "Eastern Front",
    "KHA": "Eastern Front",
    "KUR": "Eastern Front",
    "SMO": "Eastern Front",
    "STA": "Eastern Front",
    "ELA": "North Africa",
    "TOB": "North Africa",
}


def fetch_bytes(rel_path: str) -> bytes:
    req = urllib.request.Request(
        BASE_RAW_URL + rel_path,
        headers={"User-Agent": USER_AGENT},
    )
    with urllib.request.urlopen(req, timeout=45) as resp:
        return resp.read()


def infer_faction(team_name: str) -> str:
    upper = team_name.upper()
    if "GER" in upper or "AXIS" in upper or "AFRIKA" in upper:
        return "GER"
    if "SOVIET" in upper or "RUS" in upper:
        return "RUS"
    if "CANADA" in upper or "CAN" in upper:
        return "CAN"
    if "BRITISH" in upper or "ALLIES" in upper or "GB" in upper:
        return "GB"
    return "US"


def display_team_name(team_name: str, map_key: str) -> str:
    # Driel lists "ALLIES" in source data; clarify British Airborne / Forces
    if map_key == "DRI" and team_name.upper() == "ALLIES":
        return "BRITISH FORCES"
    return team_name.upper()


def parse_source_maps() -> dict:
    raw_js = fetch_bytes("js/maps.js").decode("utf-8")
    node_script = (
        "let src='';"
        "process.stdin.on('data',c=>src+=c);"
        "process.stdin.on('end',()=>{"
        "  const db = new Function(src + '; return MAP_DATABASE;')();"
        "  process.stdout.write(JSON.stringify(db));"
        "});"
    )
    proc = subprocess.run(
        ["node", "-e", node_script],
        input=raw_js.encode("utf-8"),
        capture_output=True,
        check=True,
    )
    return json.loads(proc.stdout.decode("utf-8"))


def process_map_image(key: str, src_img_path: str, src_thumb_path: str) -> tuple[str, int, int]:
    MAPS_DIR.mkdir(parents=True, exist_ok=True)
    THUMBS_DIR.mkdir(parents=True, exist_ok=True)

    map_filename = f"map_{key.lower()}.webp"
    thumb_filename = f"{key.lower()}.webp"
    out_map = MAPS_DIR / map_filename
    out_thumb = THUMBS_DIR / thumb_filename

    raw_map = fetch_bytes(src_img_path)
    with Image.open(io.BytesIO(raw_map)) as img:
        img = img.convert("RGB")
        if img.width > 2048 or img.height > 2048:
            img = img.resize((2048, 2048), Image.Resampling.LANCZOS)
        img.save(out_map, format="WEBP", quality=82, method=5)

    try:
        raw_thumb = fetch_bytes(src_thumb_path)
        with Image.open(io.BytesIO(raw_thumb)) as timg:
            timg = timg.convert("RGB")
            timg.thumbnail((420, 260), Image.Resampling.LANCZOS)
            timg.save(out_thumb, format="WEBP", quality=78, method=5)
    except Exception:
        with Image.open(out_map) as fallback:
            fallback = fallback.resize((320, 320), Image.Resampling.LANCZOS)
            fallback.save(out_thumb, format="WEBP", quality=75, method=5)

    return key, out_map.stat().st_size, out_thumb.stat().st_size


def generate_pwa_icons() -> None:
    """Generate crisp HLL-style tactical reticle icons for iOS & PWA manifest."""
    ICONS_DIR.mkdir(parents=True, exist_ok=True)

    for size in (180, 192, 512):
        # Oversample 2x for antialiasing
        s = size * 2
        img = Image.new("RGBA", (s, s), (12, 15, 13, 255))
        draw = ImageDraw.Draw(img)

        # Subtle olive radial/vignette border
        pad = int(s * 0.06)
        draw.rectangle(
            [pad, pad, s - pad, s - pad],
            outline=(212, 162, 76, 160),
            width=max(2, s // 96),
        )

        # Corner tactical brackets
        b_len = int(s * 0.14)
        b_w = max(3, s // 48)
        gold = (240, 180, 41, 255)
        for (x0, y0, dx, dy) in (
            (pad, pad, 1, 1),
            (s - pad, pad, -1, 1),
            (pad, s - pad, 1, -1),
            (s - pad, s - pad, -1, -1),
        ):
            draw.line([(x0, y0), (x0 + dx * b_len, y0)], fill=gold, width=b_w)
            draw.line([(x0, y0), (x0, y0 + dy * b_len)], fill=gold, width=b_w)

        cx = cy = s // 2
        # Outer dispersion ring (dashed effect)
        r_outer = int(s * 0.34)
        for deg in range(0, 360, 20):
            draw.arc(
                [cx - r_outer, cy - r_outer, cx + r_outer, cy + r_outer],
                start=deg,
                end=deg + 11,
                fill=(212, 162, 76, 235),
                width=max(3, s // 55),
            )

        # Inner lethal ring
        r_inner = int(s * 0.17)
        draw.ellipse(
            [cx - r_inner, cy - r_inner, cx + r_inner, cy + r_inner],
            outline=(214, 76, 62, 240),
            width=max(3, s // 64),
        )

        # Crosshair ticks
        tick_w = max(3, s // 60)
        gap = int(s * 0.08)
        reach = int(s * 0.42)
        for angle in (0, 90, 180, 270):
            rad = math.radians(angle)
            x1 = cx + int(math.cos(rad) * gap)
            y1 = cy + int(math.sin(rad) * gap)
            x2 = cx + int(math.cos(rad) * reach)
            y2 = cy + int(math.sin(rad) * reach)
            draw.line([(x1, y1), (x2, y2)], fill=(232, 226, 210, 235), width=tick_w)

        # Center dot
        r_dot = max(4, s // 42)
        draw.ellipse(
            [cx - r_dot, cy - r_dot, cx + r_dot, cy + r_dot],
            fill=gold,
        )

        out = img.resize((size, size), Image.Resampling.LANCZOS)
        out.save(ICONS_DIR / f"icon-{size}.png", format="PNG", optimize=True)


def normalize_maps(raw_db: dict) -> list[dict]:
    normalized = []
    for key, cfg in raw_db.items():
        gun_sort = cfg.get("gunSort") or "y"
        labels = cfg.get("guns") or []
        points = cfg.get("strongpoints") or []

        allies_raw = [p for p in points if p.get("type") == "point" and p.get("team") != "ger"]
        axis_raw = [p for p in points if p.get("type") == "point" and p.get("team") == "ger"]

        if gun_sort == "x":
            allies_raw.sort(key=lambda p: p["gameX"])
            axis_raw.sort(key=lambda p: p["gameX"])
        else:
            allies_raw.sort(key=lambda p: -p["gameY"])
            axis_raw.sort(key=lambda p: -p["gameY"])

        def format_guns(gun_list: list[dict], side_prefix: str) -> list[dict]:
            out = []
            for idx, g in enumerate(gun_list):
                default_lbl = f"HQ Gun {idx + 1}"
                label = labels[idx] if idx < len(labels) else default_lbl
                short_label = f"G{idx + 1}"
                out.append(
                    {
                        "id": f"{side_prefix}_{idx + 1}",
                        "index": idx,
                        "shortLabel": short_label,
                        "label": label,
                        "gameX": round(float(g["gameX"]), 2),
                        "gameY": round(float(g["gameY"]), 2),
                    }
                )
            return out

        strongpoints = [
            {
                "id": sp.get("id", ""),
                "label": sp.get("label", ""),
                "gameX": round(float(sp["gameX"]), 2),
                "gameY": round(float(sp["gameY"]), 2),
                "radius": round(float(sp.get("radius", 5000.0)), 1),
                "team": sp.get("team", "neu"),
            }
            for sp in points
            if sp.get("type") == "strongpoint"
        ]

        t1_raw = cfg["teams"]["t1"]
        t2_raw = cfg["teams"]["t2"]

        normalized.append(
            {
                "key": key,
                "name": cfg["name"],
                "front": FRONT_BY_KEY.get(key, "Western Front"),
                "image": f"assets/maps/map_{key.lower()}.webp",
                "thumb": f"assets/thumbs/{key.lower()}.webp",
                "widthMeters": float(cfg.get("widthMeters", 2000)),
                "heightMeters": float(cfg.get("heightMeters", 2000)),
                "gunSort": gun_sort,
                "sides": {
                    "allies": {
                        "name": display_team_name(t1_raw, key),
                        "faction": infer_faction(t1_raw),
                        "guns": format_guns(allies_raw, "ALLIES"),
                    },
                    "axis": {
                        "name": display_team_name(t2_raw, key),
                        "faction": infer_faction(t2_raw),
                        "guns": format_guns(axis_raw, "AXIS"),
                    },
                },
                "strongpoints": strongpoints,
            }
        )

    normalized.sort(key=lambda m: m["name"].lower())
    return normalized


def write_maps_module(maps_list: list[dict]) -> None:
    DATA_OUT.parent.mkdir(parents=True, exist_ok=True)
    header = (
        "// Auto-generated by scripts/prepare-maps.py\n"
        "// Map coordinates sourced from MIT-licensed l1tku/hll-arty-map-calculator.\n"
        "// Tactical map textures are property of Team17 / Expression Games / Black Matter (non-commercial fan use).\n\n"
    )
    body = "export const MAPS = " + json.dumps(maps_list, indent=2, ensure_ascii=False) + ";\n\n"
    helpers = (
        "export const MAPS_BY_KEY = Object.fromEntries(MAPS.map((m) => [m.key, m]));\n"
    )
    DATA_OUT.write_text(header + body + helpers, encoding="utf-8")
    JSON_OUT.parent.mkdir(parents=True, exist_ok=True)
    JSON_OUT.write_text(json.dumps(maps_list, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def main() -> None:
    print("Fetching and parsing HLL map database...")
    raw_db = parse_source_maps()
    print(f"Found {len(raw_db)} maps.")

    maps_list = normalize_maps(raw_db)
    write_maps_module(maps_list)
    print(f"Wrote {DATA_OUT.relative_to(ROOT)} ({len(maps_list)} maps).")

    print("Generating PWA icons...")
    generate_pwa_icons()

    print("Downloading and optimizing 21 tactical maps to 2048x2048 WebP...")
    total_map_bytes = 0
    total_thumb_bytes = 0
    with concurrent.futures.ThreadPoolExecutor(max_workers=6) as pool:
        futures = [
            pool.submit(process_map_image, key, cfg["image"], cfg.get("thumbnail", ""))
            for key, cfg in raw_db.items()
        ]
        for fut in concurrent.futures.as_completed(futures):
            k, m_sz, t_sz = fut.result()
            total_map_bytes += m_sz
            total_thumb_bytes += t_sz
            print(f"  {k:4s} -> map {m_sz / 1024:6.1f} KB | thumb {t_sz / 1024:5.1f} KB")

    print(
        f"Done! Total maps: {total_map_bytes / (1024 * 1024):.2f} MB | "
        f"Total thumbs: {total_thumb_bytes / (1024 * 1024):.2f} MB"
    )


if __name__ == "__main__":
    main()
