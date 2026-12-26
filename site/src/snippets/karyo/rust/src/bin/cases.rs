//! Five moments, each with the home-made loop and with Karyo: cases CASE home|karyo [begin|again]
//!
//! Prints what happened as JSON, the same as cases.py. What stands under `//: CASE` is shown on the page.

use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use karyo::creature::conversation::{self, Line, Message};
use karyo::creature::protocol::Input;
use karyo::creature::vocab::{Decision, Named, Run, StopFor, ToolCall};
use karyo_pieces::homemade::{turn, Call, Said, Stopped};
use karyo_pieces::host::{event, Agent, Fault, Host, Opened, Piece};
use karyo_pieces::kept::{in_memory, open};
use serde_json::{json, Value};

#[derive(Clone)]
enum Bit {
    Text(&'static str),
    Call(&'static str, &'static str, &'static str),
}
use Bit::Text;

const FERN: Bit = Bit::Call("a", "water", "fern");
const DIG: Bit = Bit::Call("a", "dig", "");

type Answers = VecDeque<Vec<Bit>>;
type Log = Arc<Mutex<Vec<Value>>>;
/// A tool: its name, its argument, and what tells it to stop.
type Tool = Arc<
    dyn Fn(&str, &str, &Receiver<()>) -> Result<String, Stopped>
        + Send
        + Sync,
>;
fn told(log: &Log, who: &str, text: &str) {
    log.lock().unwrap().push(json!([who, text]));
}

fn wait(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
}

fn user(content: &str) -> Said {
    Said { role: "user", content: content.into(), ..Said::default() }
}

fn home_model(
    answers: Vec<Vec<Bit>>,
    log: Log,
) -> impl FnMut(&[Said]) -> Said {
    let mut answers = Answers::from(answers);
    move |_| {
        let mut said = Said { role: "assistant", ..Said::default() };
        for bit in answers.pop_front().unwrap() {
            match bit {
                Bit::Text(text) => said.content += text,
                Bit::Call(id, name, args) => said.calls.push(Call {
                    id: id.into(),
                    name: name.into(),
                    args: args.into(),
                }),
            }
        }
        if !said.content.is_empty() {
            told(&log, "model", &said.content);
        }
        said
    }
}

/// The agent of a case: answers written down before, one tool, and an order.
struct Told {
    answers: Mutex<Answers>,
    tool: Tool,
    log: Log,
}

impl Agent for Told {
    fn model(&self, _line: &Line<String>) -> impl Iterator<Item = Piece> {
        let answer = self.answers.lock().unwrap().pop_front().unwrap();
        answer.into_iter().map(|bit| match bit {
            Bit::Text(text) => {
                told(&self.log, "model", text);
                Piece::Text(text.into())
            }
            Bit::Call(id, name, args) => {
                Piece::Call(ToolCall::new(id, name, args.into()))
            }
        })
    }

    //: order
    fn may(&self, call: &ToolCall<String>) -> Decision<String> {
        let ordered = call.name == "water";
        Decision::Run(Run {
            ordered,
            ..Run::new(&call.name, call.args.clone())
        })
    }
    //: end

    fn tool(
        &self,
        run: &Run<String>,
        stopped: &Receiver<()>,
    ) -> Result<String, String> {
        (self.tool)(&run.name, &run.args, stopped)
            .map_err(|_| "[stopped]".into())
    }
}

fn host(
    opened: std::io::Result<Opened>,
    answers: Vec<Vec<Bit>>,
    tool: Tool,
    log: Log,
) -> Host<Told> {
    let answers = Mutex::new(answers.into());
    Host::new(Told { answers, tool, log }, opened.unwrap()).unwrap()
}

fn row(role: &str, content: &str, calls: Vec<&str>) -> Value {
    let who = match role {
        "user" => "you",
        "assistant" => "model",
        _ => "tool",
    };
    let calls = calls.iter().map(|name| format!("[wants {name}]"));
    let words: Vec<String> = Some(content.to_string())
        .into_iter()
        .filter(|one| !one.is_empty())
        .chain(calls)
        .collect();
    json!([who, words.join(" ")])
}

fn home_rows(messages: &[Said]) -> Vec<Value> {
    messages
        .iter()
        .map(|one| {
            row(
                one.role,
                &one.content,
                one.calls.iter().map(|call| call.name.as_str()).collect(),
            )
        })
        .collect()
}

fn rows(messages: &[Arc<Message<String>>]) -> Vec<Value> {
    let of = |one: &Arc<Message<String>>| {
        row(
            one.role.name(),
            one.content().map_or("", |text| text),
            one.calls.iter().map(|call| call.name.as_str()).collect(),
        )
    };
    messages.iter().map(of).collect()
}

fn say(home: bool, log: Log) -> Value {
    let of = log.clone();
    let water: Tool = Arc::new(move |_, it, _| {
        told(&of, "tool", &format!("water({it}) begins"));
        wait(400);
        told(&of, "tool", &format!("water({it}) is done"));
        Ok(format!("The {it} has a litre."))
    });
    told(&log, "you", "Water the fern.");
    if home {
        let of = log.clone();
        let person = thread::spawn(move || {
            wait(150);
            told(&of, "you", "Are you there?");
        });
        let mut model = home_model(
            vec![
                vec![FERN],
                vec![Text("The fern has its water.")],
                vec![Text("Yes, I am here.")],
            ],
            log.clone(),
        );
        let (_stop, stopped) = mpsc::channel();
        let tools = |call: &Call| water(&call.name, &call.args, &stopped);
        let mut messages = vec![user("Water the fern.")];
        let _ = turn(&mut messages, &mut model, &tools);
        person.join().unwrap();
        messages.push(user("Are you there?"));
        let _ = turn(&mut messages, &mut model, &tools);
    } else {
        let answers = vec![
            vec![FERN],
            vec![Text("Yes, the water still runs.")],
            vec![Text("The fern has its water.")],
        ];
        let mut host = host(in_memory(), answers, water, log.clone());
        let (happened, of) = (host.sender(), log.clone());
        let person = thread::spawn(move || {
            wait(150);
            told(&of, "you", "Are you there?");
            //: say
            happened.send(event("Are you there?"))
            //: end
        });
        host.put("Water the fern.").unwrap();
        host.run().unwrap();
        person.join().unwrap().unwrap();
    }
    let log = log.lock().unwrap();
    json!(*log)
}

fn order(home: bool, log: Log) -> Value {
    let (began, bars) = (Instant::now(), Log::default());
    let of = bars.clone();
    let tool: Tool = Arc::new(move |name, it, _| {
        let now = || (began.elapsed().as_secs_f64() / 0.2).round() as u64;
        let start = now();
        wait(200);
        of.lock().unwrap().push(json!([
            format!("{name}({it})"),
            start,
            now()
        ]));
        Ok(String::new())
    });
    let calls = [
        ("0", "look", "shelf"),
        ("1", "look", "door"),
        ("2", "water", "fern"),
        ("3", "water", "moss"),
    ];
    let answers = vec![
        calls.map(|(id, name, it)| Bit::Call(id, name, it)).to_vec(),
        vec![Text("Done.")],
    ];
    if home {
        let (_stop, stopped) = mpsc::channel();
        let _ = turn(&mut vec![], &mut home_model(answers, log), &|call| {
            tool(&call.name, &call.args, &stopped)
        });
    } else {
        let mut host = host(in_memory(), answers, tool, log);
        host.put("Look around, then water both.").unwrap();
        host.run().unwrap();
    }
    let place = |bar: &Value| {
        calls
            .iter()
            .position(|(_, name, it)| bar[0] == format!("{name}({it})"))
    };
    let mut bars = bars.lock().unwrap().clone();
    bars.sort_by_key(place);
    json!(bars)
}

fn stop(home: bool, log: Log) -> Value {
    let water: Tool = Arc::new(|_, _, stopped| {
        match stopped.recv_timeout(Duration::from_secs(60)) {
            Ok(()) => Err(Stopped),
            Err(_) => Ok(String::new()),
        }
    });
    if home {
        let (stop, stopped) = mpsc::channel();
        thread::spawn(move || {
            wait(100);
            stop.send(()).unwrap();
            wait(10_000);
        });
        let mut messages = vec![user("Water the fern.")];
        let _ = turn(
            &mut messages,
            &mut home_model(vec![vec![FERN]], log),
            &|call| water(&call.name, &call.args, &stopped),
        );
        messages.push(user("Leave it, it rains."));
        return json!(home_rows(&messages));
    }
    let answers = vec![vec![FERN], vec![Text("Good.")]];
    let mut host = host(in_memory(), answers, water, log);
    let happened = host.sender();
    thread::spawn(move || {
        wait(100);
        //: stop
        happened.send(Input::StopTurn(StopFor::Nothing))
        //: end
    });
    host.put("Water the fern.").unwrap();
    host.run().unwrap();
    host.put("Leave it, it rains.").unwrap();
    host.run().unwrap();
    let all = rows(host.core.line().messages());
    json!(all[..all.len() - 1])
}

fn back(home: bool, log: Log) -> Value {
    let answers = vec![
        vec![Text("It is green.")],
        vec![Text("The hole is there.")],
        vec![Text("It has its water.")],
    ];
    if home {
        let mut model = home_model(answers, log);
        let mut messages = vec![user("How is the fern?")];
        let _ = turn(&mut messages, &mut model, &|_| Err(Stopped));
        messages.push(user("Dig a hole."));
        let _ = turn(&mut messages, &mut model, &|_| Err(Stopped));
        messages.truncate(2);
        messages.push(user("Water it."));
        let _ = turn(&mut messages, &mut model, &|_| Err(Stopped));
        return json!({"now": home_rows(&messages), "before": []});
    }
    let none: Tool = Arc::new(|_, _, _| Err(Stopped));
    let mut host = host(in_memory(), answers, none, log);
    for words in ["How is the fern?", "Dig a hole."] {
        host.put(words).unwrap();
        host.run().unwrap();
    }
    //: back
    let old = host.core.line().clone();
    let pieces = vec![conversation::Piece::Old { from: 0, to: Some(2) }];
    let switch = Input::SwitchLine {
        from: old.clone(),
        pieces,
        any_origin: false,
        keep_turn: false,
    };
    let both = host.step([switch, event("Water it.")]);
    //: end
    both.unwrap();
    host.run().unwrap();
    json!({"now": rows(host.core.line().messages()), "before": rows(&old.messages()[2..])})
}

fn power(home: bool, log: Log, begin: bool) -> Value {
    // The process is gone in the middle of the tool.
    let dig: Tool = Arc::new(|_, _, _| std::process::exit(0));
    if home {
        let mut messages = Vec::new();
        if begin {
            messages.push(user("Dig a hole."));
            let (_stop, stopped) = mpsc::channel();
            let _ = turn(
                &mut messages,
                &mut home_model(vec![vec![DIG]], log),
                &|call| dig(&call.name, &call.args, &stopped),
            );
        }
        return json!(home_rows(&messages));
    }
    let answers =
        vec![vec![if begin { DIG } else { Text("Shall I dig again?") }]];
    let garden = Told { answers: Mutex::new(answers.into()), tool: dig, log };
    let opened = || -> Result<Host<Told>, Fault> {
        //: power
        let host = Host::new(garden, open("garden")?)?;
        //: end
        Ok(host)
    };
    let mut host = opened().unwrap();
    if begin {
        host.put("Dig a hole.").unwrap();
    }
    host.run().unwrap();
    json!(rows(host.core.line().messages()))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (home, log) = (args[1] == "home", Log::default());
    let out = match args[0].as_str() {
        "say" => say(home, log),
        "order" => order(home, log),
        "stop" => stop(home, log),
        "back" => back(home, log),
        _ => power(home, log, args[2] == "begin"),
    };
    println!("{out}");
}
