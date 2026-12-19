//! What the demo shell prints for a command, and its exit code.

/// What a line prints: each `;`- or `&&`-separated command in turn.
pub fn answer(line: &str) -> (String, u32) {
    let mut out = String::new();
    let (mut start, mut quoted, mut exit) = (0, false, 0);
    let mut run = |command: &str, out: &mut String| {
        if !command.trim().is_empty() {
            let (printed, code) = one(command.trim());
            out.push_str(&printed);
            exit = code;
        }
    };
    for (i, c) in line.char_indices() {
        match c {
            '\'' => quoted = !quoted,
            ';' | '&' if !quoted => {
                run(&line[start..i], &mut out);
                start = i + 1;
            }
            _ => {}
        }
    }
    run(&line[start..], &mut out);
    (out, exit)
}

const UNIT: &str = "\x1b[32m●\x1b[0m nginx.service - A high performance web server\n\
\x20    Loaded: loaded (/lib/systemd/system/nginx.service; enabled)\n\
\x20    Active: \x1b[1;32mactive (running)\x1b[0m since Sat 2026-12-19 10:52:07; 6s ago\n\
\x20  Main PID: 41207 (nginx)\n";

const LOG: &str = "12:04:51 \x1b[34mINFO\x1b[0m  GET /v1/hosts 200 4.1ms\n\
12:04:55 \x1b[1;31mERROR\x1b[0m upstream timed out: billing-svc\n\
12:04:55 \x1b[1;31mERROR\x1b[0m retry 3/3 failed after 30000ms\n\
12:04:56 \x1b[1;33mWARN\x1b[0m  slow query (212ms) on sessions_by_user\n\
12:05:02 \x1b[34mINFO\x1b[0m  GET /v1/hosts 200 3.8ms\n";

const DISK: &str = "Filesystem      Size  Used Avail Use% Mounted on\n\
/dev/sda1        78G   74G  4.0G  95% /\n";

const SIZES: &str = "41G\t/var/lib/docker/containers\n\
18G\t/var/lib/docker/overlay2\n\
3.9G\t/var/log/journal\n\
1.2G\t/usr/lib\n";

const PORTS: &str = "State   Recv-Q  Send-Q  Local Address:Port  Process\n\
LISTEN  0       511     0.0.0.0:8080        users:((\"node\",pid=2231,fd=19))\n";

/// The service behind nginx: stopped, since something holds its port.
const API: &str = "\x1b[1;31m×\x1b[0m api.service - API server\n\
\x20    Loaded: loaded (/etc/systemd/system/api.service; enabled)\n\
\x20    Active: \x1b[1;31mfailed\x1b[0m (Result: exit-code) since 10:31:07; 2min ago\n\
\x20  Main PID: 48120 (code=exited, status=1/FAILURE)\n";

const API_LOG: &str = "\
10:31:07 node[48120]: Error: listen EADDRINUSE: address already in use 0.0.0.0:8080\n\
10:31:07 systemd[1]: api.service: Main process exited, code=exited\n\
10:31:07 systemd[1]: api.service: Failed with result 'exit-code'.\n";

const LISTING: &str = "\x1b[1;34mapp\x1b[0m  \x1b[1;34mbackups\x1b[0m  \x1b[1;34mlogs\x1b[0m  \
\x1b[1;32mdeploy.sh\x1b[0m  docker-compose.yml  .env.example  README.md\n";

fn one(command: &str) -> (String, u32) {
    let command = command.strip_prefix("sudo ").unwrap_or(command);
    let mut words = command.split_whitespace();
    let word = words.next().unwrap_or("");
    let rest: Vec<&str> = words.collect();
    let has = |w: &str| rest.contains(&w);
    let (out, exit): (String, u32) = match word {
        "ls" | "ll" => (LISTING.into(), 0),
        "git" if has("log") => (
            "\x1b[33ma41c9e2\x1b[0m Retry billing calls with backoff\n\
             \x1b[33m7f02b18\x1b[0m Cache sessions_by_user for 30 s\n\
             \x1b[33mc3d55e0\x1b[0m Bump tokio to 1.44\n"
                .into(),
            0,
        ),
        "git" => (
            " \x1b[31mM\x1b[0m app/server.ts\n \x1b[31mM\x1b[0m app/routes/hosts.ts\n\
             \x1b[31m??\x1b[0m logs/\n"
                .into(),
            0,
        ),
        "uptime" => (
            " 09:41:07 up 23 days,  4:12,  1 user,  load average: 0.08, 0.11, 0.09\n".into(),
            0,
        ),
        "uname" => ("Linux 6.8.0-45-generic x86_64\n".into(), 0),
        "df" => (DISK.into(), 0),
        "du" => (SIZES.into(), 0),
        "ss" if has("8080") => (PORTS.lines().skip(1).map(|l| format!("{l}\n")).collect(), 0),
        "ss" => (PORTS.into(), 0),
        // The site is down until its service is started by hand; the shell
        // keeps no state, so only its health page knows of it.
        "curl" if command.contains("/health") => ("HTTP/1.1 200 OK\n".into(), 0),
        "curl" => ("HTTP/1.1 502 Bad Gateway\n".into(), 0),
        "journalctl" => (API_LOG.into(), 0),
        "kill" => (String::new(), 0),
        "tail" => (LOG.into(), 0),
        "free" => (
            "               total        used        free\n\
             Mem:           7.7Gi       1.8Gi       4.1Gi\n"
                .into(),
            0,
        ),
        "whoami" => ("deploy\n".into(), 0),
        "pwd" => ("/home/deploy/app\n".into(), 0),
        "nginx" => (
            "nginx: configuration file /etc/nginx/nginx.conf test is successful\n".into(),
            0,
        ),
        "systemctl" => match rest.last() {
            _ if has("api") && has("status") => (API.into(), 3),
            _ if has("api") => (String::new(), 0),
            Some(unit) if !unit.starts_with("nginx") && !unit.starts_with("--") => (
                format!("Failed to restart {unit}.service: Unit {unit}.service not found.\n"),
                5,
            ),
            _ if has("status") => (UNIT.into(), 0),
            _ if has("is-active") => ("active\n".into(), 0),
            _ => (String::new(), 0),
        },
        "docker" if has("ps") => ("Restarting (1) 12 seconds ago\n".into(), 0),
        "docker" => (
            "permission denied while trying to connect to the Docker daemon socket\n".into(),
            1,
        ),
        "./migrate.sh" => (
            "Connecting with DB_PASSWORD=correct-horse-battery\n\
             psql: error: connection to server at \"10.0.4.12\", port 5432 failed: \
             Connection refused\n"
                .into(),
            2,
        ),
        "echo" => (
            format!("{}\n", command.trim_start_matches("echo").trim()),
            0,
        ),
        "printf" => ("\x1b[1;34mtero\x1b[0m \x1b[32mok\x1b[0m\n".into(), 0),
        "clear" => ("\x1b[2J\x1b[H".into(), 0),
        other => (format!("bash: {other}: command not found\n"), 127),
    };
    (out.replace('\n', "\r\n"), exit)
}
