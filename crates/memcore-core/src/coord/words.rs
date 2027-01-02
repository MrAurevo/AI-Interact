//! Words looked for in the coordination documents. They are written in French, so most patterns are French too; a smaller
//! set reads English, and says nothing whenever a sentence leaves a doubt.
use regex::Regex;
use std::collections::HashSet;
use std::sync::OnceLock;

/// Longest line the patterns look at: keeps a 1 MB line cheap.
pub const MAX_LINE: usize = 20_000;

struct W {
    /// What is written as an identifier, in a sentence: `names` tells which ones are.
    id: Regex,
    /// A whole one, as a line of a mission may give it.
    code: Regex,
    /// A negation and nothing else.
    no: Regex,
    /// Under a condition, undone, in part, or a question: nothing can be said.
    doubt: Regex,
    later: Regex,
    not_done: Regex,
    failed: Regex,
    cancelled: Regex,
    done: Regex,
    /// `the installed version`: the word describes something, it does not say that something was installed.
    describes: Regex,
    running: Regex,
    asked: Regex,
    authorised: Regex,
    /// The beginning of a negation whose end is not there.
    half: Regex,
    /// Something about an installation, a script or a guide for one, is not the installation.
    aside: Regex,
    /// A sentence that takes back the one before it.
    undone: Regex,
    /// The same questions for a sentence in English.
    en: English,
    status: Vec<(&'static str, Regex)>,
    report: Regex,
}

struct English {
    /// The words that make a sentence worth reading.
    about: Regex,
    doubt: Regex,
    not_done: Regex,
    describes: Regex,
    undone: Regex,
}

/// Words that may stand between "installation" and the word that says what became of it.
const MID: &str = r"(?:,? (?:est|a été|bien|déjà|et|puis|mais|autorisée|demandée|locale|réelle|d['’]\S+|de \S+|du \S+))*,? ";
const DONE: &str = "(?:faite|réussie|terminée|effectuée|réalisée|achevée|exécutée)";
const NO: &str = "(?:non|pas|jamais|ni|plus|nullement|aucunement)(?: (?:encore|été|toujours|totalement|complètement|entièrement|correctement|vraiment)){0,2}";
/// From a negation to the word it is about.
const GAP: &str = r#"(?:\)? ['’"]?|-)"#;
/// What takes an installation back.
const UNDONE: &str = "(?:annulée?s?|refusée?s?|abandonnée?s?|supprimée?s?|effacée?s?|enlevée?s?|retirée?s?|restaurée?s?|cassée?s?|revenue?s? en arrière|retour arrière|rollback)";
/// "… d'installation" is about the installation itself after these words only.
const STEPS: [&str; 9] = ["cours", "autorisation", "autorisations", "accord", "demande", "demandes", "tentative", "tentatives", "fin"];
/// After "l'", or between a determiner and "installé", these make a statement: "Aurore l'a installé", "la carte est installée".
const VERBS: [&str; 14] = ["est", "sont", "était", "étaient", "ont", "avons", "avez", "avait", "avaient", "été", "déjà", "bien", "enfin", "ici"];

fn w() -> &'static W {
    static W_: OnceLock<W> = OnceLock::new();
    W_.get_or_init(|| {
        let re = |s: &str| {
            let s = s.replace("{DID}", r"(?:\b{IN}|\binstallation{MID}{DONE}\b)").replace("{MID}", MID).replace("{DONE}", DONE);
            let s = s.replace("{NO}", NO).replace("{GAP}", GAP).replace("{UNDONE}", UNDONE).replace("{IN}", r"(?:ré-?)?installée?s?\b");
            Regex::new(&format!("(?i){s}")).unwrap()
        };
        let doubt = [
            r"\?|retour arrière|\bretirée?s?\b|\b(?:partiellement|majoritairement|à moitié|en partie|presque|à peine|guère) {IN}|\binstallation{MID}(?:partielle|incomplète)\b",
            r"(?:\b(?:si|quand|lorsque|une fois|avant de|à moins|(?:dès|tant|avant) que)\b|\b(?:s|lorsqu|(?:dès|tant|avant) qu)['’])[^,;:|.]{0,60}\b{IN}",
            // To be checked, expected, supposed or told by somebody else.
            r"\b(?:vérifier|contrôler|confirmer|assurer|objectif|critère|attendue?s?|cible|todo|supposée?s?|censée?s?|crois|paraît|semble|probablement|sans doute|peut-être|normalement|dit (?:que|qu['’]))\b[^,;|]{0,60}\b{IN}",
            // Done in part, or done and undone.
            r"{DID}[^,;|]{0,40},? ?(?:\b(?:en partie|à moitié|partiellement|en théorie|sauf|avec (?:des |quelques )?erreurs?)\b|\bà \d{1,2} ?%)",
            r"(?:{DID}|{DID}[^,;|]{0,40} \p{L}+) (?:seulement|uniquement)\b",
            r"{DID}[^;|]{0,40}\b(?:puis|ensuite|finalement|mais|avant d['’]être),? (?:\S+ ){0,2}{UNDONE}\b",
            r"\binstallation{MID}(?:échouée|ratée|interrompue|a échoué)\b[^;|]{0,60}\b(?:réussie?|refaite|relancée|réparée|corrigée)\b",
            // A negation about something else than being there.
            r"\b{IN} (?:que\b|qu['’])|\b(?:non|pas|jamais) ?, ?[^,;:.|]{0,30}, ?{IN}|\b{NO}{GAP}ré-?installée?s?\b",
        ];
        // Taken back, and nothing else: "Retiré le 5." but not "Retiré le mode debug.", which is about something else.
        let when = r"(?:(?:depuis )?(?:hier|le \d{1,2}(?:er)?(?: (?:janvier|février|mars|avril|mai|juin|juillet|août|septembre|octobre|novembre|décembre))?(?: \d{4})?)|aujourd['’]hui|ensuite|à \d\S*(?: h(?: \d\d)?)?|par \S+|avec l['’]accord \S+|faite?|effectuée?|réalisée?)";
        let undone = format!(r"^[ |—–-]*(?:(?:puis|ensuite|finalement|mais),? )?(?:non|pas encore|faux|{{UNDONE}}(?: {when}){{0,4}})(?: ?[.,;!)|]| ?$)");
        W {
            id: Regex::new(r"\b(?:\p{Lu}[\p{Lu}\d]*-)+\d{1,4}(?:\.\d{1,2})?(?: [A-Z]\b)?").unwrap(),
            code: Regex::new(r"^[A-Z][A-Z\d]+(?:-[A-Z][A-Z\d]+)*-\d{1,4}(?:\.\d{1,2})?(?: [A-Z])?$").unwrap(),
            no: re("^{NO}$"),
            doubt: re(&doubt.join("|")),
            later: re(r"\bêtre (?:\S+ )?{IN}|\b(?:sera|seront|serait|seraient|soit|soient) (?:\S+ ){0,2}(?:{IN}|en service\b)|\bà {IN}|\b{IN} (?:demain|bientôt|prochainement|plus tard)\b|\binstallation{MID}(?:prévue|planifiée|envisagée|à faire|à venir|demain)\b|\bà installer\b|\b(?:re)?(?:mise|mettre) en service\b"),
            not_done: re(r"\b{NO}{GAP}{IN}|\b{IN} nulle part\b|\b{IN} ?[:=(\[,—–-]* ?{NO}(?: ?[)\].,;:!|]| ?$)|\brien (?:d['’]|n['’]est |n['’]a été ){IN}|\bdésinstallée?s?\b|\b(?:pas|plus) en service\b|\baucune installation\b|\binstallation{MID}(?:n['’](?:est|a) )?{NO} (?:{DONE}|eu lieu|abouti|réussi)\b|\binstallation{MID}(?:reportée|suspendue)\b"),
            failed: re(r"\binstallation{MID}(?:échouée|ratée|interrompue|a échoué)\b"),
            cancelled: re(r"\binstallation{MID}(?:refusée|annulée|abandonnée)\b"),
            done: re(r"\b{IN}|\binstallation{MID}{DONE}\b|\ben service\b"),
            describes: re(r"(?:\b(?:la|les?|une?|des|du|cette|cet?|ces|sa|son|ses|leurs?|aucune?|chaque|toute|dernière) |\bl['’])(\p{L}{3,})(?: (\p{L}+))? {IN}|\bdépendances? {IN}"),
            running: re(r"\binstallation{MID}en cours\b|\ben cours d['’]installation\b"),
            asked: re(r"\binstallation{MID}demandée\b|\b(?:attend|demand|en attente)[^.;]{0,40}install"),
            authorised: re(r"\binstallation{MID}(?:autorisée|accordée|approuvée)\b|\bautoris\S+ (?:à |d['’]|l['’]|de l['’])install"),
            half: re(r"\bn['’](?:est|a|ont|était|avait) {IN}"),
            aside: re(r"(\p{L}+) d['’]installation\b"),
            undone: re(&undone),
            en: English {
                about: re(r"\b(?:un)?installed\b"),
                // A condition, a plan, a request, a check to make, a part of it, or something undone afterwards: nothing can be said.
                doubt: re(r"\?|\b(?:if|when|once|until|unless|whether|before|after|should|would|could|might|may|can|must|will|shall|be|being|get|gets|supposed|expected|probably|maybe|perhaps|partly|partially|mostly|almost|nearly|half|hardly|only|except|errors?|then|but|removed|reverted|rolled back|rollback|undone|check|verify|confirm|sure|ensure|says?|claims?|needs?|wants?|ready to|asked|request(?:ed)?|approv\w+|authori[sz]\w+|allowed|agreement|pending|waiting|awaiting|planned|scheduled|tomorrow|later|soon|next|goal|todo|in theory|\d{1,2} ?%)\b"),
                not_done: re(r"(?:\b(?:not|never|nothing|none|no longer)\b|n['’]t\b)[^,;:.|]{0,30}\binstalled\b|\buninstalled\b|\binstalled ?[:=] ?(?:no|not yet|false)\b"),
                // "the installed version", "no installed file": the word describes something.
                describes: re(r"\b(?:the|an?|this|that|its|our|your|any|each|every|no|already|currently)(?: \w+)? installed\b(?: \w+)?|\binstalled (?:version|versions|app|application|copy|one|files?|packages?|tools?)\b"),
                undone: re(r"^[ |—–-]*(?:(?:then|later|but|and),? )?(?:it was |was |since )?(?:uninstalled|removed|reverted|rolled back|undone|cancelled|canceled|no longer|not any more|false)\b"),
            },
            // First match wins in this order.
            status: vec![
                ("cancelled", re(r"\b(?:annulée?s?|abandonnée?s?|renoncé|cancell?ed|abandoned)\b")),
                ("blocked", re(r"\b(?:bloquée?s?|bloque|blocage|bloquant|blocked)\b")),
                ("waiting_approval", re(r"accord (?:d['’]\w+ |du propriétaire )?(?:demandé|attendu)|attend (?:l['’](?:accord|autorisation)|la décision)|à décider|en attente d['’](?:accord|approbation)|décision d['’]\w+ attendue|autorisation (?:demandée|attendue)|\b(?:a?waiting)(?: for)? (?:\S+ ){0,2}(?:approval|agreement|decision|go-ahead)\b|\b(?:approval|decision) (?:needed|required|requested|pending)\b")),
                ("waiting_review", re(r"relecture (?:\w+ ){0,2}(?:demandée|attendue)|en attente de relecture|à relire|revue (?:demandée|attendue)|en relecture|\b(?:a?waiting)(?: for)? (?:\S+ ){0,2}review\b|\b(?:in|under) review\b|\breview (?:needed|required|requested|pending)\b")),
                ("in_progress", re(r"\b(?:en cours|lancée?s?|démarrée?s?|commencée?s?|in progress|started|ongoing|under ?way)\b")),
                ("planned", re(r"\b(?:prévue?s?|à faire|planifiée?s?|à venir|à programmer|planned|scheduled|to do)\b")),
                ("completed", re(r"\b(?:terminée?s?|finie?s?|closes?|validée?s?|réussies?|fermée?s?|completed|finished|done|validated|closed)\b")),
                ("ready", re(r"\b(?:prête?s?|à lancer|peut commencer|ready|can start)\b")),
            ],
            report: re(r"\b(?:voir|see) ([A-Za-z0-9][A-Za-z0-9._-]*\.md)\b"),
        }
    })
}

