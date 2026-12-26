type Call = { id: string; name: string; args: any };
export type Said = {
  role: string;
  content: string;
  id?: string;
  calls?: Call[];
};
export type Model = (messages: Said[]) => Promise<Said>;
export type Tools = Record<string, (args: any) => Promise<string>>;

//: show
async function turn(messages: Said[], model: Model, tools: Tools) {
  while (true) {
    const answer = await model(messages);
    messages.push(answer);
    if (!answer.calls?.length) return;
    for (const call of answer.calls) {
      const content = await tools[call.name]!(call.args);
      messages.push({ role: "tool", id: call.id, content });
    }
  }
}
//: end

export { turn };
