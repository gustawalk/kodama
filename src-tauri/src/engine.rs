use crate::model::{Entry, RunInput, RunResult, Variable};
use crate::script::{run_script, ScriptResponse};
use base64::Engine;
use futures_util::StreamExt;
#[cfg(test)]
use reqwest::cookie::Jar;
use reqwest::{
    header::{HeaderMap, HeaderName, HeaderValue},
    Client, Method, Url,
};
use std::{
    collections::HashMap,
    error::Error,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tauri::ipc::Channel;
use tokio::io::AsyncReadExt;
use tokio_util::io::ReaderStream;
use uuid::Uuid;

const MAX_RESPONSE_BYTES: usize = 10 * 1024 * 1024;

fn random_value(name: &str) -> Result<String, String> {
    let id = Uuid::new_v4();
    let bytes = id.as_bytes();
    const FIRST: [&str; 8] = [
        "Alex", "Sam", "Jordan", "Taylor", "Morgan", "Casey", "Robin", "Jamie",
    ];
    const LAST: [&str; 8] = [
        "Lee", "Patel", "Silva", "Kim", "Garcia", "Brown", "Nguyen", "Costa",
    ];
    const COMPANIES: [&str; 8] = [
        "Northstar Labs",
        "Cedar Systems",
        "Bluebird Software",
        "Acme Services",
        "Pioneer Works",
        "Maple Logistics",
        "Harbor Health",
        "Summit Data",
    ];
    const WORDS: [&str; 12] = [
        "account",
        "invoice",
        "project",
        "shipment",
        "profile",
        "message",
        "ticket",
        "report",
        "workspace",
        "subscription",
        "contact",
        "document",
    ];
    let first = FIRST[bytes[0] as usize % FIRST.len()];
    let last = LAST[bytes[1] as usize % LAST.len()];
    let slug = format!(
        "{}-{}-{}",
        first.to_lowercase(),
        last.to_lowercase(),
        bytes[2]
    );
    Ok(match name {
        "uuid" => id.to_string(),
        "firstName" => first.into(),
        "lastName" => last.into(),
        "fullName" => format!("{first} {last}"),
        "email" => format!(
            "{}.{}{}@example.test",
            first.to_lowercase(),
            last.to_lowercase(),
            bytes[2]
        ),
        "username" => format!("{}{}", first.to_lowercase(), bytes[2]),
        "integer" => (u16::from_be_bytes([bytes[0], bytes[1]]) % 10_000).to_string(),
        "boolean" => (bytes[0].is_multiple_of(2)).to_string(),
        "phoneNumber" => format!("+1-202-555-01{:02}", bytes[2] % 100),
        "company" => COMPANIES[bytes[3] as usize % COMPANIES.len()].into(),
        "url" => format!("https://example.test/{slug}"),
        // RFC 5737 TEST-NET-1 range is reserved for documentation/examples.
        "ipv4" => format!("192.0.2.{}", bytes[3] % 254 + 1),
        "slug" => slug,
        "word" => WORDS[bytes[4] as usize % WORDS.len()].into(),
        "decimal" => format!("{}.{:02}", bytes[5] % 100, bytes[6]),
        _ => return Err(format!("Unknown random generator: {name}")),
    })
}

fn resolve_path_params(
    url: &str,
    entries: &[Entry],
    variables: &HashMap<String, String>,
    runtime: &HashMap<String, String>,
) -> Result<String, String> {
    let mut result = String::new();
    let mut parts = url.splitn(2, "//");
    let scheme = parts.next().unwrap_or("");
    let rest = parts.next().ok_or("Invalid URL")?;
    let path_start = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    result.push_str(scheme);
    result.push_str("//");
    result.push_str(&rest[..path_start]);
    let suffix = &rest[path_start..];
    let (path, tail) = suffix
        .find(['?', '#'])
        .map(|index| (&suffix[..index], &suffix[index..]))
        .unwrap_or((suffix, ""));
    for (index, segment) in path.split('/').enumerate() {
        if index > 0 {
            result.push('/');
        }
        if let Some(name) = segment.strip_prefix(':').filter(|name| {
            !name.is_empty()
                && name
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        }) {
            let row = entries
                .iter()
                .find(|row| row.enabled && row.key == name)
                .ok_or_else(|| format!("Path parameter :{name} is missing. Add and enable it in Params before sending."))?;
            let value = interpolate_at(
                &row.value,
                variables,
                runtime,
                &format!("path parameter :{name}"),
            )?;
            if value.is_empty() {
                return Err(format!(
                    "Path parameter :{name} has no value. Set it in Params before sending."
                ));
            }
            let mut encoder = Url::parse("https://kodama.invalid/").map_err(|e| e.to_string())?;
            encoder
                .path_segments_mut()
                .map_err(|_| "Could not encode path parameter")?
                .push(&value);
            result.push_str(encoder.path().trim_start_matches('/'));
        } else {
            result.push_str(segment);
        }
    }
    result.push_str(tail);
    Ok(result)
}

pub(crate) fn apply_scope(target: &mut HashMap<String, String>, variables: &[Variable]) {
    for item in variables {
        if !item.name.trim().is_empty() {
            target.insert(item.name.clone(), item.value.clone());
        }
    }
}

fn interpolate(
    input: &str,
    variables: &HashMap<String, String>,
    runtime: &HashMap<String, String>,
) -> Result<String, String> {
    let mut output = String::new();
    let mut rest = input;
    while let Some(start) = rest.find("{{") {
        output.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let end = after.find("}}").ok_or("Unclosed variable reference")?;
        let key = after[..end].trim();
        if let Some(generator) = key
            .strip_prefix("$random.")
            .or_else(|| key.strip_prefix("random."))
        {
            output.push_str(&random_value(generator)?);
        } else {
            let value = if let Some(runtime_key) = key.strip_prefix("_.") {
                runtime.get(runtime_key)
            } else {
                variables.get(key)
            };
            let value = value.ok_or_else(|| format!("Variable {key} is not defined. Set it in Vars, the active environment, or the collection before sending."))?;
            if value.trim().is_empty() {
                return Err(format!("Variable {key} has no value. Set it in Vars, the active environment, or the collection before sending."));
            }
            output.push_str(value);
        }
        rest = &after[end + 2..];
    }
    output.push_str(rest);
    Ok(output)
}

pub(crate) fn interpolate_at(
    input: &str,
    variables: &HashMap<String, String>,
    runtime: &HashMap<String, String>,
    field: &str,
) -> Result<String, String> {
    interpolate(input, variables, runtime).map_err(|error| format!("{error}\nUsed in: {field}"))
}

pub(crate) fn resolve_entries(
    entries: &[Entry],
    vars: &HashMap<String, String>,
    runtime: &HashMap<String, String>,
    field: &str,
) -> Result<Vec<(String, String)>, String> {
    entries
        .iter()
        .filter(|entry| entry.enabled && !entry.key.trim().is_empty())
        .map(|entry| {
            Ok((
                interpolate_at(&entry.key, vars, runtime, field)?,
                interpolate_at(
                    &entry.value,
                    vars,
                    runtime,
                    &format!("{field} {}", entry.key),
                )?,
            ))
        })
        .collect()
}

fn append_query_pairs(url: &mut Url, query: Vec<(String, String)>) -> Result<(), String> {
    if query.is_empty() {
        return Ok(());
    }
    let mut encoded_url = Url::parse("https://kodama.invalid/").map_err(|e| e.to_string())?;
    encoded_url.query_pairs_mut().extend_pairs(query);
    let encoded = encoded_url.query().unwrap_or("").replace('+', "%20");
    let existing = url.query().unwrap_or("");
    let separator = if existing.is_empty() || existing.ends_with('&') {
        ""
    } else {
        "&"
    };
    let combined = format!("{existing}{separator}{encoded}");
    url.set_query(Some(&combined));
    Ok(())
}

fn changed_runtime(
    previous: &HashMap<String, String>,
    updated: &HashMap<String, String>,
    runtime: &mut HashMap<String, String>,
) {
    for (key, value) in updated {
        if previous.get(key) != Some(value) {
            runtime.insert(key.clone(), value.clone());
        }
    }
}

#[cfg(test)]
pub async fn execute(input: RunInput) -> Result<RunResult, String> {
    execute_with_jar(input, Arc::new(Jar::default())).await
}

pub fn build_client(
    jar: Arc<impl reqwest::cookie::CookieStore + 'static>,
) -> Result<Client, String> {
    Client::builder()
        .cookie_provider(jar)
        .redirect(reqwest::redirect::Policy::limited(10))
        .build()
        .map_err(|e| e.to_string())
}

#[cfg(test)]
pub async fn execute_with_jar(input: RunInput, jar: Arc<Jar>) -> Result<RunResult, String> {
    execute_with_client(input, build_client(jar)?, None).await
}

async fn open_upload(path: &str, label: &str) -> Result<(tokio::fs::File, u64), String> {
    if path.is_empty() {
        return Err(format!("Choose a file for the {label}."));
    }
    let error = |error| format!("Could not read file {path} for the {label}: {error}");
    let metadata = tokio::fs::metadata(path).await.map_err(error)?;
    if !metadata.is_file() {
        return Err(format!("Choose a regular file for the {label}: {path}"));
    }
    let file = tokio::fs::File::open(path).await.map_err(error)?;
    let length = file.metadata().await.map_err(error)?.len();
    Ok((file, length))
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadProgress {
    sent_bytes: u64,
    total_bytes: u64,
    elapsed_ms: u64,
}

struct UploadTracker {
    channel: Channel<UploadProgress>,
    state: Mutex<UploadTransfer>,
}

struct UploadTransfer {
    sent: u64,
    total: u64,
    started: Instant,
    last_update: Instant,
}

impl UploadTracker {
    fn new(channel: Channel<UploadProgress>) -> Self {
        let now = Instant::now();
        Self {
            channel,
            state: Mutex::new(UploadTransfer {
                sent: 0,
                total: 0,
                started: now,
                last_update: now,
            }),
        }
    }

    fn start(&self, total: u64) {
        if let Ok(mut state) = self.state.lock() {
            state.total = total;
            state.started = Instant::now();
            state.last_update = state.started;
            self.report(&state, state.started);
        }
    }

    fn advance(&self, bytes: usize) {
        if let Ok(mut state) = self.state.lock() {
            state.sent += bytes as u64;
            let now = Instant::now();
            if state.sent == state.total
                || now.duration_since(state.last_update) >= Duration::from_millis(200)
            {
                state.last_update = now;
                self.report(&state, now);
            }
        }
    }

    fn report(&self, state: &UploadTransfer, now: Instant) {
        let _ = self.channel.send(UploadProgress {
            sent_bytes: state.sent,
            total_bytes: state.total,
            elapsed_ms: now.duration_since(state.started).as_millis() as u64,
        });
    }
}

fn upload_body(
    file: tokio::fs::File,
    length: u64,
    tracker: Option<Arc<UploadTracker>>,
) -> reqwest::Body {
    reqwest::Body::wrap_stream(ReaderStream::new(file.take(length)).map(move |chunk| {
        if let (Some(tracker), Ok(bytes)) = (&tracker, &chunk) {
            tracker.advance(bytes.len());
        }
        chunk
    }))
}

fn request_timeout(timeout_ms: Option<u64>) -> Option<Duration> {
    match timeout_ms.unwrap_or(30_000) {
        0 => None,
        millis => Some(Duration::from_millis(millis)),
    }
}

pub async fn execute_with_client(
    input: RunInput,
    client: Client,
    progress: Option<Channel<UploadProgress>>,
) -> Result<RunResult, String> {
    let started = Instant::now();
    let mut variables = HashMap::new();
    apply_scope(&mut variables, &input.defaults);
    apply_scope(&mut variables, &input.collection_variables);
    apply_scope(&mut variables, &input.environment_variables);
    variables.extend(input.runtime_variables.clone());
    let mut runtime = input.runtime_variables;
    let mut request = input.request;

    if !request.trusted
        && (!request.pre_script.trim().is_empty() || !request.post_script.trim().is_empty())
    {
        return Err(
            "Scripts are disabled for this imported request. Review and trust it before sending."
                .into(),
        );
    }
    if !request.trusted
        && (request.body.kind == "binary"
            || (request.body.kind == "multipart"
                && request.body.fields.iter().any(|field| {
                    field.enabled && !field.key.trim().is_empty() && field.file_path.is_some()
                })))
    {
        return Err("Review and trust this imported request before sending local files.".into());
    }
    if !request.pre_script.trim().is_empty() {
        let output = run_script(&request.pre_script, &variables, &request, None)?;
        changed_runtime(&variables, &output.variables, &mut runtime);
        variables = output.variables;
        request = output.request;
    }
    let url_text = resolve_path_params(
        &interpolate_at(&request.url, &variables, &runtime, "request URL")?,
        &request.path_params,
        &variables,
        &runtime,
    )?;
    let mut url = Url::parse(&url_text).map_err(|e| format!("Invalid URL: {e}"))?;
    if url.scheme() != "http" && url.scheme() != "https" {
        return Err("Only HTTP and HTTPS URLs are supported".into());
    }
    let query = resolve_entries(&request.query, &variables, &runtime, "query parameter")?;
    append_query_pairs(&mut url, query)?;
    let method = Method::from_bytes(request.method.as_bytes())
        .map_err(|e| format!("Invalid HTTP method: {e}"))?;
    let has_response_body = method != Method::HEAD;
    let mut headers = HeaderMap::new();
    for (key, value) in resolve_entries(&request.headers, &variables, &runtime, "header")? {
        let name = HeaderName::from_bytes(key.as_bytes())
            .map_err(|e| format!("Invalid header name: {e}"))?;
        let value =
            HeaderValue::from_str(&value).map_err(|e| format!("Invalid header value: {e}"))?;
        headers.append(name, value);
    }
    let binary = request.body.kind == "binary";
    let multipart = request.body.kind == "multipart";
    if binary || multipart {
        headers.remove(reqwest::header::CONTENT_LENGTH);
    }
    if multipart {
        headers.remove(reqwest::header::CONTENT_TYPE);
    } else if binary {
        headers
            .entry(reqwest::header::CONTENT_TYPE)
            .or_insert(HeaderValue::from_static("application/octet-stream"));
    }
    let mut builder = client.request(method, url).headers(headers);
    if let Some(timeout) = request_timeout(request.timeout_ms) {
        builder = builder.timeout(timeout);
    }
    let tracker = progress.map(|channel| Arc::new(UploadTracker::new(channel)));
    let mut upload_bytes = None;
    match request.auth.kind.as_str() {
        "basic" => {
            builder = builder.basic_auth(
                interpolate_at(
                    &request.auth.username,
                    &variables,
                    &runtime,
                    "Basic auth username",
                )?,
                Some(interpolate_at(
                    &request.auth.password,
                    &variables,
                    &runtime,
                    "Basic auth password",
                )?),
            )
        }
        "bearer" => {
            let token = interpolate_at(&request.auth.token, &variables, &runtime, "Bearer token")?;
            if token.trim().is_empty() {
                return Err("Bearer token is empty. Enter a token or variable in Auth, or choose No auth if this request does not need it.".into());
            }
            builder = builder.bearer_auth(token)
        }
        _ => {}
    }
    match request.body.kind.as_str() {
        "json" => {
            let body = interpolate_at(&request.body.text, &variables, &runtime, "JSON body")?;
            if !body.trim().is_empty() {
                serde_json::from_str::<serde_json::Value>(&body)
                    .map_err(|e| format!("Invalid JSON body: {e}"))?;
                builder = builder
                    .header("content-type", "application/json")
                    .body(body);
            }
        }
        "text" => {
            builder = builder.body(interpolate_at(
                &request.body.text,
                &variables,
                &runtime,
                "text body",
            )?)
        }
        "form" => {
            builder = builder.form(&resolve_entries(
                &request.body.fields,
                &variables,
                &runtime,
                "form field",
            )?)
        }
        "binary" => {
            let path = request.body.file_path.as_deref().unwrap_or_default();
            let (file, length) = open_upload(path, "binary body").await?;
            upload_bytes = Some(length);
            builder = builder
                .header(reqwest::header::CONTENT_LENGTH, length)
                .body(upload_body(file, length, tracker.clone()));
        }
        "multipart" => {
            let mut form = reqwest::multipart::Form::new();
            for field in request
                .body
                .fields
                .iter()
                .filter(|field| field.enabled && !field.key.trim().is_empty())
            {
                let key = interpolate_at(&field.key, &variables, &runtime, "multipart field")?;
                let label = format!("multipart field {}", field.key);
                if let Some(path) = &field.file_path {
                    let (file, length) = open_upload(path, &label).await?;
                    let filename = std::path::Path::new(path)
                        .file_name()
                        .ok_or_else(|| format!("Invalid filename for {label}"))?
                        .to_string_lossy()
                        .into_owned();
                    upload_bytes = Some(upload_bytes.unwrap_or(0) + length);
                    let part = reqwest::multipart::Part::stream_with_length(
                        upload_body(file, length, tracker.clone()),
                        length,
                    )
                    .file_name(filename)
                    .mime_str("application/octet-stream")
                    .map_err(|error| error.to_string())?;
                    form = form.part(key, part);
                } else {
                    let value = interpolate_at(&field.value, &variables, &runtime, &label)?;
                    form = form.text(key, value);
                }
            }
            builder = builder.multipart(form);
        }
        _ => {}
    }
    if let (Some(tracker), Some(bytes)) = (&tracker, upload_bytes) {
        tracker.start(bytes);
    }
    let mut response = builder.send().await.map_err(|e| {
        let kind = if e.is_timeout() {
            "Request timed out"
        } else if e.is_connect() {
            "Could not connect to server"
        } else if e.is_redirect() {
            "Redirect failed"
        } else if e.is_request() {
            "Invalid request"
        } else if e.is_body() {
            "Could not send request body"
        } else {
            "Request failed"
        };
        let mut causes = Vec::new();
        let mut source = e.source();
        while let Some(cause) = source {
            causes.push(cause.to_string());
            source = cause.source();
        }
        format!(
            "{kind}\nURL: {url_text}\nDetails: {e}{}",
            if causes.is_empty() {
                String::new()
            } else {
                format!("\nCause: {}", causes.join(" → "))
            }
        )
    })?;
    let status = response.status();
    let response_url = response.url().to_string();
    let status_text = status.canonical_reason().unwrap_or("").to_string();
    let response_headers: Vec<(String, String)> = response
        .headers()
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("<binary>").to_string()))
        .collect();
    let too_large = format!(
            "Response exceeds the 10 MiB preview limit\nURL: {response_url}\nUse a download tool for larger bodies."
    );

    if has_response_body
        && status != reqwest::StatusCode::NOT_MODIFIED
        && response
            .content_length()
            .is_some_and(|size| size > MAX_RESPONSE_BYTES as u64)
    {
        return Err(too_large.clone());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| format!("Could not read response\nURL: {response_url}\nDetails: {e}"))?
    {
        if chunk.len() > MAX_RESPONSE_BYTES - bytes.len() {
            return Err(too_large.clone());
        }
        bytes.extend_from_slice(&chunk);
    }
    let size = bytes.len();
    let (body, binary) = match String::from_utf8(bytes) {
        Ok(text) => (text, false),
        Err(error) => (
            base64::engine::general_purpose::STANDARD.encode(error.into_bytes()),
            true,
        ),
    };
    if !request.post_script.trim().is_empty() {
        if binary {
            return Err("Post-response scripts cannot read binary responses".into());
        }
        let script_response = ScriptResponse {
            status: status.as_u16(),
            headers: &response_headers,
            body: &body,
        };
        let output = run_script(
            &request.post_script,
            &variables,
            &request,
            Some(&script_response),
        )?;
        changed_runtime(&variables, &output.variables, &mut runtime);
    }
    Ok(RunResult {
        url: response_url,
        status: status.as_u16(),
        status_text,
        headers: response_headers,
        body,
        binary,
        size,
        elapsed_ms: started.elapsed().as_millis(),
        runtime_variables: runtime,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ApiRequest, Auth, Body};
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn precedence_and_runtime_reference() {
        let mut variables = HashMap::new();
        apply_scope(
            &mut variables,
            &[Variable {
                id: "1".into(),
                name: "TOKEN".into(),
                value: "default".into(),
                secret: false,
            }],
        );
        apply_scope(
            &mut variables,
            &[Variable {
                id: "2".into(),
                name: "TOKEN".into(),
                value: "environment".into(),
                secret: false,
            }],
        );
        assert_eq!(
            interpolate("{{TOKEN}}", &variables, &HashMap::new()).unwrap(),
            "environment"
        );
        assert!(interpolate("{{_.TOKEN}}", &variables, &HashMap::new()).is_err());
        let runtime = HashMap::from([("TOKEN".into(), "fresh".into())]);
        assert_eq!(
            interpolate("Bearer {{_.TOKEN}}", &variables, &runtime).unwrap(),
            "Bearer fresh"
        );
    }

    #[test]
    fn missing_and_empty_variables_identify_the_field() {
        let runtime = HashMap::new();
        let missing = interpolate_at(
            "Bearer {{_.TOKEN}}",
            &HashMap::new(),
            &runtime,
            "Authorization header",
        )
        .unwrap_err();
        assert!(missing.contains("Variable _.TOKEN is not defined"));
        assert!(missing.contains("Authorization header"));
        let variables = HashMap::from([("PORT".into(), String::new())]);
        let empty = interpolate_at(
            "http://localhost:{{PORT}}",
            &variables,
            &runtime,
            "request URL",
        )
        .unwrap_err();
        assert!(empty.contains("has no value"));
        assert!(empty.contains("request URL"));
    }

    #[test]
    fn path_parameters_are_encoded_and_random_templates_resolve() {
        let row = Entry {
            file_path: None,
            id: "id".into(),
            key: "id".into(),
            value: "a/b c".into(),
            enabled: true,
        };
        let url = resolve_path_params(
            "https://example.test/items/:id?expand=true",
            &[row],
            &HashMap::new(),
            &HashMap::new(),
        )
        .unwrap();
        assert_eq!(url, "https://example.test/items/a%2Fb%20c?expand=true");
        assert!(resolve_path_params(
            "https://example.test/items/:missing",
            &[],
            &HashMap::new(),
            &HashMap::new()
        )
        .is_err());
        let generated = interpolate("{{$random.uuid}}", &HashMap::new(), &HashMap::new()).unwrap();
        assert!(Uuid::parse_str(&generated).is_ok());
        let generated_alias =
            interpolate("{{random.uuid}}", &HashMap::new(), &HashMap::new()).unwrap();
        assert!(Uuid::parse_str(&generated_alias).is_ok());
        let integer: u16 = random_value("integer").unwrap().parse().unwrap();
        assert!(integer < 10_000);
        assert!(random_value("phoneNumber")
            .unwrap()
            .starts_with("+1-202-555-01"));
        assert!(random_value("url")
            .unwrap()
            .starts_with("https://example.test/"));
        assert!(random_value("ipv4").unwrap().starts_with("192.0.2."));
        assert!(random_value("company").unwrap().len() > 3);
        assert!(interpolate("{{$random.unknown}}", &HashMap::new(), &HashMap::new()).is_err());
        assert!(interpolate("{{random.unknown}}", &HashMap::new(), &HashMap::new()).is_err());
    }

    #[test]
    fn request_timeout_preserves_the_default_and_allows_long_or_unlimited_requests() {
        assert_eq!(request_timeout(None), Some(Duration::from_secs(30)));
        assert_eq!(
            request_timeout(Some(900_000)),
            Some(Duration::from_secs(900))
        );
        assert_eq!(request_timeout(Some(0)), None);
    }

    #[test]
    fn uploads_binary_and_multipart_files_to_a_local_receiver() {
        use std::io::{BufRead, BufReader};

        let path = std::env::temp_dir().join(format!("kodama-{}.bin", Uuid::new_v4()));
        let bytes = [0, 255, 128, 10];
        std::fs::write(&path, bytes).unwrap();
        let path_string = path.to_str().unwrap();

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/upload", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let mut received = Vec::new();
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let mut reader = BufReader::new(&mut stream);
                let mut headers = String::new();
                loop {
                    let mut line = String::new();
                    assert_ne!(reader.read_line(&mut line).unwrap(), 0);
                    if line == "\r\n" {
                        break;
                    }
                    headers.push_str(&line);
                }
                let lower = headers.to_ascii_lowercase();
                let length: usize = lower
                    .lines()
                    .find_map(|line| line.strip_prefix("content-length: "))
                    .unwrap()
                    .parse()
                    .unwrap();
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                )
                .unwrap();
                received.push((headers, body));
            }
            received
        });

        let events = Arc::new(Mutex::new(Vec::new()));
        let send = |body: serde_json::Value| {
            let request = serde_json::from_value(serde_json::json!({
                "id": "upload", "name": "Upload", "method": "POST", "url": url,
                "trusted": true, "timeoutMs": 0, "body": body
            }))
            .unwrap();
            let events = Arc::clone(&events);
            let progress = Channel::new(move |event| {
                let tauri::ipc::InvokeResponseBody::Json(event) = event else {
                    panic!("Expected JSON progress event");
                };
                let event: serde_json::Value = serde_json::from_str(&event).unwrap();
                events.lock().unwrap().push((
                    event["sentBytes"].as_u64().unwrap(),
                    event["totalBytes"].as_u64().unwrap(),
                ));
                Ok(())
            });
            tauri::async_runtime::block_on(execute_with_client(
                RunInput {
                    request,
                    defaults: vec![],
                    collection_variables: vec![],
                    environment_variables: vec![],
                    runtime_variables: HashMap::new(),
                },
                Client::builder().no_proxy().build().unwrap(),
                Some(progress),
            ))
        };
        let binary = serde_json::json!({ "kind": "binary", "filePath": path_string });
        send(binary.clone()).unwrap();
        {
            let events = events.lock().unwrap();
            assert_eq!(events.first(), Some(&(0, 4)));
            assert_eq!(events.last(), Some(&(4, 4)));
        }
        events.lock().unwrap().clear();
        send(serde_json::json!({ "kind": "multipart", "fields": [
            { "id": "text", "key": "item", "value": "caption" },
            { "id": "file1", "key": "item", "filePath": path_string },
            { "id": "file2", "key": "item", "filePath": path_string },
            { "id": "disabled", "key": "ignored", "enabled": false, "filePath": "" }
        ] }))
        .unwrap();
        {
            let events = events.lock().unwrap();
            assert_eq!(events.first(), Some(&(0, 8)));
            assert_eq!(events.last(), Some(&(8, 8)));
        }
        std::fs::remove_file(&path).unwrap();
        assert!(send(binary).unwrap_err().contains(path_string));

        let received = server.join().unwrap();
        assert_eq!(received[0].1, bytes);
        assert!(received[0]
            .0
            .contains("content-type: application/octet-stream"));
        assert!(received[1]
            .0
            .contains("content-type: multipart/form-data; boundary="));
        let multipart_text = String::from_utf8_lossy(&received[1].1);
        assert_eq!(multipart_text.matches("name=\"item\"").count(), 3);
        assert!(multipart_text.contains("caption"));
        assert!(multipart_text.contains(path.file_name().unwrap().to_str().unwrap()));
        assert_eq!(
            received[1]
                .1
                .windows(bytes.len())
                .filter(|window| *window == bytes)
                .count(),
            2
        );
    }

    #[test]
    fn query_spaces_use_percent_20_without_changing_existing_query() {
        let mut url = Url::parse("https://example.test/search?existing=a+b").unwrap();
        append_query_pairs(&mut url, vec![("q".into(), "full+ query".into())]).unwrap();
        assert_eq!(
            url.as_str(),
            "https://example.test/search?existing=a+b&q=full%2B%20query"
        );
    }

    #[test]
    fn login_script_updates_token_used_by_next_http_request() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            for index in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let mut buffer = [0_u8; 4096];
                let read = stream.read(&mut buffer).unwrap();
                let text = String::from_utf8_lossy(&buffer[..read]);
                if index == 0 {
                    assert!(text.starts_with("POST /login"));
                    let body = r#"{"token":"fresh-token"}"#;
                    write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).unwrap();
                } else {
                    assert!(text.starts_with("GET /protected"));
                    assert!(text
                        .to_lowercase()
                        .contains("authorization: bearer fresh-token"));
                    let body = r#"{"authorized":true}"#;
                    write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).unwrap();
                }
            }
        });
        let make = |name: &str, method: &str, path: &str| ApiRequest {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.into(),
            method: method.into(),
            kind: String::new(),
            socket: None,
            url: format!("http://127.0.0.1:{port}{path}"),
            folder_id: None,
            query: vec![],
            path_params: vec![],
            headers: vec![],
            auth: Auth::default(),
            body: Body::default(),
            pre_script: String::new(),
            post_script: String::new(),
            trusted: true,
            timeout_ms: Some(3000),
            source_key: None,
        };
        let mut login = make("Login", "POST", "/login");
        login.post_script = "_.TOKEN = response.json().token;".into();
        let first = tauri::async_runtime::block_on(execute(RunInput {
            request: login,
            defaults: vec![],
            collection_variables: vec![],
            environment_variables: vec![],
            runtime_variables: HashMap::new(),
        }))
        .unwrap();
        assert_eq!(first.runtime_variables["TOKEN"], "fresh-token");
        let mut protected = make("Protected", "GET", "/protected");
        protected.headers.push(Entry {
            file_path: None,
            id: uuid::Uuid::new_v4().to_string(),
            key: "Authorization".into(),
            value: "Bearer {{_.TOKEN}}".into(),
            enabled: true,
        });
        let second = tauri::async_runtime::block_on(execute(RunInput {
            request: protected,
            defaults: vec![],
            collection_variables: vec![],
            environment_variables: vec![],
            runtime_variables: first.runtime_variables,
        }))
        .unwrap();
        assert_eq!(second.status, 200);
        assert_eq!(second.body, r#"{"authorized":true}"#);
        server.join().unwrap();
    }

    #[test]
    fn shared_cookie_jar_sends_login_cookie_on_next_request() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            for index in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let mut buffer = [0_u8; 4096];
                let read = stream.read(&mut buffer).unwrap();
                let text = String::from_utf8_lossy(&buffer[..read]);
                if index == 0 {
                    write!(stream, "HTTP/1.1 200 OK\r\nSet-Cookie: session=abc; Path=/; HttpOnly\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
                } else {
                    assert!(text.to_ascii_lowercase().contains("cookie: session=abc"));
                    write!(
                        stream,
                        "HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    )
                    .unwrap();
                }
            }
        });
        let jar = Arc::new(Jar::default());
        for path in ["login", "protected"] {
            let request = ApiRequest {
                id: uuid::Uuid::new_v4().to_string(),
                name: path.into(),
                method: "GET".into(),
                kind: String::new(),
                socket: None,
                url: format!("http://127.0.0.1:{port}/{path}"),
                folder_id: None,
                query: vec![],
                path_params: vec![],
                headers: vec![],
                auth: Auth::default(),
                body: Body::default(),
                pre_script: String::new(),
                post_script: String::new(),
                trusted: true,
                timeout_ms: Some(3000),
                source_key: None,
            };
            tauri::async_runtime::block_on(execute_with_jar(
                RunInput {
                    request,
                    defaults: vec![],
                    collection_variables: vec![],
                    environment_variables: vec![],
                    runtime_variables: HashMap::new(),
                },
                jar.clone(),
            ))
            .unwrap();
        }
        server.join().unwrap();
    }
}
