use crate::email_recipients::EmailRecipient;
use anyhow::{Result, anyhow};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{info, warn};

/// Shared progress of a Mailchimp sync, polled by the newsletter page to show
/// a live counter while the sync runs.
#[derive(Debug, Clone, Default, Serialize)]
pub struct MailchimpSyncProgress {
    /// One of `"pulling"`, `"storing"`, `"pushing"` or `"done"`.
    pub phase: String,
    /// Number of members pulled from Mailchimp / expected.
    pub pulled: usize,
    pub pulled_total: usize,
    /// Number of staff rows whose status was stored in the DB.
    pub stored: usize,
    /// Number of subscribers pushed to Mailchimp / expected.
    pub pushed: usize,
    pub pushed_total: usize,
    pub push_ok: usize,
    pub push_errors: usize,
    /// Set to the error message when the sync failed, `None` otherwise.
    pub error: Option<String>,
}

pub type SyncProgressHandle = Arc<Mutex<MailchimpSyncProgress>>;
pub type PendingSync =
    Arc<Mutex<Option<(tokio::task::JoinHandle<()>, tokio::sync::watch::Sender<()>)>>>;

#[derive(Debug, Clone)]
pub struct MailchimpClient {
    client: Client,
    api_key: String,
    server_prefix: String,
    list_id: String,
    from_name: String,
    from_email: String,
}

#[derive(Debug, Serialize)]
struct MemberBody {
    email_address: String,
    status_if_new: &'static str,
    merge_fields: MergeFields,
}

#[derive(Debug, Serialize)]
struct MergeFields {
    #[serde(rename = "FNAME")]
    fname: String,
    #[serde(rename = "LNAME")]
    lname: String,
}

#[derive(Debug, Serialize)]
struct CampaignCreateBody {
    #[serde(rename = "type")]
    type_: &'static str,
    recipients: CampaignRecipients,
    settings: CampaignSettings,
}

#[derive(Debug, Serialize)]
struct CampaignRecipients {
    list_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    segment_opts: Option<SegmentOpts>,
}

#[derive(Debug, Serialize)]
struct SegmentOpts {
    #[serde(rename = "match")]
    match_: &'static str,
    conditions: Vec<SegmentCondition>,
}

#[derive(Debug, Serialize)]
struct SegmentCondition {
    condition_type: &'static str,
    field: &'static str,
    op: &'static str,
    value: String,
}

#[derive(Debug, Serialize)]
struct CampaignSettings {
    subject_line: String,
    from_name: String,
    reply_to: String,
}

#[derive(Debug, Serialize)]
struct CampaignContentBody {
    html: String,
}

#[derive(Debug, Deserialize)]
struct CampaignResponse {
    id: String,
}

#[derive(Debug, Deserialize)]
struct ErrorResponse {
    title: Option<String>,
    detail: Option<String>,
}

#[derive(Debug, Deserialize)]
struct MembersListResponse {
    members: Vec<MemberItem>,
    total_items: usize,
}

#[derive(Debug, Deserialize)]
struct MemberItem {
    email_address: String,
    status: String,
}

impl MailchimpClient {
    pub fn new(
        api_key: String,
        server_prefix: String,
        list_id: String,
        from_name: String,
        from_email: String,
    ) -> Self {
        Self {
            client: Client::builder()
                .connect_timeout(std::time::Duration::from_secs(10))
                .timeout(std::time::Duration::from_secs(30))
                .build()
                .expect("Mailchimp HTTP client configuration is valid"),
            api_key,
            server_prefix,
            list_id,
            from_name,
            from_email,
        }
    }

    pub fn is_configured(&self) -> bool {
        !self.api_key.is_empty()
            && !self.server_prefix.is_empty()
            && !self.list_id.is_empty()
            && !self.from_email.is_empty()
    }

    /// Fail with an explicit error when Mailchimp is not configured.
    fn require_configured(&self) -> Result<()> {
        if self.is_configured() {
            Ok(())
        } else {
            Err(anyhow!(
                "Mailchimp not configured (set MAILCHIMP_API_KEY, MAILCHIMP_SERVER_PREFIX, \
                 MAILCHIMP_LIST_ID and MAILCHIMP_FROM_EMAIL)"
            ))
        }
    }

