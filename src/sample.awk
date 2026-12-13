# Linux CPU counters include guest time in user and nice already.
$1 == "cpu" {
    for (i = 2; i <= 9; i++) total += $i
    idle = $5 + $6
}
/^cpu[0-9]+ / { cores++ }
$1 == "MemTotal:" { ram = $2 }
$1 == "MemAvailable:" { free = $2 }
FILENAME == "/proc/uptime" { uptime = int($1) }
END {
    if (!ram || !total || !cores) exit 1
    cpu = -1
    if (prev > 0 && total > prev)
        cpu = 100 * (1 - (idle - last_idle) / (total - prev))
    printf "%.0f %.0f %.2f %d %.2f %.2f %d\n", total, idle, cpu, cores, (ram-free)/1048576, ram/1048576, uptime
}
