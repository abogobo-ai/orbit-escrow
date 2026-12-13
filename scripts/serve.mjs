import { createServer } from "node:http";
import { readFileSync, existsSync } from "node:fs";

// Serves the web app plus the Stellar SDK / Freighter API bundles from
// node_modules so `npm install && npm run serve` works without a CDN.
// (The page falls back to jsDelivr if these local bundles are missing.)
const FILES = {
  "/": ["../web/index.html", "text/html"],
  "/vendor/stellar-sdk.min.js": [
    "../node_modules/@stellar/stellar-sdk/dist/stellar-sdk.min.js",
    "text/javascript",
  ],
  "/vendor/freighter-api.min.js": [
    "../node_modules/@stellar/freighter-api/build/index.min.js",
    "text/javascript",
  ],
};
createServer((req, res) => {
  const entry = FILES[req.url.split("?")[0]];
  if (!entry) { res.writeHead(404); return res.end("not found"); }
  const path = new URL(entry[0], import.meta.url);
  if (!existsSync(path)) { res.writeHead(404); return res.end("run npm install first"); }
  res.writeHead(200, { "content-type": entry[1] });
  res.end(readFileSync(path));
}).listen(4321, () => console.log("OrbitEscrow demo at http://localhost:4321"));