    fn base_url(&self) -> String {
        format!("https://{}.api.mailchimp.com/3.0", self.server_prefix)
    }

    /// Add or update a member in the Mailchimp audience.
    /// Uses PUT with subscriber hash (MD5 of lowercase email) for upsert semantics.
    pub async fn upsert_member(
        &self,
        email: &str,
        first_name: &str,
        last_name: &str,
    ) -> Result<()> {
        self.require_configured()?;
        let hash = md5_hex(email.trim().to_lowercase().as_bytes());
        let url = format!(
            "{}/lists/{}/members/{}",
            self.base_url(),
            self.list_id,
            hash
        );

        let body = MemberBody {
            email_address: email.trim().to_lowercase(),
            status_if_new: "subscribed",
            merge_fields: MergeFields {
                fname: first_name.to_string(),
                lname: last_name.to_string(),
            },
        };

        let response = self
            .client
            .put(&url)
            .basic_auth("aghil", Some(&self.api_key))
            .json(&body)
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            let err: ErrorResponse = response.json().await.unwrap_or(ErrorResponse {
                title: Some("Unknown error".into()),
                detail: None,
            });
            return Err(anyhow!(
                "Mailchimp upsert_member failed ({}): {} – {}",
                status,
                err.title.unwrap_or_default(),
                err.detail.unwrap_or_default()
            ));
        }

