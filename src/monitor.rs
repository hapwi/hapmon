use serde_json::{Value, json};
use std::{collections::HashMap, fs};
use std::{path::PathBuf, process::Command};

fn read(cmd: &mut Command) -> Option<String> {
    let out = cmd.env("LC_ALL", "C").output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

#[derive(Default)]
pub struct Monitor {
    ticks: HashMap<(u32, u64), u64>,
    page_kib: u64,
    clock_hz: u64,
    total: u64,
    idle: u64,
}

impl Monitor {
    pub fn sample(&mut self) -> Result<Value, &'static str> {
        let private = PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
            .join(".local/lib/hapmon/bawk");
        let output = read(
            Command::new(if private.is_file() {
                private
            } else {
                "bawk".into()
            })
            .args([
                "-v",
                &format!("prev={}", self.total),
                "-v",
                &format!("last_idle={}", self.idle),
                include_str!("sample.awk"),
                "/proc/stat",
                "/proc/meminfo",
                "/proc/uptime",
            ]),
        )
        .ok_or("Cannot read /proc using bawk. Check your installation.")?;
        let v: Vec<f64> = output
            .split_whitespace()
            .filter_map(|x| x.parse().ok())
            .collect();
        let [total, idle, cpu, cores, used, ram, uptime] = v[..] else {
            return Err("Invalid bawk output");
        };
        let elapsed = (total as u64).saturating_sub(self.total);
        self.total = total as u64;
        self.idle = idle as u64;
        let gpu=read(Command::new("nvidia-smi").args(["--query-gpu=utilization.gpu,temperature.gpu,memory.used,memory.total,name","--format=csv,noheader,nounits"]))
            .and_then(|out|{
                let mut fields=out.lines().next()?.split(',').map(str::trim);
                let mut number=||fields.next()?.parse::<f64>().ok();
                Some(json!({"percent":number(),"celsius":number(),"used_mib":number(),"total_mib":number(),"name":fields.next()?}))
            });
        let windows=read(Command::new("hyprctl").args(["-j","clients"]))
            .and_then(|out|serde_json::from_str::<Vec<Value>>(&out).ok())
            .map(|list|list.iter().filter(|w|w["mapped"]==true).map(|w|json!({"address":w["address"],"pid":w["pid"],"app":w["class"],"workspace":w["workspace"]["name"]})).collect::<Vec<_>>());
        if self.page_kib == 0 {
            self.clock_hz = read(Command::new("getconf").arg("CLK_TCK"))
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or_default();
            self.page_kib = read(Command::new("getconf").arg("PAGESIZE"))
                .and_then(|v| v.trim().parse::<u64>().ok())
                .ok_or("Cannot read memory page size")?
                / 1024;
        }
        let mut ticks = HashMap::new();
        let mut processes = Vec::new();
        for entry in fs::read_dir("/proc")
            .map_err(|_| "Cannot open /proc")?
            .flatten()
        {
            let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else {
                continue;
            };
            let Ok(stat) = fs::read_to_string(entry.path().join("stat")) else {
                continue;
            };
            // comm may contain spaces and closing parentheses. Field 3 starts after the last one.
            let Some((comm, rest)) = stat.rsplit_once(") ") else {
                continue;
            };
            let fields: Vec<_> = rest.split_whitespace().collect();
            let num = |i: usize| fields.get(i)?.parse::<u64>().ok();
            let (Some(user), Some(sys), Some(start), Some(pages)) =
                (num(11), num(12), num(19), num(21))
            else {
                continue;
            };
            if pages == 0 {
                continue;
            }
            let id = (pid, start);
            ticks.insert(id, user + sys);
            let cpu = self
                .ticks
                .get(&id)
                .filter(|_| elapsed > 0)
                .map(|last| 100. * (user + sys).saturating_sub(*last) as f64 / elapsed as f64);
            let name = comm
                .split_once('(')
                .map(|(_, name)| name)
                .unwrap_or("unknown");
            processes.push(
                json!({"pid":pid,"start_ticks":start,"ppid":num(1),"name":name,"rss_kib":pages*self.page_kib,"cpu_percent":cpu}),
            );
        }
        self.ticks = ticks;
        crate::activity::annotate(&mut processes);
        if self.clock_hz > 0 {
            for p in processes
                .iter_mut()
                .filter(|p| crate::activity::can_stop(p))
            {
                if let Some(start) = p["start_ticks"].as_u64() {
                    p["running_seconds"] =
                        (uptime as u64).saturating_sub(start / self.clock_hz).into();
                }
            }
        }
        processes.sort_by_key(|p| std::cmp::Reverse(p["rss_kib"].as_u64()));
        Ok(
            json!({"uptime_seconds":uptime as u64,"cpu_percent":(cpu>=0.).then_some(cpu.min(100.)),
            "threads":cores as u32,"used_gib":used,"total_gib":ram,"gpu":gpu,"windows":windows,"processes":processes}),
        )
    }
}
