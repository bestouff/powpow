use crate::models::HelloAssoOrderItem;

pub struct CampaignSource {
    pub url: String,
    pub form_type: &'static str,
    pub form_slug: String,
}

/// Accept public ticketing links and the corresponding `HelloAsso` admin links.
pub fn campaign_source(value: &str, organization: &str) -> Result<CampaignSource, &'static str> {
    const INVALID: &str =
        "Indiquez l'URL HelloAsso d'une billetterie de votre association (…/evenements/…).";
    let url = reqwest::Url::parse(value.trim()).map_err(|_| INVALID)?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return Err(INVALID);
    }
    let segments: Vec<_> = url.path().trim_matches('/').split('/').collect();
    let path = match url.host_str() {
        Some("admin.helloasso.com") => segments.as_slice(),
        Some("www.helloasso.com" | "helloasso.com")
            if segments.first() == Some(&"associations") =>
        {
            &segments[1..]
        }
        _ => return Err(INVALID),
    };
    let [association, kind, slug, ..] = path else {
        return Err(INVALID);
    };
    if *association != organization
        || *kind != "evenements"
        || slug.is_empty()
        || !slug.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
    {
        return Err(INVALID);
    }
    Ok(CampaignSource {
        url: format!("https://www.helloasso.com/associations/{association}/{kind}/{slug}"),
        form_type: "Event",
        form_slug: (*slug).to_string(),
    })
}

pub fn is_pass(item: &HelloAssoOrderItem) -> bool {
    // Event tickets use Registration. Retain Membership for previously configured campaigns.
    matches!(item.type_.as_str(), "Membership" | "Registration")
}

pub fn is_active(item: &HelloAssoOrderItem) -> bool {
    item.state == "Processed" || (item.state == "Registered" && item.amount == 0)
}

pub struct PassHolder<'a> {
    pub first_name: &'a str,
    pub last_name: &'a str,
    pub email: &'a str,
}

fn nonempty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|s| !s.is_empty())
}

pub fn holder(item: &HelloAssoOrderItem) -> PassHolder<'_> {
    let user = item.user.as_ref();
    let first_name = nonempty(user.and_then(|user| user.first_name.as_deref()));
    let last_name = nonempty(user.and_then(|user| user.last_name.as_deref()));
    let custom_email = item
        .custom_fields
        .iter()
        .find(|field| {
            field.name.as_deref().is_some_and(|name| {
                matches!(
                    name.trim().to_lowercase().as_str(),
                    "adresse mail" | "email" | "e-mail" | "adresse e-mail"
                )
            })
        })
        .and_then(|field| nonempty(field.answer.as_deref()));
    let email = custom_email.or_else(|| nonempty(user.and_then(|user| user.email.as_deref())));
    PassHolder {
        first_name: first_name.unwrap_or_default(),
        last_name: last_name.unwrap_or_default(),
        email: email.unwrap_or_default(),
    }
}

/// A payer's email is household contact information, not the recipient's identity.
pub fn match_holder(
    holder: &PassHolder<'_>,
    people: &[(uuid::Uuid, String, String)],
) -> Result<uuid::Uuid, &'static str> {
    let first = crate::auto_import::normalize_name(holder.first_name);
    let last = crate::auto_import::normalize_name(holder.last_name);
    if first.is_empty() || last.is_empty() {
        return Err("Prénom ou nom du bénéficiaire manquant.");
    }
    let mut matches = people.iter().filter(|(_, f, l)| {
        crate::auto_import::normalize_name(f) == first
            && crate::auto_import::normalize_name(l) == last
    });
    match (matches.next(), matches.next()) {
        (Some((id, _, _)), None) => Ok(*id),
        (None, _) => Err("Aucune personne ne porte exactement ce prénom et ce nom."),
        _ => Err("Plusieurs personnes portent ce prénom et ce nom."),
    }
}

#[derive(sqlx::FromRow)]
pub struct RecipientReview {
    pub id: uuid::Uuid,
    pub userid: Option<uuid::Uuid>,
    pub helloasso_item_id: i64,
    pub helloasso_order_id: Option<i64>,
    pub season: i16,
    pub purchased_at: Option<chrono::DateTime<chrono::Utc>>,
    pub tariff: String,
    pub printed: bool,
    pub recipient_first_name: String,
    pub recipient_last_name: String,
    pub recipient_email: String,
    pub payer_first_name: String,
    pub payer_last_name: String,
    pub payer_email: String,
    pub review_reason: Option<String>,
    pub recipient_version: i64,
}

impl RecipientReview {
    pub fn search_context(&self) -> crate::manual_import::Context {
        crate::manual_import::Context {
            source: crate::auto_import::Source::HelloAsso(self.helloasso_item_id),
            season: self.season,
            fields: crate::manual_import::StaffFields {
                first_name: self.recipient_first_name.clone(),
                last_name: self.recipient_last_name.clone(),
                email: self.recipient_email.clone(),
                ..Default::default()
            },
            payer_email: self.payer_email.clone(),
            details: vec![],
            warnings: vec![],
            imported_to: self.userid,
        }
    }
}

pub struct RecipientCandidate {
    pub person: crate::manual_import::Candidate,
    pub previous_payer: bool,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RecipientAction {
    Link,
    Create,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResolveRecipient {
    pub action: RecipientAction,
    pub expected_version: i64,
    pub staff_id: Option<uuid::Uuid>,
    #[serde(default)]
    pub first_name: String,
    #[serde(default)]
    pub last_name: String,
    #[serde(default)]
    pub email: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn campaign_urls_identify_the_organization_form_type_and_slug() {
        for url in [
            "https://admin.helloasso.com/station/evenements/winter-pass/diffusion",
            "https://www.helloasso.com/associations/station/evenements/winter-pass?source=test",
            "https://www.helloasso.com/associations/station/evenements/winter-pass",
        ] {
            let source = campaign_source(url, "station").unwrap();
            assert_eq!(source.form_slug, "winter-pass");
            assert_eq!(source.form_type, "Event");
            assert!(!source.url.contains('?'));
        }
        for invalid in [
            "https://admin.helloasso.com/other/evenements/winter-pass/diffusion",
            "https://helloasso.com.evil.example/associations/station/evenements/winter-pass",
            "http://www.helloasso.com/associations/station/evenements/winter-pass",
            "https://www.helloasso.com/associations/station/evenements/",
            "https://admin.helloasso.com/station/adhesions/winter-pass/diffusion",
            "https://www.helloasso.com/associations/station/adhesions/winter-pass",
            "https://www.helloasso.com/associations/station/dons/winter-pass",
            "https://user:pass@admin.helloasso.com/station/evenements/winter-pass",
            "javascript:alert(1)",
        ] {
            assert!(campaign_source(invalid, "station").is_err(), "{invalid}");
        }
    }
}
