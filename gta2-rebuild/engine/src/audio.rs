//! The audio playback model (M5, CHARTER S8).
//!
//! What is modelled, and at what grade (the M5 receipt carries
//! the full evidence trail):
//!
//! - **Bank mechanics — PROVEN.** An SDT bank decodes exactly as
//!   the format layer proved at Phase 2 (rate 5500 = 8-bit
//!   unsigned PCM, everything else 16-bit signed LE, mono).
//!   Field 4 of the 24-byte record is the per-play playback-rate
//!   variation range in Hz (a random displacement bounded by
//!   ±field4, drawn per play); field 5 is the loop-start byte
//!   offset into the sample; field 6, uniformly 0xFFFFFFFF, is
//!   the loop end stored as −1 = "to the sample end". The
//!   identifications are triangulated: the opengta2 (MIT) SDT
//!   struct layout names the fields VariationSampleRate /
//!   LoopStart / LoopEnd and applies the variation exactly so;
//!   the v10.5 host census names the matching manager methods
//!   (GetLoopStart / GetLoopEnd / SetChannelLoopPoints,
//!   GetRandomDisplacement / ConvertToPlayBackRate); and the
//!   corpus shape tests in the M5 receipt confirm the ranges
//!   (variation < rate in 978/978; the authored-loop wrap-
//!   continuity signature at field5 in 27/27 nonzero records).
//! - **Script emitters — PROVEN at the event level.** SOUND /
//!   SOUND_DECSET / CREATE_SOUND records create positional
//!   sound objects (the VM registers them in `world.sounds` and
//!   logs creations in `world.audio_log`); DELETE_ITEM removes
//!   one. Play types are the DMA manual's PLAY_FOREVER /
//!   PLAY_INSTANT; the byte mapping 0 = FOREVER, 1 = INSTANT is
//!   INFERENCE (manual order + the DECSET census: 560/560 play
//!   type 0 on declaration-time ambient emitters).
//! - **Announcer vocals — PROVEN mapping.** DISPLAY_MESSAGE ids
//!   in the DMA manual's table speak the named loose WAV from
//!   the Vocals set (IMA-ADPCM, decoded here and verified
//!   against every file's fact chunk). Which simulation events
//!   trigger the other ~67 vocal files is UNKNOWN (the deciding
//!   evidence is the host's ProcessType10_Vocals code).
//! - **Positional playback — mechanisms PROVEN, curves a
//!   STATED MODEL.** The manual ("get loud/quiet as the player
//!   approaches") and the host census (ComputeEmitterDistance-
//!   Squared, CalcVolume, ComputePan) prove distance volume and
//!   pan exist and that distance² is a volume input. The gain /
//!   pan laws applied by the renderer below are a stated model
//!   labelled INFERENCE, in the M4 light-blend precedent; the
//!   original's curves remain UNKNOWN.
//! - **Type → bank index — UNKNOWN.** Script sound types span
//!   3..=49; whether a type is a bank index is neither proven
//!   nor excluded (deciding evidence: the host's
//!   InitSampleForType table). The scheduler therefore takes
//!   the bank index as a parameter; callers that pass
//!   `sound_id` as the index do so under a labelled hypothesis.
//!
//! Boundary: this module renders to an in-memory buffer (and,
//! in the verification driver, to a WAV file) **as verification
//! only**. There is deliberately no device audio backend:
//! device output is behind an operator decision that has not
//! been given (CHARTER S8).

use std::rc::Rc;

use crate::world::SoundDef;

/// Sample rate of the offline verification renderer. 22050 is
/// the modal bank rate and the Vocals rate; the choice is a
/// renderer convention, not a claim about the original's
/// mixing rate (the host used the Miles Sound System).
pub const RENDER_RATE: u32 = 22050;

// ----------------------------------------------------------------
// Bank
// ----------------------------------------------------------------

/// One decoded bank sample: PCM at its native rate, plus the
/// playback fields the SDT record carries.
#[derive(Debug, Clone)]
pub struct BankEntry {
    /// Native sample rate (Hz).
    pub rate: u32,
    /// SDT field 4: per-play rate variation range (Hz).
    pub variation: u32,
    /// SDT field 5 converted to samples: the loop-start point.
    /// 0 = loop from the start.
    pub loop_start: usize,
    /// Decoded mono PCM, 16-bit.
    pub pcm: Rc<Vec<i16>>,
}

