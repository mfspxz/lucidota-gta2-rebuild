//! adjudicate: generate the M2 per-code adjudication table.
//!
//! Usage: adjudicate <phase2-census.json> <phase3-handlers.csv> <out.csv>
//!
//! One row per SCR type code (450): name, corpus occurrences and
//! payload sizes (Phase 2 census), Phase 2 schema presence/size,
//! Phase 3 v10.5 handler match (exact / family / none), the VM's
//! disposition class (from gta2_engine::vm::classify — the same
//! name sets the executor dispatches on), and the basis note.

use std::collections::BTreeMap;

use gta2::opcodes;
use gta2::payloads;
use gta2_engine::vm::{classify, Class};

fn parse_census(text: &str) -> BTreeMap<u16, BTreeMap<u32, u64>> {
    let mut out: BTreeMap<u16, BTreeMap<u32, u64>> = BTreeMap::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    let mut cur_code: Option<u16> = None;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let start = i + 1;
            let mut j = start;
            while j < bytes.len() && bytes[j] != b'"' {
                j += 1;
            }
            let tok = &text[start..j];
            // After the closing quote: ':' then either '{' (a code
            // key) or a number (a size key inside a code block).
            let mut k = j + 1;
            while k < bytes.len() && (bytes[k] == b':' || bytes[k] == b' ') {
                k += 1;
            }
            if k < bytes.len() && bytes[k] == b'{' {
                cur_code = tok.parse().ok();
                if let Some(c) = cur_code {
                    out.entry(c).or_default();
                }
            } else if let Some(c) = cur_code {
                // size key; value follows the colon.
                let mut v = k;
                let mut num = String::new();
                while v < bytes.len() && bytes[v].is_ascii_digit() {
                    num.push(bytes[v] as char);
                    v += 1;
                }
                if let (Ok(size), Ok(count)) = (tok.parse::<u32>(), num.parse::<u64>()) {
                    out.entry(c).or_default().insert(size, count);
                }
            }
            i = j + 1;
        } else {
            i += 1;
        }
    }
    out
}

fn stem(name: &str) -> String {
    let mut s = name.to_string();
    for suf in ["_2D_STR", "_3D_STR", "_2D_INT", "_3D_INT", "_2D", "_3D", "_STR", "_INT"] {
        if let Some(t) = s.strip_suffix(suf) {
            s = t.to_string();
            break;
        }
    }
    while s.ends_with(|c: char| c.is_ascii_digit()) {
        s.pop();
    }
    s.trim_end_matches('_').to_string()
}

fn handler_match(name: &str, handlers: &[String]) -> (&'static str, String) {
    if name.chars().all(|c| c.is_ascii_digit()) || stem(name).is_empty() {
        return ("none", String::new());
    }
    for h in handlers {
        if h == name {
            return ("exact", h.clone());
        }
    }
    let ns = stem(name);
    for h in handlers {
        let hs = stem(h);
        if hs == ns || ns.starts_with(&hs) || hs.starts_with(&ns) {
            return ("family", h.clone());
        }
    }
    ("none", String::new())
}

