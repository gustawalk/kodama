import { entry, newRequest, type ApiRequest } from "./types";

function words(command: string): string[] {
  const result: string[] = [];
  let current = "";
  let quote = "";
  let started = false;
  for (let i = 0; i < command.length; i++) {
    const char = command[i];
    if (!quote && /\s/.test(char)) {
      if (started) {
        result.push(current);
        current = "";
        started = false;
      }
    } else if (char === "'" && quote !== '"') {
      quote = quote === "'" ? "" : "'";
      started = true;
    } else if (char === '"' && quote !== "'") {
      quote = quote === '"' ? "" : '"';
      started = true;
    } else if (char === "\\" && quote !== "'" && i + 1 < command.length) {
      if (command[i + 1] === "\n") {
        i++;
        continue;
      }
      if (command[i + 1] === "\r" && command[i + 2] === "\n") {
        i += 2;
        continue;
      }
      current += command[++i];
      started = true;
    } else {
      current += char;
      started = true;
    }
  }
  if (quote) throw new Error("Unclosed quote in cURL command");
  if (started) result.push(current);
  return result;
}

export function importCurl(command: string): ApiRequest {
  const args = words(command.trim());
  if (args.shift() !== "curl") throw new Error("Paste a cURL command starting with curl");
  const request = newRequest("Imported cURL request");
  let method = "";
  let data = "";
  let url = "";
  let form = false;
  let getWithData = false;
  for (let i = 0; i < args.length; i++) {
    const arg = args[i];
    const take = () => {
      if (!args[i + 1]) throw new Error(`Missing value for ${arg}`);
      return args[++i];
    };
    if (["-X", "--request"].includes(arg)) method = take().toUpperCase();
    else if (["-H", "--header"].includes(arg)) {
      const raw = take();
      const colon = raw.indexOf(":");
      if (colon < 1) throw new Error(`Invalid header: ${raw}`);
      request.headers.push({
        ...entry(),
        key: raw.slice(0, colon).trim(),
        value: raw.slice(colon + 1).trim(),
      });
    } else if (["-d", "--data", "--data-raw", "--data-binary"].includes(arg)) {
      const part = take();
      if (arg === "--data-binary" && part.startsWith("@")) {
        if (request.body.filePath !== undefined || part === "@-" || part === "@")
          throw new Error("Choose one local file for the binary body");
        request.body.filePath = part.slice(1);
      } else {
        if (arg !== "--data-raw" && part.startsWith("@"))
          throw new Error("Use --data-binary for a local file body");
        data += (data ? "&" : "") + part;
      }
    } else if (["-F", "--form", "--form-string"].includes(arg)) {
      form = true;
      const pair = take();
      const equal = pair.indexOf("=");
      if (equal < 1) throw new Error(`Invalid form field: ${pair}`);
      const value = pair.slice(equal + 1);
      const file = arg !== "--form-string" && value.startsWith("@");
      const path = file ? value.slice(1) : "";
      if (file && (!path || path === "-"))
        throw new Error("Choose a local file for the multipart field");
      if (file && !path.startsWith('"') && /[;,]/.test(path))
        throw new Error("Use a quoted path for a single multipart file");
      request.body.fields.push({
        ...entry(),
        key: pair.slice(0, equal),
        value: file ? "" : value,
        ...(file ? { filePath: path.startsWith('"') ? JSON.parse(path) : path } : {}),
      });
    } else if (["-u", "--user"].includes(arg)) {
      const user = take();
      const colon = user.indexOf(":");
      request.auth = {
        kind: "basic",
        username: colon < 0 ? user : user.slice(0, colon),
        password: colon < 0 ? "" : user.slice(colon + 1),
        token: "",
      };
    } else if (arg === "--url") url = take();
    else if (arg === "-G" || arg === "--get") {
      method = "GET";
      getWithData = true;
    } else if (
      [
        "-s",
        "-S",
        "-L",
        "-k",
        "--silent",
        "--show-error",
        "--location",
        "--insecure",
        "--compressed",
      ].includes(arg)
    ) {
      /* transport flags are not stored */
    } else if (arg.startsWith("-")) throw new Error(`Unsupported cURL option: ${arg}`);
    else if (!url) url = arg;
    else throw new Error(`Unexpected cURL argument: ${arg}`);
  }
  if (!url) throw new Error("cURL command has no URL");
  request.url = getWithData && data ? `${url}${url.includes("?") ? "&" : "?"}${data}` : url;
  const segments = url.split("/").filter(Boolean);
  request.name = segments[segments.length - 1]?.split("?")[0] || "Imported request";
  const binary = request.body.filePath !== undefined;
  if (binary && (data || form || getWithData))
    throw new Error("A binary file body cannot be combined with cURL data or form options");
  request.method = method || (data || form || binary ? "POST" : "GET");
  if (binary || request.body.fields.some((field) => field.filePath !== undefined))
    request.trusted = false;
  if (binary) request.body.kind = "binary";
  else if (form) request.body.kind = "multipart";
  else if (data && !getWithData) {
    request.body.text = data;
    request.body.kind = request.headers.some(
      (h) => h.key.toLowerCase() === "content-type" && h.value.includes("application/json"),
    )
      ? "json"
      : "text";
  }
  return request;
}

