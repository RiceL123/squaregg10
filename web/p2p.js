// Connects the browsers of the players in a versus room to each other. Public Nostr relays introduce
// them, and from then on what they say goes straight from one to the other, over WebRTC.
// What they say is up to the game (crates/squaregg_core/src/game/versus/room.rs).

// These passed messages on quickly when they were tried, and are run by different people. Everyone
// needs one in common, so it's better to have too many.
const RELAYS = [
  "wss://nostr.liberty.fans",
  "wss://nostr-01.yakihonne.com",
  "wss://bucket.coracle.social",
  "wss://relay.mostro.network",
  "wss://relay.fundstr.me",
  "wss://relay.nostrhub.fr",
  "wss://nostr.hifish.org",
  "wss://relay.minibolt.info",
];
const ICE_SERVERS = [{ urls: ["stun:stun.l.google.com:19302", "stun:stun.cloudflare.com:3478"] }];
const ROOMS = 1_000_000;
const LONGEST_MESSAGE = 100_000;

// The library needs this, and Safari only has it since 17.4.
Promise.withResolvers ??= function () {
  let resolve, reject;
  const promise = new this((...both) => ([resolve, reject] = both));
  return { promise, resolve, reject };
};

// The IPv4 address that this network has on the internet, or nothing if that takes too long.
async function publicAddress() {
  const connection = new RTCPeerConnection({ iceServers: ICE_SERVERS });
  try {
    return await new Promise((resolve) => {
      setTimeout(resolve, 2000);
      connection.onicecandidate = ({ candidate }) => {
        const found = candidate?.candidate.match(/ (\d+\.\d+\.\d+\.\d+) \d+ typ srflx/);
        if (found || !candidate) resolve(found?.[1]);
      };
      connection.createDataChannel("");
      connection.setLocalDescription();
    });
  } finally {
    connection.close();
  }
}

// Everyone behind the same router has the same address on the internet, so they get the same room.
// The address itself stays here.
async function roomOfNetwork() {
  const address = await publicAddress();
  if (!address) return null;
  const hash = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(`squaregg ${address}`));
  return new DataView(hash).getUint32(0) % ROOMS;
}

/**
 * Without a number it's the room of this network. `onEvent` gets what happened, whom it's from and
 * what they say. Players with another version don't meet.
 */
export function join(version, number, onEvent) {
  const appId = `squaregg10/${version}`;
  let library, room, say;
  let left = false;
  const tell = (event, from = "", text = "") => {
    if (!left) onEvent(event, from, text);
  };

  // Always as someone new. Relays repeat what was said in the last few seconds, and players who lost
  // a connection don't notice right away. Neither would lead to a new connection for a while.
  const enter = () => {
    library.clearUserIdentity(appId).catch(() => {});
    const entered = library.joinRoom(
      {
        appId,
        // so that the relays don't see the introductions
        password: `squaregg10 ${number}`,
        // by default it would give every player an identity that stays
        identity: "none",
        maxReceiveBytes: LONGEST_MESSAGE,
        relayConfig: { urls: RELAYS, warnOnRelayFailure: false },
        rtcConfig: { iceServers: ICE_SERVERS },
      },
      String(number),
    );
    const players = new Set();
    room = entered;
    say = entered.makeAction("say");
    say.onMessage((text, { peerId }) => {
      if (typeof text === "string") tell("message", peerId, text);
    });
    entered.onPeerJoin(({ peerId }) => {
      players.add(peerId);
      tell("connected", peerId);
    });
    entered.onPeerLeave(async ({ peerId }) => {
      tell("disconnected", peerId);
      players.delete(peerId);
      if (players.size > 0 || left || room !== entered) return;
      // either they all left, or this player's network was gone for a moment
      room = say = null;
      await entered.leave().catch(() => {});
      if (!left) enter();
    });
    entered.onError(({ code }) => {
      if (code === "relay-failed") tell("trouble", "", "no-relays");
      if (code === "peer-connect-failed") tell("trouble", "", "blocked");
    });
  };

  const connect = async () => {
    if (!isSecureContext) return tell("failed", "", "insecure");
    if (!globalThis.RTCPeerConnection) return tell("failed", "", "no-webrtc");

    const loading = import("./trystero-0.27.0.js");
    const networks = roomOfNetwork().catch(() => null);
    number ??= (await networks) ?? Math.floor(Math.random() * ROOMS);
    library = await loading;
    if (left) return;

    enter();
    tell("room", "", String(number));
    if (number === (await networks)) tell("room", "network", String(number));
  };
  connect().catch((error) => {
    console.error(error);
    tell("failed", "", "not-loaded");
  });

  return {
    send(text, to) {
      say?.send(text, { target: to }).catch(() => {}); // they just left
    },
    leave() {
      left = true;
      room?.leave().catch(() => {});
    },
  };
}
