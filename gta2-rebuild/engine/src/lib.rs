//! gta2-engine: the clean-room 1-for-1 rebuild of GTA2's engine
//! (programme DEC-2026-D6; see ../CHARTER.md). M1 scope: district
//! loading, headless rendering through the format layer's Phase 2
//! renderer, and the SCR VM host executing district main scripts.

pub mod anim;
pub mod audio;
pub mod district;
pub mod frontend;
pub mod input;
pub mod render2;
pub mod render_headless;
pub mod sha256;
pub mod sprites;
pub mod vm;
pub mod world;
