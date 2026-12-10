// Observe real pointer releases. Accept a result only after the destination's
// egui controls exist and the browser reaches the following animation frame.
export function measureInputs(app, canvas, transport) {
  const destinations = new Map([["nav.maps", "maps.title"], ["nav.play", "play.player"]]);
  const samples = [];
  const panel = document.createElement("details");
  panel.style.cssText = "position:fixed;inset:auto .5rem .5rem auto;max-height:32vh;overflow:auto;padding:.5rem;background:Canvas;color:CanvasText;font:12px monospace";
  const summary = document.createElement("summary");
  const output = document.createElement("pre");
  panel.id = "latency";
  output.setAttribute("aria-label", "Navigation timing samples");
  panel.append(summary, output);
  document.body.append(panel);
  let pending;
  let attempted = 0;
  let missed = 0;

  function display() {
    summary.textContent = "Navigation timings · " + samples.length + " of " + attempted;
    output.textContent = JSON.stringify({attempted, missed, samples}, null, 2);
  }
  async function engineStatus() {
    const start = performance.now();
    try {
      const {Ok: state} = await transport.call({operation: "status"});
      if (!state?.running) return null;
      return {pid: state.pid, slots: state.available_import_slots,
              round_trip_ms: +(performance.now() - start).toFixed(2)};
    } catch {
      return null;
    }
  }
  canvas.addEventListener("pointerup", event => {
    if (!event.isTrusted || event.button !== 0 || attempted >= 120) return;
    const rect = canvas.getBoundingClientRect();
    const target = JSON.parse(app.hit_test((event.clientX - rect.x) / rect.width,
                                           (event.clientY - rect.y) / rect.height) || "null");
    const marker = destinations.get(target?.id);
    if (!marker || app.lookup(marker)) return;
    if (pending) missed++;
    pending = {marker, tab: target.id, started: event.timeStamp, before: engineStatus()};
    attempted++;
  }, {capture: true});
  display();
  return {
    layoutChanged() {
      if (!pending || !app.lookup(pending.marker)) return;
      const input = pending;
      pending = null;
      requestAnimationFrame(async () => {
        const elapsed = performance.now() - input.started;
        const [before, after] = await Promise.all([input.before, engineStatus()]);
        samples.push({tab: input.tab, input_to_frame_ms: +elapsed.toFixed(2), before, after});
        display();
      });
    }
  };
}