/// A decoded SDT/RAW bank.
#[derive(Debug, Clone)]
pub struct Bank {
    pub entries: Vec<BankEntry>,
}

impl Bank {
    /// Parse the SDT index and decode every sample's PCM out of
    /// the paired RAW bytes, under the Phase 2 rules.
    pub fn from_bytes(sdt: &[u8], raw: Vec<u8>) -> Result<Bank, String> {
        let parsed = gta2::sdt::parse_sdt(sdt).map_err(|e| format!("sdt: {e}"))?;
        let mut entries = Vec::with_capacity(parsed.samples.len());
        for s in &parsed.samples {
            let bytes = gta2::sdt::sample_pcm(s, &raw).map_err(|e| format!("pcm: {e}"))?;
            let pcm: Vec<i16> = if s.inferred_bits_per_sample() == 8 {
                bytes.iter().map(|b| ((*b as i16) - 128) << 8).collect()
            } else {
                bytes
                    .chunks_exact(2)
                    .map(|c| i16::from_le_bytes([c[0], c[1]]))
                    .collect()
            };
            let bytes_per_sample = (s.inferred_bits_per_sample() / 8) as usize;
            entries.push(BankEntry {
                rate: s.sample_rate,
                variation: s.field4,
                loop_start: (s.field5 as usize) / bytes_per_sample.max(1),
                pcm: Rc::new(pcm),
            });
        }
        Ok(Bank { entries })
    }

    pub fn entry(&self, index: usize) -> Option<&BankEntry> {
        self.entries.get(index)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

// ----------------------------------------------------------------
// Deterministic variation draw
// ----------------------------------------------------------------

/// The deterministic substitute for the original's per-play
/// random rate displacement: a 32-bit LCG with the Numerical
/// Recipes constants (the same generator family the M4
/// renderer uses for light variance). The original's RNG is
/// not recoverable from the evidence; what the model claims is
/// the *bound* (±field4) and the per-play draw, not the
/// original's sequence.
#[derive(Debug, Clone)]
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Rng {
        Rng(seed)
    }

    pub fn next_u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        self.0
    }

    /// A displacement in [−variation, +variation): the shape
    /// opengta2 applies (`rate += random.Next(-v, +v)`).
    /// Variation 0 draws nothing and returns 0.
    pub fn displacement(&mut self, variation: u32) -> i32 {
        if variation == 0 {
            return 0;
        }
        ((self.next_u32() % (2 * variation)) as i32) - variation as i32
    }
}

// ----------------------------------------------------------------
// Positional model (STATED MODEL — see module docs)
// ----------------------------------------------------------------

/// Gain and pan for an emitter at SCR_f (ex, ey) heard by a
/// listener at SCR_f (lx, ly). STATED MODEL, graded INFERENCE:
/// gain = R² / (R² + d²) with R = 10 blocks over the distance²
/// the host's own ComputeEmitterDistanceSquared names as the
/// volume input; pan is the lateral offset clamped at 16
/// blocks. The original's curves are UNKNOWN.
pub fn positional_gain_pan(ex: i32, ey: i32, lx: i32, ly: i32) -> (f64, f64) {
    let dx = (ex - lx) as f64 / 16384.0;
    let dy = (ey - ly) as f64 / 16384.0;
    let d2 = dx * dx + dy * dy;
    let gain = 100.0 / (100.0 + d2);
    let pan = (dx / 16.0).clamp(-1.0, 1.0);
    (gain, pan)
}

fn pan_gains(gain: f64, pan: f64) -> (f64, f64) {
    if pan >= 0.0 {
        (gain * (1.0 - pan), gain)
    } else {
        (gain, gain * (1.0 + pan))
    }
}

// ----------------------------------------------------------------
// Mixer (offline verification renderer — NOT a device backend)
// ----------------------------------------------------------------

/// One voice's render record: when it sounded, at what
/// effective rate, and with what positional gains.
#[derive(Debug, Clone, PartialEq)]
pub struct VoiceEvent {
    pub slot: u16,
    pub label: String,
    pub start_frame: usize,
    /// Frame at which an INSTANT voice ended; None while a
    /// FOREVER voice is still sounding at the render's end.
    pub end_frame: Option<usize>,
    pub eff_rate: u32,
    pub displacement: i32,
    pub gain: f64,
    pub pan: f64,
}

struct Voice {
    pcm: Rc<Vec<i16>>,
    start_frame: usize,
    eff_rate: u32,
    gain_l: f64,
    gain_r: f64,
    forever: bool,
    loop_start: usize,
    phase: u64,
    done: bool,
    event: usize,
}

