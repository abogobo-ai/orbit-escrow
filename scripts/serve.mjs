import { createServer } from "node:http";
import { readFileSync } from "node:fs";
const html = readFileSync(new URL("../web/index.html", import.meta.url));
createServer((_, res) => { res.writeHead(200, { "content-type": "text/html" }); res.end(html); })
  .listen(4321, () => console.log("OrbitEscrow demo at http://localhost:4321"));