/// Cut `s` to at most `MAX_LINE` bytes on a character boundary.
pub fn bound(s: &str) -> &str {
    if s.len() <= MAX_LINE {
        return s;
    }
    let mut n = MAX_LINE;
    while !s.is_char_boundary(n) {
        n -= 1;
    }
    &s[..n]
}

/// Something written as an identifier in a text.
struct Name<'a> {
    at: usize,
    said: &'a str,
    /// It is one. If not, it is a name all the same, and what is said there is about that.
    sure: bool,
}

/// The identifiers of a text, each read as a whole: `ATL-3` is not in `HUB-ATL-3`. Words of two to six letters, or else the system in "done
/// on WINDOWS-11" would be a mission, and so would `MP3-12`. Any words when they are in `known`: the letters of the projects in the settings,
/// and what is before the number in the identifiers that the lines of the missions give. The name of a file is none: `REPORT-ATL-3.md`.
fn names<'a>(s: &'a str, known: &'a HashSet<String>) -> impl Iterator<Item = Name<'a>> {
    let s = bound(s);
    w().id.find_iter(s).filter_map(move |m| {
        let all = letters(m.as_str())?;
        let first = all.split('-').next()?;
        let (several, short) = (first != all, all.split('-').all(|w| (2..=6).contains(&w.len()) && w.bytes().all(|b| b.is_ascii_uppercase())));
        let file = several && s[m.end()..].strip_prefix('.').is_some_and(|r| r.starts_with(|c: char| c.is_ascii_alphabetic()));
        let sure = known.contains(all) || !file && (short || known.contains(first));
        (sure || several && !file).then_some(Name { at: m.start(), said: m.as_str(), sure })
    })
}
/// `ATL-10.2` for `ATL-10.2 A`.
pub fn base_of(id: &str) -> &str {
    id.split(' ').next().unwrap_or(id)
}

/// `HUB-ATL` for `HUB-ATL-10.2 A`: what is before the number.
pub fn letters(id: &str) -> Option<&str> {
    base_of(id).rsplit_once('-').map(|x| x.0)
}

/// The identifier a text begins with. `known`: as in `names`.
pub fn id_at_start(s: &str, known: &HashSet<String>) -> Option<String> {
    names(s, known).next().filter(|n| n.at == 0 && n.sure).map(|n| n.said.to_string())
}

/// A whole identifier as people write them, whatever its words: `ATL-10.2 A`, `HUB-ATL-3`, `WORKSHOP-04`, `KIT2-01`. A word begins with a letter.
pub fn is_code(s: &str) -> bool {
    s.len() <= super::made::MAX_ID && w().code.is_match(s)
}

/// A whole mission id, of either form: `ATL-10.2 A`, or `atlas-004` as the app gives them.
pub fn is_id(s: &str) -> bool {
    is_code(s) || super::made::split_id(s).is_some()
}

