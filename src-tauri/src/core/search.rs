// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Finding words in texts, with exact positions.
use super::analysis::Ctx;
use super::anchor::CharIndex;
use super::model::Doc;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FindQuery {
    pub term: String,
    pub whole_word: bool,
    pub match_case: bool,
    pub codes: Vec<String>,
    pub subcodes: bool,
    pub filter: super::analysis::Filter,
    pub limit: usize,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    pub source_id: String,
    pub start: usize,
    pub end: usize,
    pub line: usize,
    pub left: String,
    pub hit: String,
    pub right: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub total: usize,
    pub hits: Vec<Hit>,
}

/// One character for one character, so positions in folded text are positions in the text.
fn fold(c: char, keep_case: bool) -> char {
    match c {
        '’' | '‘' => '\'',
        '“' | '”' => '"',
        '\u{a0}' | '\n' | '\t' => ' ',
        c if keep_case => c,
        c => c.to_lowercase().next().unwrap_or(c),
    }
}

/// Every place where `term` occurs, as code point ranges.
pub fn places(text: &str, term: &str, whole_word: bool, match_case: bool) -> Vec<(usize, usize)> {
    let want: Vec<char> = term.trim().chars().map(|c| fold(c, match_case)).collect();
    if want.is_empty() {
        return vec![];
    }
    let have: Vec<char> = text.chars().map(|c| fold(c, match_case)).collect();
    let mut out = vec![];
    let mut i = 0;
    while i + want.len() <= have.len() {
        let end = i + want.len();
        let edge = |i: usize, j: usize| !(have[i].is_alphanumeric() && have[j].is_alphanumeric());
        if have[i] == want[0] && have[i..end] == want[..] && (!whole_word || ((i == 0 || edge(i - 1, i)) && (end == have.len() || edge(end - 1, end)))) {
            out.push((i, end));
            i = end;
        } else {
            i += 1;
        }
    }
    out
}

const AROUND: usize = 70;

pub fn hit(source: &str, d: &Doc, a: usize, b: usize) -> Hit {
    let flat = |s: &str| s.replace(['\n', '\t'], " ");
    let (from, to) = (a.saturating_sub(AROUND), (b + AROUND).min(d.idx.len));
    let (mut left, mut right) = (flat(d.slice(from, a)), flat(d.slice(b, to)));
    // A word cut in half at either end is left out.
    if from > 0
        && !d.slice(from - 1, from).ends_with(char::is_whitespace)
        && let Some(i) = left.find(' ')
    {
        left.drain(..=i);
    }
    if to < d.idx.len
        && !d.slice(to, to + 1).starts_with(char::is_whitespace)
        && let Some(i) = right.rfind(' ')
        && i > 0
    {
        right.truncate(i);
    }
    Hit {
        source_id: source.into(),
        start: a,
        end: b,
        line: d.slice(0, a).matches('\n').count() + 1,
        left,
        hit: flat(d.slice(a, b)),
        right,
    }
}

impl Ctx<'_> {
    pub fn find(&self, q: &FindQuery) -> Found {
        let limit = if q.limit == 0 { 5000 } else { q.limit };
        let mut out = Found::default();
        for (source, ranges) in self.scope(&q.codes, q.subcodes, &q.filter) {
            let Some(d) = self.docs.get(source) else { continue };
            for (a, b) in places(&d.text, &q.term, q.whole_word, q.match_case) {
                if ranges.iter().any(|r| a >= r.0 && b <= r.1) {
                    out.total += 1;
                    if out.hits.len() < limit {
                        out.hits.push(hit(source, d, a, b));
                    }
                }
            }
        }
        out
    }
}

/// Selects a stretch exactly as quoted, allowing for spacing and quote marks. Used to check
/// suggested passages: anything not found word for word is refused.
pub fn locate(text: &str, quote: &str) -> Option<(usize, usize)> {
    let solid = |s: &str| s.chars().enumerate().filter(|(_, c)| !c.is_whitespace()).map(|(i, c)| (i, fold(c, true))).collect::<Vec<_>>();
    let (have, want) = (solid(text), solid(quote));
    if want.len() < 3 {
        return None;
    }
    have.windows(want.len()).find(|w| w.iter().zip(&want).all(|(a, b)| a.1 == b.1)).map(|w| (w[0].0, w[w.len() - 1].0 + 1))
}

/// Lines that begin with `Name:`, as name and range of the whole turn.
pub fn turns(text: &str) -> Vec<(String, usize, usize)> {
    let idx = CharIndex::new(text);
    let mut out: Vec<(String, usize, usize)> = vec![];
    let mut at = 0;
    for line in text.split('\n') {
        let n = line.chars().count();
        if let Some(k) = super::subtitles::speaker(line) {
            out.push((line.chars().take(k - 1).collect(), at, at + n));
        } else if n > 0
            && let Some(l) = out.last_mut()
        {
            // A turn runs on until the next speaker.
            l.2 = at + n;
        }
        at += n + 1;
    }
    debug_assert!(out.iter().all(|t| t.2 <= idx.len));
    out
}

