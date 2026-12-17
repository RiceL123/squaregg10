# squaregg10

Clear tiles in a rectangle that add up to 10. Play it at https://ricel123.github.io/squaregg10/.

| | |
|---|---|
| [`crates/squaregg_core`](crates/squaregg_core) | The game, in Rust with [Bevy](https://bevy.org) 0.20. Its README explains the controls and the scoring. |
| [`site`](site) | A [Phoenix](https://www.phoenixframework.org) 1.8 app with live scores and chat, backed by PostgreSQL. |
| [`web`](web) | The page the browser version of the game runs in. |

## The game

```sh
cargo run -p squaregg --features dev   # the dev feature links Bevy dynamically, for faster rebuilds
```

On Linux, Bevy needs [a few system packages](https://github.com/bevyengine/bevy/blob/main/docs/linux_dependencies.md).

For the browser version, install the `wasm32-unknown-unknown` target, `wasm-opt` (from
[binaryen](https://github.com/WebAssembly/binaryen)) and the `wasm-bindgen-cli` version that `Cargo.lock` names for
`wasm-bindgen`, then:

```sh
./scripts/build-web.sh   # into target/pages
python3 -m http.server 8080 -d target/pages
```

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
