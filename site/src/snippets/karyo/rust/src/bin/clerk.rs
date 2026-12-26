use std::env;
use std::error::Error;

use karyo::creature::conversation::{Message, Role};
use karyo::creature::kernel::{AskModel, CallTool, Failed};
use karyo::creature::vocab::{Named, ToolCall};
use karyo::creature::{Kernel, Want};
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

fn asked(want: &AskModel) -> Result<Value, ureq::Error> {
    let base = env::var("OPENAI_BASE_URL")
        .unwrap_or("https://api.openai.com/v1".into());
    let key = env::var("OPENAI_API_KEY").unwrap_or_default();
    let messages: Vec<Value> =
        want.messages().iter().map(|one| sent(one)).collect();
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

fn model(want: AskModel) -> Result<(), Failed> {
    let said = asked(&want).map_err(|why| why.to_string())?;
    if let Some(text) = said["content"].as_str() {
        want.answer(text);
    }
    let word = |one: &Value| one.as_str().unwrap_or_default().to_string();
    for call in said["tool_calls"].as_array().into_iter().flatten() {
        let function = &call["function"];
        want.answer(ToolCall::new(
            word(&call["id"]),
            word(&function["name"]),
            word(&function["arguments"]),
        ));
    }
    Ok(())
}

fn tool(want: CallTool) -> Result<String, Box<dyn Error>> {
    match want.name.as_str() {
        "check_stock" => Ok(check_stock(&want.args)?),
        other => Err(format!("there is no tool {other}").into()),
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let prompt =
        "You keep a small plant shop. Answer in one or two sentences.";
    let clerk = Kernel::new();
    clerk.add(Role::System, prompt.into())?;
    clerk.put("Can I sell five ferns?");
    for want in &clerk {
        match want {
            Want::AskModel(want) => want.start_thread(model),
            Want::MayCall(want) => want.run(),
            Want::CallTool(want) => want.start_thread(tool),
            Want::TurnOver(_) => break,
            _ => {}
        }
    }
    println!("{}", clerk.last_answer().unwrap_or_default());
    Ok(())
}
