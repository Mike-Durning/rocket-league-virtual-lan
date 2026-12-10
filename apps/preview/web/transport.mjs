const pause = ms => new Promise(resolve => setTimeout(resolve,ms));
const headers = {"Content-Type":"application/json"};
export async function pair() {
  const token = new URLSearchParams(location.hash.slice(1)).get("pair");
  if (token) {
    const result = await fetch("/api/pair",{method:"POST",headers,body:JSON.stringify({token})});
    history.replaceState(null,"",location.pathname+location.search);
    if (!result.ok) throw new Error("The browser pairing link has expired. Open the current Dev link.");
  }
  const result = await fetch("/api/status");
  if (!result.ok) throw new Error("Open this page from the current companion pairing link.");
  return (await result.json()).api_version;
}

export class Transport {
  constructor(app, version) { this.app=app; this.version=version; this.pending=0; this.closed=false; this.abort=new AbortController(); }
  stop() { this.closed=true; this.abort.abort(); }
  async call(command) {
    const result=await fetch("/api/call",{method:"POST",headers,signal:this.abort.signal,
      body:JSON.stringify({version:this.version,request_id:crypto.randomUUID(),command})});
    if (result.ok) return result.json();
    if (result.headers.get("content-type")?.startsWith("application/json")) {
      const reply = await result.json();
      if (reply?.Err) return reply;
    }
    throw new Error("Browser host returned HTTP "+result.status);
  }
  submit(serialized) {
    if (this.closed || this.pending >= 16) return false;
    this.pending++;
    this.run(serialized).catch(e=>{
      if(!this.closed) this.app.reply(serialized,JSON.stringify({Err:{code:"internal",message:e.message,retryable:true}}));
    }).finally(()=>this.pending--);
    return true;
  }
  async run(serialized) {
    const reply=await this.call(JSON.parse(serialized));
    this.app.reply(serialized,JSON.stringify(reply));
    const id=reply.Ok?.job_id;
    if(!id) return;
    while (!this.closed) {
      const outcome=await this.call({operation:"get_job",id});
      if(outcome.Err) { this.app.reply(serialized,JSON.stringify(outcome)); return; }
      const job=outcome.Ok;
      if(job.state==="succeeded" || job.state==="failed") {
        this.app.reply(serialized,JSON.stringify(job.error ? {Err:job.error} : {Ok:job.result})); return;
      }
      await pause(180);
    }
  }
  async observe() {
    while(!this.closed) {
      let reader;
      try {
        const response=await fetch("/api/events",{signal:this.abort.signal});
        if(!response.ok || !response.body) throw new Error("Event stream unavailable");
        reader=response.body.pipeThrough(new TextDecoderStream()).getReader();
        let buffer="";
        while(!this.closed) {
          const {done,value}=await reader.read(); if(done) break;
          buffer+=value;
          let end;
          while((end=buffer.indexOf("\n"))!==-1) {
            const event=JSON.parse(buffer.slice(0,end)); buffer=buffer.slice(end+1);
            if(event.kind==="snapshot") this.app.snapshot(JSON.stringify(event.view));
            else this.app.disconnected(event.kind==="stopped");
          }
          if(buffer.length>16*1024*1024+1024) throw new Error("Event exceeds the bounded snapshot size");
        }
      } catch { /* A later passive connection can recover a fresh view. */ }
      finally { if(reader) await reader.cancel().catch(()=>{}); }
      if(!this.closed){this.app.disconnected(false);await pause(800);}
    }
  }
}
