const SHELL_CACHE = "hll-arty-shell-v1";
const MAPS_CACHE = "hll-arty-maps-v1";

const SHELL_ASSETS = [
  "./",
  "./index.html",
  "./manifest.json",
  "./css/styles.css",
  "./js/app.js",
  "./js/ballistics.js",
  "./js/map-viewport.js",
  "./js/timer.js",
  "./js/data/maps.js",
  "./assets/icons/icon-180.png",
  "./assets/icons/icon-192.png",
  "./assets/icons/icon-512.png",
];

self.addEventListener("install", (event) => {
  event.waitUntil(
    caches.open(SHELL_CACHE).then((cache) => cache.addAll(SHELL_ASSETS))
  );
  self.skipWaiting();
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches.keys().then((keys) =>
      Promise.all(
        keys
          .filter((k) => k !== SHELL_CACHE && k !== MAPS_CACHE)
          .map((k) => caches.delete(k))
      )
    )
  );
  self.clients.claim();
});

self.addEventListener("fetch", (event) => {
  const req = event.request;
  if (req.method !== "GET") return;
  const url = new URL(req.url);
  if (url.origin !== self.location.origin) return;

  // Cache-first for map & thumbnail WebP assets
  if (url.pathname.includes("/assets/maps/") || url.pathname.includes("/assets/thumbs/")) {
    event.respondWith(
      caches.open(MAPS_CACHE).then(async (cache) => {
        const cached = await cache.match(req);
        if (cached) return cached;
        const fresh = await fetch(req);
        if (fresh.ok) cache.put(req, fresh.clone());
        return fresh;
      })
    );
    return;
  }

  // Stale-while-revalidate for app shell files
  event.respondWith(
    caches.open(SHELL_CACHE).then(async (cache) => {
      const cached = await cache.match(req);
      const netPromise = fetch(req)
        .then((res) => {
          if (res.ok) cache.put(req, res.clone());
          return res;
        })
        .catch(() => cached);
      return cached || netPromise;
    })
  );
});

self.addEventListener("message", (event) => {
  const data = event.data;
  if (!data || data.type !== "CACHE_ALL_MAPS" || !Array.isArray(data.urls)) return;

  event.waitUntil(
    (async () => {
      const cache = await caches.open(MAPS_CACHE);
      const total = data.urls.length;
      let done = 0;

      for (const u of data.urls) {
        try {
          const hit = await cache.match(u);
          if (!hit) {
            const res = await fetch(u);
            if (res.ok) await cache.put(u, res);
          }
        } catch {
          // Skip transient errors
        }
        done++;
        const clients = await self.clients.matchAll();
        for (const client of clients) {
          client.postMessage({ type: "CACHE_PROGRESS", done, total });
        }
      }

      const clients = await self.clients.matchAll();
      for (const client of clients) {
        client.postMessage({ type: "CACHE_DONE", total });
      }
    })()
  );
});
