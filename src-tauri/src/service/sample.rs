// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! The sample study. Every person, place and word in it is invented. The interviews carry
//! their coding inside the text as short tags, so text and coding cannot drift apart.
use super::{App, Job};
use crate::core::model::*;
use crate::core::refi::count;
use crate::error::Result;
use std::collections::HashMap;

/// Tag, heading (0 to 4), name, dye, definition, use when, do not use when.
type Row = (&'static str, usize, &'static str, usize, &'static str, &'static str, &'static str);

const HEADINGS: [(&str, usize, &str); 5] = [
    ("Work of the hands", 0, "What people learn, feel and lose while repairing."),
    ("Being together", 5, "What the café does for people besides repairing."),
    ("Against waste", 1, "Why things are kept, and what people think of throwing them away."),
    ("Keeping it running", 2, "What it takes for the café to exist next year."),
    ("Passing it on", 7, "How skill and the right to repair move from one person to another."),
];

const CODES: [Row; 23] = [
    ("sk", 0, "Learning by doing", 0, "Skill gained by handling the thing itself, not from explanation.", "someone describes how they came to know something with their hands", "a skill is only mentioned"),
    ("pt", 0, "Patience", 12, "Slowness as something chosen, learned or noticed.", "time is given to a person or a thing on purpose", "someone simply waits in the queue"),
    ("pd", 0, "Pride in a repair", 4, "Feeling good about having made something work or last.", "", "the pride is about other people's praise"),
    ("fr", 0, "First repair", 4, "The first time a person repairs something themselves.", "", ""),
    ("fl", 0, "Failure as part of it", 13, "Things that cannot be saved, and what people do with that.", "", ""),
    ("bl", 1, "Belonging", 5, "Signs that a person has a place here.", "a place, a role or an object marks someone as part of the group", "friendliness without any lasting place"),
    ("tk", 1, "Talk over tools", 15, "Conversation that happens because hands and eyes are busy.", "", ""),
    ("ln", 1, "Loneliness eased", 8, "Being alone outside the café, and what changes inside it.", "a person speaks of being alone, or of company as the reason to come", "people only sit together (see Talk over tools)"),
    ("ct", 1, "Friction", 11, "Disagreement, silence and small wars within the group.", "", "a visitor is rude (see Who counts as a repairer)"),
    ("ws", 2, "Anger at waste", 6, "Strong feeling about things being thrown away.", "", ""),
    ("dz", 2, "Designed to break", 1, "Products made so that they cannot be opened or repaired.", "", ""),
    ("mm", 2, "Things with memories", 10, "Objects kept because of a person or a time.", "the value lies in who owned it", ""),
    ("iv", 2, "“It still had a voice”", 10, "In the words of Marta. A repaired object brings back a person.", "", ""),
    ("mn", 2, "Saving money", 3, "Repair because buying new is too expensive.", "", ""),
    ("bo", 3, "Tiredness", 13, "Volunteers worn out by the work or by being needed.", "", ""),
    ("rc", 3, "Finding helpers", 2, "Attracting, keeping and replacing volunteers.", "", ""),
    ("sp", 3, "Space and rent", 14, "The cellar, the library, and what a room allows.", "", ""),
    ("tl", 3, "Tools and parts", 3, "Equipment, parts and who pays for them.", "", ""),
    ("rl", 3, "Rules and liability", 8, "Insurance, forms, and the café's own rules.", "", ""),
    ("te", 4, "Teaching others", 7, "Letting someone else do it, on purpose.", "a repairer holds back so that the owner acts", "a repairer explains at length (see Friction)"),
    ("ch", 4, "Children at the table", 9, "What children do at the café.", "", ""),
    ("ro", 4, "Who counts as a repairer", 7, "Assumptions about gender, age and trade.", "", ""),
    ("zz", 4, "To discuss", 13, "Passages the two coders want to look at together.", "", ""),
];

struct Person {
    name: &'static str,
    about: &'static str,
    /// Age, role, occupation, years at the café, lives alone, day of the interview.
    facts: [&'static str; 6],
}

const PEOPLE: [Person; 6] = [
    Person { name: "Marta", about: "Repairs textiles. Came with her husband's radio.", facts: ["71", "Volunteer", "Retired nurse", "4", "true", "2026-02-17"] },
    Person { name: "Joris", about: "Founder. Keeps the book of repairs.", facts: ["68", "Volunteer", "Retired tram mechanic", "11", "false", "2026-02-19"] },
    Person { name: "Samira", about: "Repairs phones and laptops while writing her thesis.", facts: ["24", "Volunteer", "Student", "2", "true", "2026-02-24"] },
    Person { name: "Anneke", about: "Keeps the books and the keys.", facts: ["63", "Organiser", "School secretary", "9", "false", "2026-03-03"] },
    Person { name: "Dirk", about: "First visit, with his mother's bread machine.", facts: ["61", "Visitor", "Former refuse driver", "0", "true", "2026-03-14"] },
    Person { name: "Leila", about: "Brings her son Milan, who is nine.", facts: ["38", "Visitor", "Pharmacy assistant", "2", "false", "2026-03-21"] },
];

const DAY: &str = "2026-03-28T10:00:00Z";

/// A stretch coded in the marked-up text: tag, whether the second coder made it, start, end.
type Span = (String, bool, i64, i64);

/// Splits marked-up text into plain text and coded stretches.
fn unpack(raw: &str) -> (String, Vec<Span>) {
    let mut text = String::new();
    let mut at = 0i64;
    let mut open: Vec<(&str, i64)> = vec![];
    let mut out = vec![];
    let raw = raw.replace("\r\n", "\n");
    let mut rest = raw.trim_end();
    while let Some(i) = rest.find('<') {
        let end = rest[i..].find('>').map_or(rest.len(), |e| i + e);
        text.push_str(&rest[..i]);
        at += rest[..i].chars().count() as i64;
        let tag = &rest[i + 1..end];
        if let Some(t) = tag.strip_prefix('/') {
            if let Some(k) = open.iter().rposition(|o| o.0 == t) {
                let (_, start) = open.remove(k);
                let second = t.ends_with('2');
                // Passages end with their last word, not with the space after it.
                let tail = text.chars().rev().take_while(|c| c.is_whitespace()).count() as i64;
                out.push((t.trim_end_matches(['0', '2']).to_string(), second, start, at - tail));
            }
        } else {
            open.push((tag, at));
        }
        rest = rest.get(end + 1..).unwrap_or("");
    }
    text.push_str(rest);
    out.sort_by_key(|s| (s.2, -s.3));
    (text, out)
}

fn target(kind: &str, id: &str) -> Target {
    Target { kind: kind.into(), id: id.into() }
}

struct Sample {
    w: Whole,
    codes: HashMap<&'static str, String>,
    coders: [String; 2],
}

impl Sample {
    fn code(&mut self, place: Selection, tag: &str, second: bool) -> String {
        let user = &self.coders[usize::from(second)];
        let same = |s: &&Selection| s.source_id == place.source_id && s.text() == place.text() && s.region() == place.region() && s.time() == place.time();
        let id = match self.w.selections.iter().find(same) {
            Some(s) => s.id.clone(),
            None => {
                let id = new_id();
                self.w.selections.push(Selection { id: id.clone(), created: DAY.into(), created_by: Some(user.clone()), ..place });
                id
            }
        };
        if let Some(code) = self.codes.get(tag) {
            self.w.codings.push(Coding { id: new_id(), selection_id: id.clone(), code_id: code.clone(), user_id: Some(user.clone()), created: DAY.into(), example: false });
        }
        id
    }

    fn source(&mut self, kind: &str, name: &str, about: &str, body: SourceBody) -> String {
        let id = new_id();
        let sort = self.w.sources.len() as f64;
        self.w.sources.push(Source { id: id.clone(), kind: kind.into(), name: name.into(), description: about.into(), created: DAY.into(), modified: DAY.into(), created_by: Some(self.coders[0].clone()), sort, ..Default::default() });
        self.w.bodies.insert(id.clone(), body);
        id
    }

    /// A text with its tags. Speaker names become bold.
    fn text(&mut self, kind: &str, name: &str, about: &str, raw: &str) -> String {
        let (text, spans) = unpack(raw);
        let marks = crate::core::search::turns(&text).into_iter().map(|(n, a, _)| Mark { start: a as i64, end: (a + n.chars().count() + 1) as i64, kind: "bold".into() }).collect();
        let id = self.source(kind, name, about, SourceBody { text: Some(text), marks, ..Default::default() });
        for (tag, second, start, end) in spans {
            self.code(Selection { source_id: id.clone(), start: Some(start), end: Some(end), ..Default::default() }, &tag, second);
        }
        id
    }

    /// The first passage of a source that starts with these words.
    fn find(&self, source: &str, words: &str) -> Option<String> {
        let text = self.w.bodies.get(source)?.text.as_ref()?;
        let at = text.chars().count().checked_sub(text.split_once(words)?.1.chars().count() + words.chars().count())? as i64;
        self.w.selections.iter().find(|s| s.source_id == source && s.start == Some(at)).map(|s| s.id.clone())
    }

    fn memo(&mut self, title: &str, body: &str, links: Vec<Target>) {
        self.w.memos.push(Memo { id: new_id(), title: title.into(), body: body.into(), created: DAY.into(), modified: DAY.into(), created_by: Some(self.coders[0].clone()), links });
    }
}

fn build() -> (Whole, Vec<(String, &'static [u8])>) {
    let users = [("Ida Brandt", "IB"), ("Tomás Rey", "TR")].map(|(name, initials)| User { id: new_id(), name: name.into(), initials: initials.into() });
    let coders = [users[0].id.clone(), users[1].id.clone()];
    let mut s = Sample {
        w: Whole {
            project: Project {
                id: new_id(),
                name: "Linden Street Repair Café".into(),
                description: "Sample study. Why do people repair together? Six invented interviews, field notes, a plan and a handbook.".into(),
                created: DAY.into(),
                modified: now(),
                user_id: coders[0].clone(),
                sample: true,
            },
            users: users.to_vec(),
            ..Default::default()
        },
        codes: HashMap::new(),
        coders,
    };

    let heads: Vec<String> = HEADINGS.iter().map(|_| new_id()).collect();
    for (i, (name, dye, about)) in HEADINGS.iter().enumerate() {
        s.w.codes.push(Code { id: heads[i].clone(), sort: i as f64, name: name.to_string(), colour: DYES[*dye].1.into(), definition: about.to_string(), codable: false, created: DAY.into(), ..Default::default() });
    }
    for (i, (tag, head, name, dye, definition, use_when, avoid_when)) in CODES.iter().enumerate() {
        let id = new_id();
        // "First repair" is a kind of pride, and Marta's words are a kind of memory.
        let parent = match *tag {
            "fr" => s.codes.get("pd").cloned(),
            "iv" => s.codes.get("mm").cloned(),
            _ => Some(heads[*head].clone()),
        };
        let key = ["sk", "pt", "pd", "bl", "tk", "ws", "bo", "rc", "te"].iter().position(|k| k == tag).map(|k| (k + 1).to_string());
        s.w.codes.push(Code {
            id: id.clone(), parent_id: parent, sort: i as f64, name: name.to_string(), colour: DYES[*dye].1.into(), definition: definition.to_string(),
            use_when: use_when.to_string(), avoid_when: avoid_when.to_string(), codable: true, key, created: DAY.into(),
        });
        s.codes.insert(tag, id);
    }

    let mut files: Vec<(String, &'static [u8])> = vec![];
    let texts = [
        ("Interview 1 Marta", include_str!("../../resources/sample/marta.txt")),
        ("Interview 2 Joris", include_str!("../../resources/sample/joris.txt")),
        ("Interview 3 Samira", include_str!("../../resources/sample/samira.txt")),
        ("Interview 4 Anneke", include_str!("../../resources/sample/anneke.txt")),
        ("Interview 5 Dirk", include_str!("../../resources/sample/dirk.txt")),
    ];
    let mut ids: Vec<String> = texts.iter().map(|(n, t)| s.text("text", n, "", t)).collect();

    let leila = s.text("audio", "Interview 6 Leila", "Recorded at the café. Read by computer voices.", include_str!("../../resources/sample/leila.txt"));
    let times: Vec<i64> = serde_json::from_str(include_str!("../../resources/sample/leila-times.json")).unwrap_or_default();
    if let Some(b) = s.w.bodies.get_mut(&leila) {
        let starts = std::iter::once(0).chain(b.text.iter().flat_map(|t| t.chars().enumerate().filter(|(_, c)| *c == '\n').map(|(i, _)| i as i64 + 1)));
        b.sync = starts.zip(times).map(|(pos, ms)| Sync { id: new_id(), pos, ms }).collect();
    }
    ids.push(leila.clone());
    let notes = s.text("text", "Field notes 14 March", "Written during and after a Saturday at the café.", include_str!("../../resources/sample/notes.txt"));
    let plan = s.source("image", "Floor plan", "Drawn from memory on 14 March.", SourceBody::default());
    let book = s.source("pdf", "Handbook for volunteers", "Fourth edition, two pages.", SourceBody::default());
    for (id, ext, bytes) in [
        (&leila, "mp3", &include_bytes!("../../resources/sample/leila.mp3")[..]),
        (&plan, "png", &include_bytes!("../../resources/sample/floor-plan.png")[..]),
        (&book, "pdf", &include_bytes!("../../resources/sample/handbook.pdf")[..]),
    ] {
        let name = format!("{id}.{ext}");
        if let Some(x) = s.w.sources.iter_mut().find(|x| x.id == *id) {
            (x.file, x.original_name) = (Some(name.clone()), Some(format!("{}.{ext}", x.name)));
        }
        files.push((name, bytes));
    }
    let area = |x1: f64, y1: f64, x2: f64, y2: f64| Selection { source_id: plan.clone(), x1: Some(x1), y1: Some(y1), x2: Some(x2), y2: Some(y2), ..Default::default() };
    let hooks = s.code(area(62.0, 100.0, 232.0, 180.0), "bl", false);
    s.code(area(896.0, 398.0, 1114.0, 582.0), "ch", false);
    s.code(area(940.0, 640.0, 1140.0, 750.0), "tl", false);
    s.code(area(62.0, 630.0, 410.0, 750.0), "bo", false);
    if let Some(x) = s.w.selections.iter_mut().find(|x| x.id == hooks) {
        x.comment = "Eleven names, two empty hooks. Compare Marta: “I have a hook with my name on it.”".into();
    }

    // Cases with their attributes.
    let attributes = [("Age", "Integer", "Age at the time of the interview"), ("Role", "Text", "Volunteer, organiser or visitor"), ("Occupation", "Text", ""), ("Years at the café", "Integer", ""), ("Lives alone", "Boolean", ""), ("Interviewed on", "Date", "")];
    for (i, (name, kind, about)) in attributes.iter().enumerate() {
        s.w.attributes.push(Attribute { id: new_id(), name: name.to_string(), kind: kind.to_string(), description: about.to_string(), sort: i as f64 });
    }
    for (i, p) in PEOPLE.iter().enumerate() {
        let case = new_id();
        s.w.cases.push(Case { id: case.clone(), name: p.name.into(), description: p.about.into(), sort: i as f64 });
        s.w.case_links.push(CaseLink { id: new_id(), case_id: case.clone(), source_id: ids[i].clone(), selection_id: None });
        for (a, v) in s.w.attributes.iter().zip(p.facts) {
            s.w.values.push(Value { attribute_id: a.id.clone(), target_kind: "case".into(), target_id: case.clone(), value: v.into() });
        }
    }

    // Themes: what the analysis has gathered so far. They cut across the headings on purpose.
    let themes: [(&str, &str, &[&str]); 4] = [
        ("The repair is an excuse", "People come with an object and stay for the company that the object makes possible.", &["bl", "tk", "ln", "mm", "iv"]),
        ("Slowness is the skill", "What experienced volunteers learn is not repairing but holding back.", &["pt", "te", "sk", "fr", "fl"]),
        ("Ownership means opening", "Anger is not about money but about being locked out of one's own things.", &["dz", "ws"]),
        ("Held up by a few", "The café depends on people who are tired, and it finds new ones only by giving them something to do.", &["bo", "rc", "sp", "rl", "tl"]),
    ];
    for (i, (name, about, codes)) in themes.iter().enumerate() {
        let members = codes.iter().filter_map(|c| s.codes.get(c)).map(|c| target("code", c)).collect();
        s.w.sets.push(Set { id: new_id(), name: name.to_string(), description: about.to_string(), kind: "theme".into(), sort: i as f64, members });
    }
    let interviews = ids.iter().map(|i| target("source", i)).collect();
    s.w.sets.push(Set { id: new_id(), name: "Interviews".into(), description: String::new(), kind: "group".into(), sort: 4.0, members: interviews });
    s.w.sets.push(Set { id: new_id(), name: "Observation".into(), description: String::new(), kind: "group".into(), sort: 5.0, members: vec![target("source", &notes), target("source", &plan), target("source", &book)] });

    // Memos.
    let code = |s: &Sample, t: &str| target("code", s.codes.get(t).map_or("", String::as_str));
    let excuse = s.find(&ids[0], "It is most of why I stay.");
    let hook = s.find(&ids[0], "I have a hook");
    let sign = s.find(&ids[3], "Then Marta changed the sign");
    let passage = |x: Option<String>| x.map(|x| target("selection", &x));
    let links = [Some(code(&s, "tk")), Some(code(&s, "ln")), passage(excuse)].into_iter().flatten().collect();
    s.memo(
        "The zips are an excuse",
        "Marta says it outright, but Dirk says it too: he talks about his mother only because another man is holding the machine.\n\nThe object gives people a reason to sit next to each other without having to account for themselves. Samira puts it best: “I am there because the thing is broken.”\n\nCheck whether this also holds for the organisers. Anneke hardly talks about company at all.",
        links,
    );
    let links = [Some(code(&s, "rc")), Some(code(&s, "te")), passage(sign)].into_iter().flatten().collect();
    s.memo(
        "Ask for the screwdriver, not the skill",
        "The change of the market sign and the way of teaching at the tables are the same move. Never ask whether people can. Give them something to hold.\n\nPossible title for chapter 4.",
        links,
    );
    let links = [Some(code(&s, "bl")), passage(hook), Some(target("selection", &hooks))].into_iter().flatten().collect();
    s.memo("Hooks", "Belonging is always told through an object: a hook, a chair, a mug, a key made of chocolate, a van.", links);
    s.memo("Agreement with Tomás", "Tomás coded interviews 1 and 2 on his own. We agree on tiredness and waste, less on friction. He codes only open conflict, I also code silence.\n\nDecide before coding the rest.", vec![target("project", "project"), code(&s, "ct")]);

    // One typical quote for each code, the longest one Ida found.
    let ida = s.coders[0].clone();
    let length: HashMap<&str, i64> = s.w.selections.iter().filter_map(|x| Some((x.id.as_str(), x.end? - x.start?))).collect();
    let mut best: HashMap<String, (i64, usize)> = HashMap::new();
    for (i, c) in s.w.codings.iter().enumerate().filter(|(_, c)| c.user_id.as_ref() == Some(&ida)) {
        let n = length.get(c.selection_id.as_str()).copied().unwrap_or(0);
        let e = best.entry(c.code_id.clone()).or_insert((n, i));
        if n > e.0 {
            *e = (n, i);
        }
    }
    for (_, i) in best.into_values() {
        s.w.codings[i].example = true;
    }
    tell(&mut s, &ids);
    (s.w, files)
}

/// Finding, what it rests on, what the researcher makes of it, then source, first words, weight and note.
type Claim = (&'static str, &'static [&'static str], &'static str, &'static [(usize, &'static str, &'static str, &'static str)]);
const CLAIMS: [Claim; 3] = [
    (
        "People come with a broken thing and stay for the company",
        &["ln", "tk"],
        "The object is a reason to sit beside somebody without having to say why. It works for volunteers and for visitors, and nobody plans it.\n\nSamira is the test. She came because she had no money, and her reason for staying is still the same as Marta's.",
        &[
            (0, "It is most of why I stay.", "for", "The clearest statement. She adds that she would never say it at the general meeting."),
            (2, "In the cellar I do not have to explain", "for", ""),
            (4, "I have it in my calendar.", "for", "A first visit, so this is hope and not habit."),
            (4, "I have never told anybody that.", "for", ""),
            (5, "I thought I would wait outside", "for", ""),
            (2, "I had no money, that is how.", "against", "Need brought her, not loneliness. It explains the first visit but not the second."),
        ],
    ),
    (
        "Experienced volunteers teach by holding back",
        &["te"],
        "Slowness is the skill they are proud of last. All of them describe having been faster once.",
        &[
            (0, "I started with doing it for people.", "for", ""),
            (1, "Here, if I am fast", "for", "Best quote for the chapter."),
            (0, "And when somebody new does come", "against", "Some men still explain at length. Holding back is a rule because it is not everyone's habit."),
        ],
    ),
    (
        "The café is held up by a few tired people",
        &["bo", "rc"],
        "",
        &[
            (0, "December was hard.", "for", ""),
            (1, "I am tired in a way that sleep does not fix.", "for", ""),
            (2, "If it was a team of four", "for", ""),
            (3, "Then Marta changed the sign", "against", "Six people in one morning. New helpers can be found when the question is right."),
        ],
    ),
];

/// Findings, and a believable record of how the codebook grew.
fn tell(s: &mut Sample, ids: &[String]) {
    let ida = s.w.users[0].name.clone();
    let at = |d: &str, t: &str| format!("2026-{d}T{t}:00Z");
    // Interviews were coded two days after they were held.
    let days = ["02-19", "02-21", "02-26", "03-05", "03-16", "03-23"];
    let day: HashMap<String, String> = ids.iter().zip(days).map(|(i, d)| (i.clone(), at(d, "13:20"))).collect();
    let place: HashMap<String, String> = s.w.selections.iter().map(|x| (x.id.clone(), x.source_id.clone())).collect();
    for x in &mut s.w.selections {
        if let Some(d) = day.get(&x.source_id) {
            x.created = d.clone();
        }
    }
    for c in &mut s.w.codings {
        if let Some(d) = place.get(&c.selection_id).and_then(|p| day.get(p)) {
            c.created = d.clone();
        }
    }
    for c in &mut s.w.codes {
        c.created = at("02-10", "09:00");
    }
    let id = |s: &Sample, t: &str| s.codes.get(t).cloned().unwrap_or_default();
    let entry = |when: String, kind: &str, what: &str, was: &str, now: &str, reason: &str, about: Vec<String>| Entry {
        at: when, user: ida.clone(), kind: kind.into(), what: what.into(), was: was.into(), now: now.into(), reason: reason.into(), about, ..Default::default()
    };
    let (ln, pt, te, ct, ro) = (id(s, "ln"), id(s, "pt"), id(s, "te"), id(s, "ct"), id(s, "ro"));
    let mut log = vec![
        entry(at("02-10", "09:00"), "code", "Made 24 codes under five headings after a first reading of two interviews.", "", "", "", s.w.codes.iter().map(|c| c.id.clone()).collect::<Vec<_>>().into_iter().take(1).collect()),
        entry(at("02-24", "10:15"), "code", "Renamed the code “Slowness” to “Patience”.", "", "", "Slowness sounds like a fault. Marta and Joris both describe something they chose.", vec![pt]),
        entry(at("03-06", "16:40"), "code", "Merged “Lonely at home” and “Company” into “Loneliness eased”. N quotes moved.", "", "", "Nobody talks about one without the other. Two codes split single sentences.", vec![new_id(), new_id(), ln.clone()]),
        entry(at("03-09", "11:05"), "code", "Changed the definition of “Teaching others”.", "Showing someone how a repair is done.", "Letting someone else do it, on purpose.", "Tomás and I coded it differently in interview 1. The point is who holds the screwdriver.", vec![te]),
        entry(at("03-17", "14:30"), "code", "Split the code “Friction”: N quotes moved to “Who counts as a repairer”.", "", "", "A visitor who asks for the repair man is not a quarrel within the group.", vec![ct, ro.clone()]),
    ];
    for (code, was, until) in [(ln, "Lonely at home", at("03-06", "16:40")), (ro, "Friction", at("03-17", "14:30"))] {
        let before = s.w.earlier.len();
        for c in s.w.codings.iter().filter(|c| c.code_id == code && c.created < until) {
            s.w.earlier.push(Earlier { coding_id: c.id.clone(), at: until.clone(), user: ida.clone(), was: was.into() });
        }
        // The record states the number that is really there.
        let n = count(s.w.earlier.len() - before, "quote", "quotes");
        for e in log.iter_mut().filter(|e| e.at == until) {
            e.what = e.what.replace("N quotes", &n);
        }
    }
    for (i, t) in s.w.sets.iter().filter(|t| t.kind == "theme").enumerate() {
        log.push(entry(at("03-25", &format!("09:{}", 10 + i * 7)), "theme", &format!("Made the theme “{}”.", t.name), "", "", "", vec![t.id.clone()]));
    }
    for (i, (claim, rests, reading, quotes)) in CLAIMS.iter().enumerate() {
        let when = at("03-28", &format!("{:02}:00", 9 + i));
        let f = Finding {
            id: new_id(), claim: claim.to_string(), reading: reading.to_string(), sort: i as f64, created: when.clone(), modified: when.clone(), created_by: Some(s.coders[0].clone()),
            rests: rests.iter().map(|t| target("code", &id(s, t))).collect(),
        };
        log.push(entry(when.clone(), "finding", &format!("Wrote the finding “{claim}”."), "", "", "", vec![f.id.clone()]));
        for (src, words, stance, note) in *quotes {
            let Some(sel) = s.find(&ids[*src], words) else { continue };
            let Some(x) = s.w.selections.iter().find(|x| x.id == sel) else { continue };
            let text: String = s.w.bodies.get(&x.source_id).and_then(|b| b.text.as_ref()).map(|t| t.chars().skip(x.start.unwrap_or(0) as usize).take((x.end.unwrap_or(0) - x.start.unwrap_or(0)) as usize).collect()).unwrap_or_default();
            let short = crate::db::journal::shorten(&text, 70);
            log.push(entry(when.clone(), "finding", &format!("Decided that “{short}” {} “{claim}”.", if *stance == "for" { "supports" } else { "speaks against" }), "", "", "", vec![f.id.clone(), sel.clone()]));
            s.w.evidence.push(Evidence { id: new_id(), finding_id: f.id.clone(), selection_id: sel, stance: stance.to_string(), note: note.to_string(), words: text, created: when.clone(), created_by: Some(s.coders[0].clone()) });
        }
        s.w.findings.push(f);
    }
    s.w.journal = log;
}

impl App {
    pub fn create_sample(&self, job: &Job) -> Result<String> {
        job.tell(None, "Preparing the sample study");
        let (mut w, files) = build();
        let id = w.project.id.clone();
        let dir = self.project_dir(&id)?;
        let folder = dir.join("files");
        let work = || -> Result<()> {
            std::fs::create_dir_all(&folder)?;
            for (name, bytes) in files {
                std::fs::write(folder.join(name), bytes)?;
            }
            for s in &mut w.sources {
                if let Some(f) = s.file.clone() {
                    let body = w.bodies.entry(s.id.clone()).or_default();
                    self.describe(s, body, &folder.join(f), job)?;
                }
            }
            self.code_handbook(&mut w);
            Ok(())
        };
        if let Err(e) = work() {
            let _ = std::fs::remove_dir_all(&dir);
            return Err(e);
        }
        self.add_project(&id, &w)?;
        Ok(id)
    }

    /// The handbook's text is known only after the PDF was read.
    fn code_handbook(&self, w: &mut Whole) {
        let Some(id) = w.sources.iter().find(|s| s.kind == "pdf").map(|s| s.id.clone()) else { return };
        let Some(text) = w.bodies.get(&id).and_then(|b| b.text.clone()) else { return };
        for (quote, code) in [
            ("A visitor who only watches has not been helped, even when the thing works again.", "Teaching others"),
            ("Give the screwdriver to the owner. Nobody explains anything unless they are asked.", "Teaching others"),
            ("Nobody explains anything unless they are asked.", "Rules and liability"),
            ("Open it all the same, so that the owner sees why.", "Failure as part of it"),
            ("Every mains appliance is tested before it leaves the cellar.", "Rules and liability"),
            ("If you are tired, turn the sign on the door.", "Tiredness"),
            ("You do not need a reason and you may keep your hook.", "Belonging"),
        ] {
            let (Some((a, b)), Some(c)) = (crate::core::search::locate(&text, quote), w.codes.iter().find(|c| c.name == code)) else { continue };
            let s = Selection { id: new_id(), source_id: id.clone(), start: Some(a as i64), end: Some(b as i64), created: DAY.into(), created_by: Some(w.project.user_id.clone()), ..Default::default() };
            w.codings.push(Coding { id: new_id(), selection_id: s.id.clone(), code_id: c.id.clone(), user_id: Some(w.project.user_id.clone()), created: DAY.into(), example: false });
            w.selections.push(s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::analysis::{Ctx, Query};
    use crate::core::agreement::AgreementQuery;
    use crate::db::{ops::positions_are_sound, rows};
    use std::path::Path;

    #[test]
    fn tags_become_exact_places() {
        let (t, s) = unpack("A <x>b <y2>ç</y2> d </x>e");
        assert_eq!(t, "A b ç d e");
        assert_eq!(s, [("x".into(), false, 2, 7), ("y".into(), true, 4, 5)]);
    }

    #[test]
    fn the_sample_is_whole_and_worth_looking_at() {
        let dir = std::env::temp_dir().join(format!("themeloom-sample-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let app = App::start(dir.clone(), root.join("resources/pdfium").join(crate::core::readers::pdf::LIBRARY), false).unwrap();
        let id = app.create_sample(&Job::silent()).unwrap();
        app.open_project(&id).unwrap();
        let snap = app.with(|s| {
            assert!(positions_are_sound(&s.db)?);
            s.snapshot()
        }).unwrap();
        let w = &snap.whole;
        println!("{} sources, {} codings, {} passages, {} codes", w.sources.len(), w.codings.len(), w.selections.len(), w.codes.len());
        assert_eq!((w.findings.len(), w.evidence.len()), (3, CLAIMS.iter().map(|c| c.3.len()).sum()));
        assert!(w.earlier.len() >= 8 && w.journal.len() > 20);
        assert!(w.sources.len() == 9 && w.codings.len() > 170 && w.memos.iter().all(|m| m.links.len() >= 2));
        assert!(w.sources.iter().all(|s| s.kind != "audio" || s.duration_ms.is_some_and(|d| d > 40_000)));
        for s in &w.sources {
            let Some(d) = snap.docs.get(&s.id) else { continue };
            assert!(!d.text.contains(['<', '>']), "{}", s.name);
            // Passages begin and end with a word or its punctuation.
            for x in w.selections.iter().filter(|x| x.source_id == s.id) {
                let (a, b) = x.text().unwrap();
                let t = d.slice(a, b);
                assert!(t.trim() == t && t.len() > 5, "{t:?}");
            }
        }
        let ctx = Ctx::new(w, &snap.docs);
        let used = ctx.theme_counts(&Default::default());
        for c in w.codes.iter().filter(|c| c.codable && c.name != "To discuss") {
            assert!(used[&c.id] > 0, "{} is unused", c.name);
        }
        assert!(ctx.retrieve(&Query { examples: true, ..Default::default() }).len() > 15);
        let codes = w.codes.iter().filter(|c| c.codable).map(|c| c.id.clone()).collect();
        let k = ctx.compare(&AgreementQuery { a: w.users[0].id.clone(), b: w.users[1].id.clone(), codes, unit: "character".into(), both_only: true, ..Default::default() });
        println!("kappa {:?}, {} sources", k.pooled.kappa, k.sources.len());
        for f in ctx.finding_cards() {
            println!("{} for, {} against, {} waiting: {}", f.supports, f.against, f.waiting, f.finding.claim);
            assert!(f.supports >= 2 && f.against >= 1 && f.waiting >= 1 && f.changed == 0);
        }
        let story = ctx.story(&w.findings[0].id).unwrap();
        assert!(story.cases_for.len() == 4 && story.silent.len() == 2 && story.decisions.iter().any(|d| d.what.starts_with("Merged")));
        assert!(story.weighed.iter().any(|x| x.coded.iter().any(|c| c.earlier.iter().any(|e| e.was == "Lonely at home"))));
        if let Ok(k) = std::env::var("THEMELOOM_KEEP") {
            let o = crate::service::pack::PackOptions { context: true, codebook: true, decisions: true, ..Default::default() };
            app.save_pack(&o, &Path::new(&k).join("pack.html")).unwrap();
        }
        assert!(k.sources.len() == 2 && k.pooled.kappa.is_some_and(|k| k > 0.4 && k < 0.95));

        // The whole study also survives the trip through REFI-QDA, files included.
        let to = dir.join("study.qdpx");
        app.export_project(&to, &Job::silent()).unwrap();
        let (again, report) = app.import_project(&to, &Job::silent()).unwrap();
        app.open_project(&again).unwrap();
        let back = app.with(|s| rows::load(&s.db, true)).unwrap();
        // One entry more: that the project was imported.
        assert_eq!((back.findings.clone(), back.evidence.len(), back.journal.len() - 1, back.earlier.len()), (w.findings.clone(), w.evidence.len(), w.journal.len(), w.earlier.len()));
        assert_eq!((report.codings, back.codings.len(), back.selections.len(), back.memos.len()), (w.codings.len(), w.codings.len(), w.selections.len(), 4));
        if let Ok(k) = std::env::var("THEMELOOM_KEEP") {
            std::fs::copy(&to, Path::new(&k).join("sample.qdpx")).unwrap();
        }
        app.close_project().unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
