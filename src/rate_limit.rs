use chrono::{Local, NaiveDate};
use std::{
    collections::HashMap,
    net::IpAddr,
    sync::Mutex,
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct RateLimits(Mutex<HashMap<String, (Instant, u32)>>);

impl RateLimits {
    pub fn allow(&self, key: &str, limit: u32, window: Duration) -> bool {
        self.check_at(key, limit, window, Instant::now()).is_ok()
    }

    fn check_at(
        &self,
        key: &str,
        limit: u32,
        window: Duration,
        now: Instant,
    ) -> Result<(), Duration> {
        let Ok(mut buckets) = self.0.lock() else {
            return Err(window);
        };
        buckets.retain(|_, (expires, _)| *expires > now);
        if buckets.len() >= 4096 && !buckets.contains_key(key) {
            return Err(window);
        }
        let (expires, count) = buckets.entry(key.to_string()).or_insert((now + window, 0));
        if *count >= limit {
            return Err(expires.saturating_duration_since(now));
        }
        *count += 1;
        Ok(())
    }
}

#[derive(Default)]
pub struct SearchLimits {
    global: RateLimits,
    clients: Mutex<HashMap<IpAddr, DailySearches>>,
}

struct DailySearches {
    day: NaiveDate,
    attempts: u8,
    banned_until: Option<Instant>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum SearchRejection {
    Client(Duration),
    Shared(Duration),
}

impl SearchLimits {
    pub fn check(&self, ip: IpAddr) -> Result<(), SearchRejection> {
        self.check_at(ip, Local::now().date_naive(), Instant::now())
    }

    fn check_at(&self, ip: IpAddr, day: NaiveDate, now: Instant) -> Result<(), SearchRejection> {
        let minute = Duration::from_secs(60);
        self.global
            .check_at("global", 300, minute, now)
            .map_err(SearchRejection::Shared)?;
        // IPv4-mapped addresses share a quota with IPv4; IPv6 privacy addresses
        // within one /64 share a quota to prevent trivial address rotation.
        let network = match ip.to_canonical() {
            IpAddr::V4(ip) => IpAddr::V4(ip),
            IpAddr::V6(ip) => {
                let [a, b, c, d, ..] = ip.segments();
                IpAddr::V6([a, b, c, d, 0, 0, 0, 0].into())
            }
        };
        let Ok(mut clients) = self.clients.lock() else {
            return Err(SearchRejection::Shared(minute));
        };
        clients.retain(|_, client| {
            client.day == day || client.banned_until.is_some_and(|until| until > now)
        });
        if clients.len() >= 4096 && !clients.contains_key(&network) {
            return Err(SearchRejection::Shared(minute));
        }
        let client = clients.entry(network).or_insert(DailySearches {
            day,
            attempts: 0,
            banned_until: None,
        });
        if client.day != day {
            client.day = day;
            client.attempts = 0;
        }
        // Count attempts during a ban as well: ignoring the ban escalates it.
        client.attempts = client.attempts.saturating_add(1);
        let ban = match client.attempts {
            10 => Some(Duration::from_hours(1)),
            15 => Some(Duration::from_hours(24)),
            20 => Some(Duration::from_hours(168)),
            _ => None,
        };
        if let Some(ban) = ban {
            // Crossing midnight or a shorter threshold never shortens an active ban.
            client.banned_until = client.banned_until.max(Some(now + ban));
        }
        match client.banned_until.filter(|until| *until > now) {
            Some(until) => Err(SearchRejection::Client(until.duration_since(now))),
            None => Ok(()),
        }
    }
}

/// Walk the proxy chain from the socket peer, stopping at the first untrusted IP.
/// Headers supplied directly by a client cannot choose its rate-limit bucket.
pub fn client_ip(peer: IpAddr, headers: &axum::http::HeaderMap, trusted: &[IpAddr]) -> IpAddr {
    let peer = peer.to_canonical();
    let mut current = peer;
    for value in headers.get_all("x-forwarded-for").iter().rev() {
        if !trusted.contains(&current) {
            return current;
        }
        let Ok(value) = value.to_str() else {
            return peer;
        };
        for address in value.rsplit(',') {
            if !trusted.contains(&current) {
                return current;
            }
            let Ok(address) = address.trim().parse::<IpAddr>() else {
                return peer;
            };
            current = address.to_canonical();
        }
    }
    current
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_are_independent_and_expire() {
        let limiter = RateLimits::default();
        let now = Instant::now();
        let window = Duration::from_secs(60);
        assert!(limiter.check_at("login:a", 1, window, now).is_ok());
        assert_eq!(limiter.check_at("login:a", 1, window, now), Err(window));
        assert!(limiter.check_at("login:b", 1, window, now).is_ok());
        assert!(limiter.check_at("login:a", 1, window, now + window).is_ok());
    }

    #[test]
    fn search_bans_escalate_on_blocked_attempts_and_expire() {
        let limiter = SearchLimits::default();
        let ip = "192.0.2.1".parse().unwrap();
        let now = Instant::now();
        let day = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
        for _ in 1..10 {
            assert!(limiter.check_at(ip, day, now).is_ok());
        }
        for attempt in 10..=21 {
            let elapsed = Duration::from_secs(attempt);
            let remaining = match attempt {
                10..=14 => 3600 - (attempt - 10),
                15..=19 => 86_400 - (attempt - 15),
                _ => 604_800 - (attempt - 20),
            };
            assert_eq!(
                limiter.check_at(ip, day, now + elapsed),
                Err(SearchRejection::Client(Duration::from_secs(remaining))),
                "attempt {attempt}"
            );
        }
        assert!(
            limiter
                .check_at(
                    "192.0.2.2".parse().unwrap(),
                    day,
                    now + Duration::from_secs(21)
                )
                .is_ok()
        );
        let week_later = day + chrono::Days::new(7);
        assert_eq!(
            limiter.check_at(ip, week_later, now + Duration::from_secs(604_819)),
            Err(SearchRejection::Client(Duration::from_secs(1)))
        );
        assert!(
            limiter
                .check_at(ip, week_later, now + Duration::from_secs(604_820))
                .is_ok()
        );
    }

    #[test]
    fn expired_bans_keep_the_days_count_and_midnight_keeps_active_bans() {
        let limiter = SearchLimits::default();
        let ip = "192.0.2.1".parse().unwrap();
        let now = Instant::now();
        let day = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
        for _ in 1..10 {
            assert!(limiter.check_at(ip, day, now).is_ok());
        }
        assert_eq!(
            limiter.check_at(ip, day, now),
            Err(SearchRejection::Client(Duration::from_secs(3600)))
        );
        for _ in 11..15 {
            assert!(
                limiter
                    .check_at(ip, day, now + Duration::from_secs(3600))
                    .is_ok()
            );
        }
        assert_eq!(
            limiter.check_at(ip, day, now + Duration::from_secs(3600)),
            Err(SearchRejection::Client(Duration::from_hours(24)))
        );
        // The next day's tenth request must not replace the remaining day-long
        // ban with a shorter one-hour ban.
        for _ in 1..=10 {
            assert_eq!(
                limiter.check_at(ip, day.succ_opt().unwrap(), now + Duration::from_secs(7200)),
                Err(SearchRejection::Client(Duration::from_hours(23)))
            );
        }
        assert!(
            limiter
                .check_at(ip, day.succ_opt().unwrap(), now + Duration::from_hours(25))
                .is_ok()
        );
    }

    #[test]
    fn unbanned_clients_get_a_fresh_count_each_calendar_day() {
        let limiter = SearchLimits::default();
        let ip = "192.0.2.1".parse().unwrap();
        let now = Instant::now();
        let day = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
        for _ in 1..10 {
            assert!(limiter.check_at(ip, day, now).is_ok());
        }
        for _ in 1..10 {
            assert!(
                limiter
                    .check_at(ip, day.succ_opt().unwrap(), now + Duration::from_secs(60))
                    .is_ok()
            );
        }
        assert_eq!(
            limiter.check_at(ip, day.succ_opt().unwrap(), now + Duration::from_secs(60)),
            Err(SearchRejection::Client(Duration::from_secs(3600)))
        );
        assert!(
            SearchLimits::default()
                .check_at(ip, day.succ_opt().unwrap(), now + Duration::from_secs(60))
                .is_ok()
        );
    }

    #[test]
    fn parallel_searches_cannot_overrun_the_quota() {
        let limiter = SearchLimits::default();
        let ip = "192.0.2.1".parse().unwrap();
        let now = Instant::now();
        let day = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
        let allowed = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..64)
                .map(|_| scope.spawn(|| limiter.check_at(ip, day, now)))
                .collect();
            handles
                .into_iter()
                .flat_map(|handle| handle.join().unwrap())
                .count()
        });
        assert_eq!(allowed, 9);
        assert_eq!(
            limiter.check_at(ip, day, now),
            Err(SearchRejection::Client(Duration::from_hours(168)))
        );
    }

    #[test]
    fn global_search_limit_bounds_address_rotation() {
        let limiter = SearchLimits::default();
        let now = Instant::now();
        let day = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
        for client in 0..300 {
            let ip = std::net::Ipv4Addr::from(0xc000_0200 + client);
            assert!(limiter.check_at(ip.into(), day, now).is_ok());
        }
        let ip = "198.51.100.1".parse().unwrap();
        for _ in 0..30 {
            assert_eq!(
                limiter.check_at(ip, day, now),
                Err(SearchRejection::Shared(Duration::from_secs(60)))
            );
        }
        // Shared overload does not count toward a client's daily ban.
        for _ in 1..10 {
            assert!(
                limiter
                    .check_at(ip, day, now + Duration::from_secs(60))
                    .is_ok()
            );
        }
    }

    #[test]
    fn address_variants_share_search_quotas() {
        let limiter = SearchLimits::default();
        let now = Instant::now();
        let day = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
        for _ in 1..10 {
            assert!(
                limiter
                    .check_at("2001:db8:1:2::1".parse().unwrap(), day, now)
                    .is_ok()
            );
            assert!(
                limiter
                    .check_at("::ffff:192.0.2.1".parse().unwrap(), day, now)
                    .is_ok()
            );
        }
        for ip in ["2001:db8:1:2::ffff", "192.0.2.1"] {
            assert!(limiter.check_at(ip.parse().unwrap(), day, now).is_err());
        }
        assert!(
            limiter
                .check_at("2001:db8:1:3::1".parse().unwrap(), day, now)
                .is_ok()
        );
    }

    #[test]
    fn full_limiter_rejects_new_keys_without_evicting_existing_limits() {
        let limiter = RateLimits::default();
        let now = Instant::now();
        let window = Duration::from_secs(60);
        for key in 0..4096 {
            assert!(limiter.check_at(&key.to_string(), 1, window, now).is_ok());
        }
        assert!(limiter.check_at("extra", 1, window, now).is_err());
        assert!(limiter.check_at("0", 1, window, now).is_err());
        assert!(limiter.check_at("extra", 1, window, now + window).is_ok());
    }

    #[test]
    fn client_capacity_preserves_bans_and_reclaims_expired_records() {
        let limiter = SearchLimits::default();
        let now = Instant::now();
        let day = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
        let banned_ip = "198.51.100.1".parse().unwrap();
        for _ in 0..20 {
            let _ = limiter.check_at(banned_ip, day, now);
        }
        for client in 0..4095 {
            let at = now + Duration::from_secs((u64::from(client) / 250 + 1) * 60);
            let ip = std::net::Ipv4Addr::from(0xc000_0200 + client);
            assert!(limiter.check_at(ip.into(), day, at).is_ok());
        }
        let later = now + Duration::from_mins(30);
        let new_ip = "203.0.113.1".parse().unwrap();
        assert_eq!(
            limiter.check_at(new_ip, day, later),
            Err(SearchRejection::Shared(Duration::from_secs(60)))
        );
        assert_eq!(
            limiter.check_at(banned_ip, day, later),
            Err(SearchRejection::Client(
                Duration::from_hours(168) - Duration::from_mins(30)
            ))
        );
        assert!(
            limiter
                .check_at(new_ip, day.succ_opt().unwrap(), later)
                .is_ok()
        );
        assert_eq!(
            limiter.check_at(banned_ip, day.succ_opt().unwrap(), later),
            Err(SearchRejection::Client(
                Duration::from_hours(168) - Duration::from_mins(30)
            ))
        );
    }

    #[test]
    fn forwarded_addresses_require_a_trusted_socket_peer_and_proxy_chain() {
        let peer = "127.0.0.1".parse().unwrap();
        let client = "192.0.2.1".parse().unwrap();
        let trusted = [peer, "10.0.0.1".parse().unwrap()];
        let mut headers = axum::http::HeaderMap::new();
        headers.insert("x-forwarded-for", "203.0.113.9, 192.0.2.1".parse().unwrap());
        assert_eq!(client_ip(client, &headers, &trusted), client);
        assert_eq!(client_ip(peer, &headers, &trusted), client);
        assert_eq!(client_ip(peer, &headers, &[]), peer);
        headers.append("x-forwarded-for", "10.0.0.1".parse().unwrap());
        assert_eq!(client_ip(peer, &headers, &trusted), client);
        headers.insert(
            "x-forwarded-for",
            "invalid, 192.0.2.1, 10.0.0.1".parse().unwrap(),
        );
        assert_eq!(client_ip(peer, &headers, &trusted), client);
        headers.insert("x-forwarded-for", "192.0.2.1, invalid".parse().unwrap());
        assert_eq!(client_ip(peer, &headers, &trusted), peer);
        headers.insert("x-forwarded-for", "::ffff:192.0.2.1".parse().unwrap());
        assert_eq!(
            client_ip("::ffff:127.0.0.1".parse().unwrap(), &headers, &trusted),
            client
        );
        headers.clear();
        assert_eq!(client_ip(peer, &headers, &trusted), peer);
    }
}
