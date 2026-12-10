// This module is placed only in a disposable copy of the paired web bundle.
import { startCompanion, startupError } from "/web/review.mjs";
import { pair, Transport } from "/web/transport.mjs";

const epoch = crypto.randomUUID();
const historyKey = "rllan.smoke.observations";
const observations = JSON.parse(sessionStorage.getItem(historyKey) || "[]");
const tabs = ["play", "maps", "rooms", "friends", "settings"];
const ids = [...tabs.map(key => "nav." + key), "settings.title", "appearance.order", "appearance.order.play.down"];
const canvas = document.querySelector("#companion");
let app, lastOrder;

function report(event) {
  if (observations.length >= 256) throw new Error("Smoke observation limit reached");
  observations.push({...event, epoch});
  const serialized = JSON.stringify(observations);
  sessionStorage.setItem(historyKey, serialized);
  canvas.dataset.smokeObservations = serialized;
}

function hit(x, y, bounds) {
  return JSON.parse(app.hit_test((x - bounds.left) / bounds.width, (y - bounds.top) / bounds.height) || "null");
}

function publishLayout() {
  const bounds = canvas.getBoundingClientRect();
  if (!app || !bounds.width || !bounds.height) return;
  const targets = {};
  for (const id of ids) {
    const target = JSON.parse(app.lookup(id) || "null");
    if (!target) continue;
    const [left, top, width, height] = target.rect;
    const x = bounds.left + (left + width / 2) * bounds.width;
    const y = bounds.top + (top + height / 2) * bounds.height;
    if (hit(x, y, bounds)?.id === id) targets[id] = {x, y};
  }
  canvas.dataset.smokeTargets = JSON.stringify(targets);
  if (!tabs.every(key => targets["nav." + key])) return;
  const order = [...tabs].sort((a, b) => targets["nav." + a].y - targets["nav." + b].y);
  if (order.join() !== lastOrder) {
    lastOrder = order.join();
    report({kind: "layout", order});
  }
}

canvas.addEventListener("pointerdown", event => {
  if (!app || !event.isTrusted || event.button !== 0) return;
  const bounds = canvas.getBoundingClientRect();
  const target = hit(event.clientX, event.clientY, bounds);
  if (target && ids.includes(target.id)) {
    report({kind: "pointer", target: target.id, x: event.clientX, y: event.clientY});
  }
}, {capture: true});

try {
  const version = await pair();
  await startCompanion({
    tracking: true,
    connect: client => new Transport(client, version),
    configure: client => { app = client; },
    onLayout: publishLayout,
  });
  publishLayout();
} catch (error) {
  startupError(error);
}
