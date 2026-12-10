import { startCompanion, startupError } from "/web/review.mjs";
import { pair, Transport } from "/web/transport.mjs";

const query = new URLSearchParams(location.search);
const setup = query.has("setup");
const sample = setup || query.has("sample");
const benchmark = !setup && query.has("benchmark");
const latency = !sample && query.has("latency");
const tracking = latency || (benchmark ? query.get("tracking") !== "0" :
  typeof document.oai?.annotation?.registerSurface === "function");

function sampleTransport(app) {
  return {
    submit(command) {
      const reply = {Err: {code: "stopped", message: "Open paired Dev review to run engine operations.", retryable: false}};
      queueMicrotask(() => app.reply(command, JSON.stringify(reply)));
      return true;
    },
    observe() { app.sample(benchmark); },
    stop() {},
  };
}

try {
  const version = sample ? null : await pair();
  let navigation;
  const {app, wasm, canvas, transport} = await startCompanion({
    connect: app => sample ? sampleTransport(app) : new Transport(app, version),
    setup, tracking,
    configure: app => app.configure_benchmark(benchmark),
    onLayout: () => navigation?.layoutChanged(),
  });
  if (latency) {
    const {measureInputs} = await import("./input-latency.mjs");
    navigation = measureInputs(app, canvas, transport);
  }
  if (benchmark) {
    const {measure} = await import("./benchmark.mjs");
    await measure(app, wasm, canvas, tracking, sample);
  }
} catch (error) {
  startupError(error);
}
