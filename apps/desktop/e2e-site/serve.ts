// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// Serves target/docs-site on localhost for the tests: `node e2e-site/serve.ts <port>`.

import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { extname, join, normalize } from "node:path";

const root = join(import.meta.dirname, "../../../target/docs-site");
const types: Record<string, string> = {
  ".css": "text/css; charset=utf-8",
  ".html": "text/html; charset=utf-8",
  ".txt": "text/plain; charset=utf-8",
  ".woff2": "font/woff2",
};

const server = createServer((request, response) => {
  const { pathname } = new URL(request.url ?? "/", "http://localhost");
  // `normalize` keeps a path that starts with a slash inside the folder.
  const name = normalize(decodeURIComponent(pathname));
  const file = join(root, name, pathname.endsWith("/") ? "index.html" : "");
  readFile(file).then(
    (content) => {
      const type = types[extname(file)] ?? "application/octet-stream";
      response.writeHead(200, { "content-type": type }).end(content);
    },
    () => response.writeHead(404).end(),
  );
});
server.listen(Number(process.argv[2]), "localhost");