const quote = (value: string) => `'${value.replace(/'/g, "'\\''")}'`;
export function exportCurl(request: ApiRequest): string {
  let url = request.url;
  (request.pathParams ?? [])
    .filter((row) => row.enabled && row.value)
    .forEach((row) => {
      url = url.replace(`/:${row.key}`, `/${encodeURIComponent(row.value)}`);
    });
  const query = request.query.filter((row) => row.enabled && row.key);
  if (query.length)
    url += `${url.includes("?") ? "&" : "?"}${new URLSearchParams(query.map((row) => [row.key, row.value])).toString().replace(/\+/g, "%20")}`;
  const parts = ["curl", "-X", request.method, quote(url)];
  const binary = request.body.kind === "binary";
  const multipart = request.body.kind === "multipart";
  const headers = request.headers.filter((item) => item.enabled && item.key.trim());
  for (const { key, value } of headers) {
    const name = key.trim().toLowerCase();
    if ((binary || multipart) && name === "content-length") continue;
    if (multipart && name === "content-type") continue;
    parts.push("-H", quote(`${key}: ${value}`));
  }
  if (binary && !headers.some(({ key }) => key.trim().toLowerCase() === "content-type"))
    parts.push("-H", quote("Content-Type: application/octet-stream"));
  if (request.auth.kind === "basic")
    parts.push("-u", quote(`${request.auth.username}:${request.auth.password}`));
  if (request.auth.kind === "bearer")
    parts.push("-H", quote(`Authorization: Bearer ${request.auth.token}`));
  if (request.body.kind === "json")
    parts.push(
      "-H",
      quote("Content-Type: application/json"),
      "--data-raw",
      quote(request.body.text),
    );
  if (request.body.kind === "text") parts.push("--data-raw", quote(request.body.text));
  if (request.body.kind === "binary" && request.body.filePath)
    parts.push("--data-binary", quote(`@${request.body.filePath}`));
  if (request.body.kind === "multipart")
    request.body.fields
      .filter((item) => item.enabled && item.key)
      .forEach((item) => {
        if (item.filePath) {
          parts.push("-F", quote(`${item.key}=@${JSON.stringify(item.filePath)}`));
        } else if (item.filePath === undefined) {
          parts.push("--form-string", quote(`${item.key}=${item.value}`));
        }
      });
  if (request.body.kind === "form")
    parts.push(
      "-H",
      quote("Content-Type: application/x-www-form-urlencoded"),
      "--data-raw",
      quote(
        new URLSearchParams(
          request.body.fields
            .filter((item) => item.enabled && item.key)
            .map((item) => [item.key, item.value]),
        ).toString(),
      ),
    );
  return parts.join(" ");
}