        Ok(())
    }

    /// Sync grouped email recipients to the Mailchimp audience.
    pub async fn archive_member(&self, email: &str) -> Result<()> {
        self.require_configured()?;
        let hash = md5_hex(email.trim().to_lowercase().as_bytes());
        let response = self
            .client
            .delete(format!(
                "{}/lists/{}/members/{hash}",
                self.base_url(),
                self.list_id
            ))
            .basic_auth("aghil", Some(&self.api_key))
            .send()
            .await?;
        if response.status() != reqwest::StatusCode::NOT_FOUND {
            response.error_for_status()?;
        }
        Ok(())
    }

    /// Sync grouped email recipients to the Mailchimp audience.
    /// Returns (`success_count`, `error_count`).
    ///
    /// When `progress` is provided, updates the `pushed` / `push_ok` /
    /// `push_errors` counters as the sync goes.
    pub async fn sync_recipients(
        &self,
        recipients: &[EmailRecipient],
        progress: Option<&SyncProgressHandle>,
    ) -> Result<(usize, usize)> {
        self.require_configured()?;
        let mut ok = 0usize;
        let mut err_count = 0usize;

        if let Some(progress) = progress {
            let mut p = progress.lock().await;
            p.pushed_total = recipients.len();
        }

        for recipient in recipients {
            match self
                .upsert_member(
                    &recipient.email,
                    &recipient.first_name,
                    &recipient.last_name,
                )
                .await
            {
                Ok(()) => ok += 1,
                Err(e) => {
                    warn!("Mailchimp sync failed for {}: {}", recipient.email, e);
                    err_count += 1;
                }
            }
            if let Some(progress) = progress {
                let mut p = progress.lock().await;
                p.push_ok = ok;
                p.push_errors = err_count;
                p.pushed = ok + err_count;
            }
        }

        info!("Mailchimp sync done: {} ok, {} errors", ok, err_count);
        Ok((ok, err_count))
    }

    /// Fetch the email address and current status of every member of the
    /// audience. Statuses are Mailchimp member statuses: `subscribed`,
    /// `unsubscribed`, `non-subscribed`, `cleaned` or `pending`.
    /// Paginates through the Mailchimp API (1000 per page).
    pub async fn list_member_statuses(
        &self,
        progress: Option<&SyncProgressHandle>,
    ) -> Result<Vec<(String, String)>> {
        const COUNT: usize = 100;
        self.require_configured()?;
        let mut members: Vec<(String, String)> = Vec::new();
        let mut offset = 0;

        loop {
            let url = format!(
                "{}/lists/{}/members?count={}&offset={}",
                self.base_url(),
                self.list_id,
                COUNT,
                offset
            );

            let response = self
                .client
                .get(&url)
                .basic_auth("aghil", Some(&self.api_key))
                .send()
                .await?;

            if !response.status().is_success() {
                let status = response.status();
                let err: ErrorResponse = response.json().await.unwrap_or(ErrorResponse {
                    title: Some("Unknown error".into()),
                    detail: None,
                });
                return Err(anyhow!(
                    "Mailchimp list members failed ({}): {} – {}",
                    status,
                    err.title.unwrap_or_default(),
                    err.detail.unwrap_or_default()
                ));
            }

            let page: MembersListResponse = response.json().await?;
            members.extend(
                page.members
                    .into_iter()
                    .map(|m| (m.email_address, m.status)),
            );

            if let Some(progress) = progress {
                let mut p = progress.lock().await;
                p.pulled_total = page.total_items;
                p.pulled = members.len();
            }

            let fetched = (offset + COUNT).min(page.total_items);
            if fetched >= page.total_items {
                break;
            }
            offset = fetched;
        }

        Ok(members)
    }

    /// Send a campaign email to every member of the audience.
    pub async fn send_to_all(&self, subject: &str, html: &str) -> Result<String> {
        self.send_campaign(subject, html, None).await
    }

    /// Send a campaign email to a single member (identified by email).
    pub async fn send_to_member(&self, email: &str, subject: &str, html: &str) -> Result<String> {
        let segment = SegmentOpts {
            match_: "all",
            conditions: vec![SegmentCondition {
                condition_type: "EmailAddress",
                field: "EMAIL",
                op: "is",
                value: email.trim().to_lowercase(),
            }],
        };
        self.send_campaign(subject, html, Some(segment)).await
    }

    /// Create a campaign, set its content, and send it.
    /// Returns the campaign ID.
    async fn send_campaign(
        &self,
        subject: &str,
        html: &str,
        segment_opts: Option<SegmentOpts>,
    ) -> Result<String> {
        self.require_configured()?;
        // 1. Create campaign
        let create_url = format!("{}/campaigns", self.base_url());

        let create_body = CampaignCreateBody {
            type_: "regular",
            recipients: CampaignRecipients {
                list_id: self.list_id.clone(),
                segment_opts,
            },
            settings: CampaignSettings {
                subject_line: subject.to_string(),
                from_name: self.from_name.clone(),
                reply_to: self.from_email.clone(),
            },
        };

        let response = self
            .client
            .post(&create_url)
            .basic_auth("aghil", Some(&self.api_key))
            .json(&create_body)
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            let err: ErrorResponse = response.json().await.unwrap_or(ErrorResponse {
                title: Some("Unknown error".into()),
                detail: None,
            });
            return Err(anyhow!(
                "Mailchimp create campaign failed ({}): {} – {}",
                status,
                err.title.unwrap_or_default(),
                err.detail.unwrap_or_default()
            ));
        }

        let campaign: CampaignResponse = response.json().await?;
        let campaign_id = campaign.id;

        info!("Created Mailchimp campaign {}", campaign_id);

        // 2. Set content
        let content_url = format!("{}/campaigns/{}/content", self.base_url(), campaign_id);

        let response = self
            .client
            .put(&content_url)
            .basic_auth("aghil", Some(&self.api_key))
            .json(&CampaignContentBody {
                html: html.to_string(),
            })
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            let err: ErrorResponse = response.json().await.unwrap_or(ErrorResponse {
                title: Some("Unknown error".into()),
                detail: None,
            });
            return Err(anyhow!(
                "Mailchimp set content failed ({}): {} – {}",
                status,
                err.title.unwrap_or_default(),
                err.detail.unwrap_or_default()
            ));
        }

        // 3. Send
        let send_url = format!("{}/campaigns/{}/actions/send", self.base_url(), campaign_id);

        let response = self
            .client
            .post(&send_url)
            .basic_auth("aghil", Some(&self.api_key))
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            let err: ErrorResponse = response.json().await.unwrap_or(ErrorResponse {
                title: Some("Unknown error".into()),
                detail: None,
            });
            return Err(anyhow!(
                "Mailchimp send campaign failed ({}): {} – {}",
                status,
                err.title.unwrap_or_default(),
                err.detail.unwrap_or_default()
            ));
        }

        info!("Sent Mailchimp campaign {}", campaign_id);
        Ok(campaign_id)
    }
}

