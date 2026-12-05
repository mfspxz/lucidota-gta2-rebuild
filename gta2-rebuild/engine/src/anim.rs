//! Animation and light state machines (M4), driven by an
//! explicit tick parameter. The tick is the scheduler's clock
//! (world.tick at a fixed point, advanced by the caller when a
//! render wants a later phase). The identification tick = game
//! frame / game cycle is the documents' own vocabulary: the map
//! format counts animation in "game frames" and light timing in
//! "game cycles", and the scripting manual counts DELAY in
//! "game cycles" — the same unit the M3 scheduler proved
//! tick-exact. The tick's wall-clock duration stays UNKNOWN
//! (M3 receipt).
//!
//! Tile animation (GBH Map Format SS8): `frame_rate` = number of
//! game frames each animation frame is displayed for; `repeat` =
//! number of times the animation plays, 0 = forever; `base`
//! marks the animating tile and is what the map stores. After a
//! finite animation finishes, this model shows the base tile
//! again — the documents do not state the end state, so that
//! choice is labelled in the M4 receipt. No shipped district
//! uses repeat > 0 (measured: all 41 animations have repeat 0),
//! so the finite path is implemented from the document alone
//! and is uncorroborated by the corpus.
//!
//! Lights (GBH Map Format SS9): on_time == 0 means the light is
//! not animated (steady on). Otherwise the light alternates
//! on_time cycles on / off_time cycles off. `shape` != 0 is a
//! random variance: the maximum number of *additional* cycles
//! that might be added to each on or off phase. The original's
//! RNG for this is not documented (UNKNOWN); this module models
//! the variance with a per-light LCG so traces are
//! deterministic, and the M4 receipt labels every shape-affected
//! phase as modelled, not proven. No shipped district exercises
//! it: the only shape != 0 light (bil, shape 51) has on_time 0
//! and is therefore steady.

use gta2::gmp::{MapLight, TileAnimation};

/// Frame of a tile animation at `tick`: (tile to draw, frame
/// index within tiles[], finished flag for finite repeats).
pub fn anim_frame_at(anim: &TileAnimation, tick: u64) -> (u16, usize, bool) {
    let len = anim.tiles.len();
    if len == 0 {
        return (anim.base, 0, true);
    }
    let fr = (anim.frame_rate as u64).max(1);
    let step = tick / fr;
    if anim.repeat == 0 {
        let idx = (step % len as u64) as usize;
        (anim.tiles[idx], idx, false)
    } else {
        let total = anim.repeat as u64 * len as u64;
        if step >= total {
            (anim.base, len - 1, true)
        } else {
            let idx = (step % len as u64) as usize;
            (anim.tiles[idx], idx, false)
        }
    }
}

/// Deterministic per-light variance source for `shape`: a
/// 32-bit LCG (Numerical Recipes constants), seeded by the
/// light's index in the LGHT array. A modelling choice — the
/// original's RNG is UNKNOWN (see module docs).
fn variance(seed: u32, phase: u32, shape: u8) -> u32 {
    if shape == 0 {
        return 0;
    }
    let mut s = seed
        .wrapping_mul(0x9E37_79B9)
        .wrapping_add(phase.wrapping_mul(0x85EB_CA6B))
        .wrapping_add(0x27D4_EB2F);
    s = s.wrapping_mul(1664525).wrapping_add(1013904223);
    (s >> 16) % (shape as u32 + 1)
}

/// Is light `index` (its position in the LGHT array) on at
/// `tick`? Phase 0 starts ON at tick 0 — the documents do not
/// state an initial phase; starting on is the stated choice.
pub fn light_on_at(light: &MapLight, index: usize, tick: u64) -> bool {
    if light.on_time == 0 {
        return true; // not animated: steady on
    }
    let on = light.on_time as u64;
    let off = light.off_time as u64;
    if light.shape == 0 {
        let period = on + off;
        if period == 0 {
            return true;
        }
        return tick % period < on;
    }
    // Variance model: walk phases from 0, each phase's length is
    // its base length + variance(phase). Bounded walk: phases
    // are >= 1 cycle, so at most `tick` iterations; traces call
    // this for bounded tick windows.
    let mut t = 0u64;
    let mut phase: u32 = 0;
    loop {
        let base = if phase % 2 == 0 { on } else { off };
        let len = base + variance(index as u32, phase, light.shape) as u64;
        if tick < t + len {
            return phase % 2 == 0;
        }
        t += len;
        phase += 1;
    }
}

/// Transition ticks of a light over [0, window): the ticks at
/// which its on/off state changes. Used by the light trace.
pub fn light_transitions(light: &MapLight, index: usize, window: u64) -> Vec<u64> {
    let mut out = Vec::new();
    let mut prev = light_on_at(light, index, 0);
    for t in 1..window {
        let now = light_on_at(light, index, t);
        if now != prev {
            out.push(t);
            prev = now;
        }
    }
    out
}
