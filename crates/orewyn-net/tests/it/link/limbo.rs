//! The verification of cluster certificates against x509-limbo, through the
//! verifiers that a link uses ([`Trust`]). A case that must be refused is
//! refused, unless `skips` gives the reason why it does not apply. A case that
//! must pass may be refused: the verification is stricter.

mod skips;

use std::collections::BTreeSet;
use std::time::Duration;

use orewyn_net::link::Trust;
use rustls::client::danger::ServerCertVerifier as _;
use rustls::pki_types::pem::PemObject as _;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use serde_json::Value;

use crate::vectors::fetched;

fn certificate(pem: &Value) -> Option<CertificateDer<'static>> {
    CertificateDer::from_pem_slice(pem.as_str()?.as_bytes()).ok()
}

fn certificates(pems: &Value) -> Option<Vec<CertificateDer<'static>>> {
    pems.as_array()?.iter().map(certificate).collect()
}

/// When the case is checked: its `validation_time`, or now.
fn time(case: &Value) -> UnixTime {
    let Some(text) = case["validation_time"].as_str() else {
        return UnixTime::now();
    };
    let format = &time::format_description::well_known::Rfc3339;
    let at = time::OffsetDateTime::parse(text, format).unwrap();
    let seconds = u64::try_from(at.unix_timestamp()).unwrap();
    UnixTime::since_unix_epoch(Duration::from_secs(seconds))
}

/// Whether a link would accept the peer of the case.
fn accepted(case: &Value) -> bool {
    let (Some(roots), Some(leaf), Some(between)) = (
        certificates(&case["trusted_certs"]),
        certificate(&case["peer_certificate"]),
        certificates(&case["untrusted_intermediates"]),
    ) else {
        return false;
    };
    let Ok(trust) = Trust::new(roots) else {
        return false;
    };
    if case["validation_kind"] == "CLIENT" {
        let client = trust.client();
        return client
            .verify_client_cert(&leaf, &between, time(case))
            .is_ok();
    }
    let name = case["expected_peer_name"]["value"].as_str().unwrap();
    let Ok(name) = ServerName::try_from(name.to_owned()) else {
        return false;
    };
    trust
        .server()
        .verify_server_cert(&leaf, &between, &name, &[], time(case))
        .is_ok()
}

/// Why a case does not apply to the link, by what it holds.
fn skipped(case: &Value) -> Option<&'static str> {
    let listed = |field: &str| case[field].as_array().is_some_and(|a| !a.is_empty());
    if listed("crls") {
        return Some("a link reads no revocation lists (docs/design/security.md)");
    }
    if case["validation_kind"] == "SERVER" && case["expected_peer_name"].is_null() {
        return Some("a dialer always expects a name");
    }
    None
}

#[test]
fn every_chain_that_must_be_refused_is_refused() {
    let json: Value = serde_json::from_slice(&fetched("x509-limbo/limbo.json")).unwrap();
    let listed: BTreeSet<&str> = skips::SKIPPED
        .iter()
        .flat_map(|(_, ids)| ids.iter().copied())
        .collect();
    let (mut refused, mut taken) = (0, BTreeSet::new());
    for case in json["testcases"].as_array().unwrap() {
        if case["expected_result"] != "FAILURE" || skipped(case).is_some() {
            continue;
        }
        if accepted(case) {
            taken.insert(case["id"].as_str().unwrap());
        } else {
            refused += 1;
        }
    }
    let wrong: Vec<_> = taken.difference(&listed).collect();
    assert!(wrong.is_empty(), "accepted: {wrong:#?}");
    let stale: Vec<_> = listed.difference(&taken).collect();
    assert!(stale.is_empty(), "skipped but refused or gone: {stale:#?}");
    assert!(refused > 8000, "only {refused} cases ran");
}
