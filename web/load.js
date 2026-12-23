// Downloads the game. It's packed with Brotli, which is a third smaller than what the host would send, and
// unpacked here while it downloads. When the connection is lost it goes on where it was, instead of
// starting over, as that could take forever on a weak one.

const GAME = "pkg/squaregg_bg.wasm";
const UNPACKER = "unpack.wasm";
/** Without anything new for this long, the connection is as good as lost. */
const STALLED_MS = 20_000;
/** How often in a row it tries again without getting anything. */
const TRIES = 8;
const LONGEST_WAIT_MS = 8000;

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

// a proxy that changes how a file is packed marks its tag as weak
const tagOf = (response) => response.headers.get("etag")?.replace(/^W\//, "");

/** The bytes of a file as they come in. `onProgress` gets the part that is there, from 0 to 1. */
async function* download(url, onProgress) {
  let received = 0;
  let total = 0;
  let tag;
  let failures = 0;
  while (true) {
    const abort = new AbortController();
    let stalled;
    const watch = () => {
      clearTimeout(stalled);
      stalled = setTimeout(() => abort.abort(), STALLED_MS);
    };
    let fatal = false;
    try {
      watch();
      const headers = received ? { Range: `bytes=${received}-` } : {};
      const response = await fetch(url, { headers, signal: abort.signal });
      if (!response.ok) {
        // it isn't there, which doesn't get better by asking again
        fatal = response.status >= 400 && response.status < 500;
        throw new Error(`${url}: ${response.status}`);
      }
      if (received && tagOf(response) !== tag) {
        // there is a new version of the game since then
        fatal = true;
        throw new Error(`${url} has changed`);
      }
      tag = tagOf(response);
      // not every server can send only the rest
      let skip = response.status === 206 ? 0 : received;
      if (response.status !== 206) total = Number(response.headers.get("content-length"));

      const reader = response.body.getReader();
      while (true) {
        watch();
        const { done, value } = await reader.read();
        if (done) break;
        const fresh = value.subarray(Math.min(skip, value.length));
        skip -= value.length - fresh.length;
        if (!fresh.length) continue;
        received += fresh.length;
        failures = 0;
        if (total) onProgress(Math.min(received / total, 1));
        clearTimeout(stalled);
        yield fresh;
      }
      if (!total || received >= total) return;
      throw new Error(`${url} ended early`);
    } catch (error) {
      failures += 1;
      if (fatal || failures > TRIES) throw error;
      console.warn("Trying again:", error);
    } finally {
      clearTimeout(stalled);
      abort.abort();
    }
    await wait(Math.min(250 * 2 ** failures, LONGEST_WAIT_MS));
  }
}

/** For browsers that can't do this themselves, such as Chrome. */
async function* unpack(packed, unpacker) {
  const { instance } = await unpacker;
  const { memory, unpack, is_finished, ...exports } = instance.exports;
  // These stay the same. The first call makes the memory grow, and that replaces its buffer, so the buffer
  // has to be looked up after every call.
  const [input, output, most] = [exports.input(), exports.output(), exports.input_size()];
  for await (const bytes of packed) {
    for (let at = 0; at < bytes.length; at += most) {
      const piece = bytes.subarray(at, at + most);
      new Uint8Array(memory.buffer, input, piece.length).set(piece);
      let length = unpack(piece.length);
      while (length > 0) {
        // a copy, as the next piece goes to the same place
        yield new Uint8Array(memory.buffer, output, length).slice();
        length = unpack(0);
      }
      if (length < 0) throw new Error("The download is broken");
    }
  }
  if (!is_finished()) throw new Error("The download is incomplete");
}

const streamOf = (pieces) => new ReadableStream({
  async pull(controller) {
    try {
      const { done, value } = await pieces.next();
      if (done) controller.close();
      else controller.enqueue(value);
    } catch (error) {
      controller.error(error);
    }
  },
  cancel: () => pieces.return(),
});

const unpacksBrotli = () => {
  try {
    new DecompressionStream("brotli");
    return true;
  } catch {
    return false;
  }
};

/** The game as a response that the browser can compile while it comes in. */
export const loadGame = (onProgress) => {
  const packed = download(`${GAME}.br`, onProgress);
  let game;
  if (unpacksBrotli()) {
    game = streamOf(packed).pipeThrough(new DecompressionStream("brotli"));
  } else {
    const unpacker = fetch(UNPACKER)
      .then((response) => response.arrayBuffer())
      .then((bytes) => WebAssembly.instantiate(bytes));
    // it's waited for only once the first piece of the game is there
    unpacker.catch(() => {});
    game = streamOf(unpack(packed, unpacker));
  }
  return new Response(game, { headers: { "Content-Type": "application/wasm" } });
};

/** The way without any of this, in case it doesn't work. */
export const PLAIN_GAME = GAME;
