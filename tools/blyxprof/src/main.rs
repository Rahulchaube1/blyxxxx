use clap::Parser;
use std::path::PathBuf;
use std::process::{self, Command, Stdio};
use std::time::Instant;

#[derive(Parser, Debug)]
#[command(
    name = "blyxprof",
    version,
    about = "Execution latency profiler for Blyx programs and binaries"
)]
struct Cli {
    /// Executable binary or .blyx source file to profile
    target: PathBuf,

    /// Number of measured iterations
    #[arg(short = 'n', long = "runs", default_value_t = 5)]
    runs: usize,

    /// Number of unmeasured warmup iterations
    #[arg(short = 'w', long = "warmup", default_value_t = 1)]
    warmup: usize,

    /// Output results as JSON
    #[arg(long)]
    json: bool,

    /// Extra arguments forwarded to the target
    #[arg(last = true)]
    args: Vec<String>,
}

#[derive(Debug, PartialEq)]
pub struct Stats {
    pub runs: usize,
    pub min_ms: f64,
    pub median_ms: f64,
    pub mean_ms: f64,
    pub p95_ms: f64,
    pub max_ms: f64,
}

pub fn compute_stats(samples_ms: &[f64]) -> Option<Stats> {
    if samples_ms.is_empty() {
        return None;
    }
    let mut sorted = samples_ms.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let n = sorted.len();
    let min_ms = sorted[0];
    let max_ms = sorted[n - 1];
    let mean_ms = sorted.iter().sum::<f64>() / (n as f64);
    let median_ms =
        if n % 2 == 1 { sorted[n / 2] } else { (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0 };
    let p95_idx = ((n as f64 * 0.95).ceil() as usize).saturating_sub(1).min(n - 1);
    let p95_ms = sorted[p95_idx];
    Some(Stats { runs: n, min_ms, median_ms, mean_ms, p95_ms, max_ms })
}

fn run_once(target: &PathBuf, extra_args: &[String]) -> Result<f64, String> {
    let is_blyx_src = target.extension().and_then(|e| e.to_str()) == Some("blyx");
    let mut cmd = if is_blyx_src {
        let mut c = Command::new("blyxc");
        c.arg("run").arg(target);
        c
    } else {
        Command::new(target)
    };
    cmd.args(extra_args).stdout(Stdio::null()).stderr(Stdio::piped());

    let start = Instant::now();
    let output =
        cmd.output().map_err(|e| format!("failed to launch '{}': {e}", target.display()))?;
    let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("target exited with {}: {}", output.status, stderr.trim()));
    }
    Ok(elapsed_ms)
}

fn main() {
    let cli = Cli::parse();
    if cli.runs == 0 {
        eprintln!("blyxprof: --runs must be at least 1");
        process::exit(2);
    }

    for _ in 0..cli.warmup {
        if let Err(e) = run_once(&cli.target, &cli.args) {
            eprintln!("blyxprof (warmup): {e}");
            process::exit(1);
        }
    }

    let mut samples = Vec::with_capacity(cli.runs);
    for i in 0..cli.runs {
        match run_once(&cli.target, &cli.args) {
            Ok(ms) => samples.push(ms),
            Err(e) => {
                eprintln!("blyxprof (run {}): {e}", i + 1);
                process::exit(1);
            }
        }
    }

    let stats = compute_stats(&samples).expect("runs >= 1");
    if cli.json {
        println!(
            "{{\"target\":\"{}\",\"runs\":{},\"min_ms\":{:.3},\"median_ms\":{:.3},\"mean_ms\":{:.3},\"p95_ms\":{:.3},\"max_ms\":{:.3}}}",
            cli.target.display(),
            stats.runs,
            stats.min_ms,
            stats.median_ms,
            stats.mean_ms,
            stats.p95_ms,
            stats.max_ms
        );
    } else {
        println!("blyxprof: {}", cli.target.display());
        println!("  runs   : {} (warmup: {})", stats.runs, cli.warmup);
        println!("  min    : {:.3} ms", stats.min_ms);
        println!("  median : {:.3} ms", stats.median_ms);
        println!("  mean   : {:.3} ms", stats.mean_ms);
        println!("  p95    : {:.3} ms", stats.p95_ms);
        println!("  max    : {:.3} ms", stats.max_ms);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_summary_statistics_accurately() {
        let stats = compute_stats(&[10.0, 20.0, 30.0, 40.0, 50.0]).unwrap();
        assert_eq!(stats.runs, 5);
        assert_eq!(stats.min_ms, 10.0);
        assert_eq!(stats.median_ms, 30.0);
        assert_eq!(stats.mean_ms, 30.0);
        assert_eq!(stats.p95_ms, 50.0);
        assert_eq!(stats.max_ms, 50.0);
        assert!(compute_stats(&[]).is_none());
    }
}