pub fn stop_words(language: &str) -> &'static str {
    match language {
        "en" => "a about above after again against all also am an and any are aren't as at be because been before being below between both but by can can't cannot could couldn't did didn't do does doesn't doing don't down during each even few for from further get go going got had hadn't has hasn't have haven't having he he'd he'll he's her here hers herself him himself his how i i'd i'll i'm i've if in into is isn't it it's its itself just let's like me more most my myself no nor not of off on once one only or other ought our ours ourselves out over own really same she she'd she'll she's should shouldn't so some such than that that's the their theirs them themselves then there there's these they they'd they'll they're they've this those through to too under until up us very was wasn't we we'd we'll we're we've well were weren't what what's when where which while who who's whom why will with won't would wouldn't yeah yes you you'd you'll you're you've your yours yourself yourselves",
        "de" => "aber alle als also am an auch auf aus bei bin bis bist da dann das dass dein dem den denn der des die dir doch du durch ein eine einem einen einer eines er es etwas euch euer für gegen hab habe haben hat hatte hatten hier hin ich ihm ihn ihr ihre im in ins ist ja jede jeder jetzt kann kein keine können man mein mich mir mit nach nicht nichts noch nun nur ob oder ohne schon sehr sein seine sich sie sind so soll um und uns unser unter vom von vor wann war waren warum was weil wenn wer werden wie wieder wir wird wo zu zum zur über",
        "es" => "a al algo como con cuando de del desde donde e el ella ellas ellos en entre era es esa ese eso esta estaba este esto estos fue ha hay he la las le les lo los más me mi muy nada ni no nos nosotros o otra otro para pero poco por porque pues que qué quien se sea ser si sí sin sobre son su sus también te tiene todo todos tu un una unas uno unos y ya yo",
        "fr" => "a ai alors au aussi autre aux avec avoir bien c'est ce ces cet cette comme d dans de des donc du elle elles en est et était être fait il ils j j'ai je l la là le les leur lui ma mais me même mes moi mon n ne nos notre nous on ont ou où oui par parce pas plus pour qu que quand qui sa sans se ses si son sont sur t ta te tes toi ton tout tous très tu un une va vos votre vous y ça",
        "it" => "a ai al alla allora anche che chi ci come con cosa così da dal dalla dei del della delle di e è era essere fa gli ha hanno ho i il in io la le lei lo loro lui ma mi mia mio molto ne nei nel nella no noi non o per perché più poi però quando quello questa questo se si sì sia sono su sua suo sul tu tutti tutto un una uno voi",
        "pt" => "a ao aos as até com como da das de dela dele do dos e é ela elas ele eles em entre era essa esse esta está este eu foi há isso isto já lá mais mas me meu minha muito na não nas nem no nos nós o os ou para pela pelo por porque quando que quem se sem ser seu sim só sua são também te tem tudo um uma você vocês",
        "nl" => "aan al als bij dan dat de der deze die dit doen door dus een en er ga geen had heb hebben heeft het hij hoe ik in is ja je kan maar me meer met mij mijn na naar niet nog nu of om omdat ons ook op over te toch toen tot u uit uw van veel voor want was wat we wel werd wie wij wordt zal ze zich zij zijn zo zou",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_exact_places() {
        let t = "İt’s old. OLD tools,\nolder 😀 old";
        assert_eq!(places(t, "old", true, false), [(5, 8), (10, 13), (29, 32)]);
        assert_eq!(places(t, "old", false, true).len(), 3);
        assert_eq!(places(t, "tools, older", false, false), [(14, 26)]);
        assert_eq!(places(t, "t's", false, false), [(1, 4)]);
        assert!(places(t, "  ", false, false).is_empty());
        let d = Doc::new(t.into());
        let h = hit("s", &d, 29, 32);
        assert_eq!((h.line, h.hit.as_str()), (2, "old"));
    }

    #[test]
    fn suggested_quotes_must_exist() {
        let t = "She said “never again” and\n  left early.";
        let (a, b) = locate(t, "\"never again\" and left").unwrap();
        assert_eq!(t.chars().skip(a).take(b - a).collect::<String>(), "“never again” and\n  left");
        assert_eq!(locate(t, "never came back"), None);
        assert_eq!(locate(t, "a"), None);
    }

    #[test]
    fn speaker_turns() {
        let t = turns("Title\nAna: one\nmore\n\nBen: two");
        assert_eq!(t, [("Ana".into(), 6, 19), ("Ben".into(), 21, 29)]);
    }
}
