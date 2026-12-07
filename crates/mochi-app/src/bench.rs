//! Self-measurement for `--bench`: CPU time, resident memory and frame counts,
//! read from procfs. On non-Linux systems only frame/tick counts are reported.

use std::time::Instant;

#[derive(Default)]
pub struct Bench {
    start: Option<Instant>,
    pub ticks: u64,
    pub frames: u64,
    rss_samples: Vec<f64>,
    cpu0: Option<f64>,
    startup_ms: f64,
    pub per_state: [u64; 5],
    pub render_us: u64,
    pub present_us: u64,
}

/// Process CPU seconds (user + system) and RSS in MB, if procfs is available.
fn proc_stats() -> Option<(f64, f64)> {
    let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
    // Fields after the ")" of comm; utime and stime are the 12th and 13th of those.
    let rest = stat.rsplit_once(')')?.1;
    let f: Vec<&str> = rest.split_whitespace().collect();
    let ticks: f64 = f.get(11)?.parse::<f64>().ok()? + f.get(12)?.parse::<f64>().ok()?;
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let kb: f64 = status.lines().find(|l| l.starts_with("VmRSS:"))?.split_whitespace().nth(1)?.parse().ok()?;
    // USER_HZ is 100 on all mainstream Linux configurations.
    Some((ticks / 100.0, kb / 1024.0))
}

impl Bench {
    pub fn begin(&mut self, startup_ms: f64) {
        self.start = Some(Instant::now());
        self.cpu0 = proc_stats().map(|s| s.0);
        self.startup_ms = startup_ms;
    }

    pub fn sample(&mut self) {
        if let Some((_, rss)) = proc_stats() {
            self.rss_samples.push(rss);
        }
    }

    pub fn report(&self, characters: usize) -> String {
        let wall = self.start.map(|s| s.elapsed().as_secs_f64()).unwrap_or(0.0).max(1e-6);
        let mut out = format!("bench: characters={characters}\nbench: startup_ms={:.0}\nbench: wall_s={wall:.1}\nbench: ticks={} ({:.1}/s)\nbench: frames_rendered={} ({:.1}/s)\n", self.startup_ms, self.ticks, self.ticks as f64 / wall, self.frames, self.frames as f64 / wall);
        if let (Some(c0), Some((c1, _))) = (self.cpu0, proc_stats()) {
            out += &format!("bench: cpu_percent={:.2}\n", (c1 - c0) / wall * 100.0);
        }
        if !self.rss_samples.is_empty() {
            let avg = self.rss_samples.iter().sum::<f64>() / self.rss_samples.len() as f64;
            let max = self.rss_samples.iter().cloned().fold(0.0, f64::max);
            out += &format!("bench: rss_mb_avg={avg:.1} rss_mb_max={max:.1}\n");
        }
        if self.frames > 0 {
            out += &format!("bench: avg_render_ms={:.3} avg_present_ms={:.3}\n", self.render_us as f64 / self.frames as f64 / 1000.0, self.present_us as f64 / self.frames as f64 / 1000.0);
        }
        let names = ["active", "idle", "sleeping", "background", "interactive"];
        let parts: Vec<String> = names.iter().zip(self.per_state).map(|(n, c)| format!("{n}={c}")).collect();
        out.push_str(&format!("bench: ticks_by_state {}\n", parts.join(" ")));
        out
    }
}
