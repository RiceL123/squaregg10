// A bot that pops the first eggs it finds. It's here as a start for your own: docs/bot-protocol.md
// explains the messages.

let board;
let position;

onmessage = ({ data: message }) => {
  switch (message.type) {
    case "rules":
      postMessage({ type: "ready" });
      break;
    case "start":
      ({ board, position } = message);
      break;
    case "popped":
      position = message.position;
      for (const [row, col] of squares(message.area)) board[row][col] = null;
      break;
    case "suggest":
      if (message.position === position) postMessage({ type: "suggestion", position, moves: findMoves() });
      break;
    case "quit":
      close();
  }
};

function* squares({ lower, upper, left, right }) {
  for (let row = lower; row <= upper; row++) {
    for (let col = left; col <= right; col++) yield [row, col];
  }
}

function findMoves() {
  for (let lower = 0; lower < board.length; lower++) {
    for (let left = 0; left < board[0].length; left++) {
      for (let upper = lower; upper < board.length; upper++) {
        for (let right = left; right < board[0].length; right++) {
          const area = { left, right, lower, upper };
          let sum = 0;
          for (const [row, col] of squares(area)) sum += board[row][col] ?? 0;
          if (sum === 10) return [area];
        }
      }
    }
  }
  return [];
}

postMessage({ type: "info", name: "Example", version: "1", author: "Squaregg", protocol: 1, features: [] });
