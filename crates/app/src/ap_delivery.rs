//! Outbound ActivityPub delivery: the half that used to be only verified.
//!
//! `federation_queue`, `enqueue_activity`, `get_pending_queue` and `mark_queue_sent` shipped with M43 and
//! had tests — and no process ever read the queue. A row queued, sat `pending` forever, and the intake
//! side's signed inbox made the instance look federated while nothing it said could leave.
//!
//! This module signs a queued activity with the instance key and POSTs it, in the header order
//! `http_signature::check` verifies: `(request-target)`, `host`, `date`, `digest`, `content-type`. A
//! failure is retried until [`MAX_ATTEMPTS`] rather than latching `failed` on the first 503, because a
//! peer restarting is not a lost activity.

use std::time::Duration;

use crate::http_signature;
use crate::state::AppState;
use darkhold_db::federation as fed;

/// How many delivery attempts a queued activity gets before it is left `failed` for an operator to see.
pub const MAX_ATTEMPTS: i64 = 5;

/// The `Date` header format HTTP requires: IMF-fixdate, always GMT.
const HTTP_DATE: &[time::format_description::FormatItem<'static>] =
    time::macros::format_description!(
        "[weekday repr:short], [day] [month repr:short] [year] [hour]:[minute]:[second] GMT"
    );

/// The `host` header value a receiver will see for this URL: host plus port when the port is not the
/// scheme's default.
///
/// It is signed, so it must match what the peer's HTTP server hears — `example.test` and
/// `example.test:8443` are two different signing strings and only one of them verifies.
fn authority(url: &url::Url) -> Option<String> {
    let host = url.host_str()?;
    let default = match url.scheme() {
        "http" => 80,
        "https" => 443,
        _ => 0,
    };
    Some(match url.port() {
        Some(port) if port != default => format!("{host}:{port}"),
        _ => host.to_owned(),
    })
}

/// Drain up to `limit` pending deliveries. Returns `(sent, failed_this_pass)`.
pub async fn drain(state: &AppState, limit: i64) -> Result<(usize, usize), String> {
    let pending = fed::get_pending_queue(state.db(), limit)
        .await
        .map_err(|e| e.to_string())?;
    if pending.is_empty() {
        return Ok((0, 0));
    }
    let key = crate::keys::signing_key().map_err(|e| e.to_string())?;
    let key_id = format!(
        "{}/federation/actor#main-key",
        state.config().site.base_url
    );
    let mut sent = 0usize;
    let mut failed = 0usize;
    for (queue_id, activity_id, inbox) in pending {
        let Some(payload) = fed::activity_payload(state.db(), &activity_id)
            .await
            .map_err(|e| e.to_string())?
        else {
            // A queue row pointing at an activity that is gone can never succeed; retire it.
            fed::mark_queue_failed(state.db(), &queue_id)
                .await
                .map_err(|e| e.to_string())?;
            failed += 1;
            continue;
        };
        match deliver_one(state, &key, &key_id, &inbox, &payload).await {
            Ok(()) => {
                fed::mark_queue_sent(state.db(), &queue_id)
                    .await
                    .map_err(|e| e.to_string())?;
                sent += 1;
            }
            Err(error) => {
                tracing::warn!(%inbox, %error, "ActivityPub delivery failed");
                fed::mark_queue_retry(state.db(), &queue_id, MAX_ATTEMPTS)
                    .await
                    .map_err(|e| e.to_string())?;
                failed += 1;
            }
        }
    }
    Ok((sent, failed))
}

/// One signed POST. `Ok(())` only for a 2xx answer: a peer that stores and answers 500 has not taken it.
async fn deliver_one(
    state: &AppState,
    key: &rsa::RsaPrivateKey,
    key_id: &str,
    inbox: &str,
    body: &str,
) -> Result<(), String> {
    let url = url::Url::parse(inbox).map_err(|e| format!("inbox {inbox} is not a URL: {e}"))?;
    let host = authority(&url).ok_or_else(|| format!("inbox {inbox} has no host"))?;
    let target = match url.query() {
        Some(query) => format!("{}?{query}", url.path()),
        None => url.path().to_owned(),
    };
    let date = time::OffsetDateTime::now_utc()
        .format(HTTP_DATE)
        .map_err(|e| e.to_string())?;
    let digest = http_signature::digest_of(body.as_bytes());
    let content_type = "application/activity+json";
    let signature = http_signature::sign(
        key,
        key_id,
        "post",
        &target,
        &host,
        &date,
        &digest,
        content_type,
    )?;
    let response = state
        .reqwest_client()
        .post(inbox)
        .timeout(Duration::from_secs(10))
        .header("host", &host)
        .header("date", &date)
        .header("digest", &digest)
        .header("content-type", content_type)
        .header("signature", signature)
        .header("accept", content_type)
        .body(body.to_owned())
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if response.status().is_success() {
        Ok(())
    } else {
        Err(format!(
            "{inbox} answered {}",
            response.status().as_u16()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_signed_host_includes_a_non_default_port() {
        let url = url::Url::parse("http://127.0.0.1:8098/federation/inbox").unwrap();
        assert_eq!(authority(&url).unwrap(), "127.0.0.1:8098");
        let url = url::Url::parse("https://darkhold.polarisocial.xyz/federation/inbox").unwrap();
        assert_eq!(authority(&url).unwrap(), "darkhold.polarisocial.xyz");
        let url = url::Url::parse("https://peer.test:443/inbox").unwrap();
        assert_eq!(authority(&url).unwrap(), "peer.test");
    }

    #[test]
    fn a_signature_this_module_makes_verifies_against_its_own_key() {
        // The signer and the verifier are two functions that must agree on one string; this is the
        // cheapest place to notice when they stop.
        let key = rsa::RsaPrivateKey::new(&mut rand::thread_rng(), 2048).unwrap();
        let public = rsa::pkcs8::EncodePublicKey::to_public_key_pem(
            &key.to_public_key(),
            rsa::pkcs8::LineEnding::LF,
        )
        .unwrap();
        let date = time::OffsetDateTime::now_utc().format(HTTP_DATE).unwrap();
        let digest = http_signature::digest_of(b"{}");
        let header = http_signature::sign(
            &key,
            "https://a.test/federation/actor#main-key",
            "post",
            "/federation/inbox",
            "a.test",
            &date,
            &digest,
            "application/activity+json",
        )
        .unwrap();
        let parsed = http_signature::SignatureHeader::parse(&header).expect("parse");
        let input = format!(
            "(request-target): post /federation/inbox\nhost: a.test\ndate: {date}\ndigest: {digest}\ncontent-type: application/activity+json"
        );
        http_signature::verify_rsa(&public, &input, &parsed.signature).expect("verifies");
        // The date this module formats must also pass the freshness check the inbox applies.
        http_signature::fresh(&date).expect("an IMF-fixdate is fresh");
        assert!(!parsed.signature.is_empty()
            && parsed.algorithm == "rsa-sha256"
            && parsed.headers.len() == 5);
    }
}
