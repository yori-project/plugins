use super::*;
use ring::signature::KeyPair;
use serde_json::json;

const NOW: u64 = 1_797_746_118;

fn key(seed: u8) -> Ed25519KeyPair {
    Ed25519KeyPair::from_seed_unchecked(&[seed; 32]).unwrap()
}
fn hex(seed: u8) -> String {
    public_hex(key(seed).public_key().as_ref())
}
const PUBLISHER: u8 = 1;
const REVIEWER: u8 = 2;
const AUTHORITY: u8 = 3;

fn release(change: impl FnOnce(&mut serde_json::Value)) -> (Envelope, Manifest) {
    let mut payload = json!({
        "api":4,"id":"planner","name":"Planner","repository":"https://github.com/example/planner",
        "version":"v1.0.0","target":PORTABLE_TARGET,"asset":PORTABLE_ASSET,"scopes":[],
        "source":"a".repeat(40),"digest":"b".repeat(64)
    });
    change(&mut payload);
    let signed = Envelope::sign_release(&key(PUBLISHER), payload.to_string()).unwrap();
    Envelope::release(&serde_json::to_vec(&signed).unwrap(), PORTABLE_TARGET).unwrap()
}

fn record(manifest: &Manifest, built: u64) -> Record {
    Record { built, ..Record::now(&Pin::of(manifest).unwrap()).unwrap() }
}

fn approve(release: &(Envelope, Manifest), attestation: &[u8], reviewer: &str) -> Result<Reviewed> {
    let evidence = Evidence { attestation, reviewer };
    Reviewed::check(&release.0, &release.1, &hex(AUTHORITY), Some(&evidence), NOW)
}

fn refusal(result: Result<Reviewed>) -> String {
    result.err().expect("refused").to_string()
}

#[test]
fn fresh_evidence_from_the_configured_reviewer_is_enough() {
    let subject = release(|_| {});
    for built in [NOW, NOW - FRESH] {
        let attestation = sign(&key(REVIEWER), &subject.0, &subject.1, record(&subject.1, built)).unwrap();
        let reviewed = approve(&subject, &attestation, &hex(REVIEWER)).unwrap();
        assert_eq!((reviewed.fingerprint, reviewed.digest), (subject.0.fingerprint(), "b".repeat(64)));
    }
}

#[test]
fn missing_stale_and_early_evidence_is_refused() {
    let subject = release(|_| {});
    let missing = Reviewed::check(&subject.0, &subject.1, &hex(AUTHORITY), None, NOW);
    assert!(refusal(missing).contains("needs its reviewer's"));
    for (built, why) in [(NOW - FRESH - 1, "older than seven days"), (NOW + 1, "in the future")] {
        let attestation = sign(&key(REVIEWER), &subject.0, &subject.1, record(&subject.1, built)).unwrap();
        assert!(refusal(approve(&subject, &attestation, &hex(REVIEWER))).contains(why));
    }
}

#[test]
fn evidence_covers_exactly_one_release() {
    let subject = release(|_| {});
    let attestation = sign(&key(REVIEWER), &subject.0, &subject.1, record(&subject.1, NOW)).unwrap();
    for (field, value) in [
        ("source", json!("c".repeat(40))),
        ("digest", json!("c".repeat(64))),
        ("version", json!("v1.0.1")),
        ("scopes", json!(["selection"])),
    ] {
        let other = release(|payload| payload[field] = value);
        assert!(refusal(approve(&other, &attestation, &hex(REVIEWER))).contains("another release"), "{field}");
        if field != "scopes" {
            assert!(sign(&key(REVIEWER), &other.0, &other.1, record(&subject.1, NOW)).is_err(), "{field}");
        }
    }
}

#[test]
fn a_submission_cannot_vouch_for_itself() {
    let subject = release(|_| {});
    let by = |seed| sign(&key(seed), &subject.0, &subject.1, record(&subject.1, NOW)).unwrap();
    assert!(refusal(approve(&subject, &by(PUBLISHER), &hex(REVIEWER))).contains("another key"));
    for misused in [PUBLISHER, AUTHORITY] {
        assert!(refusal(approve(&subject, &by(misused), &hex(misused))).contains("key of their own"));
    }
    assert!(refusal(approve(&subject, &by(REVIEWER), "")).contains("no reviewer key"));
    let unsigned = serde_json::to_vec(&record(&subject.1, NOW)).unwrap();
    assert!(approve(&subject, &unsigned, &hex(REVIEWER)).is_err());
    let as_release = Envelope::sign_release(&key(REVIEWER), subject.0.payload.clone()).unwrap();
    assert!(approve(&subject, &serde_json::to_vec(&as_release).unwrap(), &hex(REVIEWER)).is_err());
}
