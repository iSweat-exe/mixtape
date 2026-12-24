// Development server with hot reloading. `tauri android dev` and `tauri ios dev` set
// TAURI_DEV_HOST: the phone then loads the page over the network.
import index from "../index.html";

const server = Bun.serve({
  port: 1420,
  hostname: process.env.TAURI_DEV_HOST ?? "localhost",
  development: true,
  routes: { "/": index },
});

console.log(`Mixtape interface on ${server.url}`);
