use plue::output::to_toon;
use serde_json::{json, Value};
use std::{hint::black_box, time::Instant};

fn main() {
    for count in [20, 500] {
        let mut records = Vec::new();
        let mut lines = Vec::new();
        for n in 1..=count {
            records.push(json!({
                "author": {"login": "ari"},
                "labels": ["bug", "needs review"],
                "milestone": null,
                "number": n,
                "title": format!("Fix issue {n}")
            }));
            lines.push(format!(
                r#"author.login:ari labels:[bug,"needs review"] number:{n} title:"Fix issue {n}""#
            ));
        }
        let input = Value::Array(records);
        let expected = lines.join("\n");
        let render = || to_toon(black_box(&input), None);
        assert_eq!(render(), expected);
        let mut samples = [0; 9];
        for sample in &mut samples {
            let start = Instant::now();
            for _ in 0..20 {
                assert_eq!(render(), expected);
            }
            *sample = start.elapsed().as_nanos() / 20;
        }
        samples.sort_unstable();
        println!(
            "issues={count} output_bytes={} median_ns={} samples_ns={samples:?}",
            expected.len(),
            samples[4]
        );
    }
    #[cfg(target_os = "linux")]
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        if let Some(peak) = status.lines().find(|line| line.starts_with("VmHWM:")) {
            println!("{peak}");
        }
    }
}
