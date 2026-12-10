const frame=()=>new Promise(resolve=>requestAnimationFrame(resolve));

function distribution(values) {
  if(!values.length) return null;
  const sorted=Array.from(values).sort((a,b)=>a-b);
  const at=fraction=>Number(sorted[Math.ceil(fraction*sorted.length)-1].toFixed(4));
  return {samples:sorted.length,p50:at(0.5),p95:at(0.95)};
}

// The diagnostic route drives the actual egui/WebGPU renderer at the same viewport in both modes.
export async function measure(app,wasm,canvas,tracking,sample) {
  for(let i=0;i<30;i++) { app.request_frame(); await frame(); }
  app.take_frame_times();
  const intervals=[],picks=[];
  let hits=0;
  let previous=await frame();
  for(let i=0;i<120;i++) {
    app.request_frame();
    const now=await frame();
    intervals.push(now-previous);
    previous=now;
    const start=performance.now();
    for(let j=0;j<128;j++) {
      const x=((j*43+7)%128+0.5)/128;
      const y=((j*71+i)%128+0.5)/128;
      if(app.hit_test(x,y)) hits++;
    }
    picks.push((performance.now()-start)*1000/128);
  }
  const report={
    tracking,workload:sample?"512-map sample library":"paired profile",viewport_css_px:[canvas.clientWidth,canvas.clientHeight],
    device_pixel_ratio:devicePixelRatio,wasm_linear_memory_bytes:wasm.memory.buffer.byteLength,
    visible_frame_interval_ms:distribution(intervals),egui_layout_ms:distribution(app.take_frame_times()),
    mean_pick_us_per_batch:distribution(picks),pick_calls:120*128,pick_hits:hits,
  };
  if(performance.memory) report.js_used_heap_bytes=performance.memory.usedJSHeapSize;
  const output=document.createElement("pre");
  output.style.cssText="position:fixed;inset:auto .5rem .5rem auto;max-height:32vh;overflow:auto;margin:0;padding:.7rem 1rem;background:#172027;color:#e3ecee;font:12px monospace";
  output.id="benchmark"; output.setAttribute("aria-label","Browser performance measurements");
  output.textContent=JSON.stringify(report,null,2);
  document.body.append(output);
}
