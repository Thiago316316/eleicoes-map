// Dev-only web server for data/site/ (`just serve`). Never deployed (rule #12).
//
// Why not `python3 -m http.server`: the page reads the .pmtiles file in small
// pieces with HTTP Range requests ("bytes 1000-1999 of this file"), which
// Python's server doesn't support. This one does, with no dependencies.
//
// It only listens on 127.0.0.1 (this computer), only serves files below the
// site folder, and only GET/HEAD.

import { createServer } from "node:http";
import { createReadStream } from "node:fs";
import { realpath, stat } from "node:fs/promises";
import { extname, join, sep } from "node:path";

const siteFolder = await realpath(process.argv[2] ?? "data/site");
const port = Number(process.env.PORT ?? 8000);

const contentTypes = {
  ".html": "text/html; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".mjs": "text/javascript; charset=utf-8",
  ".json": "application/json",
  ".pmtiles": "application/octet-stream",
  // Needed by WebAssembly.instantiateStreaming (security #12.8).
  ".wasm": "application/wasm",
};

const server = createServer(async (request, response) => {
  try {
    if (request.method !== "GET" && request.method !== "HEAD") {
      return reply(response, 405, "method not allowed");
    }
    const urlPath = decodeURIComponent(new URL(request.url, "http://localhost").pathname);
    const requested = join(siteFolder, urlPath.endsWith("/") ? `${urlPath}index.html` : urlPath);
    // realpath resolves `..` and symlinks; the result must still be inside the site folder.
    const filePath = await realpath(requested).catch(() => null);
    if (filePath === null || !filePath.startsWith(siteFolder + sep)) {
      return reply(response, 404, "not found");
    }
    const fileStat = await stat(filePath);
    if (!fileStat.isFile()) {
      return reply(response, 404, "not found");
    }

    const headers = {
      "Content-Type": contentTypes[extname(filePath)] ?? "application/octet-stream",
      "Accept-Ranges": "bytes",
      "Cache-Control": "no-cache",
      "X-Content-Type-Options": "nosniff",
    };
    const range = parseRange(request.headers.range, fileStat.size);
    if (range === "invalid") {
      response.writeHead(416, { "Content-Range": `bytes */${fileStat.size}` });
      return response.end();
    }
    if (range === null) {
      response.writeHead(200, { ...headers, "Content-Length": fileStat.size });
      return request.method === "HEAD" ? response.end() : createReadStream(filePath).pipe(response);
    }
    response.writeHead(206, {
      ...headers,
      "Content-Range": `bytes ${range.start}-${range.end}/${fileStat.size}`,
      "Content-Length": range.end - range.start + 1,
    });
    return request.method === "HEAD"
      ? response.end()
      : createReadStream(filePath, { start: range.start, end: range.end }).pipe(response);
  } catch (error) {
    console.error(error);
    return reply(response, 500, "server error");
  }
});

// Reads the Range header. Three results:
// - null: no Range header -> the whole file, status 200. This is the normal
//   case for most requests (index.html, map.js, the results JSON...). Only the
//   .pmtiles reads send a Range header. 200 says "here is the file", not
//   "you are allowed": every file here is public anyway.
// - "invalid": a header we can't serve -> status 416.
// - { start, end }: those bytes only -> status 206 (partial content).
// Accepted forms: `bytes=START-END`, `bytes=START-` (to the end), `bytes=-LAST` (the last LAST bytes).
function parseRange(header, size) {
  if (header === undefined) return null;
  // Step 1, the shape: is it `bytes=<digits>-<digits>` at all?
  const match = /^bytes=(\d*)-(\d*)$/.exec(header);
  if (match === null || (match[1] === "" && match[2] === "")) return "invalid";
  // Step 2, the numbers: the shape can be right and the numbers still useless
  // (`bytes=900-100`, or a start past the end of the file). Work out start and
  // end, then check them against the file's size below.
  let start;
  let end;
  if (match[1] === "") {
    start = Math.max(0, size - Number(match[2]));
    end = size - 1;
  } else {
    start = Number(match[1]);
    end = match[2] === "" ? size - 1 : Math.min(Number(match[2]), size - 1);
  }
  return start <= end && start < size ? { start, end } : "invalid";
}

function reply(response, status, text) {
  response.writeHead(status, { "Content-Type": "text/plain; charset=utf-8" });
  response.end(text);
}

server.listen(port, "127.0.0.1", () => {
  console.log(`serving ${siteFolder} at http://127.0.0.1:${port}/ (Ctrl+C to stop)`);
});
