import { startCompanion, startupError } from "/web/review.mjs";
import { pair, Transport } from "/web/transport.mjs";

try {
  const version = await pair();
  await startCompanion({connect: app => new Transport(app, version)});
} catch (error) {
  startupError(error);
}
