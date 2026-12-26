//! Five moments, each with the home-made loop and with Karyo: cases CASE home|karyo [begin|again]
//!
//! Prints what happened as JSON, the same as cases.py. What stands under `//: CASE` is shown on the page.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use karyo::creature::conversation::{Message, Piece};
use karyo::creature::core::Texts;
use karyo::creature::session::Session;
use karyo::creature::storage::{FileStorage, StorageError};
use karyo::creature::vocab::{Named, ToolCall};
use karyo::creature::{Kernel, Want};
use karyo_pieces::homemade::{turn, Call, Said, Stopped};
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
/// A tool: its name, its argument, and whether it is to stop.
type Tool = Arc<
    dyn Fn(&str, &str, &dyn Fn() -> bool) -> Result<String, Stopped>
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

/// The loop around a kernel, on a thread of its own: answers written down before, and one tool.
fn carry(kernel: &Kernel, answers: Vec<Vec<Bit>>, tool: Tool, log: Log) {
    let kernel = kernel.clone();
    let mut answers = Answers::from(answers);
    thread::spawn(move || {
        for want in &kernel {
            match want {
                Want::AskModel(want) => {
                    let answer = answers.pop_front().unwrap();
                    let log = log.clone();
                    want.start_thread(move |want| {
                        for bit in answer {
                            match bit {
                                Bit::Text(text) => {
                                    told(&log, "model", text);
                                    want.answer(text);
                                }
                                Bit::Call(id, name, args) => want.answer(
                                    ToolCall::new(id, name, args.into()),
                                ),
                            }
                        }
                        Ok(())
                    })
                }
                Want::MayCall(want) => {
                    //: order
                    let ordered = want.name == "water";
                    want.ordered(ordered).run();
                    //: end
                }
                Want::CallTool(want) => {
                    let tool = tool.clone();
                    want.start_thread(move |want| {
                        tool(&want.name, &want.args, &|| want.is_cancelled())
                            .map_err(|_| Texts::default().halfway_text)
                    })
                }
                _ => {}
            }
        }
    });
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
        let tools = |call: &Call| water(&call.name, &call.args, &|| false);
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
        let kernel = Kernel::new();
        carry(&kernel, answers, water, log.clone());
        kernel.put("Water the fern.");
        wait(150);
        told(&log, "you", "Are you there?");
        //: say
        kernel.put("Are you there?");
        //: end
        kernel.all_done().wait();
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
        let _ = turn(&mut vec![], &mut home_model(answers, log), &|call| {
            tool(&call.name, &call.args, &|| false)
        });
    } else {
        let kernel = Kernel::new();
        carry(&kernel, answers, tool, log);
        kernel.put("Look around, then water both.").wait();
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
    let water: Tool = Arc::new(|_, _, stops| {
        while !stops() {
            wait(1);
        }
        Err(Stopped)
    });
    if home {
        let stop = Arc::new(AtomicBool::new(false));
        let stops = stop.clone();
        thread::spawn(move || {
            wait(100);
            stop.store(true, Ordering::Release);
        });
        let stops = || stops.load(Ordering::Acquire);
        let mut messages = vec![user("Water the fern.")];
        let _ = turn(
            &mut messages,
            &mut home_model(vec![vec![FERN]], log),
            &|call| water(&call.name, &call.args, &stops),
        );
        messages.push(user("Leave it, it rains."));
        return json!(home_rows(&messages));
    }
    let answers = vec![vec![FERN], vec![Text("Good.")]];
    let kernel = Kernel::new();
    carry(&kernel, answers, water, log);
    kernel.put("Water the fern.");
    wait(100);
    //: stop
    kernel.stop();
    //: end
    kernel.put("Leave it, it rains.").wait();
    let all = rows(kernel.line().messages());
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
    let kernel = Kernel::new();
    carry(&kernel, answers, none, log);
    kernel.put("How is the fern?").wait();
    kernel.put("Dig a hole.").wait();
    //: back
    let old = kernel.line();
    let first_two = vec![Piece::Old { from: 0, to: Some(2) }];
    let turn = kernel.switch_and_put(old.clone(), first_two, "Water it.");
    //: end
    turn.unwrap().wait();
    let now = rows(kernel.line().messages());
    json!({"now": now, "before": rows(&old.messages()[2..])})
}

fn power(home: bool, log: Log, begin: bool) -> Value {
    // The process is gone in the middle of the tool.
    let dig: Tool = Arc::new(|_, _, _| std::process::exit(0));
    if home {
        let mut messages = Vec::new();
        if begin {
            messages.push(user("Dig a hole."));
            let _ = turn(
                &mut messages,
                &mut home_model(vec![vec![DIG]], log),
                &|call| dig(&call.name, &call.args, &|| false),
            );
        }
        return json!(home_rows(&messages));
    }
    let answers =
        vec![vec![if begin { DIG } else { Text("Shall I dig again?") }]];
    let open = || -> Result<Kernel, StorageError> {
        //: power
        let storage = FileStorage::open("garden")?;
        let session = Session::open(Arc::new(storage))?;
        let kernel = Kernel::open(&session, "agent")?;
        //: end
        Ok(kernel)
    };
    let kernel = open().unwrap();
    carry(&kernel, answers, dig, log);
    if begin {
        kernel.put("Dig a hole.");
    }
    kernel.all_done().wait();
    json!(rows(kernel.line().messages()))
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