/// Compute the hex-encoded MD5 hash of `data`.
/// Mailchimp uses `MD5(lowercase_email)` as subscriber hash.
fn md5_hex(data: &[u8]) -> String {
    use std::fmt::Write;
    // Simple MD5 implementation inline to avoid adding a dependency.
    // We only need it for short email strings.
    let digest = md5_digest(data);
    let mut s = String::with_capacity(32);
    for b in &digest {
        write!(s, "{b:02x}").unwrap();
    }
    s
}

// Minimal MD5 (RFC 1321) – only used for subscriber hashes.
fn md5_digest(input: &[u8]) -> [u8; 16] {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76a_a478,
        0xe8c7_b756,
        0x2420_70db,
        0xc1bd_ceee,
        0xf57c_0faf,
        0x4787_c62a,
        0xa830_4613,
        0xfd46_9501,
        0x6980_98d8,
        0x8b44_f7af,
        0xffff_5bb1,
        0x895c_d7be,
        0x6b90_1122,
        0xfd98_7193,
        0xa679_438e,
        0x49b4_0821,
        0xf61e_2562,
        0xc040_b340,
        0x265e_5a51,
        0xe9b6_c7aa,
        0xd62f_105d,
        0x0244_1453,
        0xd8a1_e681,
        0xe7d3_fbc8,
        0x21e1_cde6,
        0xc337_07d6,
        0xf4d5_0d87,
        0x455a_14ed,
        0xa9e3_e905,
        0xfcef_a3f8,
        0x676f_02d9,
        0x8d2a_4c8a,
        0xfffa_3942,
        0x8771_f681,
        0x6d9d_6122,
        0xfde5_380c,
        0xa4be_ea44,
        0x4bde_cfa9,
        0xf6bb_4b60,
        0xbebf_bc70,
        0x289b_7ec6,
        0xeaa1_27fa,
        0xd4ef_3085,
        0x0488_1d05,
        0xd9d4_d039,
        0xe6db_99e5,
        0x1fa2_7cf8,
        0xc4ac_5665,
        0xf429_2244,
        0x432a_ff97,
        0xab94_23a7,
        0xfc93_a039,
        0x655b_59c3,
        0x8f0c_cc92,
        0xffef_f47d,
        0x8584_5dd1,
        0x6fa8_7e4f,
        0xfe2c_e6e0,
        0xa301_4314,
        0x4e08_11a1,
        0xf753_7e82,
        0xbd3a_f235,
        0x2ad7_d2bb,
        0xeb86_d391,
    ];

    let orig_len_bits = (input.len() as u64) * 8;
    let mut msg = input.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&orig_len_bits.to_le_bytes());

    let (mut a0, mut b0, mut c0, mut d0): (u32, u32, u32, u32) =
        (0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476);

    for chunk in msg.as_chunks::<64>().0 {
        let mut words = [0u32; 16];
        for (index, word) in chunk.as_chunks::<4>().0.iter().enumerate() {
            words[index] = u32::from_le_bytes(*word);
        }

        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);

        for round in 0..64 {
            let (mixed, word_index) = match round {
                0..=15 => ((b & c) | ((!b) & d), round),
                16..=31 => ((d & b) | ((!d) & c), (5 * round + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * round + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * round) % 16),
            };
            let mixed = mixed
                .wrapping_add(a)
                .wrapping_add(K[round])
                .wrapping_add(words[word_index]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(mixed.rotate_left(S[round]));
        }

        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut result = [0u8; 16];
    result[0..4].copy_from_slice(&a0.to_le_bytes());
    result[4..8].copy_from_slice(&b0.to_le_bytes());
    result[8..12].copy_from_slice(&c0.to_le_bytes());
    result[12..16].copy_from_slice(&d0.to_le_bytes());
    result
}

#[cfg(test)]
mod tests {
    use super::md5_hex;

    #[test]
    fn test_md5_known_values() {
        assert_eq!(md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5_hex(b"hello"), "5d41402abc4b2a76b9719d911017c592");
    }
}
