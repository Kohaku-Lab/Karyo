//! The home-made loop, shared by the cases.

#[derive(Clone, Default)]
pub struct Call {
    pub id: String,
    pub name: String,
    pub args: String,
}

#[derive(Clone, Default)]
pub struct Said {
    pub role: &'static str,
    pub content: String,
    pub id: String,
    pub calls: Vec<Call>,
}

pub struct Stopped;
pub type Done = Result<(), Stopped>;
pub type Model<'a> = dyn FnMut(&[Said]) -> Said + 'a;
pub type Tools<'a> = dyn Fn(&Call) -> Result<String, Stopped> + 'a;

//: show
pub fn turn(list: &mut Vec<Said>, model: &mut Model, tools: &Tools) -> Done {
    loop {
        let answer = model(list);
        list.push(answer.clone());
        if answer.calls.is_empty() {
            return Ok(());
        }
        for call in answer.calls {
            let content = tools(&call)?;
            list.push(Said {
                role: "tool",
                id: call.id,
                content,
                calls: vec![],
            });
        }
    }
}
//: end
