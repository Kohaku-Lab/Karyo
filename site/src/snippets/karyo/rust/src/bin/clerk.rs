use std::env;
use std::sync::mpsc::Receiver;

use karyo::creature::conversation::{Line, Message, Role};
use karyo::creature::vocab::{Named, Run, ToolCall};
use karyo_pieces::host::{Agent, Fault, Host, Piece};
use karyo_pieces::kept::in_memory;
use serde_json::{from_str, json, Value};

const STOCK: [(&str, u32); 2] = [("fern", 3), ("moss", 12)];

fn check_stock(args: &str) -> Result<String, serde_json::Error> {
    let args: Value = from_str(args)?;
    let item = args["item"].as_str().unwrap_or_default();
    let count = STOCK.iter().find(|one| one.0 == item).map_or(0, |one| one.1);
    Ok(format!("{item}: {count}"))
}

fn sent(message: &Message<String>) -> Value {
    let mut out =
        json!({ "role": message.role.name(), "content": message.content() });
    if let Some(id) = &message.tool_call_id {
        out["tool_call_id"] = json!(id);
    }
    if !message.calls.is_empty() {
        let call = |one: &ToolCall<String>| {
            json!({
                "id": one.id,
                "type": "function",
                "function": { "name": one.name, "arguments": one.args },
            })
        };
        out["tool_calls"] = message.calls.iter().map(call).collect();
    }
    out
}

fn asked(line: &Line<String>) -> Result<Value, ureq::Error> {
    let base = env::var("OPENAI_BASE_URL")
        .unwrap_or("https://api.openai.com/v1".into());
    let key = env::var("OPENAI_API_KEY").unwrap_or_default();
    let messages: Vec<Value> =
        line.messages().iter().map(|one| sent(one)).collect();
    let tool = json!({
        "name": "check_stock",
        "description": "How many of a plant we have.",
        "parameters": {
            "type": "object",
            "properties": { "item": { "type": "string" } },
            "required": ["item"],
        },
    });
    let mut answer = ureq::post(format!("{base}/chat/completions"))
        .header("Authorization", format!("Bearer {key}"))
        .send_json(json!({
            "model": "your-model",
            "messages": messages,
            "tools": [{ "type": "function", "function": tool }],
        }))?;
    let answer: Value = answer.body_mut().read_json()?;
    Ok(answer["choices"][0]["message"].clone())
}

struct Clerk;

impl Agent for Clerk {
    fn model(&self, line: &Line<String>) -> impl Iterator<Item = Piece> {
        let Ok(said) = asked(line) else {
            return vec![Piece::Failed].into_iter();
        };
        let word = |one: &Value| one.as_str().unwrap_or_default().to_string();
        let text = said["content"].as_str();
        let calls = said["tool_calls"].as_array().into_iter().flatten();
        text.map(|text| Piece::Text(text.into()))
            .into_iter()
            .chain(calls.map(|call| {
                let function = &call["function"];
                Piece::Call(ToolCall::new(
                    word(&call["id"]),
                    word(&function["name"]),
                    word(&function["arguments"]),
                ))
            }))
            .collect::<Vec<_>>()
            .into_iter()
    }

    fn tool(
        &self,
        run: &Run<String>,
        _stopped: &Receiver<()>,
    ) -> Result<String, String> {
        check_stock(&run.args).map_err(|why| why.to_string())
    }
}

fn main() -> Result<(), Fault> {
    let prompt =
        "You keep a small plant shop. Answer in one or two sentences.";
    let mut clerk = Host::new(Clerk, in_memory()?)?;
    clerk.core.add(Message::new(Role::System, prompt.into()))?;
    clerk.put("Can I sell five ferns?")?;
    clerk.run()?;
    let last = clerk.core.line().messages().last();
    println!("{}", last.and_then(|one| one.content()).map_or("", |one| one));
    Ok(())
}
