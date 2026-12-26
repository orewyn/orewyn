//! One request, its redirects and its answer.

use orewyn_shared::world::fetch::{MAX_ANSWER_BODY, Outcome, Outgoing};
use orewyn_shared::world::http::Response;
use reqwest::header::{CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue, LOCATION};
use reqwest::{Method, StatusCode, Url, redirect};

use crate::config::Hosts;
use crate::instance::plugin_fetch::address::{Target, check};

const MAX_REDIRECTS: usize = 5;
/// The headers that are the instance's.
const OWN: [&str; 5] = [
    "host",
    "content-length",
    "transfer-encoding",
    "connection",
    "upgrade",
];

/// Sends `request` and follows its redirects, each one checked as the first URL.
pub(super) async fn send(hosts: &Hosts, request: Outgoing) -> Outcome {
    let mut url = Url::parse(&request.url).map_err(|_| "the URL is not valid".to_owned())?;
    let mut method = Method::from_bytes(request.method.as_bytes())
        .map_err(|_| "the method is not valid".to_owned())?;
    let mut headers = header_map(&request.headers)?;
    let mut body = request.body;
    for hop in 0..=MAX_REDIRECTS {
        let target = check(hosts, &url).await.map_err(|why| match hop {
            0 => why,
            _ => format!("a redirect was refused: {why}"),
        })?;
        let response = client(&target)?
            .request(method.clone(), url.clone())
            .headers(headers.clone())
            .body(body.clone())
            .send()
            .await
            // The URL can carry a secret.
            .map_err(|e| format!("the request failed: {}", e.without_url()))?;
        let Some(next) = redirected(&url, &response)? else {
            return read(response).await;
        };
        // As browsers do, these go on as a `GET` without the body.
        let status = response.status();
        if (status == StatusCode::SEE_OTHER && method != Method::HEAD)
            || (method == Method::POST
                && matches!(status, StatusCode::MOVED_PERMANENTLY | StatusCode::FOUND))
        {
            method = Method::GET;
            body.clear();
        }
        // A secret in a header is for the server that was named.
        if next.origin() != url.origin() {
            keep_content_type(&mut headers);
        }
        url = next;
    }
    Err("more than 5 redirects".to_owned())
}

/// Drops every header but `content-type`, which describes the body.
fn keep_content_type(headers: &mut HeaderMap) {
    let kept = headers.remove(CONTENT_TYPE);
    headers.clear();
    if let Some(value) = kept {
        headers.insert(CONTENT_TYPE, value);
    }
}

fn header_map(headers: &[(String, String)]) -> Result<HeaderMap, String> {
    let mut map = HeaderMap::new();
    for (name, value) in headers {
        if OWN.iter().any(|o| name.eq_ignore_ascii_case(o)) {
            return Err(format!("the instance sets the header `{name}` itself"));
        }
        let (Ok(name), Ok(value)) = (
            HeaderName::try_from(name.as_str()),
            HeaderValue::try_from(value.as_str()),
        ) else {
            return Err("a header is not valid".to_owned());
        };
        map.append(name, value);
    }
    Ok(map)
}

/// A client that reaches the checked addresses and nothing else: no proxy of the
/// environment, and no redirect that was not checked.
// ponytail: one client for each request; keep one for each host if plugins send often
// enough for the TLS setup to show.
fn client(target: &Target) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .no_proxy()
        .redirect(redirect::Policy::none())
        .resolve_to_addrs(&target.host, &target.addresses)
        .build()
        .map_err(|_| "the request could not be made".to_owned())
}

pub(super) fn redirected(url: &Url, response: &reqwest::Response) -> Result<Option<Url>, String> {
    if !matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
        return Ok(None);
    }
    let Some(location) = response.headers().get(LOCATION) else {
        return Ok(None);
    };
    let next = location
        .to_str()
        .ok()
        .and_then(|l| url.join(l).ok())
        .ok_or_else(|| "a redirect has no valid location".to_owned())?;
    if url.scheme() == "https" && next.scheme() == "http" {
        return Err("a redirect from `https` to `http` was refused".to_owned());
    }
    Ok(Some(next))
}

pub(super) async fn read(mut response: reqwest::Response) -> Outcome {
    let status = response.status().as_u16();
    // Nothing keeps cookies, and a recording would hold them.
    let headers = response
        .headers()
        .iter()
        .filter(|(n, _)| n.as_str() != "set-cookie")
        .filter_map(|(n, v)| Some((n.as_str().to_owned(), v.to_str().ok()?.to_owned())))
        .collect();
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| format!("the answer was cut off: {}", e.without_url()))?
    {
        if body.len() + chunk.len() > MAX_ANSWER_BODY {
            return Err("the body of the answer is over 1 MiB".to_owned());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(Response {
        status,
        headers,
        body,
    })
}
