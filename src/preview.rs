// Deterministic sample data for the README. No desktop or process names from the host.
use super::{N, State};
use serde_json::json;

pub(super) fn preview(s: &mut State) {
    s.next = f64::MAX;
    let names = [
        "rustc", "codex", "node", "claude", "Cursor", "t3code", "bun", "ollama", "Music",
        "Terminal",
    ];
    let processes: Vec<_> = names
        .iter()
        .enumerate()
        .map(|(i, name)| {
            json!({
        "tool":(["Codex","Codex","Claude","Claude","Cursor","T3 Code","T3 Code","Ollama","Cursor","T3 Code"][i]),"name":name,"pid":3401+i*123,"rss_kib":([920,1852,1560,410,42,120,60,46,90,12][i]*1024),
        "cpu_percent":([21.3,12.8,5.3,3.6,2.1,1.2,0.8,0.4,0.2,0.1][i])})
        })
        .collect();
    s.history = (0..N)
        .map(|i| {
            let x = i as f64;
            [
                Some(
                    35. + 12. * (x * 0.4).sin()
                        + 7. * (x * 1.7).cos()
                        + if i > 34 { 16. } else { 0. },
                ),
                Some(43. + (x / 7.).floor() * 3. + (x * 0.5).sin()),
                Some(22. + 8. * (x * 0.7).sin() + if (12..28).contains(&i) { 40. } else { 0. }),
                Some(
                    18. + 7. * (x * 0.4).sin()
                        + 4. * (x * 1.7).cos()
                        + if i > 34 { 11. } else { 0. },
                ),
            ]
        })
        .collect();
    for (i, name) in ["Codex", "Claude", "Cursor", "T3 Code", "Ollama"]
        .iter()
        .enumerate()
    {
        s.dash.disks.push(crate::storage::Disk {
            tool: name.to_string(),
            kind: "Sample".into(),
            path: "/example".into(),
            bytes: [3800, 1250, 2100, 6800, 15600][i] * 1048576,
            partial: false,
            repo: None,
            build: false,
            identity: (0, 0),
            age: 2,
            last_changed: String::new(),
            head: None,
            commit_date: None,
            subject: String::new(),
            upstream: None,
        });
    }
    s.history.last_mut().unwrap()[3] = Some(47.8);
    s.data = json!({"threads":16,"used_gib":19.2,"total_gib":32,"uptime_seconds":17640,
        "processes":processes,"gpu":{"celsius":57,"used_mib":4096},
        "windows":[{"pid":3524,"address":"demo","app":"Blender","workspace":"2"},{"pid":3647,"address":"demo","app":"Firefox","workspace":"1"}]});
}
