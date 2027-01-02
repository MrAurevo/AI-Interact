//! The steps an AI listed for the request it is on, pure part: played again from the last bytes of its transcript. Only numbers come out of
//! here, never the text of a step.
use crate::talks::Ai;
use regex::bytes::Regex;
use serde::Serialize;
use serde_json::Value;
use std::sync::OnceLock;

/// `done` of `total`, and how many are under way. A step that was cancelled is in none of them, so `total` can be 0: nothing to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct Steps {
    pub done: usize,
    pub total: usize,
    pub doing: usize,
}
impl Steps {
    /// The same list once the AI is at rest. The last step stays under way when a turn ends well: when it is the only one left, it is done.
    pub fn at_rest(self) -> Steps {
        if self.doing == 1 && self.done + 1 == self.total {
            return Steps { done: self.total, doing: 0, ..self };
        }
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Mark {
    Pending,
    Doing,
    Done,
    Cancelled,
}

enum Call {
    /// A whole list: it takes the place of the one before.
    List(Vec<Mark>),
    /// A change to the list there is. The steps are counted from 1.
    Change { done: Vec<usize>, advance: bool, start: Option<usize> },
}

/// A list as it stands, to go on with when its transcript grows. What the steps say is not in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan(Vec<Mark>);
impl Plan {
    pub fn steps(&self) -> Steps {
        count(&self.0)
    }
}

/// Whose list is looked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whose {
    /// The conversation itself.
    Talk(Ai),
    /// An agent inside a conversation with Claude, which has a transcript and a list of its own.
    Agent,
}

/// The lines that may hold a call: most are long and do not.
fn named(line: &&[u8]) -> bool {
    static NAMED: OnceLock<Regex> = OnceLock::new();
    NAMED.get_or_init(|| Regex::new("update_plan|TodoWrite").unwrap()).is_match(line)
}

/// The last list of steps in these bytes, the end of a transcript, with what was changed in it since. `None`: no list in there, and it may be
/// further up. `starts_mid_line`: the first line is cut, and left out.
pub fn last_plan(whose: Whose, bytes: &[u8], starts_mid_line: bool) -> Option<Plan> {
    let from = if starts_mid_line { bytes.iter().position(|b| *b == b'\n')? + 1 } else { 0 };
    let mut since = Vec::new(); // the latest first
    for line in bytes[from..].rsplit(|b| *b == b'\n').filter(named) {
        for call in calls(whose, line).into_iter().rev() {
            match call {
                Call::List(mut marks) => {
                    since.iter().rev().for_each(|c| change(&mut marks, c));
                    return Some(Plan(marks));
                }
                other => since.push(other),
            }
        }
    }
    None
}

/// The same, counted.
pub fn last_steps(ai: Ai, bytes: &[u8], starts_mid_line: bool) -> Option<Steps> {
    last_plan(Whose::Talk(ai), bytes, starts_mid_line).map(|p| p.steps())
}

/// What the whole lines written since then change in it.
pub fn go_on(plan: &mut Option<Plan>, whose: Whose, lines: &[u8]) {
    for call in lines.split(|b| *b == b'\n').filter(named).flat_map(|l| calls(whose, l)) {
        match (call, plan.as_mut()) {
            (Call::List(marks), _) => *plan = Some(Plan(marks)),
            (other, Some(p)) => change(&mut p.0, &other),
            _ => {} // a change to a list that was never seen
        }
    }
}

/// The calls of one line, in order. Nothing for a line that is cut, or that only speaks of them.
fn calls(whose: Whose, line: &[u8]) -> Vec<Call> {
    let Ok(v) = serde_json::from_slice::<Value>(line) else { return Vec::new() };
    match whose {
        // The lines of an agent say that they are its own.
        Whose::Talk(Ai::Claude) | Whose::Agent if v["type"] == "assistant" && (v["isSidechain"] == true) == (whose == Whose::Agent) => {
            v["message"]["content"].as_array().into_iter().flatten().filter(|b| b["type"] == "tool_use").filter_map(claude_call).collect()
        }
        Whose::Talk(Ai::Codex) if v["type"] == "response_item" => codex_call(&v["payload"]).into_iter().collect(),
        _ => Vec::new(),
    }
}

fn claude_call(block: &Value) -> Option<Call> {
    let (name, input) = (block["name"].as_str()?, &block["input"]);
    if name == "TodoWrite" {
        return marks(&input["todos"]).map(Call::List); // an empty one clears the list
    }
    if !name.ends_with("update_plan") {
        return None;
    }
    if let Some(list) = marks(&input["items"]).filter(|l| !l.is_empty()) {
        return Some(Call::List(list));
    }
    let done = input["done"].as_array().into_iter().flatten().filter_map(number).collect();
    Some(Call::Change { done, advance: input["advance"] == true, start: number(&input["start"]) })
}

/// Codex gives its whole list each time, as a text.
fn codex_call(p: &Value) -> Option<Call> {
    if p["type"] != "function_call" || p["name"] != "update_plan" {
        return None;
    }
    let arguments: Value = serde_json::from_str(p["arguments"].as_str()?).ok()?;
    marks(&arguments["plan"]).map(Call::List)
}

fn marks(list: &Value) -> Option<Vec<Mark>> {
    let mark = |step: &Value| {
        let status = step.as_object()?.get("status").and_then(Value::as_str);
        Some(match status.unwrap_or("") {
            "completed" => Mark::Done,
            "in_progress" => Mark::Doing,
            "cancelled" | "canceled" => Mark::Cancelled,
            _ => Mark::Pending,
        })
    };
    list.as_array()?.iter().map(mark).collect()
}

/// `2`, `2.0` and `"2"`.
fn number(v: &Value) -> Option<usize> {
    let n = v.as_f64().or_else(|| v.as_str()?.trim().parse().ok())?;
    (n.fract() == 0.0 && (1.0..=10_000.0).contains(&n)).then_some(n as usize)
}

fn change(marks: &mut [Mark], call: &Call) {
    let Call::Change { done, advance, start } = call else { return };
    for n in done {
        if let Some(m) = marks.get_mut(n - 1) {
            *m = Mark::Done;
        }
    }
    let leave = |marks: &mut [Mark], now: Mark| marks.iter_mut().filter(|m| **m == Mark::Doing).for_each(|m| *m = now);
    if *advance {
        leave(marks, Mark::Done);
        if let Some(next) = marks.iter_mut().find(|m| **m == Mark::Pending) {
            *next = Mark::Doing;
        }
    }
    if let Some(n) = start.filter(|n| *n <= marks.len()) {
        leave(marks, Mark::Pending);
        marks[n - 1] = Mark::Doing;
    }
}

fn count(marks: &[Mark]) -> Steps {
    let of = |mark: Mark| marks.iter().filter(|m| **m == mark).count();
    Steps { done: of(Mark::Done), total: marks.len() - of(Mark::Cancelled), doing: of(Mark::Doing) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// One line of a transcript of Claude that calls a tool.
    fn tool(name: &str, input: Value) -> String {
        json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "t", "name": name, "input": input}]}}).to_string()
    }
    fn plan(input: Value) -> String {
        tool("mcp__turn__update_plan", input)
    }
    /// `x` done, `>` under way, `-` cancelled, `.` to do.
    fn list(key: &str, marks: &str) -> Value {
        let status = |c| match c {
            'x' => "completed",
            '>' => "in_progress",
            '-' => "cancelled",
            _ => "pending",
        };
        json!({ key: marks.chars().map(|c| json!({"content": "Paint the blue door", "step": "Paint the blue door", "status": status(c)})).collect::<Vec<_>>() })
    }
    fn items(marks: &str) -> String {
        plan(list("items", marks))
    }
    fn codex(marks: &str) -> String {
        json!({"type": "response_item", "payload": {"type": "function_call", "name": "update_plan", "call_id": "c", "arguments": list("plan", marks).to_string()}}).to_string()
    }
    fn said(text: &str) -> String {
        json!({"type": "assistant", "message": {"content": [{"type": "text", "text": text}]}}).to_string()
    }
    /// `(done, total, doing)`.
    fn read(ai: Ai, lines: &[String]) -> Option<(usize, usize, usize)> {
        last_steps(ai, lines.join("\n").as_bytes(), false).map(|s| (s.done, s.total, s.doing))
    }
    fn claude(lines: &[String]) -> Option<(usize, usize, usize)> {
        read(Ai::Claude, lines)
    }

    #[test]
    fn a_list_is_counted() {
        assert_eq!(claude(&[items("xx>..")]), Some((2, 5, 1)));
        assert_eq!(claude(&[tool("TodoWrite", list("todos", "x>."))]), Some((1, 3, 1)));
        assert_eq!(claude(&[items("x-.>")]), Some((1, 3, 1)), "a cancelled step is not counted");
        assert_eq!(claude(&[items("--")]), Some((0, 0, 0)));
    }

    #[test]
    fn each_call_moves_the_list_on() {
        let (next, go) = (|| plan(json!({"advance": true})), |done: Value, start: u32| plan(json!({"done": done, "start": start})));
        assert_eq!(claude(&[items(">..."), next()]), Some((1, 4, 1)));
        assert_eq!(claude(&[items(">..."), next(), said("x"), next(), next()]), Some((3, 4, 1)));
        assert_eq!(claude(&[items(">..."), next(), next(), next(), next(), next()]), Some((4, 4, 0)), "nothing after the last one");
        assert_eq!(claude(&[items(">..."), go(json!([1, 2]), 4)]), Some((2, 4, 1)));
        assert_eq!(claude(&[items(">..."), go(json!([]), 3)]), Some((0, 4, 1)), "the one left aside is to do again");
        assert_eq!(claude(&[items(">..."), go(json!([1]), 3), next()]), Some((2, 4, 1)), "then the one that was passed over");
        assert_eq!(claude(&[items(">..."), plan(json!({"done": [1]}))]), Some((1, 4, 0)));
        assert_eq!(claude(&[items(">-.."), next()]), Some((1, 3, 1)), "a cancelled step is never begun");
    }

    #[test]
    fn a_later_list_takes_the_place_of_the_first() {
        assert_eq!(claude(&[items("xxxx"), plan(json!({"advance": true})), items(">.")]), Some((0, 2, 1)));
        assert_eq!(claude(&[items(">.."), tool("TodoWrite", list("todos", ""))]), Some((0, 0, 0)), "the list was cleared");
        assert_eq!(claude(&[items(">.."), items("")]), Some((0, 3, 1)), "a plan is never empty: refused by the app");
    }

    #[test]
    fn the_calls_of_one_line_are_in_order() {
        let both = json!({"type": "assistant", "message": {"content": [
            {"type": "tool_use", "name": "x__update_plan", "input": list("items", ">..")},
            {"type": "tool_use", "name": "x__update_plan", "input": {"advance": true}}]}});
        assert_eq!(claude(&[items("xxxxx"), both.to_string()]), Some((1, 3, 1)));
    }

    #[test]
    fn what_is_not_a_step_is_left_out() {
        let odd = plan(json!({"done": [0, 9, -1, 1.5, "no", null, 99999999999u64], "start": 12, "advance": "yes"}));
        assert_eq!(claude(&[items(">.."), odd]), Some((0, 3, 1)));
        assert_eq!(claude(&[items(">.."), plan(json!({"done": ["1", 2.0], "start": "3"}))]), Some((2, 3, 1)));
        assert_eq!(claude(&[items(">."), plan(json!({"items": ["a", "b", "c"]}))]), Some((0, 2, 1)), "not a list of steps");
        assert_eq!(claude(&[items(">."), plan(json!({"items": [{"content": "a"}, {"content": "b", "status": "soon"}]}))]), Some((0, 2, 0)));
    }

    #[test]
    fn a_line_that_only_speaks_of_it_changes_nothing() {
        let result = json!({"type": "user", "message": {"content": [{"type": "tool_result", "content": items("xxxx")}]}}).to_string();
        let mut agent: Value = serde_json::from_str(&items("xxxxxx")).unwrap();
        agent["isSidechain"] = json!(true);
        let other = tool("Bash", json!({"command": "grep update_plan", "items": [{"status": "completed"}]}));
        assert_eq!(claude(&[items(">."), said("update_plan and TodoWrite"), result, agent.to_string(), other]), Some((0, 2, 1)));
    }

    #[test]
    fn a_cut_line_is_left_out() {
        let (first, second) = (items("xx>."), plan(json!({"advance": true})));
        let text = format!("{first}\n{second}\n");
        // The file is being written: its last line is not whole.
        assert_eq!(last_steps(Ai::Claude, &text.as_bytes()[..text.len() - 4], false), Some(Steps { done: 2, total: 4, doing: 1 }));
        // The window begins inside the list: what is left tells nothing, more has to be read.
        assert_eq!(last_steps(Ai::Claude, &text.as_bytes()[9..], true), None);
        assert_eq!(last_steps(Ai::Claude, &first.as_bytes()[9..], true), None, "one line, and it is cut");
        let more = format!("{first}\n{text}");
        assert_eq!(last_steps(Ai::Claude, &more.as_bytes()[9..], true), Some(Steps { done: 3, total: 4, doing: 1 }));
        // Not a character cut in two, nor bytes that are no text.
        assert_eq!(last_steps(Ai::Claude, &[b"\xa9 update_plan \xff\n", text.as_bytes()].concat(), false), Some(Steps { done: 3, total: 4, doing: 1 }));
    }

    #[test]
    fn a_transcript_with_no_list_says_so() {
        assert_eq!(claude(&[]), None);
        assert_eq!(claude(&[said("hello"), plan(json!({"advance": true}))]), None, "a change to a list that is not there");
        assert_eq!(last_steps(Ai::Claude, b"", true), None);
    }

    #[test]
    fn codex_gives_its_whole_list_each_time() {
        assert_eq!(read(Ai::Codex, &[codex(">.."), codex("xx>")]), Some((2, 3, 1)));
        let event = json!({"type": "event_msg", "payload": {"type": "item_completed", "text": "update_plan"}}).to_string();
        let broken = json!({"type": "response_item", "payload": {"type": "function_call", "name": "update_plan", "arguments": "{\"plan\":"}}).to_string();
        let output = json!({"type": "response_item", "payload": {"type": "function_call_output", "call_id": "c", "output": "update_plan"}}).to_string();
        assert_eq!(read(Ai::Codex, &[codex("x>"), event, broken, output]), Some((1, 2, 1)));
        // Each AI has its own way to write it.
        assert_eq!(read(Ai::Codex, &[items("x>")]), None);
        assert_eq!(claude(&[codex("x>")]), None);
    }

    #[test]
    fn the_last_step_is_done_once_the_ai_is_at_rest() {
        let rest = |marks: &str| last_steps(Ai::Claude, items(marks).as_bytes(), false).unwrap().at_rest();
        assert_eq!(rest("xxxx>"), Steps { done: 5, total: 5, doing: 0 });
        assert_eq!(rest("xx-x>"), Steps { done: 4, total: 4, doing: 0 });
        assert_eq!(rest("xxx>."), Steps { done: 3, total: 5, doing: 1 }, "another one is left: it stopped on the way");
        assert_eq!(rest("xxxx."), Steps { done: 4, total: 5, doing: 0 }, "never begun");
        assert_eq!(rest("xxxxx"), Steps { done: 5, total: 5, doing: 0 });
        assert_eq!(rest("--"), Steps::default());
    }

    #[test]
    fn a_list_goes_on_with_what_is_written_since() {
        let next = || plan(json!({"advance": true}));
        let all = [items("xxx"), items(">..."), next(), said("x"), plan(json!({"done": [2], "start": 4})), next(), items(">."), next()];
        // Cut anywhere, the two parts say the same as the whole.
        for cut in 0..=all.len() {
            for ai in [Whose::Talk(Ai::Claude), Whose::Talk(Ai::Codex)] {
                let mut p = last_plan(ai, all[..cut].join("\n").as_bytes(), false);
                go_on(&mut p, ai, format!("{}\n", all[cut..].join("\n")).as_bytes());
                assert_eq!(p, last_plan(ai, all.join("\n").as_bytes(), false), "{cut} {ai:?}");
            }
        }
        let mut none = None;
        go_on(&mut none, Whose::Talk(Ai::Claude), next().as_bytes());
        assert_eq!(none, None);
    }

    #[test]
    fn an_agent_has_a_list_of_its_own() {
        let mut own: Value = serde_json::from_str(&items("x>.")).unwrap();
        own["isSidechain"] = json!(true);
        let text = [own.to_string(), items("xxxx")].join("\n");
        let of = |w| last_plan(w, text.as_bytes(), false).map(|p| p.steps());
        assert_eq!(of(Whose::Agent), Some(Steps { done: 1, total: 3, doing: 1 }));
        assert_eq!(of(Whose::Talk(Ai::Claude)), Some(Steps { done: 4, total: 4, doing: 0 }));
    }

    #[test]
    fn no_text_comes_out() {
        let p = last_plan(Whose::Talk(Ai::Claude), items("x>").as_bytes(), false).unwrap();
        assert_eq!(format!("{p:?}"), "Plan([Done, Doing])");
        let s = p.steps();
        assert_eq!(serde_json::to_string(&s).unwrap(), r#"{"done":1,"total":2,"doing":1}"#);
    }
}