/// The ids of a list, of either form.
pub fn all_ids(s: &str) -> Vec<String> {
    let none = HashSet::new();
    let mut out: Vec<String> = Vec::new();
    for n in names(s, &none).filter(|n| n.sure) {
        if !out.iter().any(|o| o == n.said) {
            out.push(n.said.to_string());
        }
    }
    for x in bound(s).split([',', ';', ' ']).map(str::trim).filter(|x| is_id(x)) {
        if !out.iter().any(|o| o == x || base_of(o) == x) {
            out.push(x.to_string());
        }
    }
    out
}

/// The first identifier of a text. `known`: as in `names`.
pub fn first_id(s: &str, known: &HashSet<String>) -> Option<String> {
    names(s, known).find(|n| n.sure).map(|n| n.said.to_string())
}

/// "Voir REVIEW.md": the report a mission points to.
pub fn report_of(s: &str) -> Option<String> {
    w().report.captures(bound(s)).map(|c| c[1].to_string())
}

/// Which characters of a line are quoted, marks included. In doubt more is quoted rather than less: words taken from another
/// text must not be read as a statement of this one.
fn quoted(cs: &[char]) -> Vec<bool> {
    let n = cs.len();
    if cs.iter().find(|c| !c.is_whitespace()) == Some(&'>') {
        return vec![true; n]; // a quoted line of Markdown
    }
    let mut q = vec![false; n];
    let word = |i: usize| cs.get(i).is_some_and(|c| c.is_alphanumeric());
    let digit = |i: usize| i > 0 && cs[i - 1].is_ascii_digit();
    // The same mark opens and closes: it opens after a space or a mark and before a word. After a digit it may be inches.
    let opens = |i: usize| !(i > 0 && word(i - 1)) && cs.get(i + 1).is_some_and(|c| !c.is_whitespace());
    let straight = |i: usize| {
        let next = |from: usize| (from..n).find(|&k| cs[k] == '"');
        let mut j = next(i + 1);
        while let Some(k) = j {
            match next(k + 1) {
                Some(m) if digit(k) && !opens(m) => j = Some(m),
                _ => return k,
            }
        }
        n - 1
    };
    let paired = |i: usize, open: char, close: &[char]| {
        let mut depth = 1;
        for k in i + 1..n {
            if close.contains(&cs[k]) {
                let inches = cs[k] == '”' && digit(k) && cs[k + 1..].iter().find(|c| **c == open || close.contains(c)).is_some_and(|c| close.contains(c));
                depth -= usize::from(!inches);
                if depth == 0 {
                    return k;
                }
            } else if cs[k] == open {
                depth += 1;
            }
        }
        n - 1 // never closed: the rest of the line is doubtful
    };
    let (mut i, mut from, mut lone) = (0, 0, false);
    while i < n {
        let end = match cs[i] {
            '«' => Some(paired(i, '«', &['»'])),
            '‹' => Some(paired(i, '‹', &['›'])),
            '“' => Some(paired(i, '“', &['”'])),
            '„' => Some(paired(i, '„', &['“', '”'])),
            '"' if opens(i) => Some(straight(i)),
            '`' => (i + 1..n).find(|&k| cs[k] == '`'),
            // Struck out: no longer said.
            '~' if cs.get(i + 1) == Some(&'~') => (i + 2..n).find(|&k| cs[k] == '~' && cs.get(k + 1) == Some(&'~')).map(|k| k + 1),
            // Mostly an apostrophe: a quotation only when it opens before a word and closes after one.
            '\'' | '‘' if !lone && opens(i) => {
                let close = if cs[i] == '‘' { '’' } else { '\'' };
                let end = (i + 1..n).find(|&k| cs[k] == close && !cs[k - 1].is_whitespace() && !word(k + 1));
                lone = end.is_none();
                end
            }
            // Closed without being opened: what comes before is doubtful.
            '»' | '›' | '”' if !(cs[i] == '”' && digit(i)) => {
                q[from..i].fill(true);
                Some(i)
            }
            _ => None,
        };
        if let Some(e) = end {
            q[i..=e].fill(true);
            i = e;
            from = e + 1;
        }
        i += 1;
    }
    q
}

struct Sentence {
    text: String,
    /// The same without what it quotes. A quotation that is only the name of a mission, or a negation, is kept.
    said: String,
}

/// Split at a sentence end followed by a capital letter or a guillemet, and at " | ". A quotation is never cut.
fn split(line: &str) -> Vec<Sentence> {
    let cs: Vec<char> = bound(line).chars().collect();
    let q = quoted(&cs);
    let mut said: Vec<char> = cs.iter().zip(&q).map(|(c, q)| if *q { ' ' } else { *c }).collect();
    let mut i = 0;
    while i < cs.len() {
        let end = (i..cs.len()).find(|&k| q[k] != q[i]).unwrap_or(cs.len());
        // A mark alone, never closed at the end of the line for one, quotes nothing.
        if q[i] && (3..24).contains(&(end - i)) {
            let inner: String = cs[i + 1..end - 1].iter().collect();
            let inner = inner.trim();
            if is_code(inner) || w().no.is_match(inner) {
                said[i + 1..end - 1].copy_from_slice(&cs[i + 1..end - 1]);
            }
        }
        i = end;
    }
    let upper = |c: char| c.is_ascii_uppercase() || ('À'..='Ý').contains(&c) || c == '«';
    let mut out = Vec::new();
    let mut cut = |a: usize, b: usize| out.push(Sentence { text: cs[a..b].iter().collect(), said: said[a..b].iter().collect() });
    let (mut from, mut i) = (0, 0);
    while i < cs.len() {
        if cs[i].is_whitespace() && !q[i] {
            if i + 2 < cs.len() && cs[i + 1] == '|' && cs[i + 2].is_whitespace() {
                cut(from, i);
                i += 3;
                from = i;
                continue;
            }
            if i > 0 && matches!(cs[i - 1], '.' | '!' | '?' | ';') {
                let j = (i..cs.len()).find(|&k| !cs[k].is_whitespace()).unwrap_or(cs.len());
                if j < cs.len() && upper(cs[j]) {
                    cut(from, i);
                    i = j;
                    from = i;
                    continue;
                }
            }
        }
        i += 1;
    }
    cut(from, cs.len());
    out.retain(|s| !s.text.trim().is_empty());
    out
}

/// The sentences of a line, as written.
pub fn sentences(line: &str) -> Vec<String> {
    split(line).into_iter().map(|s| s.text).collect()
}

/// Where an installation stands, as far as one sentence tells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Install {
    Planned,
    Asked,
    Authorised,
    Running,
    Done,
    Failed,
    Cancelled,
    NotDone,
    /// Nothing is said of it, or not clearly enough.
    Unknown,
}

impl Install {
    /// Installed or not. An installation that is allowed, asked, planned or going on is neither.
    pub fn settled(self) -> Option<bool> {
        match self {
            Install::Done => Some(true),
            Install::Failed | Install::Cancelled | Install::NotDone => Some(false),
            _ => None,
        }
    }
}

