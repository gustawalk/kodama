import { describe, expect, test } from "bun:test";
import { exportCurl, importCurl } from "./curl";

describe("cURL handoff", () => {
  test("imports a JSON request and preserves variables", () => {
    const request = importCurl(
      "curl -X POST '{{BASE_URL}}/login' -H 'Content-Type: application/json' --data-raw '{\"user\":\"demo\"}'",
    );
    expect(request.method).toBe("POST");
    expect(request.url).toBe("{{BASE_URL}}/login");
    expect(request.body.kind).toBe("json");
    expect(request.body.text).toBe('{"user":"demo"}');
    expect(importCurl(exportCurl(request)).url).toBe(request.url);
  });

  test("round-trips binary file uploads", () => {
    const request = importCurl("curl https://example.test/upload --data-binary '@/tmp/a b.bin'");
    expect(request.method).toBe("POST");
    expect(request.body.kind).toBe("binary");
    expect(request.trusted).toBe(false);
    expect(importCurl(exportCurl(request)).body.filePath).toBe("/tmp/a b.bin");
  });

  test("round-trips multipart files and literal text with the same field name", () => {
    const request = importCurl(
      "curl https://example.test/upload -F 'item=@/tmp/a b.bin' --form-string 'item=@literal'",
    );
    expect(request.body.kind).toBe("multipart");
    const fields = importCurl(exportCurl(request)).body.fields;
    expect(fields.map(({ key, value, filePath }) => ({ key, value, filePath }))).toEqual([
      { key: "item", value: "", filePath: "/tmp/a b.bin" },
      { key: "item", value: "@literal", filePath: undefined },
    ]);
  });

  test("rejects options it cannot preserve", () => {
    expect(() => importCurl("curl --proxy http://localhost https://example.com")).toThrow(
      "Unsupported cURL option",
    );
  });
  test("exports path and query parameter values", () => {
    const request = importCurl("curl 'https://example.test/products/:id'");
    request.pathParams = [{ id: "path", key: "id", value: "a/b", enabled: true }];
    request.query = [{ id: "query", key: "expand", value: "full details", enabled: true }];
    expect(exportCurl(request)).toContain(
      "https://example.test/products/a%2Fb?expand=full%20details",
    );
  });
});
