import { load } from "@kohaku-lab/karyo";

const core = (await load()).open();
const wants = core.step({ type: "event", content: "How is the fern?" });
for (const want of wants) {
  if (want.type === "ask_model") {
    const { request } = want;
    wants.push(
      ...core.step({ type: "model_said", request, content: "It is dry." }),
    );
    wants.push(...core.step({ type: "model_done", request }));
  } else if (want.type === "turn_over") {
    console.log(
      want.how,
      core.look().messages.map((message) => message.content),
    );
  }
}
