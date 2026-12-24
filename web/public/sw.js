self.addEventListener("install", () => self.skipWaiting());

self.addEventListener("activate", (event) => event.waitUntil(self.clients.claim()));

self.addEventListener("push", (event) => {
  const { title = "Schenary", body, tag, block } = event.data?.json() ?? {};
  event.waitUntil(
    self.registration.showNotification(title, {
      body,
      tag,
      renotify: Boolean(tag),
      lang: "id",
      icon: "/icons/192.png",
      badge: "/icons/badge.png",
      data: { block },
    }),
  );
});

self.addEventListener("notificationclick", (event) => {
  event.notification.close();
  event.waitUntil(open(event.notification.data?.block));
});

async function open(block) {
  const windows = await self.clients.matchAll({ type: "window", includeUncontrolled: true });
  const [client] = windows;
  if (!client) return self.clients.openWindow(block ? `/?blok=${block}` : "/");
  if (block) client.postMessage({ block });
  await client.focus();
}