/// The words alone: one space between them, whatever it was, and no mark of emphasis.
fn plain(said: &str) -> String {
    let bare: String = said.chars().filter(|c| !matches!(c, '*' | '_' | '~')).collect();
    bare.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn install_state(said: &str) -> Install {
    let low = said.to_lowercase();
    if !low.contains("install") && !low.contains("en service") {
        return Install::Unknown;
    }
    let w = w();
    let bare = plain(said);
    let said = w.aside.replace_all(&bare, |c: &regex::Captures| if STEPS.contains(&c[1].to_lowercase().as_str()) { c[0].to_string() } else { " ".to_string() });
    let said = said.as_ref();
    if w.doubt.is_match(said) {
        return Install::Unknown;
    }
    if w.later.is_match(said) {
        return Install::Planned;
    }
    let no = [(&w.failed, Install::Failed), (&w.cancelled, Install::Cancelled), (&w.not_done, Install::NotDone)];
    let missing = no.iter().find(|(re, _)| re.is_match(said)).map(|(_, i)| *i);
    let mut rest = said.to_string();
    for (re, _) in &no {
        rest = re.replace_all(&rest, " ").into_owned();
    }
    let rest = w.describes.replace_all(&rest, |c: &regex::Captures| {
        let verb = [c.get(1), c.get(2)].iter().flatten().any(|m| VERBS.contains(&m.as_str().to_lowercase().as_str()));
        if verb { c[0].to_string() } else { " ".to_string() }
    });
    match (missing, w.done.is_match(&rest)) {
        (Some(_), true) => Install::Unknown, // yes and no at once
        (Some(i), false) => i,
        (None, true) if w.half.is_match(&rest) => Install::Unknown,
        (None, true) => Install::Done,
        _ if w.running.is_match(said) => Install::Running,
        _ if w.authorised.is_match(said) && !w.asked.is_match(said) => Install::Authorised,
        _ if w.asked.is_match(said) => Install::Asked,
        _ => Install::Unknown,
    }
}

/// The same for a sentence in English, `None` whenever it is not plain.
fn installed_en(said: &str) -> Option<bool> {
    let en = &w().en;
    let said = plain(said);
    if !en.about.is_match(&said) || en.doubt.is_match(&said) {
        return None;
    }
    let missing = en.not_done.is_match(&said);
    let rest = en.not_done.replace_all(&said, " ");
    let rest = en.describes.replace_all(&rest, " ");
    match (missing, en.about.is_match(&rest)) {
        (true, false) => Some(false),
        (false, true) => Some(true),
        _ => None,
    }
}

/// "Installed or not" of a line, sentence by sentence: `(mission id, true = installed)`.
/// A sentence naming two missions, or one that is not clear, is left out. `known`: as in `names`.
pub fn installed(line: &str, known: &HashSet<String>) -> Vec<(String, bool)> {
    let ss = split(line);
    // Words without any name are about the first mission of the line, as long as no sentence or cell begins with another one:
    // then nothing says which one they are about.
    let first = ss.iter().find_map(|s| first_id(&s.said, known));
    let mut about = first.clone();
    let mut out: Vec<(String, bool)> = Vec::new();
    for (i, s) in ss.iter().enumerate() {
        if let Some(head) = names(s.said.trim_start_matches(|c: char| !c.is_alphanumeric()), known).next().filter(|n| n.at == 0) {
            about = first.clone().filter(|f| *f == head.said);
        }
        let (mut ids, mut other) = (Vec::new(), false);
        for n in names(&s.said, known) {
            other |= !n.sure;
            if n.sure && !ids.contains(&n.said) {
                ids.push(n.said);
            }
        }
        let subject = match ids.as_slice() {
            _ if other => None, // a name nobody gives to a mission
            [] => about.clone(),
            [one] => Some(one.to_string()),
            _ => None,
        };
        let Some(subject) = subject else { continue };
        let answer = i > 0 && ss[i - 1].text.trim_end().ends_with('?'); // to that question, not about the installation
        if !answer && out.last() == Some(&(subject.clone(), true)) && (w().undone.is_match(&plain(&s.said)) || w().en.undone.is_match(&plain(&s.said))) {
            out.pop(); // installed, then taken back: nothing sure
            continue;
        }
        let Some(yes) = install_state(&s.said).settled().or_else(|| installed_en(&s.said)) else { continue };
        // A mission named only inside a longer quotation: the sentence may be about it.
        if ids.is_empty() && names(&s.text, known).any(|n| n.said != subject) {
            continue;
        }
        out.push((subject, yes));
    }
    out
}

fn negated(s: &str, at: usize) -> bool {
    let before: Vec<char> = s[..at].chars().rev().take(14).collect();
    let before: String = before.into_iter().rev().collect::<String>().to_lowercase();
    let b = before.trim_end();
    let word = |n: &str| b.strip_suffix(n).is_some_and(|x| !x.ends_with(char::is_alphanumeric));
    ["non", "pas", "jamais", "pas encore", "ni"].iter().any(|n| b.ends_with(n))
        || ["not", "not yet", "never", "no", "be", "almost", "partly", "half"].iter().any(|n| word(n))
        || ["n't", "n’t"].iter().any(|n| b.ends_with(n))
}

/// Status of a task bullet: the first status of the fixed order that one of its sentences says (the last such
/// sentence is returned), or `installed` meaning completed. `None` when nothing is understood.
pub fn deduce_status(text: &str, installed_yes: bool) -> Option<(&'static str, String)> {
    let w = w();
    let ss = split(text);
    for (name, re) in &w.status {
        let hit = ss.iter().rev().find(|s| re.find(&s.said).is_some_and(|m| !negated(&s.said, m.start())));
        if let Some(s) = hit {
            return Some((name, s.text.trim().to_string()));
        }
        if *name == "completed" && installed_yes {
            return Some(("completed", ss.last().map(|s| s.text.trim().to_string()).unwrap_or_default()));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coord::docs::{self, DocIn, DocsCfg};

    fn io(v: &[(&str, bool)]) -> Vec<(String, bool)> {
        v.iter().map(|(a, b)| (a.to_string(), *b)).collect()
    }

    fn said_of(line: &str) -> Vec<(String, bool)> {
        installed(line, &HashSet::new())
    }

    #[test]
    fn an_identifier_of_several_words_is_read_as_a_whole() {
        let known: HashSet<String> = ["PLATFORM-ATL", "WORKSHOP", "KIT2"].map(String::from).into();
        let with = |l: &str| installed(l, &known);
        all(&[
            ("HUB-ATL-06 installé.", vec![("HUB-ATL-06", true)]),
            ("ATL-06 prêt. HUB-ATL-06 installé.", vec![("HUB-ATL-06", true)]),
            ("« HUB-ATL-06 » installé. ATL-06 non installé.", vec![("HUB-ATL-06", true), ("ATL-06", false)]),
            ("Paquet pré-ATL-06 installé.", vec![("ATL-06", true)]),
            // The system of a PC is no mission, and the name of a file neither.
            ("ATL-06 installé sur WINDOWS-11.", vec![("ATL-06", true)]),
            ("ATL-06 installé sur KIT2-12.", vec![("ATL-06", true)]),
            ("ATL-06 installé, voir REPORT-ATL-06.md et SUMMARY-ATL-07.md.", vec![("ATL-06", true)]),
            // A name no mission has: it is not about `ATL-06`, nor about the mission before it.
            ("PLATFORM-ATL-06 installé.", vec![]),
            ("ATL-07 prêt. PLATFORM-ATL-06 installé.", vec![]),
            ("ATL-07 prêt. PLATFORM-ATL-06 relu. Installé.", vec![]),
            ("ÉTÉ-ATL-06 installé. V2-ATL-06 installé.", vec![]),
        ]);
        assert_eq!(with("ATL-07 prêt. PLATFORM-ATL-06 installé."), io(&[("PLATFORM-ATL-06", true)]));
        assert_eq!(with("ATL-07 et WORKSHOP-04 B installés."), io(&[]), "two are named");
        // A semicolon ends a sentence: the same answer as for short words.
        assert_eq!(with("ATL-07 relu ; HUB-04 B installé."), io(&[("HUB-04 B", true)]));
        assert_eq!(with("ATL-07 relu ; WORKSHOP-04 B installé."), io(&[("WORKSHOP-04 B", true)]));
        assert_eq!(with("ATL-07 relu. WORKSHOP-04 B installé. WORKSHOP-05 non installé."), io(&[("WORKSHOP-04 B", true), ("WORKSHOP-05", false)]));
        // Letters with a digit, and the first word alone, for those who have them in the settings.
        assert_eq!(with("KIT2-12 installé. KIT2-ATL-06 non installé. MP3-12 relu."), io(&[("KIT2-12", true), ("KIT2-ATL-06", false)]));
        assert_eq!(with("KIT2-12 installé, voir KIT2-NOTES-06.md."), io(&[("KIT2-12", true)]));
    }

    #[test]
    fn any_words_in_an_identifier_that_is_given() {
        for good in ["ATL-3", "HUB-ATL-06", "WORKSHOP-04", "PLATFORM-ATL-10.2 B", "KIT2-01", "HUB-V2-3", "atlas-004"] {
            assert!(is_id(good), "{good}");
        }
        for bad in ["", "ATL", "HUB-ATL", "-ATL-3", "HUB--3", "H-3", "Hub-3", "HUB-3-", "HUB 3", "2KIT-3", "HUB-2-3", "KIT2", "ATL-3 AB", "ATL-3, ATL-4", &format!("{}-3", "A".repeat(39))] {
            assert!(!is_id(bad), "{bad}");
        }
        assert_eq!(all_ids("HUB-ATL-3, ATL-10 A; WORKSHOP-04 atlas-002 KIT2-1 ATL-3"), ["HUB-ATL-3", "ATL-10 A", "ATL-3", "WORKSHOP-04", "atlas-002", "KIT2-1"]);
    }

    // Series ported from the throwaway trial: the first one was used to tune the rule, the second one never.
    #[test]
    fn installed_rule_reads_the_tuned_series() {
        let t: Vec<(&str, Vec<(&str, bool)>)> = vec![
            ("ATL-20 préparé, non installé.", vec![("ATL-20", false)]),
            ("ATL-20 : ni installé ni commité.", vec![("ATL-20", false)]),
            ("Paquet ATL-21 prêt, non installé. Part d'ATL-20, installé.", vec![("ATL-21", false), ("ATL-20", true)]),
            ("- ATL-21 Claude | corrigé, 205 tests réussis. Installé le 9 mars avec l'accord du propriétaire.", vec![("ATL-21", true)]),
            ("ATL-22 n'a pas été installé.", vec![("ATL-22", false)]),
            ("ATL-22 n'est pas encore installée.", vec![("ATL-22", false)]),
            ("ATL-22 sera installé demain.", vec![]),
            ("ATL-22 prêt à être installé.", vec![]),
            ("ATL-22 installé ?", vec![]),
            ("ATL-23 désinstallé hier.", vec![("ATL-23", false)]),
            ("Installation d'ATL-24 annulée.", vec![("ATL-24", false)]),
            ("ATL-24 est en service depuis 8 h.", vec![("ATL-24", true)]),
            ("ATL-24 n'est plus en service.", vec![("ATL-24", false)]),
            ("ATL-25 : installation réussie.", vec![("ATL-25", true)]),
            ("ATL-25 : aucune installation.", vec![("ATL-25", false)]),
            ("Rien n’est installé.", vec![]),
            ("ATL-26 remplace ATL-25, déjà installé.", vec![("ATL-25", true)]),
            ("Le relais ATL-27 a été posé puis retiré.", vec![]),
            ("ATL-28 installé, puis retour arrière le même jour.", vec![("ATL-28", false)]),
            ("ATL-29 mis en place chez le propriétaire.", vec![("ATL-29", true)]),
            ("ATL-30 installé hier, non commité.", vec![("ATL-30", true)]),
            ("Ne pas installer ATL-31 avant ATL-32.", vec![]),
            ("ATL-33 jamais installé, remplacé par ATL-34.", vec![("ATL-33", false)]),
            ("ATL-35 : hooks inchangés, exécutable installé conforme.", vec![("ATL-35", true)]),
        ];
        let (mut good, mut silent, mut wrong) = (0, 0, 0);
        for (line, exp) in &t {
            let exp = io(exp);
            let got = said_of(line);
            if got == exp {
                good += 1;
            } else if got.iter().all(|x| exp.contains(x)) {
                silent += 1;
            } else {
                wrong += 1;
                eprintln!("wrong: {line} -> {got:?}");
            }
        }
        // The trial gave 19 right, 5 left out, none wrong on this series; one more is read since.
        assert_eq!((good, silent, wrong), (20, 4, 0), "right, silent, wrong");
    }

    #[test]
    fn installed_rule_never_says_something_false_on_the_untuned_series() {
        let t: Vec<(&str, Vec<(&str, bool)>)> = vec![
            ("BOU-07 : paquet construit, pas installé.", vec![("BOU-07", false)]),
            ("BOU-07 installé à 14 h 05, contrôles conformes.", vec![("BOU-07", true)]),
            ("- BOU-08 Codex | en relecture. Non installé, non commité.", vec![("BOU-08", false)]),
            ("BOU-08 : on installe demain.", vec![]),
            ("BOU-09 a été installé par erreur, puis retiré.", vec![("BOU-09", false)]),
            ("BOU-10 : l'installation n'a pas eu lieu.", vec![("BOU-10", false)]),
            ("BOU-10 : installation faite, à valider.", vec![("BOU-10", true)]),
            ("BOU-11 installé sur le PC de test seulement.", vec![]),
            ("Avant BOU-12, installer BOU-11.", vec![]),
            ("BOU-12 : la version installée reste BOU-11.", vec![("BOU-11", true)]),
            ("BOU-12. La version installée n’a pas changé.", vec![]),
            ("BOU-13 : installeur prêt.", vec![]),
            ("BOU-13 : installeur testé, rien n’est installé.", vec![("BOU-13", false)]),
            ("BOU-14 | installé le 3 mars. BOU-15 non installé.", vec![("BOU-14", true), ("BOU-15", false)]),
            ("BOU-16 est installée et tourne.", vec![("BOU-16", true)]),
            ("BOU-16 : aucun fichier installé.", vec![("BOU-16", false)]),
            ("BOU-17 : dépendance installée, l'application non.", vec![]),
            ("BOU-18 : attendre avant de dire installé.", vec![]),
            ("BOU-19 : retour arrière fait.", vec![("BOU-19", false)]),
            ("BOU-20 : installation interrompue.", vec![("BOU-20", false)]),
        ];
        let (mut good, mut silent, mut wrong) = (0, 0, 0);
        for (line, exp) in &t {
            let exp = io(exp);
            let got = said_of(line);
            if got == exp { good += 1 } else if got.iter().all(|x| exp.contains(x)) { silent += 1 } else { wrong += 1 }
        }
        // The trial gave 10 right, 5 left out, 5 wrong on this series.
        assert_eq!((good, silent, wrong), (16, 4, 0), "right, silent, wrong");
    }

    #[test]
    fn english_sentences_are_read_and_a_doubt_says_nothing() {
        let (yes, no) = (vec![("ATL-7", true)], vec![("ATL-7", false)]);
        all(&[
            ("ATL-7 installed on March 9 with the owner's consent.", yes.clone()),
            ("ATL-7 | Fixed, 205 tests pass. Installed yesterday.", yes.clone()),
            ("ATL-7 is installed and running.", yes.clone()),
            ("ATL-7: the app is installed.", yes.clone()),
            ("ATL-7 ready, not installed.", no.clone()),
            ("ATL-7 is not yet installed.", no.clone()),
            ("ATL-7 hasn't been installed.", no.clone()),
            ("ATL-7 was never installed.", no.clone()),
            ("ATL-7 uninstalled yesterday.", no.clone()),
            ("ATL-7: nothing is installed.", no.clone()),
            ("ATL-7 will be installed tomorrow.", vec![]),
            ("ATL-7 to be installed.", vec![]),
            ("ATL-7 installed?", vec![]),
            ("If ATL-7 is installed, review it.", vec![]),
            ("ATL-7 installed, then removed.", vec![]),
            ("ATL-7 installed. Removed the same day.", vec![]),
            ("ATL-7 partly installed.", vec![]),
            ("ATL-7: the installed version did not change.", vec![]),
            ("ATL-7: check that it is installed.", vec![]),
            ("ATL-7: the note “not installed” is out of date.", vec![]),
            ("ATL-7 installed. ATL-8 not installed.", vec![("ATL-7", true), ("ATL-8", false)]),
        ]);
        for (text, want) in [
            ("In progress.", Some("in_progress")), ("Finished.", Some("completed")), ("Not finished.", None), ("To be done.", None), ("Waiting for the owner's approval.", Some("waiting_approval")),
            ("Waiting for review.", Some("waiting_review")), ("Blocked by the server.", Some("blocked")), ("Cancelled.", Some("cancelled")), ("Not blocked, ready.", Some("ready")), ("Planned.", Some("planned")), ("Nothing to say.", None),
        ] {
            assert_eq!(deduce_status(text, false).map(|x| x.0), want, "{text}");
        }
        assert_eq!(report_of("Finished, see REVIEW.md").as_deref(), Some("REVIEW.md"));
    }

    #[test]
    fn words_quoted_from_another_text_are_not_a_statement() {
        // Seen for real: this very sentence made a mission look not installed, against every other document.
        let line = "- ATL-17 | installé le 22 décembre avec l'accord du propriétaire. Remplace la mention « non installé » ci-dessus.";
        assert_eq!(installed(line, &HashSet::new()), io(&[("ATL-17", true)]));
        for quoted in ["« non installé »", "“non installé”", "\"non installé\"", "« pas installé. Attend un accord »"] {
            assert_eq!(installed(&format!("ATL-17 : la note {quoted} est périmée."), &HashSet::new()), vec![], "{quoted}");
        }
        // The name of a mission may be quoted, and a lone quote mark hides nothing.
        assert_eq!(installed("« ATL-18 » installé hier.", &HashSet::new()), io(&[("ATL-18", true)]));
        assert_eq!(installed("ATL-18, écran de 27\" : non installé.", &HashSet::new()), io(&[("ATL-18", false)]));
        assert_eq!(deduce_status("prêt. Remplace la mention « annulé ».", false).unwrap().0, "ready");
    }

    fn all(lines: &[(&str, Vec<(&str, bool)>)]) {
        let wrong: Vec<String> = lines.iter().filter(|(l, e)| said_of(l) != io(e)).map(|(l, e)| format!("{l}\n   got {:?}, expected {e:?}", said_of(l))).collect();
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn only_an_installation_that_is_said_to_be_done_counts_as_installed() {
        let (yes, no) = (vec![("ATL-7", true)], vec![("ATL-7", false)]);
        all(&[
            // Allowed, asked or planned is not done.
            ("ATL-7 | installation autorisée", vec![]),
            ("## ATL-7 | Installation autorisée par Aurore le 3 mars 2027", vec![]),
            ("ATL-7 | installation autorisée mais non réalisée.", no.clone()),
            ("ATL-7 | installation autorisée, pas encore faite.", no.clone()),
            ("ATL-7 | installation autorisée et faite.", yes.clone()),
            ("ATL-7 | installation autorisée puis réalisée.", yes.clone()),
            ("ATL-7 | installation terminée.", yes.clone()),
            ("ATL-7 | installation réussie.", yes.clone()),
            ("ATL-7 | installation d'ATL-7 réalisée.", yes.clone()),
            ("ATL-7 | l'installation est faite.", yes.clone()),
            ("ATL-7 | installation demandée.", vec![]),
            ("ATL-7 | installation prévue demain.", vec![]),
            ("ATL-7 | installation envisagée.", vec![]),
            ("ATL-7 | attend l'autorisation d'installer.", vec![]),
            ("ATL-7 | autorisation d’installer accordée.", vec![]),
            ("ATL-7 | installation en cours.", vec![]),
            ("ATL-7 | en cours d'installation.", vec![]),
            ("ATL-7 | installation reportée.", no.clone()),
            ("ATL-7 | installation d'ATL-7 annulée.", no.clone()),
            ("ATL-7 | installation échouée.", no.clone()),
            ("ATL-7 | l'installation a échoué.", no.clone()),
            ("ATL-7 | l'installation n'a pas été faite.", no.clone()),
            ("ATL-7 | l'installation n’est pas terminée.", no.clone()),
            // Later, under a condition, in part, or asked.
            ("ATL-7 installé demain.", vec![]),
            ("ATL-7 sera bientôt installé.", vec![]),
            ("ATL-7 va être installé.", vec![]),
            ("ATL-7 : dès qu'il est installé, relire.", vec![]),
            ("Si ATL-7 est installé, relire.", vec![]),
            ("ATL-7 partiellement installé.", vec![]),
            ("ATL-7 installé ? non.", vec![]),
            ("ATL-7 : mise en service demain.", vec![]),
            // Said to be missing, in other words.
            ("ATL-7 non encore installé.", no.clone()),
            ("ATL-7 : les fichiers n'ont pas été installés.", no.clone()),
            ("ATL-7 n'est toujours pas installé.", no.clone()),
            // The word describes something: it does not say that the mission was installed.
            ("ATL-7 : corrections absentes de l'application installée.", vec![]),
            ("ATL-7 : la version installée ne change pas.", vec![]),
            ("ATL-7 : aucun fichier installé.", vec![]),
            ("ATL-7 : dépendance installée.", vec![]),
            // And what has always been understood stays so.
            ("ATL-7 : l'application est installée.", yes.clone()),
            ("ATL-7 | Aurore l'a installé hier.", yes.clone()),
            ("ATL-7 est resté en service.", yes.clone()),
            ("ATL-7 | paquet prêt, **non installé**.", no.clone()),
            ("ATL-7 | installé le 3. ATL-8 non installé.", vec![("ATL-7", true), ("ATL-8", false)]),
        ]);
    }

    #[test]
    fn the_stages_of_an_installation_are_told_apart() {
        use Install::*;
        for (s, want) in [
            ("Installation envisagée.", Planned),
            ("Installation prévue demain.", Planned),
            ("Sera installé demain.", Planned),
            ("Installation demandée.", Asked),
            ("Attend l'autorisation d'installer.", Asked),
            ("Installation autorisée.", Authorised),
            ("Autorisation d’installer accordée.", Authorised),
            ("Installation en cours.", Running),
            ("Installation autorisée et faite.", Done),
            ("Installation réussie.", Done),
            ("Installé.", Done),
            ("Installation échouée.", Failed),
            ("Installation annulée.", Cancelled),
            ("Installation autorisée mais non réalisée.", NotDone),
            ("Non installé.", NotDone),
            ("Installé ?", Unknown),
            ("Installeur prêt.", Unknown),
            ("Rien à dire.", Unknown),
        ] {
            assert_eq!(install_state(s), want, "{s}");
        }
        let settled: Vec<_> = [Planned, Asked, Authorised, Running, Unknown, Done, Failed, Cancelled, NotDone].iter().map(|i| i.settled()).collect();
        assert_eq!(settled, [None, None, None, None, None, Some(true), Some(false), Some(false), Some(false)]);
    }

    #[test]
    fn a_quotation_is_set_aside_before_the_line_is_cut_into_sentences() {
        let yes = vec![("ATL-7", true)];
        all(&[
            ("ATL-7 | note “Début. Non installé. Fin”", vec![]),
            ("ATL-7 | note « Début. Non installé. Fin »", vec![]),
            ("ATL-7 | note \"Début. Non installé. Fin\"", vec![]),
            ("ATL-7 | note ‘Début. Non installé. Fin’", vec![]),
            ("ATL-7 | note 'Début. Non installé. Fin'", vec![]),
            ("ATL-7 | note „Début. Non installé. Fin“", vec![]),
            ("ATL-7 | installé hier. Note « Début. Non installé. Fin ».", yes.clone()),
            // Separators, bold and code of Markdown inside a quotation, and a quoted line.
            ("ATL-7 | installé. Note « a | Non installé | b ».", yes.clone()),
            ("ATL-7 | installé. Note « **Non installé.** Voir - la suite ».", yes.clone()),
            ("ATL-7 | la mention `non installé` est retirée du texte.", vec![]),
            ("> ATL-7 non installé.", vec![]),
            ("ATL-7 | ancienne mention « non installé » remplacée.", vec![]),
            // One quotation inside another.
            ("ATL-7 | note « il dit “Fin. Non installé.” Puis rien. Non installé. »", vec![]),
            ("ATL-7 | note « a « b. Non installé. » Non installé. »", vec![]),
            // Never closed, or never opened: nothing is worked out from the doubtful part.
            ("ATL-7 | installé. Note « Début. Non installé. Fin", yes.clone()),
            ("ATL-7 | note “Début. Non installé.", vec![]),
            ("ATL-7 | note \"Début. Non installé.", vec![]),
            ("ATL-7 : début. Non installé. Fin »", vec![]),
            // An inch mark is not a quotation mark.
            ("ATL-7, écran de 27\" : non installé.", vec![("ATL-7", false)]),
            ("ATL-7, écrans de 27\" et 32\" : non installé.", vec![("ATL-7", false)]),
            ("ATL-7, écran de 27” : non installé.", vec![("ATL-7", false)]),
            ("ATL-7 | note \"écran de 27\" non installé. Fin\"", vec![]),
            // An apostrophe is not one either.
            ("ATL-7 : l'outil d'Aurore n'est pas installé, c'est dit.", vec![("ATL-7", false)]),
            // The name of a mission may be quoted; one named inside a longer quotation is not the subject.
            ("« ATL-7 » installé hier.", yes.clone()),
            ("`ATL-7` installé hier.", yes.clone()),
            ("ATL-7 | la note « ATL-9 prêt » est fausse, installé hier.", vec![]),
            ("ATL-7 | « ATL-8 et ATL-9 » installés.", vec![]),
        ]);
        // The sentence shown is the whole one, quotation included.
        assert_eq!(sentences("Prêt. Note « a. B | c ». Fin."), ["Prêt.", "Note « a. B | c ».", "Fin."]);
        assert_eq!(deduce_status("prêt. Note “Début. Annulé. Fin”", false).unwrap(), ("ready", "prêt.".to_string()));
        assert_eq!(deduce_status("note “Début. Annulé. Fin”", false), None);
    }

    #[test]
    fn a_lone_quotation_mark_never_stops_the_reading() {
        for mark in ["«", "»", "‹", "›", "“", "”", "„", "\"", "'", "‘", "’", "`"] {
            for line in [format!("{mark} ATL-7 installé"), format!("ATL-7 installé {mark}"), format!("ATL-7 installé. {mark}"), format!("{mark}"), format!("{mark}{mark}"), format!("ATL-7 {mark}{mark} installé"), format!("{mark} "), format!("- {mark}\n")] {
                let _ = (installed(&line, &HashSet::new()), sentences(&line), deduce_status(&line, false));
            }
        }
        assert_eq!(installed("ATL-7 installé «", &HashSet::new()), io(&[("ATL-7", true)]), "nothing is quoted");
    }

    #[test]
    fn a_negation_is_seen_however_it_is_written() {
        let no = vec![("ATL-7", false)];
        all(&[
            ("ATL-7 : Installé : non", no.clone()),
            ("ATL-7 : Installé\u{a0}: non", no.clone()),
            ("ATL-7 | Installé : non", no.clone()),
            ("ATL-7 (installé : non)", no.clone()),
            ("ATL-7 — installé : pas encore", no.clone()),
            ("ATL-7 installé (pas encore)", no.clone()),
            ("ATL-7 non-installé", no.clone()),
            ("ATL-7 : **non** installé", no.clone()),
            ("ATL-7 : *pas* installé", no.clone()),
            ("ATL-7 _non_ installé", no.clone()),
            ("ATL-7 non  installé", no.clone()),
            ("ATL-7 non\u{a0}installé", no.clone()),
            ("ATL-7 pas\u{202f}encore installé", no.clone()),
            ("ATL-7 non 'installé", no.clone()),
            ("ATL-7 : n'est « pas » installé", no.clone()),
            ("ATL-7 : \"pas\" installé", no.clone()),
            ("ATL-7 nullement installé", no.clone()),
            ("ATL-7 n'est installé nulle part", no.clone()),
            ("ATL-7 installé [non]", no.clone()),
            // Not clear enough: nothing is worked out.
            ("ATL-7 : pas, à ce jour, installé", vec![]),
            ("ATL-7 : non (pas encore) installé", no.clone()),
            ("ATL-7 : ~~installé~~", vec![]),
            ("ATL-7 : n'est installé que sur le PC de test", vec![]),
            ("ATL-7 : le hook n'est pas réinstallé", vec![]),
            // A negation about something else changes nothing.
            ("ATL-7 installé, non commité", vec![("ATL-7", true)]),
            ("ATL-7 : installé : non testé", vec![("ATL-7", true)]),
            ("ATL-7 non commité, installé hier", vec![("ATL-7", true)]),
            ("ATL-7 : **installé** le 3", vec![("ATL-7", true)]),
        ]);
    }

    #[test]
    fn an_installation_undone_afterwards_is_not_said_to_be_there() {
        let yes = vec![("ATL-7", true)];
        all(&[
            ("ATL-7 : installé puis annulé", vec![]),
            ("ATL-7 : installé, puis refusé", vec![]),
            ("ATL-7 : installé puis abandonné", vec![]),
            ("ATL-7 : installé puis supprimé", vec![]),
            ("ATL-7 : installé puis revenu en arrière", vec![]),
            ("ATL-7 : installé puis rollback", vec![]),
            ("ATL-7 : installé, puis restauré à l'ancienne version", vec![]),
            ("ATL-7 installé le 3. Retiré le 5.", vec![]),
            ("ATL-7 installé le 3. Retiré le 5 mars 2027 à 14 h 05.", vec![]),
            ("ATL-7 installé le 3. Retiré hier par Aurore.", vec![]),
            ("ATL-7 installé le 3. Annulé avec l'accord d'Aurore.", vec![]),
            ("ATL-7 installé le 3 ; Retour arrière le 5.", vec![]),
            ("ATL-7 | installé le 3 | annulé le 5", vec![]),
            ("ATL-7 : installé. Puis supprimé.", vec![]),
            ("ATL-7 : installé. Finalement non.", vec![]),
            ("ATL-7 : installé. Faux.", vec![]),
            ("| ATL-7 | installé | non |", vec![]),
            ("ATL-7 : désinstallé puis réinstallé", vec![]),
            ("ATL-7 installé le 3. Désinstallé le 5.", vec![("ATL-7", true), ("ATL-7", false)]),
            // What follows is about something else.
            ("ATL-7 installé. Non commité.", yes.clone()),
            ("ATL-7 installé. Retour arrière : relancer le script.", yes.clone()),
            ("ATL-7 installé. Retour arrière prêt.", yes.clone()),
            ("ATL-7 installé. ATL-6 retiré le 5.", yes.clone()),
            ("ATL-7 installé puis vérifié", yes.clone()),
            ("ATL-7 réinstallé après la panne", yes.clone()),
            ("ATL-7 installé le 3. Commité ? Non.", yes.clone()),
            ("ATL-7 installé le 3. Poussé ? Pas encore.", yes.clone()),
            ("ATL-7 installé le 3. Supprimé hier le fichier temporaire.", yes.clone()),
            ("ATL-7 installé le 3. Retiré le 4 le mode debug.", yes.clone()),
            ("ATL-7 | installé le 3 | retiré le 4 le mode debug", yes.clone()),
            ("ATL-7 installé. Restauré par défaut : le thème.", yes.clone()),
            ("ATL-7 installé. Plus. Voir REVIEW.md.", yes.clone()),
        ]);
    }

    #[test]
    fn what_is_expected_supposed_or_partial_is_not_an_installation() {
        let yes = vec![("ATL-7", true)];
        all(&[
            ("ATL-7 : vérifier qu'il est installé", vec![]),
            ("ATL-7 : contrôler que le paquet est installé", vec![]),
            ("ATL-7 : confirmer que c'est installé", vec![]),
            ("ATL-7 : à vérifier : installé", vec![]),
            ("ATL-7 : objectif : installé avant vendredi", vec![]),
            ("ATL-7 : critère d'acceptation : installé", vec![]),
            ("ATL-7 : attendu : installé", vec![]),
            ("ATL-7 : cible : installé le 5", vec![]),
            ("ATL-7 : TODO installé", vec![]),
            ("ATL-7 supposé installé", vec![]),
            ("ATL-7 semble installé", vec![]),
            ("ATL-7 probablement installé", vec![]),
            ("ATL-7 sans doute installé", vec![]),
            ("ATL-7 censé être là, je crois qu'il est installé", vec![]),
            ("ATL-7 à peine installé", vec![]),
            ("ATL-7 installé seulement après accord", vec![]),
            ("ATL-7 : Codex dit que c'est installé", vec![]),
            ("ATL-7 installé en partie", vec![]),
            ("ATL-7 installé à moitié", vec![]),
            ("ATL-7 installé sauf le hook", vec![]),
            ("ATL-7 installé en théorie", vec![]),
            ("ATL-7 : installation terminée à 80 %", vec![]),
            ("ATL-7 : installation terminée sauf le hook", vec![]),
            ("ATL-7 : installation terminée avec erreurs", vec![]),
            // A failure of something else, or one that was made good.
            ("ATL-7 : le test d'installation a échoué", vec![]),
            ("ATL-7 : première installation échouée, deuxième réussie", vec![]),
            ("ATL-7 : documentation d'installation terminée", vec![]),
            ("ATL-7 : notice d'installation faite", vec![]),
            ("ATL-7 : assistant d’installation terminé, installation réussie", yes.clone()),
            ("ATL-7 : tentative d'installation échouée", vec![("ATL-7", false)]),
            // The same words after the statement leave it as it is.
            ("ATL-7 : installation terminée à 100 %", yes.clone()),
            ("ATL-7 : installation terminée, seulement 2 remarques", yes.clone()),
            ("ATL-7 installé à 14 h 05 seulement", yes.clone()),
            ("ATL-7 installé, à vérifier en réel", yes.clone()),
            ("ATL-7 installé le 3, résultat attendu", yes.clone()),
            ("ATL-7 installé à 14 h 05, contrôler les journaux", yes.clone()),
        ]);
    }

    #[test]
    fn words_without_a_mission_are_about_the_first_one_until_another_one_is_spoken_of() {
        let yes = vec![("ATL-7", true)];
        all(&[
            // Another mission begins a cell or a sentence: nothing says which one the next words are about.
            ("ATL-7 | installé le 3 | ATL-8 | non installé", yes.clone()),
            ("ATL-7 | non installé | ATL-8 | installé le 3", vec![("ATL-7", false)]),
            ("| ATL-7 | prêt | ATL-8 | installé |", vec![]),
            ("- ATL-7 | ATL-6 terminé | installé le 3", vec![]),
            ("- ATL-7 Claude | ATL-6 | installé le 3", vec![]),
            ("ATL-7 prêt. ATL-8 relu. Installé hier.", vec![]),
            ("ATL-7 prêt. ATL-8 relu. ATL-7 : corrigé. Installé hier.", yes.clone()),
            // One that is only mentioned does not take the place of the subject.
            ("ATL-7 prêt. Part d'ATL-6. Installé hier.", yes.clone()),
            ("- ATL-7 Claude | remplace ATL-6. Installé hier.", yes.clone()),
            ("- ATL-7 Claude | remplace ATL-6 | installé hier", yes.clone()),
        ]);
    }

    #[test]
    fn status_is_deduced_from_the_first_matching_word_of_the_fixed_order() {
        assert_eq!(deduce_status("paquet prêt. Relecture de Codex demandée.", false).unwrap().0, "waiting_review");
        assert_eq!(deduce_status("lancé, mais bloqué par ATL-02.", false).unwrap().0, "blocked");
        assert_eq!(deduce_status("annulé. Terminé avant.", false).unwrap().0, "cancelled");
        assert_eq!(deduce_status("A à D terminées.", false).unwrap().0, "completed");
        assert_eq!(deduce_status("pas terminé, en cours.", false).unwrap().0, "in_progress");
        assert_eq!(deduce_status("rien à dire.", false), None);
        assert_eq!(deduce_status("livré chez le propriétaire.", true).unwrap().0, "completed");
        assert_eq!(deduce_status("accord du propriétaire demandé.", false).unwrap().0, "waiting_approval");
    }

    #[test]
    fn a_task_bullet_gives_owner_groups_and_nested_parts() {
        let tasks = "# Missions\n- ATL-01 Codex | première analyse terminée | voir CODEX.md\n- ATL-02 | lancé. Fiabilisation.\n  - A et C | Rust développé et testé.\n  - B | Codex | correctif prêt.\n- ATL-10 A/B/C | paquet relu et validé.\n- ATL-11 Claude | installé le 3 mars.\n- BOU-05 | prêt, non installé.\n";
        let cfg = DocsCfg::new("Aurore", 1_800_000_000_000);
        let p = docs::parse(&[DocIn { name: "TASKS.md", text: tasks }], &cfg);
        let by = |id: &str| p.missions.iter().find(|m| m.id == id).unwrap_or_else(|| panic!("no {id}"));
        assert_eq!(by("ATL-01").status.value, "completed");
        assert_eq!(by("ATL-01").owner.as_ref().unwrap().value, "codex");
        assert_eq!(by("ATL-01").report.as_ref().unwrap().value, "CODEX.md");
        assert_eq!(by("ATL-01").status.origin, crate::coord::Origin::Deduced);
        assert_eq!(by("ATL-02").status.value, "in_progress");
        assert_eq!(by("ATL-02 A").status.value, "unknown");
        assert_eq!(by("ATL-02 B").owner.as_ref().unwrap().value, "codex");
        assert!(p.missions.iter().any(|m| m.id == "ATL-02 C"));
        for part in ["ATL-10 A", "ATL-10 B", "ATL-10 C"] {
            assert_eq!(by(part).status.value, "completed");
        }
        assert_eq!(by("ATL-11").installed.as_ref().unwrap().value, "yes");
        assert_eq!(by("ATL-11").status.value, "completed");
        assert_eq!(by("BOU-05").installed.as_ref().unwrap().value, "no");
        assert_eq!(by("BOU-05").status.value, "ready");
    }
}
