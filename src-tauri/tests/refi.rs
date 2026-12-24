// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! REFI-QDA exchange: a project with everything in it, and published files from other programs.
use roxmltree::Document;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use themeloom_lib::core::anchor::Change;
use themeloom_lib::core::model::*;
use themeloom_lib::core::refi::*;
use themeloom_lib::db::{Store, edit_text, rows};

struct Temp(PathBuf);
impl Temp {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("themeloom-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(p.join("files")).unwrap();
        Self(p)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn id(n: u32) -> String {
    format!("{n:08x}-1111-4111-8111-111111111111")
}
const T: &str = "2026-03-01T09:30:00Z";

/// One of everything the app can store.
fn full() -> Whole {
    let mut w = Whole { project: Project { id: id(1), name: "Everything & more".into(), description: "Two\nlines <here>".into(), created: T.into(), modified: T.into(), user_id: id(2), sample: false }, ..Default::default() };
    w.users = vec![User { id: id(2), name: "Ida Brandt".into(), initials: "IB".into() }, User { id: id(3), name: "Tomás Rey".into(), initials: "TR".into() }];
    let code = |n: u32, name: &str, parent: Option<u32>, sort: f64| Code {
        id: id(n), name: name.into(), parent_id: parent.map(id), sort, colour: "#a8402f".into(), codable: true, created: T.into(), ..Default::default()
    };
    w.codes = vec![code(10, "Care \"at work\"", None, 0.0), code(11, "Pride", Some(10), 1.0), code(12, "Folder", None, 2.0)];
    w.codes[1].definition = "Feeling good about work.\n\nIt may be quiet.".into();
    w.codes[1].use_when = "someone shows it".into();
    w.codes[1].avoid_when = "it is about others".into();
    w.codes[1].key = Some("1".into());
    w.codes[2].codable = false;
    let text = "Ana: I 😀 fix things.\nBen: Zoë’s kettle\twas old.\n\nEnd 日本";
    let sources = [(20, "text"), (21, "image"), (22, "pdf"), (23, "audio"), (24, "video")];
    for (i, (n, kind)) in sources.iter().enumerate() {
        let file = match *kind { "image" => Some("png"), "pdf" => Some("pdf"), "audio" => Some("mp3"), "video" => Some("mp4"), _ => None };
        w.sources.push(Source {
            id: id(*n), kind: kind.to_string(), name: format!("Source {n}"), description: "About".into(), file: file.map(|e| format!("{}.{e}", id(*n))),
            created: T.into(), modified: T.into(), created_by: Some(id(2)), sort: i as f64, original_name: Some("x.txt".into()), ..Default::default()
        });
        w.bodies.insert(id(*n), SourceBody { text: Some(text.into()), ..Default::default() });
    }
    w.bodies.get_mut(&id(20)).unwrap().marks = vec![Mark { start: 0, end: 4, kind: "bold".into() }];
    for n in [23, 24] {
        w.bodies.get_mut(&id(n)).unwrap().sync = vec![Sync { id: id(200 + n), pos: 0, ms: 1000 }, Sync { id: id(210 + n), pos: 22, ms: 5000 }];
    }
    let sel = |n: u32, source: u32| Selection { id: id(n), source_id: id(source), created: T.into(), created_by: Some(id(3)), name: "n".into(), comment: "c & d".into(), ..Default::default() };
    w.selections = vec![
        Selection { start: Some(5), end: Some(8), ..sel(30, 20) },
        Selection { start: Some(7), end: Some(27), ..sel(31, 20) },
        Selection { x1: Some(1.0), y1: Some(2.0), x2: Some(30.0), y2: Some(40.0), ..sel(32, 21) },
        Selection { start: Some(0), end: Some(3), ..sel(33, 21) },
        Selection { page: Some(1), x1: Some(72.0), y1: Some(700.0), x2: Some(200.0), y2: Some(650.0), start: Some(0), end: Some(9), ..sel(34, 22) },
        Selection { start: Some(27), end: Some(33), ..sel(35, 23) },
        Selection { t1: Some(1200), t2: Some(2400), ..sel(36, 23) },
        Selection { t1: Some(0), t2: Some(99), ..sel(37, 24) },
    ];
    for (k, (s, c, u)) in [(30, 11, 2), (30, 10, 3), (31, 10, 2), (32, 11, 3), (33, 11, 2), (34, 10, 2), (35, 11, 2), (36, 10, 3), (37, 10, 2)].iter().enumerate() {
        w.codings.push(Coding { id: id(40 + k as u32), selection_id: id(*s), code_id: id(*c), user_id: Some(id(*u)), created: T.into(), example: k == 2 });
    }
    let t = |kind: &str, n: u32| Target { kind: kind.into(), id: id(n) };
    w.memos = vec![Memo {
        id: id(60), title: "On pride".into(), body: "First.\n\n  Second 😀 & <third>".into(), created: T.into(), modified: T.into(), created_by: Some(id(2)),
        links: vec![t("code", 11), t("source", 20), t("selection", 30), t("coding", 40), Target { kind: "project".into(), id: "project".into() }],
    }];
    w.cases = vec![Case { id: id(70), name: "Ana".into(), description: "Volunteer".into(), sort: 0.0 }];
    w.case_links = vec![
        CaseLink { id: id(71), case_id: id(70), source_id: id(20), selection_id: None },
        CaseLink { id: id(72), case_id: id(70), source_id: id(21), selection_id: Some(id(33)) },
    ];
    for (i, (kind, value)) in [("Text", "Baker & co"), ("Integer", "41"), ("Float", "2.5"), ("Boolean", "true"), ("Date", "2026-02-03"), ("DateTime", "2026-02-03T10:00:00")].iter().enumerate() {
        let n = 80 + i as u32;
        w.attributes.push(Attribute { id: id(n), name: format!("A {kind}"), kind: kind.to_string(), description: "d".into(), sort: i as f64 });
        w.values.push(Value { attribute_id: id(n), target_kind: "case".into(), target_id: id(70), value: value.to_string() });
    }
    w.values.push(Value { attribute_id: id(80), target_kind: "source".into(), target_id: id(20), value: "Kitchen".into() });
    w.sets = vec![
        Set { id: id(90), name: "Theme".into(), description: "x".into(), kind: "theme".into(), sort: 0.0, members: vec![t("code", 10), t("code", 11)] },
        Set { id: id(91), name: "Group".into(), description: String::new(), kind: "group".into(), sort: 1.0, members: vec![t("source", 20), t("source", 22)] },
    ];
    w.links = vec![Link { id: id(95), name: "leads to".into(), direction: "OneWay".into(), colour: Some("#112233".into()), origin: id(10), target: id(11) }];
    w.graphs = Some(format!("<Graphs><Graph guid=\"{}\" name=\"g\"><Vertex guid=\"{}\" firstX=\"1\" firstY=\"2\"/></Graph></Graphs>", id(96), id(97)));
    w
}

fn sorted(mut w: Whole) -> Whole {
    w.selections.sort_by(|a, b| a.id.cmp(&b.id));
    w.codings.sort_by(|a, b| a.id.cmp(&b.id));
    w.values.sort_by(|a, b| (&a.attribute_id, &a.target_id).cmp(&(&b.attribute_id, &b.target_id)));
    // Links between cases and sources have no GUID in the standard, nor has the project.
    w.case_links.iter_mut().for_each(|l| l.id.clear());
    w.memos.iter_mut().for_each(|m| m.links.sort_by(|a, b| (&a.kind, &a.id).cmp(&(&b.kind, &b.id))));
    w.codes.iter_mut().for_each(|c| c.created.clear());
    w.project.id.clear();
    w.project.modified.clear();
    w
}

fn put_files(w: &Whole, dir: &Path) {
    for s in &w.sources {
        if let Some(f) = &s.file {
            std::fs::write(dir.join("files").join(f), format!("bytes of {f}")).unwrap();
        }
    }
}

#[test]
fn everything_survives_a_round_trip() {
    let (a, b) = (Temp::new("full-a"), Temp::new("full-b"));
    let w = full();
    put_files(&w, &a.0);
    let file = a.0.join("p.qdpx");
    let report = write_project(&w, &a.0.join("files"), &file, |_| true).unwrap();
    assert_eq!(report.notes, Vec::<String>::new());
    let (back, report) = read_project(&file, &b.0.join("files")).unwrap();
    assert_eq!(report.codings, w.codings.len());
    let (x, y) = (sorted(w.clone()), sorted(back.clone()));
    assert_eq!(x.sources, y.sources);
    assert_eq!(x.bodies, y.bodies);
    assert_eq!(x.selections, y.selections);
    assert_eq!(x, y);
    for s in w.sources.iter().filter_map(|s| s.file.as_ref()) {
        assert_eq!(std::fs::read(a.0.join("files").join(s)).unwrap(), std::fs::read(b.0.join("files").join(s)).unwrap());
    }
    // Storage and undo keep all of it too.
    let mut store = Store::create(&b.0, &back).unwrap();
    assert_eq!(sorted(rows::load(&store.db, true).unwrap()), y);
    store
        .step("edit", |db| {
            edit_text(db, &id(20), &[Change { from: 0, to: 3, insert: "Participant".into() }])?;
            db.execute("DELETE FROM codes WHERE id = ?", [id(10)])?;
            db.execute("DELETE FROM sources WHERE id = ?", [id(22)])?;
            db.execute("DELETE FROM cases", [])?;
            Ok(())
        })
        .unwrap();
    let after = rows::load(&store.db, true).unwrap();
    assert_ne!(sorted(after.clone()), y);
    assert!(after.codings.is_empty() && after.sources.len() == 4 && after.values.len() == 1);
    store.undo().unwrap();
    assert_eq!(sorted(rows::load(&store.db, true).unwrap()), y);
    store.redo().unwrap();
    assert_eq!(sorted(rows::load(&store.db, true).unwrap()), sorted(after));
    store.undo().unwrap();
    assert_eq!(sorted(rows::load(&store.db, true).unwrap()), y);
    store.close();
    if let Ok(keep) = std::env::var("THEMELOOM_KEEP") {
        std::fs::copy(&file, Path::new(&keep).join("full.qdpx")).unwrap();
        std::fs::write(Path::new(&keep).join("full.qdc"), codebook_xml(&w)).unwrap();
    }
}

#[test]
fn codebook_round_trip() {
    let t = Temp::new("book");
    let w = full();
    let p = t.0.join("a.qdc");
    std::fs::write(&p, codebook_xml(&w)).unwrap();
    let (codes, sets) = read_codebook(&p).unwrap();
    assert_eq!(codes.len(), 3);
    assert_eq!((codes[1].definition.as_str(), codes[1].use_when.as_str(), codes[1].avoid_when.as_str()), ("Feeling good about work.\n\nIt may be quiet.", "someone shows it", "it is about others"));
    assert_eq!((codes[1].parent_id.clone(), codes[2].codable), (Some(id(10)), false));
    assert_eq!(sets[0].members.len(), 2);
    assert!(read_codebook(&t.0).is_err());
}

fn package(dir: &Path, qde: &str, files: &[(&str, &[u8])]) -> PathBuf {
    let p = dir.join("in.qdpx");
    let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
    let o = zip::write::SimpleFileOptions::default();
    z.start_file("My project.qde", o).unwrap();
    z.write_all(qde.as_bytes()).unwrap();
    for (n, b) in files {
        z.start_file(*n, o).unwrap();
        z.write_all(b).unwrap();
    }
    z.finish().unwrap();
    p
}

/// Programs differ in line breaks, byte order marks, GUID spelling and folder case.
#[test]
fn accepts_the_habits_of_other_programs() {
    let t = Temp::new("habits");
    let raw = "One\r\nTwo words here\r\nThree";
    let make = |a: usize, b: usize, name: &str| {
        format!(
            r##"<Project xmlns="urn:QDA-XML:project:1.0" name="x"><CodeBook><Codes><Code guid="{{AAAAAAAA-1111-4111-8111-111111111111}}" name="C" isCodable="1" color="#abc"/></Codes></CodeBook>
            <Sources><TextSource guid="BBBBBBBB-1111-4111-8111-111111111111" name="T" plainTextPath="internal://A.TXT">
            <PlainTextSelection guid="cccccccc-1111-4111-8111-111111111111" name="{name}" startPosition="{a}" endPosition="{b}"><Coding guid="dddddddd-1111-4111-8111-111111111111"><CodeRef targetGUID="aaaaaaaa-1111-4111-8111-111111111111"/></Coding>
            <Coding guid="d2dddddd-1111-4111-8111-111111111111"><CodeRef targetGUID="eeeeeeee-1111-4111-8111-111111111111"/></Coding></PlainTextSelection>
            <PlainTextSelection guid="c2cccccc-1111-4111-8111-111111111111" startPosition="900" endPosition="910"/>
            </TextSource></Sources></Project>"##
        )
    };
    let bom: Vec<u8> = [b"\xef\xbb\xbf".as_slice(), raw.as_bytes()].concat();
    for (a, b, name) in [(5, 14, "Two words"), (4, 13, "Two words"), (5, 14, "")] {
        let p = package(&t.0, &make(a, b, name), &[("Sources/a.txt", &bom)]);
        let (w, r) = read_project(&p, &t.0.join("files")).unwrap();
        assert_eq!(w.bodies[&w.sources[0].id].text.as_deref(), Some("One\nTwo words here\nThree"));
        assert_eq!((w.selections[0].start, w.selections[0].end), (Some(4), Some(13)), "{a}..{b} {name}");
        assert_eq!((w.codings.len(), w.codes[0].colour.as_str()), (1, "#aabbcc"));
        assert_eq!(r.notes.len(), 2, "{:?}", r.notes);
        assert_eq!(w.users.len(), 1);
    }
    for bad in ["", "<Project", "<Other/>"] {
        assert!(read_project(&package(&t.0, bad, &[]), &t.0.join("files")).is_err());
    }
}

/// Every passage in every published file must cover the same words after import, and again
/// after export and a second import. The expected words come straight from the package.
/// Files come from strangers. They must not write outside the project, blow up or stop the app.
#[test]
fn hostile_packages_do_no_harm() {
    let t = Temp::new("hostile");
    let ns = "urn:QDA-XML:project:1.0";
    let qde = format!(
        r#"<Project name="x" xmlns="{ns}"><Users><User guid="{u}" name="U"/></Users><Sources>
        <PictureSource guid="{a}" name="up" path="internal://../../../evil.png"/>
        <PictureSource guid="../../{b}" name="id" path="internal://ok.png"/>
        <PictureSource guid="{c}" name="abs" path="C:\\Windows\\win.ini" currentPath="C:\\Windows\\win.ini"/>
        <TextSource guid="{d}" name="far" plainTextPath="internal://t.txt"><PlainTextSelection guid="{e}" name="" startPosition="-5" endPosition="999999999999"/></TextSource>
        </Sources></Project>"#,
        u = id(1), a = id(2), b = id(3), c = id(4), d = id(5), e = id(6)
    );
    let file = package(&t.0, &qde, &[("../../../evil.png", b"x"), ("sources/ok.png", b"y"), ("sources/t.txt", b"short")]);
    let (w, _) = read_project(&file, &t.0.join("files")).unwrap();
    for s in &w.sources {
        if let Some(f) = &s.file {
            assert!(!f.contains(['/', '\\', ':']) && !f.contains(".."), "{f}");
        }
        assert!(uuid::Uuid::parse_str(&s.id).is_ok());
    }
    assert!(w.selections.iter().all(|s| s.text().is_none_or(|(a, b)| a <= b && b <= 5)));
    let outside = t.0.parent().unwrap().join("evil.png");
    assert!(!outside.exists() && !t.0.join("evil.png").exists());

    let laughs = format!(r#"<?xml version="1.0"?><!DOCTYPE x [<!ENTITY a "aaaaaaaaaa"><!ENTITY b "&a;&a;&a;&a;">]><Project name="&b;" xmlns="{ns}"/>"#);
    let secret = format!(r#"<?xml version="1.0"?><!DOCTYPE x [<!ENTITY a SYSTEM "file:///C:/Windows/win.ini">]><Project name="&a;" xmlns="{ns}"/>"#);
    for bad in [laughs.as_str(), secret.as_str(), "", "<Project", "\0\0\0"] {
        let f = package(&t.0, bad, &[]);
        assert!(read_project(&f, &t.0.join("files")).is_err(), "{bad}");
    }
    // Hundreds of codes inside each other must not exhaust the stack.
    let deep = |n: usize| {
        let open: String = (0..n).map(|i| format!(r#"<Code guid="{}" name="c" isCodable="true">"#, id(100 + i as u32))).collect();
        format!(r#"<Project name="deep" xmlns="{ns}"><CodeBook><Codes>{open}{}</Codes></CodeBook></Project>"#, "</Code>".repeat(n))
    };
    assert_eq!(read_project(&package(&t.0, &deep(150), &[]), &t.0.join("files")).unwrap().0.codes.len(), 150);
    assert!(read_project(&package(&t.0, &deep(20_000), &[]), &t.0.join("files")).is_err());
}

#[test]
fn published_files_keep_every_passage() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.fixtures/qdpx");
    let Ok(list) = std::fs::read_dir(&dir) else { return };
    let mut files: Vec<PathBuf> = list.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "qdpx")).collect();
    files.sort();
    let keep = std::env::var("THEMELOOM_KEEP").ok();
    std::thread::scope(|s| {
        let runs: Vec<_> = files.iter().map(|f| s.spawn(|| (f.file_stem().unwrap().to_string_lossy().into_owned(), one(f, keep.as_deref())))).collect();
        for r in runs {
            let (name, line) = r.join().unwrap();
            println!("{name}: {line}");
        }
    });
}

fn one(file: &Path, keep: Option<&str>) -> String {
    let stem = file.file_stem().unwrap().to_string_lossy().into_owned();
    let (t, t2) = (Temp::new(&format!("pub-{stem}")), Temp::new(&format!("pub2-{stem}")));
    let mut zip = zip::ZipArchive::new(std::fs::File::open(file).unwrap()).unwrap();
    let names: Vec<String> = zip.file_names().map(|n| n.unwrap().into_owned()).collect();
    let mut get = |name: &str| {
        let real = names.iter().find(|n| n.eq_ignore_ascii_case(name)).unwrap_or_else(|| panic!("{name}"));
        let mut b = vec![];
        zip.by_name(real).unwrap().read_to_end(&mut b).unwrap();
        String::from_utf8(b).unwrap()
    };
    let qde = get(names.iter().find(|n| n.ends_with(".qde")).unwrap());
    let doc = Document::parse(&qde).unwrap();
    let mut want: HashMap<String, String> = HashMap::new();
    let mut codings = std::collections::HashSet::new();
    for n in doc.descendants() {
        if n.tag_name().name() == "Coding" && !n.ancestors().any(|a| a.tag_name().name() == "Note") {
            codings.insert(n.attribute("guid").unwrap().to_lowercase());
        }
        let Some(p) = n.attribute("plainTextPath").and_then(|p| p.strip_prefix("internal://")) else { continue };
        let kids: Vec<_> = n.children().filter(|c| c.tag_name().name() == "PlainTextSelection").collect();
        if kids.is_empty() {
            continue;
        }
        let raw: Vec<char> = get(&format!("sources/{p}")).chars().collect();
        for s in kids {
            let at = |a: &str| s.attribute(a).unwrap().parse::<usize>().unwrap();
            let words: String = raw[at("startPosition")..at("endPosition")].iter().collect();
            // An end between the two characters of a line break stops before the break.
            want.insert(s.attribute("guid").unwrap().to_lowercase(), words.replace("\r\n", "\n").trim_end_matches('\r').to_string());
        }
    }
    let check = |w: &Whole, r: &Report| {
        let mut seen = 0;
        for s in w.selections.iter().filter(|s| s.start.is_some()) {
            let text = w.bodies[&s.source_id].text.as_ref().unwrap();
            let (a, b) = s.text().unwrap();
            let got: String = text.chars().skip(a).take(b - a).collect();
            assert_eq!(Some(&got), want.get(&s.id), "{stem} {}", s.id);
            seen += 1;
        }
        assert_eq!(seen, want.len(), "{stem}: {:?}", r.notes);
        assert_eq!(w.codings.len(), codings.len(), "{stem}: {:?}", r.notes);
    };
    let (w, r) = read_project(file, &t.0.join("files")).unwrap();
    check(&w, &r);
    let out = t.0.join("out.qdpx");
    write_project(&w, &t.0.join("files"), &out, |_| true).unwrap();
    let (again, r2) = read_project(&out, &t2.0.join("files")).unwrap();
    check(&again, &r2);
    let (x, y) = (sorted(w), sorted(again));
    assert_eq!(x.codes, y.codes);
    assert_eq!(x.selections, y.selections);
    assert_eq!((x.sets, x.links, x.cases, x.values, x.graphs), (y.sets, y.links, y.cases, y.values, y.graphs));
    if let Some(k) = keep {
        std::fs::copy(&out, Path::new(k).join(format!("{stem}.qdpx"))).unwrap();
    }
    format!("{} · {} passages, {} codings, {} codes · {:?}", r.origin, want.len(), r.codings, r.codes, r.notes)
}
