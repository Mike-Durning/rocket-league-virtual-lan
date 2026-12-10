use anyhow::Result;
use std::time::Instant;
pub fn run() -> Result<()> {
    let frame = vec![42; 1514];
    let mut assembler = rl_transport::FrameAssembler::default();
    let mut samples = Vec::with_capacity(20_000);
    let start = Instant::now();
    for id in 0..20_000 {
        let begin = Instant::now();
        for fragment in rl_transport::fragment_frame(id, &frame, 1200)? {
            std::hint::black_box(assembler.push(&fragment));
        }
        samples.push(begin.elapsed().as_nanos());
    }
    let elapsed = start.elapsed();
    samples.sort_unstable();
    let output = serde_json::json!({"benchmark":"fragment_and_reassemble_1514_bytes","iterations":samples.len(),"p50_ns":samples[samples.len()/2],"p99_ns":samples[samples.len()*99/100],"elapsed_ms":elapsed.as_millis(),"qualification":"Algorithm microbenchmark only; not TAP, network transit, game compatibility or machine qualification"});
    serde_json::to_writer_pretty(std::io::stdout(), &output)?;
    Ok(())
}
