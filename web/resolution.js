// How many pixels the game draws. All pixels of a big, dense screen can be too many for the graphics
// chip of a laptop or phone, so this starts with at most 2 per CSS pixel in each direction, and goes
// down to 1 in steps while the game can't keep up. The browser scales the picture to the screen.
//
// The game takes the number from devicePixelRatio and listens for changes with a media query, so that
// is what this replaces.

const MOST = 2;
const LEAST = 1;
const STEP = 0.8;
/** Frames per second that are worth giving up sharpness for, where the screen can show as many. */
const SMOOTH = 100;
/** Without at least this much more speed, fewer pixels weren't worth it. */
const WORTH_IT = 1.1;
const SETTLE_MS = 3000;
const MEASURE_MS = 1000;

const ratioOfScreen = Object.getOwnPropertyDescriptor(window, "devicePixelRatio").get.bind(window);
const matchMedia = window.matchMedia.bind(window);
const listeners = new Set();
let limit = MOST;

Object.defineProperty(window, "devicePixelRatio", {
  configurable: true,
  get: () => Math.min(ratioOfScreen(), limit),
});

window.matchMedia = (query) => {
  const ratio = query.match(/^\(resolution: ([\d.]+)dppx\)/)?.[1];
  if (!ratio) return matchMedia(query);
  return {
    media: query,
    get matches() {
      return Number(ratio) === window.devicePixelRatio;
    },
    addListener: (listener) => listeners.add(listener),
    removeListener: (listener) => listeners.delete(listener),
  };
};

// the size in the screen's own pixels, which the game would prefer to the ratio
delete window.ResizeObserverEntry?.prototype.devicePixelContentBoxSize;

const changeLimit = (to) => {
  const before = window.devicePixelRatio;
  limit = to;
  if (window.devicePixelRatio !== before) for (const listener of [...listeners]) listener();
};

// zooming, or moving the window to another screen
const watchScreen = () => {
  let before = window.devicePixelRatio;
  const query = matchMedia(`(resolution: ${ratioOfScreen()}dppx)`);
  query.addEventListener?.("change", () => {
    if (window.devicePixelRatio !== before) for (const listener of [...listeners]) listener();
    watchScreen();
  }, { once: true });
};
watchScreen();

// nothing is drawn while the game loads, so the frames come as fast as the screen shows them
const gaps = [];
let loading = true;
const timeFrame = (before) => (now) => {
  if (before) gaps.push(now - before);
  if (loading) requestAnimationFrame(timeFrame(now));
};
requestAnimationFrame(timeFrame(0));

/** Call this once the game runs. */
export const keepUp = () => {
  loading = false;
  gaps.sort((a, b) => a - b);
  const screenSpeed = gaps.length < 10 ? 60 : 1000 / gaps[gaps.length >> 1];
  // a screen that gets all of its frames is still counted a little below its speed now and then
  const enough = Math.min(0.9 * screenSpeed, SMOOTH);

  let measureFrom = performance.now() + SETTLE_MS;
  let frames = 0;
  let last = 0;
  let slowSeconds = 0;
  /** What it was before the last step, and how fast. */
  let tried = null;

  const onFrame = (now) => {
    const paused = now - last > 500;
    last = now;
    // a tab in the background doesn't draw, and it takes a moment to get going again
    if (paused) measureFrom = Math.max(measureFrom, now + MEASURE_MS);
    if (now < measureFrom) {
      frames = 0;
      requestAnimationFrame(onFrame);
      return;
    }

    frames += 1;
    const time = now - measureFrom;
    if (time >= MEASURE_MS) {
      const speed = (frames * 1000) / time;
      frames = 0;
      measureFrom = now;
      slowSeconds = speed < enough ? slowSeconds + 1 : 0;

      if (tried && speed < tried.speed * WORTH_IT) {
        // something else is slow, so it might as well be sharp
        changeLimit(tried.limit);
        return;
      }
      tried = null;
      if (slowSeconds >= 2) {
        const ratio = window.devicePixelRatio;
        if (ratio <= LEAST) return;
        tried = { limit: ratio, speed };
        slowSeconds = 1;
        changeLimit(Math.max(ratio * STEP, LEAST));
        measureFrom = now + MEASURE_MS;
      }
    }
    requestAnimationFrame(onFrame);
  };
  requestAnimationFrame(onFrame);
};
