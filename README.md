# Seek

Seek is a desktop app for finding Botswana tech companies that offer attachments and internships. It is built with Rust and Rune.

## Install and run

### One-liner (Linux/macOS)
```bash
curl -fsSL https://raw.githubusercontent.com/0xClumzzy/seek/main/install.sh | bash
```

### Local install
```bash
./install.sh
```

### Manual
1. Install Rust: https://rustup.rs
2. Open a terminal in this folder.
3. Run:
```bash
cargo run
```

That is it. The first build can take a few minutes because it compiles dependencies.

## What you can do

- **Browse**: Search companies, filter by category, attachment, internship, or verified status, and view full details.
- **Dashboard**: See coverage by category, top locations, and clear notes about missing data.
- **Research**: Check dataset freshness, reload data from disk, audit links, and open job portals.

## Research notes

- Link audit checks company websites, careers pages, and portal URLs.
- Results are saved to `research-log.json`.
- A reachable link does not mean a job is open.
- A blocked or unreachable link from this machine does not always mean the site is down.
- Unknown data is shown as unknown, not as no.

## Data

The app loads company data from `companies.json`.

Runtime reload checks these locations:

1. `$BWTECH_DATA`
2. `./companies.json`
3. `../bw-tech-attach/data/companies.json`

If a reload fails, Seek shows the error instead of silently using old data.

## Tests

```bash
cargo test
```

## Build a release binary

```bash
cargo build --release
./target/release/seek
```
