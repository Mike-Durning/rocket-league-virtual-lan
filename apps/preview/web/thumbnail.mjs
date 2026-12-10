globalThis.rlMapThumbnail = async function thumbnail(address) {
  if (new URL(address).protocol !== "https:") throw new Error("HTTPS thumbnail required");
  const reply = await fetch(address, {credentials:"omit", referrerPolicy:"no-referrer", signal:AbortSignal.timeout(15000)});
  if (!reply.ok || !reply.body) throw new Error("Thumbnail unavailable");
  const reader = reply.body.getReader();
  const chunks = [];
  let size = 0;
  try {
    for (;;) {
      const {done,value} = await reader.read();
      if (done) break;
      size += value.length;
      if (size > 8 * 1024 * 1024) throw new Error("Thumbnail exceeds size limit");
      chunks.push(value);
    }
  } finally { await reader.cancel().catch(() => {}); }
  const blob = new Blob(chunks, {type:reply.headers.get("Content-Type") || "application/octet-stream"});
  const bitmap = await createImageBitmap(blob, {resizeWidth:160,resizeHeight:90});
  try {
    const canvas = new OffscreenCanvas(160,90);
    const ctx = canvas.getContext("2d", {willReadFrequently:true});
    ctx.drawImage(bitmap,0,0,160,90);
    return ctx.getImageData(0,0,160,90).data.buffer;
  } finally { bitmap.close(); }
};
