//! A cluster CA outside its dates opens no link and issues nothing.

use std::time::{Duration, SystemTime};

use crate::link::common::{listener, open, speaking};
use orewyn_net::link::{Identity, InstanceName, Limits, LinkError, Role, certs};
use rcgen::{
    BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair,
};
use rustls::pki_types::CertificateDer;
use rustls::pki_types::pem::PemObject as _;
use x509_parser::parse_x509_certificate;

/// The parameters of a cluster CA that is valid from the year `from` to the
/// year `until`.
fn params(from: i32, until: i32) -> CertificateParams {
    let mut ca = CertificateParams::new(Vec::new()).unwrap();
    ca.distinguished_name
        .push(DnType::CommonName, "orewyn cluster CA");
    ca.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
    ca.not_before = rcgen::date_time_ymd(from, 1, 1);
    ca.not_after = rcgen::date_time_ymd(until, 1, 1);
    ca
}

/// An identity whose certificate is in date, under the CA of `key` as its
/// `ca.pem` dates it.
fn identity(key: &KeyPair, (from, until): (i32, i32), name: &str, role: Role) -> Identity {
    let ca = params(from, until);
    let pem = ca.self_signed(key).unwrap().pem();
    let san = format!("{name}.{}.orewyn", role.as_str());
    let mut leaf = CertificateParams::new(vec![san]).unwrap();
    leaf.not_before = rcgen::date_time_ymd(2000, 1, 1);
    leaf.not_after = rcgen::date_time_ymd(2999, 1, 1);
    leaf.extended_key_usages = vec![
        ExtendedKeyUsagePurpose::ServerAuth,
        ExtendedKeyUsagePurpose::ClientAuth,
    ];
    let own = KeyPair::generate_for(&rcgen::PKCS_ED25519).unwrap();
    let cert = leaf
        .signed_by(&own, &Issuer::from_params(&ca, key))
        .unwrap();
    Identity::from_pem(
        pem.as_bytes(),
        cert.pem().as_bytes(),
        own.serialize_pem().as_bytes(),
    )
    .unwrap()
}

#[tokio::test]
async fn a_ca_outside_its_dates_is_refused_on_either_side() {
    let key = KeyPair::generate_for(&rcgen::PKCS_ED25519).unwrap();
    let (valid, expired, early) = ((2000, 2999), (2000, 2001), (2998, 2999));
    let cases = [
        (valid, valid),
        (expired, expired),
        (expired, valid),
        (valid, expired),
        (early, valid),
        (valid, early),
    ];
    for (game_ca, proxy_ca) in cases {
        let game = identity(&key, game_ca, "game-1", Role::Game);
        let proxy = identity(&key, proxy_ca, "proxy-1", Role::Proxy);
        let listener = listener(&game, speaking(1), Limits::default()).await;
        let (dialed, accepted) =
            open(&listener, &proxy, &game, speaking(1), Limits::default()).await;
        let ok = game_ca == valid && proxy_ca == valid;
        assert_eq!(dialed.is_ok(), ok, "{game_ca:?} {proxy_ca:?}");
        assert_eq!(accepted.is_ok(), ok, "{game_ca:?} {proxy_ca:?}");
        if game_ca != valid {
            assert!(matches!(accepted, Err(LinkError::Certificate(_))));
        }
    }
}

/// Writes `ca.pem` and `ca.key` of `ca` into `dir`.
fn write_ca(dir: &std::path::Path, ca: &CertificateParams) {
    let key = KeyPair::generate_for(&rcgen::PKCS_ED25519).unwrap();
    std::fs::write(dir.join("ca.pem"), ca.self_signed(&key).unwrap().pem()).unwrap();
    std::fs::write(dir.join("ca.key"), key.serialize_pem()).unwrap();
}

/// The end of the certificate in `path`, in seconds since 1970.
fn end_of(path: &std::path::Path) -> i64 {
    let der = CertificateDer::from_pem_file(path).unwrap();
    let (_, cert) = parse_x509_certificate(&der).unwrap();
    cert.validity().not_after.timestamp()
}

#[test]
fn no_certificate_is_issued_past_the_end_of_its_ca() {
    let name: InstanceName = "game-1".parse().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut soon = params(2000, 2001);
    soon.not_after = (SystemTime::now() + Duration::from_hours(48)).into();
    write_ca(dir.path(), &soon);
    certs::issue(dir.path(), &name, Role::Game, 3650).unwrap();
    assert_eq!(
        end_of(&dir.path().join("game-1.pem")),
        end_of(&dir.path().join("ca.pem"))
    );

    let dir = tempfile::tempdir().unwrap();
    write_ca(dir.path(), &params(2000, 2001));
    let refused = certs::issue(dir.path(), &name, Role::Game, 1);
    assert!(matches!(refused, Err(LinkError::Certificate(_))));
    assert!(!dir.path().join("game-1.pem").exists());
}