/// The offline mixer: voices are started against bank samples
/// (or raw PCM, for vocals), positioned against a listener,
/// and rendered to a stereo buffer at RENDER_RATE with an
/// integer phase accumulator (nearest-neighbour resampling —
/// a verification renderer, not the Miles resampler).
pub struct Mixer<'a> {
    bank: &'a Bank,
    rng: Rng,
    voices: Vec<Voice>,
    events: Vec<VoiceEvent>,
}

impl<'a> Mixer<'a> {
    pub fn new(bank: &'a Bank, seed: u32) -> Mixer<'a> {
        Mixer {
            bank,
            rng: Rng::new(seed),
            voices: Vec::new(),
            events: Vec::new(),
        }
    }

    /// Start a script sound object. The bank index is supplied
    /// by the caller: the type→index mapping is UNKNOWN, so
    /// passing `def.sound_id` as the index is the caller's
    /// labelled hypothesis, never this module's claim.
    /// `start_frame` is in output frames; `listener` is the
    /// listener's SCR_f position. Returns the voice event index.
    pub fn start_script(
        &mut self,
        slot: u16,
        bank_index: usize,
        def: &SoundDef,
        start_frame: usize,
        listener: (i32, i32),
    ) -> Option<usize> {
        let entry = self.bank.entry(bank_index)?;
        let (pcm, rate, variation, loop_start) = (
            entry.pcm.clone(),
            entry.rate,
            entry.variation,
            entry.loop_start,
        );
        let (gain, pan) = positional_gain_pan(def.x, def.y, listener.0, listener.1);
        Some(self.start_voice(
            slot,
            format!("bank[{bank_index}] type={}", def.sound_id),
            pcm,
            rate,
            variation,
            loop_start,
            def.play_type == 0,
            start_frame,
            gain,
            pan,
        ))
    }

    /// Start a raw-PCM voice (a decoded announcer vocal) at a
    /// stated gain/pan. In the original the vocals run on a
    /// dedicated stream channel (the host census's PlayVocal /
    /// SetVocalVolume family); here the voice mixes like any
    /// other, labelled as such.
    pub fn start_pcm(
        &mut self,
        slot: u16,
        label: String,
        pcm: Rc<Vec<i16>>,
        rate: u32,
        start_frame: usize,
        gain: f64,
        pan: f64,
    ) -> usize {
        self.start_voice(slot, label, pcm, rate, 0, 0, false, start_frame, gain, pan)
    }

    #[allow(clippy::too_many_arguments)]
    fn start_voice(
        &mut self,
        slot: u16,
        label: String,
        pcm: Rc<Vec<i16>>,
        native_rate: u32,
        variation: u32,
        loop_start: usize,
        forever: bool,
        start_frame: usize,
        gain: f64,
        pan: f64,
    ) -> usize {
        let displacement = self.rng.displacement(variation);
        let eff_rate = (native_rate as i32 + displacement).max(1) as u32;
        let (gain_l, gain_r) = pan_gains(gain, pan);
        let event = self.events.len();
        self.events.push(VoiceEvent {
            slot,
            label,
            start_frame,
            end_frame: None,
            eff_rate,
            displacement,
            gain,
            pan,
        });
        self.voices.push(Voice {
            pcm,
            start_frame,
            eff_rate,
            gain_l,
            gain_r,
            forever,
            loop_start,
            phase: 0,
            done: false,
            event,
        });
        event
    }

    /// Render `frames` stereo frames. Returns interleaved
    /// L/R i16 samples (hard-clamped sum of the voices).
    pub fn render(&mut self, frames: usize) -> Vec<i16> {
        let mut out = vec![0i16; frames * 2];
        for f in 0..frames {
            let mut l = 0.0f64;
            let mut r = 0.0f64;
            let mut ended: Vec<usize> = Vec::new();
            for v in &mut self.voices {
                if v.done || f < v.start_frame {
                    continue;
                }
                let len = v.pcm.len();
                if len == 0 {
                    v.done = true;
                    if !v.forever {
                        ended.push(v.event);
                    }
                    continue;
                }
                let mut idx = (v.phase / RENDER_RATE as u64) as usize;
                if idx >= len {
                    if v.forever {
                        let span = (len - v.loop_start.min(len - 1)) as u64;
                        v.phase -= span * RENDER_RATE as u64;
                        idx = (v.phase / RENDER_RATE as u64) as usize;
                    } else {
                        v.done = true;
                        ended.push(v.event);
                        continue;
                    }
                }
                let s = v.pcm[idx] as f64;
                l += s * v.gain_l;
                r += s * v.gain_r;
                v.phase += v.eff_rate as u64;
            }
            out[f * 2] = l.round().clamp(-32768.0, 32767.0) as i16;
            out[f * 2 + 1] = r.round().clamp(-32768.0, 32767.0) as i16;
            for e in ended {
                self.events[e].end_frame = Some(f);
            }
        }
        out
    }

    pub fn events(&self) -> &[VoiceEvent] {
        &self.events
    }
}

// ----------------------------------------------------------------
// Announcer vocals
// ----------------------------------------------------------------

/// The DMA manual's message → announcer table ("Messages which
/// Play a Sound"): a DISPLAY_MESSAGE with one of these ids
/// speaks the named file from the Vocals set. Id 5532 in the
/// manual is an editing artifact (the same id repeated with
/// different texts) and is excluded; the duplicated 5015 row
/// is one entry.
pub fn vocal_for_message(id: u16) -> Option<&'static str> {
    Some(match id {
        1124 => "JobComplete.wav",
        1125 => "JobFail.wav",
        5000 => "TimeExtended.wav",
        5015 => "TimesUp.wav",
        5031 => "SorryAboutThat.wav",
        5032 => "NiceWork.wav",
        5050 => "Choctastic.wav",
        5051 => "RaspberryRipple.wav",
        5052 => "YouShotYourLoad.wav",
        5053 => "OohDidThatHurt.wav",
        5054 => "DeathToICVans.wav",
        5055 => "CrispyCritter.wav",
        5056 => "YoureToastBuddy.wav",
        5057 => "EatLeadDeath.wav",
        5058 => "ThatsGottaHurt.wav",
        5059 => "SorryAboutThat.wav",
        5060 => "XinLoiMyMan.wav",
        5061 => "DamnSundayDrivers.wav",
        5062 => "SuckItAndSee.wav",
        5063 => "TasteMyWrath.wav",
        5501 => "RaceOver.wav",
        5502 => "2ndLap.wav",
        5503 => "FinalLap.wav",
        5504 => "RaceOn.wav",
        5505 => "30PeopleDown.wav",
        5506 => "60PeopleDown.wav",
        5507 => "90PeopleDown.wav",
        5508 => "120PeopleDown.wav",
        5509 => "150PeopleDown.wav",
        5510 => "TimeOut.wav",
        _ => return None,
    })
}