fn note(code_class: Class, name: &str, occurrences: u64, has_schema: bool) -> String {
    if !has_schema {
        return "deferred: no Phase 2 payload schema exists and the code never occurs in the corpus; nothing can be decoded or executed. Owning milestone: M7 (differential campaign) if a carrying corpus is ever adjudicated.".to_string();
    }
    if occurrences == 0 {
        return "specified-only: zero corpus occurrences; disposition assigned by family from the published-source Phase 2 schema; decoder genuine, execution unverifiable against this corpus.".to_string();
    }
    match name {
        "LAUNCH_MISSION" => "genuine: operand is a string id resolved through the main script string table (FindStringById) to a type-21 .mis filename; the overlay mission runs to completion in the same world before the caller resumes. Corpus: bil 1083=bil_end.mis, ste 551=ste_end.mis (all 15 sites), wil 822=wil_end.mis / 1125=wil_tra.mis.".into(),
        "DECLARE_MISSION" => "genuine registration: (var1=1, var2=mission-state counter) — bil 144, ste 301, wil 538; every phone-body launch guard reads exactly that counter.".into(),
        "SET_GANG_RESPECT" | "CHANGE_RESPECT" | "CHANGE_GANG_RESP" | "CHECK_RESPECT_IS"
        | "CHECK_RESPECT_GREATER" => "genuine over the VM respect map. Operand roles are a corpus inference: writes key the gang slot at var1 with the i16 at offset 2 (SET assigns, CHANGE adds — mission-end pattern +1 success / -1 fail, x148); checks read (player=1, i16 value, gang slot at offset 4) — bil_km2/bil_rh1 samples.".into(),
        "SWITCH_GENERATOR1" | "SWITCH_GENERATOR2" | "SWITCH_GENERATOR3" | "SWITCH_GENERATOR4" => {
            "genuine: generator on/off map keyed by var1; the state word is corpus-constant -1 (x2188 for _1), read as boolean nonzero = on.".into()
        }
        "S_IS_S_PLUS_S" | "S_IS_S_MINUS_S" | "S_IS_S_DIV_S" | "S_IS_S_MULT_S" | "S_IS_S_MOD_S" => {
            "genuine: FOUR_PARAMS dest=var1, sources var2/var3 as variable indices (corpus: [1144,1146,1148] three distinct counters). Division/modulo by zero is a VM fault.".into()
        }
        "S_IS_S_DIV_I" | "S_IS_S_MULT_I" | "S_IS_S_MOD_I" | "S_IS_S_PLUS_I" | "S_IS_S_MINUS_I" => {
            "genuine: FOUR_PARAMS dest=var1, source var2, immediate = i32 at offset 4 (corpus: [47,44,3] = var47 := var44 / 3). Division/modulo by zero is a VM fault.".into()
        }
        "START_EXEC" => "genuine: spawns a thread over the block to the matching STOP_EXEC (depth-counted); the spawner continues at the STOP_EXEC successor. Corpus: ste main setup block #749-771, wil main block, mission KF blocks.".into(),
        "STOP_EXEC" => "genuine: ends the executing thread (exec-block terminator; 99 corpus records vs 49 START_EXEC — blocks are also entered by jumps).".into(),
        "LOCATE_CHAR_ANY" | "LOCATE_CHAR_ONFOOT" | "LOCATE_CHAR_BY_CAR" | "LOC_SECOND_CHAR"
        | "LOC_SEC_CHAR_CAR" | "LOC_SEC_CHAR_ANY" => "sim-condition: feeding an IF_JUMP it is a simulation query (M3 owns positions), evaluated false and counted. Standalone it is the language's wait construct: the thread blocks and retries next pass (never satisfied at rest).".into(),
        _ => match code_class {
            Class::Genuine => "genuine: full semantics over VM-owned state (see vm.rs).".into(),
            Class::Record => "genuine-record: complete effect is the world record written through its proven Phase 2 schema (declarations log, bindings, spawns, registries).".into(),
            Class::RecordedOp => "recorded-op: complete script-level effect is the recorded operation (ops log + attribute write, full schema decode); simulation consequences belong to M3+.".into(),
            Class::Structural => "structural: compile-structure marker; delimits regions/bodies at load, no runtime effect.".into(),
            Class::SimCondition => "sim-condition: query over state the M3 simulation will own; evaluated false and counted by name wherever it feeds an IF_JUMP on a taken path, never silently modelled.".into(),
            Class::DeferredNoSchema => "deferred: no Phase 2 payload schema.".into(),
        },
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let census_text = std::fs::read_to_string(&args[0]).expect("read census");
    let census = parse_census(&census_text);
    let handlers_text = std::fs::read_to_string(&args[1]).expect("read handlers");
    let handlers: Vec<String> = handlers_text
        .lines()
        .skip(1)
        .filter_map(|l| l.split(',').next().map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty())
        .collect();

    let mut rows = String::new();
    rows.push_str("code,name,corpus_occurrences,corpus_payload_sizes,schema,schema_size,handler_match,handler,disposition,basis\n");
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for code in 0..450u16 {
        let name = opcodes::command_name(code)
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("type_{code}"));
        let occ_map = census.get(&code);
        let occurrences: u64 = occ_map.map(|m| m.values().sum()).unwrap_or(0);
        let sizes = occ_map
            .map(|m| {
                m.keys()
                    .map(|s| s.to_string())
                    .collect::<Vec<_>>()
                    .join("|")
            })
            .unwrap_or_default();
        let schema = payloads::payload_schema(code);
        let (has_schema, schema_size) = match schema {
            Some(s) => (true, s.size.to_string()),
            None => (false, String::new()),
        };
        let (hm, handler) = handler_match(&name, &handlers);
        let class = classify(code);
        let disposition = if !has_schema {
            "deferred-no-schema".to_string()
        } else if occurrences == 0 {
            format!("specified-family ({})", class.label())
        } else {
            class.label().to_string()
        };
        *counts.entry(disposition.clone()).or_insert(0) += 1;
        let basis = note(class, &name, occurrences, has_schema).replace(',', ";");
        rows.push_str(&format!(
            "{code},{name},{occurrences},{sizes},{},{schema_size},{hm},{handler},{disposition},{basis}\n",
            if has_schema { "yes" } else { "no" }
        ));
    }
    std::fs::write(&args[2], rows).expect("write csv");
    for (k, v) in &counts {
        println!("{k}: {v}");
    }
    println!("total: {}", counts.values().sum::<usize>());
}
