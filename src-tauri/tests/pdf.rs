// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Published PDF coding: the area marked by another program must hold the words it quotes.
use std::path::Path;
use themeloom_lib::core::readers::pdf::{LIBRARY, Pdf, align};
use themeloom_lib::core::refi::read_project;

#[test]
fn areas_from_atlas_hold_their_words() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let file = root.join("../.fixtures/qdpx/14010758.qdpx");
    if !file.exists() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("themeloom-pdf-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("files")).unwrap();
    let (w, _) = read_project(&file, &dir.join("files")).unwrap();
    let pdf = Pdf::start(root.join("resources/pdfium").join(LIBRARY));
    let (mut good, mut all, mut before, mut after) = (0, 0, 0, 0);
    for s in w.sources.iter().filter(|s| s.kind == "pdf").take(12) {
        let t = pdf.read(&dir.join("files").join(s.file.as_ref().unwrap())).unwrap();
        let have = w.bodies[&s.id].text.as_ref().unwrap();
        let map = align(&t.text, have);
        let known = map.iter().flatten().count();
        let solid = have.chars().filter(|c| !c.is_whitespace()).count();
        println!("{} pages {} aligned {known}/{solid}", s.name, t.pages.len());
        for x in w.selections.iter().filter(|x| x.source_id == s.id) {
            let (Some((a, b)), Some((page, x1, y1, x2, y2))) = (x.text(), x.region()) else { continue };
            // Boxes of the quoted words that lie inside the area when it is put on page `p`.
            let share = |p: i64| {
                let boxes: Vec<_> = map[a..b].iter().flatten().map(|i| *i as usize).collect();
                let Some(pg) = t.pages.iter().find(|q| q.page == p) else { return 0.0 };
                let inside = boxes
                    .iter()
                    .filter(|i| (pg.start as usize..pg.end as usize).contains(*i))
                    .filter(|i| {
                        let c = t.boxes[**i];
                        let (cx, cy) = (f64::from(c[0] + c[2]) / 2.0, f64::from(c[1] + c[3]) / 2.0);
                        cx >= x1 - 3.0 && cx <= x2 + 3.0 && cy >= y1 - 3.0 && cy <= y2 + 3.0
                    })
                    .count();
                inside as f64 / boxes.len().max(1) as f64
            };
            all += 1;
            good += usize::from(share(page) > 0.6);
            before += usize::from(share(page - 1) > 0.6);
            after += usize::from(share(page + 1) > 0.6);
        }
    }
    println!("{good} of {all} on the page given; {before} one before; {after} one after");
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(all > 20 && good * 10 >= all * 7);
}
