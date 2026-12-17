// Runs a bot from crates/squaregg_bot: passes it the messages of the game, and lets it think.
// worker.js is the strongest, and worker.js?style=area and worker.js?style=combo are the others.
import init, { BotWorker } from "./squaregg_bot.js";

// It looks for new messages this often while it thinks.
const THINK_MS = 15;

let bot;
const early = [];
onmessage = ({ data }) => (bot ? receive(data) : early.push(data));

// Goes on after the messages that have arrived. A timer would wait 4 ms every time.
const { port1: next, port2: wake } = new MessageChannel();
let thinking = false;
next.onmessage = () => {
  thinking = false;
  answer(bot.think(THINK_MS));
};

function receive(message) {
  if (message?.type === "quit") return close();
  answer(bot.receive(JSON.stringify(message)));
}

function answer(messages) {
  for (const message of messages) postMessage(JSON.parse(message));
  if (!thinking && bot.wants_to_think()) {
    thinking = true;
    wake.postMessage(null);
  }
}

await init();
bot = new BotWorker(new URLSearchParams(location.search).get("style") ?? undefined);
answer([bot.info()]);
early.forEach(receive);
