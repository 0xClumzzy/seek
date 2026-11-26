# Graph Report - bw-tech-desktop  (2026-11-26)

## Corpus Check
- 5 files · ~16,861 words
- Verdict: corpus is large enough that graph structure adds value.

## Summary
- 89 nodes · 214 edges · 10 communities (8 shown, 2 thin omitted)
- Extraction: 100% EXTRACTED · 0% INFERRED · 0% AMBIGUOUS
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- mod.rs
- Cx
- col
- DeviceError
- String
- Window
- days_since
- .default
- .filtered
- main.rs

## God Nodes (most connected - your core abstractions)
1. `State` - 20 edges
2. `research_view()` - 15 edges
3. `Db` - 13 edges
4. `rt()` - 13 edges
5. `dashboard_view()` - 10 edges
6. `Company` - 9 edges
7. `detail_panel()` - 9 edges
8. `view()` - 9 edges
9. `Audit` - 8 edges
10. `browse_view()` - 8 edges

## Surprising Connections (you probably didn't know these)
- `Health` --references--> `Db`  [EXTRACTED]
  src/main.rs → src/data.rs
- `run_audit()` --references--> `Db`  [EXTRACTED]
  src/main.rs → src/data.rs
- `State` --references--> `Db`  [EXTRACTED]
  src/main.rs → src/data.rs
- `top_locations()` --references--> `Db`  [EXTRACTED]
  src/main.rs → src/data.rs
- `cat_count()` --references--> `Db`  [EXTRACTED]
  src/main.rs → src/data.rs

## Import Cycles
- None detected.

## Communities (10 total, 2 thin omitted)

### Community 0 - "mod.rs"
Cohesion: 0.29
Nodes (11): Audit, check_one(), check_status(), health_row(), LinkCheck, now_iso(), String, Vec (+3 more)

### Community 1 - "Cx"
Cohesion: 0.20
Nodes (14): Result, bundled_dataset_parses(), Company, Db, known_companies_present(), load(), load_from_disk(), matching_is_case_insensitive() (+6 more)

### Community 3 - "DeviceError"
Cohesion: 0.33
Nodes (5): Data, Modes, Run, Seek, Tests

### Community 4 - "String"
Cohesion: 0.67
Nodes (3): Color, status_color(), status_pill()

### Community 6 - "Window"
Cohesion: 0.24
Nodes (21): Cx, Default, El, browse_view(), chip(), dashboard_view(), detail_panel(), divider() (+13 more)

### Community 9 - "days_since"
Cohesion: 0.32
Nodes (8): days_from_civil(), days_since(), Health, jstr(), parse_ymd(), Option, Value, today_days()

### Community 10 - ".default"
Cohesion: 0.50
Nodes (3): Self, audit_card_renders_when_results_exist(), load_audit()

### Community 730 - "main.rs"
Cohesion: 0.25
Nodes (8): Runtime, app_renders_with_full_dataset(), attachment_only_filter(), navigation_switches_modes(), pager_moves_page(), research_shows_health_and_controls(), rt(), selecting_company_shows_detail()

## Knowledge Gaps
- **4 isolated node(s):** `Run`, `Modes`, `Data`, `Tests`
  These have ≤1 connection - possible missing edges or undocumented components.
- **2 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `State` connect `Window` to `mod.rs`, `Cx`, `col`, `days_since`, `.default`, `.filtered`, `main.rs`?**
  _High betweenness centrality (0.135) - this node is a cross-community bridge._
- **Why does `Db` connect `Cx` to `mod.rs`, `days_since`, `Window`?**
  _High betweenness centrality (0.099) - this node is a cross-community bridge._
- **Why does `Company` connect `Cx` to `.filtered`?**
  _High betweenness centrality (0.062) - this node is a cross-community bridge._
- **What connects `Run`, `Modes`, `Data` to the rest of the system?**
  _4 weakly-connected nodes found - possible documentation gaps or missing edges._