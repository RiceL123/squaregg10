# squaregg10

Clear tiles in a rectangle that add up to 10. Play it at https://ricel123.github.io/squaregg10/.

| | |
|---|---|
| [`crates/squaregg_core`](crates/squaregg_core) | The game, in Rust with [Bevy](https://bevy.org) 0.20. Its README explains the controls and the scoring. |
| [`site`](site) | A [Phoenix](https://www.phoenixframework.org) 1.8 app with live scores and chat, backed by PostgreSQL. It can also host versus rounds. |
| [`web`](web) | The page the browser version of the game runs in, and what connects the players in versus. |

## The game

```sh
cargo run -p squaregg --features dev   # the dev feature links Bevy dynamically, for faster rebuilds
```

On Linux, Bevy needs [a few system packages](https://github.com/bevyengine/bevy/blob/main/docs/linux_dependencies.md).

For the browser version, install the `wasm32-unknown-unknown` target, `wasm-opt` (from
[binaryen](https://github.com/WebAssembly/binaryen)) and the `wasm-bindgen-cli` version that `Cargo.lock` names for
`wasm-bindgen`, and [Node.js](https://nodejs.org), then:

```sh
./scripts/build-web.sh   # into target/pages
python3 -m http.server 8080 -d target/pages
```

The original drawings are in [`art`](art). After changing one, run `./scripts/make-images.sh` to make the smaller version
that the game ships.

## Versus

Several players race for the eggs of the same board, and the most points win. On
[the website](https://ricel123.github.io/squaregg10/), open Versus: everyone on the same network who does that is in the
same room. Friends elsewhere get there with the link that the lobby copies, or by entering the room's number under Another
room.

The lobby shows the room's slots: four at first, and + adds more, up to eight. Everyone takes the first open one, and
pressing an open slot puts [a bot](crates/squaregg_core/README.md#the-bots) in it.

Nobody has to host anything. The browsers of the players are connected to each other (WebRTC), and they all have the whole
round, so it goes on when someone leaves. [`room.rs`](crates/squaregg_core/src/game/versus/room.rs) explains how they agree
on the board and the slots. Other computers are only needed to bring the players together:

- Public [Nostr](https://nostr.com) relays pass on the introductions. They are encrypted with the room's number, which
  keeps them from being read in passing, but not from someone who tries out all the numbers.
- The STUN servers of Google and Cloudflare tell a browser its address on the internet. The number of a network's room is
  made from that address.

As usual for direct connections, the players' computers see each other's addresses. Anyone who enters a room's number
gets in. Some internet providers, mobile ones above all, give many customers the same address, so strangers can turn up in
a network's room. Another room with a number of your own avoids that.

Some networks don't allow direct connections: guest Wi-Fi that keeps its devices apart, and some mobile and company
networks. The game says so when it finds someone but can't connect. There is no server that passes the rounds on instead
(TURN), so in that case, or without internet, one of the players can host:

```sh
./scripts/host.sh
```

It shows the address that everyone opens in their browser. [`site`](site#hosting-a-versus-game) has the details, also for
playing over the internet. The desktop version can only play this way: `cargo run -p squaregg -- 192.168.1.20:4000`.

## The site

Needs Elixir 1.17 or newer and PostgreSQL on localhost with the user and password `postgres`.

```sh
cd site
mix setup
mix phx.server   # http://localhost:4000
```

## Deploying

Pushes to `master` build the game and deploy it to GitHub Pages (`.github/workflows/pages.yml`). Pages only serves
static files, so the Phoenix site isn't part of that and needs a server of its own.

## Being found

These files in [`web`](web) are for search engines and for the apps in which a link to the game is shared:

| | |
|---|---|
| `index.html` | The title, the description, the tags for link previews, and what the game is in words. Those are inside of the canvas, where screen readers find them too |
| `preview.png` | The picture of a shared link. It's made from [`art/preview.html`](art/preview.html) |
| `sitemap.xml` | The address of the game. There is only one, as the screens only differ after the `#` |
| `google9e2e2b5604e9d68a.html` | Shows Google that the site is ours, for its [Search Console](https://search.google.com/search-console). A tag in `index.html` does the same. They have to stay there |
| `llms.txt` | What the game is, for [language models](https://llmstxt.org) |
| `robots.txt` | Everything may be read. Search engines only look for it at the root of a domain, so on GitHub Pages it only counts with a domain of its own |

The address of the game is in all of them except the picture, so change it everywhere if the game moves.