// IMA-ADPCM (the standard algorithm; the step and index tables
// are the algorithm's published constants).

const IMA_STEP: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408,
    449, 494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066,
    2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630,
    9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794,
    32767,
];

const IMA_INDEX: [i32; 16] = [-1, -1, -1, -1, 2, 4, 6, 8, -1, -1, -1, -1, 2, 4, 6, 8];

#[derive(Debug, Clone, Copy)]
struct ImaState {
    pred: i32,
    index: usize,
}

impl ImaState {
    fn step_nibble(&mut self, n: u8) -> i16 {
        let step = IMA_STEP[self.index];
        let mut diff = step >> 3;
        if n & 1 != 0 {
            diff += step >> 2;
        }
        if n & 2 != 0 {
            diff += step >> 1;
        }
        if n & 4 != 0 {
            diff += step;
        }
        if n & 8 != 0 {
            self.pred -= diff;
        } else {
            self.pred += diff;
        }
        self.pred = self.pred.clamp(-32768, 32767);
        self.index = (self.index as i32 + IMA_INDEX[n as usize]).clamp(0, 88) as usize;
        self.pred as i16
    }
}

/// A decoded Vocals WAV: interleaved PCM at the file's rate.
#[derive(Debug, Clone)]
pub struct Vocal {
    pub channels: u16,
    pub rate: u32,
    /// Frames per channel.
    pub frames: usize,
    /// Interleaved samples (frames × channels).
    pub samples: Vec<i16>,
    /// The fact chunk's frame count, when the file carries one.
    pub fact_frames: Option<usize>,
}

