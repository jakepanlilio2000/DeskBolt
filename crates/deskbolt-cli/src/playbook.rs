//! Evaluate recorded outcomes without interpreting any field as executable code.
use serde::Deserialize;
use std::{
    collections::HashSet,
    fs::File,
    io::{BufWriter, Read, Write},
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    steps: Vec<Step>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
enum Step {
    RunCommand { id: String, expect_exit: i32 },
    UploadFile { id: String, sha256: String },
    ServiceAction { id: String, state: String },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Host {
    host: String,
    results: Vec<Observation>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Observation {
    id: String,
    exit_code: Option<i32>,
    sha256: Option<String>,
    state: Option<String>,
    #[serde(default)]
    output: String,
}

impl Step {
    fn id(&self) -> &str {
        match self {
            Self::RunCommand { id, .. }
            | Self::UploadFile { id, .. }
            | Self::ServiceAction { id, .. } => id,
        }
    }
    fn accepts(&self, r: &Observation) -> bool {
        if r.id != self.id() {
            return false;
        }
        match self {
            Self::RunCommand { expect_exit, .. } => r.exit_code == Some(*expect_exit),
            Self::UploadFile { sha256, .. } => r
                .sha256
                .as_ref()
                .is_some_and(|s| s.eq_ignore_ascii_case(sha256)),
            Self::ServiceAction { state, .. } => r.state.as_ref() == Some(state),
        }
    }
}
fn distinct<'a>(names: impl Iterator<Item = &'a str>) -> bool {
    let mut seen = HashSet::new();
    names
        .into_iter()
        .all(|s| !s.trim().is_empty() && s.len() <= 128 && seen.insert(s))
}
fn validate(plan: &Plan, hosts: &[Host]) -> Result<(), String> {
    if plan.steps.is_empty()
        || hosts.is_empty()
        || plan.steps.len() > 256
        || hosts.len() > 4096
        || !distinct(plan.steps.iter().map(Step::id))
        || !distinct(hosts.iter().map(|h| h.host.as_str()))
        || plan.steps.iter().any(|step| match step {
            Step::UploadFile { sha256, .. } => {
                sha256.len() != 64 || !sha256.bytes().all(|b| b.is_ascii_hexdigit())
            }
            Step::ServiceAction { state, .. } => state.trim().is_empty(),
            _ => false,
        })
        || hosts.iter().any(|h| h.results.len() > plan.steps.len())
    {
        return Err("Invalid playbook steps, host names, or results.".into());
    }
    Ok(())
}

#[derive(Debug, PartialEq, Copy, Clone)]
enum Verdict {
    Pass,
    Fail,
    Skipped,
}
fn evaluate(plan: &Plan, host: &Host) -> Vec<Verdict> {
    let mut stopped = false;
    plan.steps
        .iter()
        .enumerate()
        .map(|(i, step)| {
            if stopped {
                Verdict::Skipped
            } else if host.results.get(i).is_some_and(|r| step.accepts(r)) {
                Verdict::Pass
            } else {
                stopped = true;
                Verdict::Fail
            }
        })
        .collect()
}
fn diff(base: &str, other: &str) -> String {
    if base == other {
        return String::new();
    }
    let mut lines = base.split('\n');
    let mut changed = Vec::new();
    for (i, line) in other.split('\n').enumerate() {
        if lines.next() != Some(line) {
            changed.push(format!("{} + {line}", i + 1));
        }
    }
    let removed = lines.count();
    if removed > 0 {
        changed.push(format!("- {removed} trailing lines"));
    }
    changed.join("\n")
}

fn csv(value: &str) -> String {
    let guard = if value.trim_start().starts_with(['=', '+', '-', '@'])
        || value.starts_with(['\r', '\n', '\t'])
    {
        "'"
    } else {
        ""
    };
    format!("\"{guard}{}\"", value.replace('"', "\"\""))
}
fn html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
fn read(path: &Path, limit: u64) -> Result<String, String> {
    let mut data = String::new();
    File::open(path)
        .and_then(|f| f.take(limit + 1).read_to_string(&mut data))
        .map_err(|e| e.to_string())?;
    if data.len() as u64 > limit {
        return Err("Report input exceeds size limit.".into());
    }
    Ok(data)
}
fn row(table: &mut impl Write, page: &mut impl Write, values: [&str; 5]) -> std::io::Result<()> {
    writeln!(table, "{}\r", values.map(csv).join(","))?;
    writeln!(
        page,
        "<tr><td>{}</td></tr>",
        values.map(html).join("</td><td>")
    )
}
pub fn report([plan, results, table, page]: &[PathBuf; 4]) -> Result<(), String> {
    let text = read(plan, 256 * 1024)?;
    let plan: Plan = match plan.extension().and_then(|s| s.to_str()) {
        Some("json") => serde_json::from_str(&text).map_err(|_| "Invalid JSON plan.")?,
        Some("toml") => toml::from_str(&text).map_err(|_| "Invalid TOML plan.")?,
        _ => return Err("Expected a JSON or TOML plan.".into()),
    };
    let hosts: Vec<Host> =
        serde_json::from_str(&read(results, 16 * 1024 * 1024)?).map_err(|_| "Invalid results.")?;
    validate(&plan, &hosts)?;
    let mut table = BufWriter::new(File::create_new(table).map_err(|e| e.to_string())?);
    let mut page = BufWriter::new(File::create_new(page).map_err(|e| e.to_string())?);
    let passed = render(&plan, &hosts, &mut table, &mut page).map_err(|e| e.to_string())?;
    if !passed {
        return Err("One or more assertions failed. See the reports.".into());
    }
    Ok(())
}
fn render(
    plan: &Plan,
    hosts: &[Host],
    mut table: impl Write,
    mut page: impl Write,
) -> std::io::Result<bool> {
    writeln!(
        page,
        "<!doctype html><meta charset=utf-8><title>Playbook report</title><style>td{{white-space:pre-wrap;padding:6px;border-bottom:1px solid #ccc}}</style><h1>Playbook report</h1><table>"
    )?;
    row(
        &mut table,
        &mut page,
        [
            "Host",
            "Step",
            "Result",
            "Output",
            "Changes from first host",
        ],
    )?;
    let mut passed = true;
    let workers = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(4);
    let verdicts = std::thread::scope(|scope| {
        let tasks: Vec<_> = hosts
            .chunks(hosts.len().div_ceil(workers))
            .map(|chunk| {
                scope.spawn(move || chunk.iter().map(|h| evaluate(plan, h)).collect::<Vec<_>>())
            })
            .collect();
        tasks
            .into_iter()
            .flat_map(|task| task.join().expect("assertion worker"))
            .collect::<Vec<_>>()
    });
    for (host, results) in hosts.iter().zip(verdicts) {
        for (i, verdict) in results.into_iter().enumerate() {
            passed &= verdict == Verdict::Pass;
            let id = plan.steps[i].id();
            fn get_output<'a>(h: &'a Host, i: usize, id: &str) -> &'a str {
                h.results
                    .get(i)
                    .filter(|r| r.id == id)
                    .map(|r| r.output.as_str())
                    .unwrap_or("")
            }
            let actual = if verdict == Verdict::Skipped {
                ""
            } else {
                get_output(host, i, id)
            };
            let delta = if verdict == Verdict::Skipped {
                String::new()
            } else {
                diff(get_output(&hosts[0], i, id), actual)
            };
            row(
                &mut table,
                &mut page,
                [&host.host, id, &format!("{verdict:?}"), actual, &delta],
            )?;
        }
    }
    writeln!(page, "</table>")?;
    table.flush()?;
    page.flush()?;
    Ok(passed)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordered_assertions_stop_on_failure_and_escape_reports() {
        let plan: Plan = toml::from_str(&format!(
            r#"
[[steps]]
kind="RunCommand"
id="check"
expect_exit=0
[[steps]]
kind="UploadFile"
id="file"
sha256="{}"
[[steps]]
kind="ServiceAction"
id="status"
state="running"
"#,
            "ab".repeat(32)
        ))
        .unwrap();
        let mut hosts:Vec<Host>=serde_json::from_value(serde_json::json!([
            {"host":"base","results":[{"id":"check","exit_code":0,"output":"first"},{"id":"file","sha256":"AB".repeat(32)},{"id":"status","state":"running"}]},
            {"host":"=bad","results":[{"id":"check","exit_code":1,"output":"<script>"}]}
        ])).unwrap();
        validate(&plan, &hosts).unwrap();
        assert_eq!(evaluate(&plan, &hosts[0]), vec![Verdict::Pass; 3]);
        assert_eq!(
            evaluate(&plan, &hosts[1]),
            [Verdict::Fail, Verdict::Skipped, Verdict::Skipped]
        );
        let (mut csv, mut page) = (vec![], vec![]);
        assert!(!render(&plan, &hosts, &mut csv, &mut page).unwrap());
        assert!(String::from_utf8(csv).unwrap().contains("'=bad"));
        assert!(
            String::from_utf8(page)
                .unwrap()
                .contains("1 + &lt;script&gt;")
        );
        hosts[0].results.swap(0, 1);
        assert_eq!(evaluate(&plan, &hosts[0])[0], Verdict::Fail);
    }
}
