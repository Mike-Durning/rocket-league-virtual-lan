import init, { WebCompanion } from "/pkg/rl_desktop.js";
import "./thumbnail.mjs";

export function startupError(error) {
  const status = document.querySelector("#status");
  status.textContent = error instanceof Error ? error.message : String(error);
  status.hidden = false;
}

export async function startCompanion({connect, setup = false, tracking, configure, onLayout}) {
  const canvas = document.querySelector("#companion");
  const outline = document.querySelector("#outline");
  const api = document.oai?.annotation;
  const wasm = await init();
  const app = new WebCompanion();
  const transport = connect(app);
  let surface, hovered, selected;

  function target(raw) {
    if (!raw) return null;
    const {id, name, role, rect: [x, y, width, height]} = JSON.parse(raw);
    const bounds = canvas.getBoundingClientRect();
    return {id, name, role, rect: {
      x: bounds.x + x * bounds.width, y: bounds.y + y * bounds.height,
      width: width * bounds.width, height: height * bounds.height,
    }};
  }

  function highlight() {
    const result = target(app.lookup(hovered ?? selected ?? ""));
    outline.hidden = !result;
    if (result) Object.assign(outline.style, {
      left: result.rect.x + "px", top: result.rect.y + "px",
      width: result.rect.width + "px", height: result.rect.height + "px",
    });
  }

  function close() {
    surface?.dispose();
    transport.stop();
    app.destroy();
  }

  try {
    const track = tracking ?? (typeof api?.registerSurface === "function");
    app.configure_review?.(track);
    configure?.(app);
    await app.start(canvas, () => queueMicrotask(() => {
      surface?.invalidate();
      highlight();
      onLayout?.();
    }), command => transport.submit(command), setup);
    transport.observe();
    if (track && typeof api?.registerSurface === "function") {
      surface = api.registerSurface({
        element: canvas,
        hitTest({clientX, clientY}) {
          const bounds = canvas.getBoundingClientRect();
          if (!bounds.width || !bounds.height) return null;
          return target(app.hit_test((clientX - bounds.x) / bounds.width, (clientY - bounds.y) / bounds.height));
        },
        renderSelection({hoveredId, selectedId}) {
          hovered = hoveredId;
          selected = selectedId;
          highlight();
        },
      });
    }
    document.querySelector("#status").hidden = true;
    canvas.focus();
    addEventListener("pagehide", close, {once: true});
    return {app, wasm, canvas, transport};
  } catch (error) {
    close();
    throw error;
  }
}