/// Decode one Vocals WAV (MS IMA-ADPCM, format tag 17).
/// Blocks are `block_align` bytes: per channel a 4-byte header
/// (predictor, step index, reserved), then nibbles — mono
/// sequential low-first; stereo in alternating 4-byte groups
/// per channel (the format's documented layout). Decoding
/// stops at the fact chunk's frame count when present (the
/// final block is stored padded).
pub fn decode_vocal_wav(bytes: &[u8]) -> Result<Vocal, String> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("not a RIFF/WAVE file".to_string());
    }
    let mut fmt: Option<(u16, u16, u32, u16)> = None; // tag, channels, rate, block_align
    let mut data: Option<&[u8]> = None;
    let mut fact_frames: Option<usize> = None;
    let mut pos = 12usize;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size =
            u32::from_le_bytes([bytes[pos + 4], bytes[pos + 5], bytes[pos + 6], bytes[pos + 7]])
                as usize;
        let body = &bytes[pos + 8..(pos + 8 + size).min(bytes.len())];
        match id {
            b"fmt " => {
                if body.len() >= 16 {
                    fmt = Some((
                        u16::from_le_bytes([body[0], body[1]]),
                        u16::from_le_bytes([body[2], body[3]]),
                        u32::from_le_bytes([body[4], body[5], body[6], body[7]]),
                        u16::from_le_bytes([body[12], body[13]]),
                    ));
                }
            }
            b"data" => data = Some(body),
            b"fact" => {
                if body.len() >= 4 {
                    fact_frames =
                        Some(u32::from_le_bytes([body[0], body[1], body[2], body[3]]) as usize);
                }
            }
            _ => {}
        }
        pos += 8 + size + (size & 1);
    }
    let (tag, channels, rate, block_align) = fmt.ok_or("no fmt chunk")?;
    if tag != 17 {
        return Err(format!("format tag {tag}, not IMA-ADPCM (17)"));
    }
    if channels == 0 || channels > 2 {
        return Err(format!("channels {channels}"));
    }
    let data = data.ok_or("no data chunk")?;
    let ba = block_align as usize;
    if ba < 4 * channels as usize || data.is_empty() {
        return Err("bad block align / empty data".to_string());
    }
    let target = fact_frames.unwrap_or(usize::MAX);
    let mut per_channel: Vec<Vec<i16>> = vec![Vec::new(); channels as usize];
    for block in data.chunks_exact(ba) {
        let mut states: Vec<ImaState> = Vec::with_capacity(channels as usize);
        for ch in 0..channels as usize {
            let h = ch * 4;
            let pred = i16::from_le_bytes([block[h], block[h + 1]]) as i32;
            let index = (block[h + 2] as usize).min(88);
            states.push(ImaState { pred, index });
            per_channel[ch].push(pred as i16);
        }
        let nibbles = &block[4 * channels as usize..];
        if channels == 1 {
            for &byte in nibbles {
                for n in [byte & 0x0F, byte >> 4] {
                    per_channel[0].push(states[0].step_nibble(n));
                }
            }
        } else {
            // Stereo: 4-byte groups alternate between channels.
            for (g, group) in nibbles.chunks_exact(4).enumerate() {
                let ch = g % 2;
                for &byte in group {
                    for n in [byte & 0x0F, byte >> 4] {
                        per_channel[ch].push(states[ch].step_nibble(n));
                    }
                }
            }
        }
    }
    // The final block is stored padded; the fact chunk carries
    // the true frame count.
    if target != usize::MAX {
        for ch in &mut per_channel {
            ch.truncate(target);
        }
    }
    let frames = per_channel.iter().map(|c| c.len()).min().unwrap_or(0);
    let mut samples = Vec::with_capacity(frames * channels as usize);
    for f in 0..frames {
        for ch in 0..channels as usize {
            samples.push(per_channel[ch][f]);
        }
    }
    Ok(Vocal {
        channels,
        rate,
        frames,
        samples,
        fact_frames,
    })
}

/// Write a stereo 16-bit WAV (verification artifacts only).
pub fn write_wav_stereo(path: &std::path::Path, pcm: &[i16], rate: u32) -> std::io::Result<()> {
    let data_len = (pcm.len() * 2) as u32;
    let mut buf: Vec<u8> = Vec::with_capacity(44 + data_len as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_len).to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
    buf.extend_from_slice(&2u16.to_le_bytes()); // stereo
    buf.extend_from_slice(&rate.to_le_bytes());
    buf.extend_from_slice(&(rate * 4).to_le_bytes());
    buf.extend_from_slice(&4u16.to_le_bytes());
    buf.extend_from_slice(&16u16.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_len.to_le_bytes());
    for s in pcm {
        buf.extend_from_slice(&s.to_le_bytes());
    }
    std::fs::write(path, buf)
}
