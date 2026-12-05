//! m4_probe6: which addressing makes every DELX delta set
//! consume exactly its declared size and stay in bounds?
//! (a) tight: linear offset into the sprite's w*h index space.
//! (b) page: offset in 256-wide page space, sprite at ptr.
use gta2_engine::district;

fn main() {
    let root = district::game_root();
    let d = district::load(&root, "bil").unwrap();
    let dels = gta2::chunk_data(
        &d.sty_bytes,
        d.sty.chunks.iter().find(|c| c.name == "DELS").unwrap(),
    );
    for n in 0..5 {
        let e = &d.sty.sprite_entries[n];
        println!("sprite {n}: ptr={} w={} h={}", e.ptr, e.w, e.h);
    }
    let mut cursor = 0usize;
    let (mut sets, mut tight_ok, mut page_ok, mut exact) = (0usize, 0usize, 0usize, 0usize);
    let (mut reltight_ok, mut relpage_ok) = (0usize, 0usize);
    for entry in &d.sty.delta_index {
        let e = &d.sty.sprite_entries[entry.which_sprite as usize];
        let (w, h) = (e.w as usize, e.h as usize);
        for &size in &entry.delta_sizes {
            let data = &dels[cursor..cursor + size as usize];
            cursor += size as usize;
            if size == 0 {
                continue;
            }
            sets += 1;
            let mut pos = 0usize;
            let (mut t_ok, mut p_ok) = (true, true);
            let mut rel = 0usize; // relative-offset cursor (tight space)
            let (mut rt_ok, mut rp_ok) = (true, true);
            let mut relp = 0usize; // relative-offset cursor (page space)
            while pos + 3 <= data.len() {
                let off = u16::from_le_bytes([data[pos], data[pos + 1]]) as usize;
                let len = data[pos + 2] as usize;
                pos += 3 + len;
                if off + len > w * h {
                    t_ok = false;
                }
                let (sx, sy) = (off % 256, off / 256);
                if sx + len > w || sy >= h {
                    p_ok = false;
                }
                rel += off;
                if rel + len > w * h {
                    rt_ok = false;
                }
                rel += len;
                relp += off;
                let (rx, ry) = (relp % 256, relp / 256);
                if rx + len > w || ry >= h {
                    rp_ok = false;
                }
                relp += len;
            }
            if pos == data.len() {
                exact += 1;
            }
            if t_ok {
                tight_ok += 1;
            }
            if p_ok {
                page_ok += 1;
            }
            if rt_ok {
                reltight_ok += 1;
            }
            if rp_ok {
                relpage_ok += 1;
            }
        }
    }
    println!(
        "sets={sets} exact_consumption={exact} tight_ok={tight_ok} page_ok={page_ok} reltight_ok={reltight_ok} relpage_ok={relpage_ok}"
    );
}
