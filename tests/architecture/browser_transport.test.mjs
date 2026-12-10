import assert from "node:assert/strict";
import test from "node:test";
import { Transport } from "../../apps/preview/web/transport.mjs";

test("the browser UI receives the host's validation and capacity errors", async t => {
  const replies = [];
  const app = { reply: (_command, encoded) => replies.push(JSON.parse(encoded)) };
  const transport = new Transport(app, 2);
  const command = JSON.stringify({operation: "get_job"});
  let response;
  t.mock.method(globalThis, "fetch", async () => response);
  for (const [status, code, retryable] of [[422, "invalid", false], [429, "busy", true]]) {
    const error = {Err: {code, message: "input or capacity error", retryable}};
    response = Response.json(error, {status});
    await transport.run(command);
    assert.deepEqual(replies.pop(), error);
  }
  response = new Response("Pair the browser", {status: 401});
  await assert.rejects(transport.call({operation: "status"}), /HTTP 401/);
});

test("a full browser stream retries passively and only a stopped event offers Start", async t => {
  const received = [];
  const transport = new Transport({
    disconnected(stopped) { received.push(stopped ? "stopped" : "unavailable"); },
    snapshot(encoded) {
      received.push(JSON.parse(encoded).revision);
      transport.stop();
    }
  }, 2);
  const requests = [];
  t.mock.method(globalThis, "fetch", async (path, options) => {
    requests.push([path, options.method ?? "GET"]);
    if (requests.length === 1) return new Response(null, {status: 429});
    const events = [{kind:"unavailable"}, {kind:"stopped"}, {kind:"snapshot", view:{revision:10}}];
    return new Response(events.map(event => JSON.stringify(event) + "\n").join(""));
  });
  await transport.observe();
  assert.deepEqual(requests, [["/api/events","GET"], ["/api/events","GET"]]);
  assert.deepEqual(received, ["unavailable","unavailable","stopped",10]);
});
