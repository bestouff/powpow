use crate::models::{HelloAssoOrder, HelloAssoOrderItem};

pub struct CampaignSource {
    pub url: String,
    pub form_type: &'static str,
    pub form_slug: String,
}

/// Accept public campaign links and the corresponding `HelloAsso` admin links.
pub fn campaign_source(value: &str, organization: &str) -> Result<CampaignSource, &'static str> {
    const INVALID: &str = "Indiquez l'URL HelloAsso d'une campagne d'adhésions ou de billetterie de votre association.";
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
        || slug.is_empty()
        || !slug.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
    {
        return Err(INVALID);
    }
    let form_type = match *kind {
        "adhesions" => "Membership",
        "evenements" => "Event",
        _ => return Err(INVALID),
    };
    Ok(CampaignSource {
        url: format!("https://www.helloasso.com/associations/{association}/{kind}/{slug}"),
        form_type,
        form_slug: (*slug).to_string(),
    })
}

pub fn is_pass(item: &HelloAssoOrderItem) -> bool {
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

pub fn holder<'a>(
    order: &'a HelloAssoOrder,
    item: &'a HelloAssoOrderItem,
) -> anyhow::Result<PassHolder<'a>> {
    let user = item.user.as_ref().unwrap_or(&order.payer);
    let first_name = nonempty(user.first_name.as_deref());
    let last_name = nonempty(user.last_name.as_deref());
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
    let email = custom_email
        .or_else(|| nonempty(user.email.as_deref()))
        .or_else(|| nonempty(order.payer.email.as_deref()));
    let (Some(first_name), Some(last_name), Some(email)) = (first_name, last_name, email) else {
        anyhow::bail!(
            "HelloAsso item {}: missing pass holder name or email",
            item.id
        );
    };
    Ok(PassHolder {
        first_name,
        last_name,
        email,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn campaign_urls_identify_the_organization_form_type_and_slug() {
        for (url, kind) in [
            (
                "https://admin.helloasso.com/station/adhesions/winter-pass/diffusion",
                "Membership",
            ),
            (
                "https://www.helloasso.com/associations/station/adhesions/winter-pass?source=test",
                "Membership",
            ),
            (
                "https://www.helloasso.com/associations/station/evenements/winter-pass",
                "Event",
            ),
        ] {
            let source = campaign_source(url, "station").unwrap();
            assert_eq!(source.form_slug, "winter-pass");
            assert_eq!(source.form_type, kind);
            assert!(!source.url.contains('?'));
        }
        for invalid in [
            "https://admin.helloasso.com/other/adhesions/winter-pass/diffusion",
            "https://helloasso.com.evil.example/associations/station/adhesions/winter-pass",
            "http://www.helloasso.com/associations/station/adhesions/winter-pass",
            "https://www.helloasso.com/associations/station/adhesions/",
            "https://www.helloasso.com/associations/station/dons/winter-pass",
            "https://user:pass@admin.helloasso.com/station/adhesions/winter-pass",
            "javascript:alert(1)",
        ] {
            assert!(campaign_source(invalid, "station").is_err(), "{invalid}");
        }
    }
}
