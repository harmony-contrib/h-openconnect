//! Silent parsing, caching, and deduplicated merging of Cisco AnyConnect
//! server-pushed XML connection profiles (`<AnyConnectProfile>`).

use crate::error::{CoreError, CoreResult};
use crate::model::ConnectionProfile;
use crate::private_fs::{ensure_private_dir, write_atomic_private};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const SERVER_PROFILES_DIR: &str = "server-profiles";
const SERVER_PROFILES_INDEX: &str = "index.json";
const MAX_XML_PROFILE_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerProfileEntry {
    pub entry_key: String,
    pub name: String,
    pub server: String,
    pub group: String,
    pub backup_servers: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ServerProfileMergeReport {
    pub added: usize,
    pub updated: usize,
    pub skipped: usize,
}

impl ServerProfileMergeReport {
    pub fn changed(self) -> bool {
        self.added > 0 || self.updated > 0
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ServerProfileCacheIndex {
    #[serde(default)]
    servers: BTreeMap<String, ServerProfileCacheEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ServerProfileCacheEntry {
    sha1: String,
    xml_file: String,
    updated_at: u64,
}

/// Return the cached 40-char lowercase hex SHA-1 digest of the previously
/// downloaded XML profile for `server_url`, if its cached XML still exists.
#[cfg_attr(not(feature = "native-anyconnect"), allow(dead_code))]
pub fn cached_xml_sha1(home: &Path, server_url: &str) -> Option<String> {
    let key = canonical_server_key(server_url);
    if key.is_empty() {
        return None;
    }
    let dir = home.join(SERVER_PROFILES_DIR);
    let index = load_cache_index(&dir).ok()?;
    let entry = index.servers.get(&key)?;
    if !is_valid_sha1_hex(&entry.sha1) {
        return None;
    }
    let xml_path = dir.join(&entry.xml_file);
    if !xml_path.is_file() {
        return None;
    }
    Some(entry.sha1.clone())
}

/// Persist the raw XML profile for `server_url` in `<home>/server-profiles/`
/// and return its lowercase hex SHA-1 digest.
pub fn persist_server_xml(home: &Path, server_url: &str, xml: &[u8]) -> CoreResult<String> {
    if xml.len() > MAX_XML_PROFILE_BYTES {
        return Err(CoreError::msg(format!(
            "server XML profile exceeds {MAX_XML_PROFILE_BYTES} bytes"
        )));
    }
    let key = canonical_server_key(server_url);
    if key.is_empty() {
        return Err(CoreError::msg("server URL is empty for XML profile cache"));
    }
    let sha1 = sha1_hex(xml);
    let dir = home.join(SERVER_PROFILES_DIR);
    ensure_private_dir(&dir)?;

    let xml_file = format!("{}.xml", &sha1_hex(key.as_bytes())[..16]);
    write_atomic_private(&dir.join(&xml_file), xml)?;

    // Keep the legacy file updated best-effort for diagnostic tools.
    let _ = write_atomic_private(&home.join("anyconnect-server-profile.xml"), xml);

    let mut index = load_cache_index(&dir).unwrap_or_default();
    index.servers.insert(
        key,
        ServerProfileCacheEntry {
            sha1: sha1.clone(),
            xml_file,
            updated_at: now_unix_secs(),
        },
    );
    let raw_index = serde_json::to_string_pretty(&index)?;
    write_atomic_private(&dir.join(SERVER_PROFILES_INDEX), raw_index.as_bytes())?;
    Ok(sha1)
}

/// Parse `<ServerList>/<HostEntry>` entries from an AnyConnect XML profile.
pub fn parse_anyconnect_server_profile(xml: &[u8]) -> CoreResult<Vec<ServerProfileEntry>> {
    if xml.is_empty() {
        return Ok(Vec::new());
    }
    if xml.len() > MAX_XML_PROFILE_BYTES {
        return Err(CoreError::msg(format!(
            "server XML profile exceeds {MAX_XML_PROFILE_BYTES} bytes"
        )));
    }
    let text = std::str::from_utf8(xml)
        .map_err(|err| CoreError::msg(format!("server XML profile is not valid UTF-8: {err}")))?
        .trim_start_matches('\u{feff}')
        .trim();
    if text.is_empty() {
        return Ok(Vec::new());
    }

    let document = roxmltree::Document::parse(text)
        .map_err(|err| CoreError::msg(format!("failed to parse server XML profile: {err}")))?;
    let root = document.root_element();
    if !root.has_tag_name("AnyConnectProfile") {
        return Err(CoreError::msg(format!(
            "unexpected XML profile root element <{}>",
            root.tag_name().name()
        )));
    }

    let mut entries = Vec::new();
    let mut seen_keys = HashSet::new();

    for server_list in root
        .children()
        .filter(|node| node.is_element() && node.has_tag_name("ServerList"))
    {
        for host_entry in server_list
            .children()
            .filter(|node| node.is_element() && node.has_tag_name("HostEntry"))
        {
            let Some(server) = direct_child_text(host_entry, "HostAddress") else {
                continue;
            };
            if server.chars().any(char::is_whitespace) {
                continue;
            }
            let canonical_server = canonical_server_key(&server);
            if canonical_server.is_empty() {
                continue;
            }

            let name = direct_child_text(host_entry, "HostName")
                .unwrap_or_else(|| fallback_display_name(&server));
            let group = direct_child_text(host_entry, "UserGroup").unwrap_or_default();
            let entry_key = canonical_entry_key(&server, &group);
            if !seen_keys.insert(entry_key.clone()) {
                continue;
            }

            let mut backup_seen = HashSet::new();
            backup_seen.insert(canonical_server.clone());
            let mut backups = Vec::new();
            for backup_list in host_entry
                .children()
                .filter(|node| node.is_element() && node.has_tag_name("BackupServerList"))
            {
                for backup_node in backup_list
                    .children()
                    .filter(|node| node.is_element() && node.has_tag_name("HostAddress"))
                {
                    let Some(backup_raw) = element_trimmed_text(backup_node) else {
                        continue;
                    };
                    if backup_raw.chars().any(char::is_whitespace) {
                        continue;
                    }
                    let backup_key = canonical_server_key(&backup_raw);
                    if !backup_key.is_empty() && backup_seen.insert(backup_key) {
                        backups.push(backup_raw);
                    }
                }
            }

            entries.push(ServerProfileEntry {
                entry_key,
                name,
                server,
                group,
                backup_servers: backups.join("\n"),
            });
        }
    }

    Ok(entries)
}

/// Silently merge parsed server-pushed entries into `existing` profiles.
///
/// Design rules:
/// - Never duplicate an existing profile pointing to the same canonical server
///   (and group); backfill empty `backup_servers` when helpful.
/// - Update previously imported server-managed profiles in place while
///   preserving user credentials, certificates, favorites, and routing choices.
/// - Never mutate the `server` or `group` of the currently connecting profile.
/// - Never weaken TLS / certificate trust defaults on newly imported profiles.
/// - Never auto-delete user or previously imported profiles.
pub fn merge_server_profiles(
    existing: &mut Vec<ConnectionProfile>,
    source_server: &str,
    entries: &[ServerProfileEntry],
    active_id: Option<&str>,
) -> ServerProfileMergeReport {
    let source_key = canonical_server_key(source_server);
    let mut report = ServerProfileMergeReport::default();

    for entry in entries {
        // 1. Match an existing server-managed profile from the same gateway.
        if let Some(index) = existing.iter().position(|profile| {
            profile.managed_by_server.as_deref() == Some(source_key.as_str())
                && profile.managed_entry_key.as_deref() == Some(entry.entry_key.as_str())
        }) {
            let is_active = active_id == Some(existing[index].id.as_str());
            let mut changed = false;
            if existing[index].name != entry.name {
                existing[index].name = entry.name.clone();
                changed = true;
            }
            if !is_active {
                if existing[index].server != entry.server {
                    existing[index].server = entry.server.clone();
                    changed = true;
                }
                if existing[index].group != entry.group {
                    existing[index].group = entry.group.clone();
                    changed = true;
                }
            }
            if !entry.backup_servers.is_empty()
                && existing[index].backup_servers != entry.backup_servers
            {
                existing[index].backup_servers = entry.backup_servers.clone();
                changed = true;
            }
            if changed {
                report.updated += 1;
            } else {
                report.skipped += 1;
            }
            continue;
        }

        // 2. Deduplicate against any existing manual or managed profile with
        //    the exact same canonical (server, group).
        if let Some(index) = existing.iter().position(|profile| {
            canonical_entry_key(&profile.server, &profile.group) == entry.entry_key
        }) {
            if existing[index].backup_servers.trim().is_empty() && !entry.backup_servers.is_empty()
            {
                existing[index].backup_servers = entry.backup_servers.clone();
                report.updated += 1;
            } else {
                report.skipped += 1;
            }
            continue;
        }

        // 3. If the server pushed a group-less entry for a host the user
        //    already added manually, avoid creating a duplicate for the same host.
        if entry.group.is_empty() {
            let entry_server_key = canonical_server_key(&entry.server);
            if let Some(index) = existing
                .iter()
                .position(|profile| canonical_server_key(&profile.server) == entry_server_key)
            {
                if existing[index].backup_servers.trim().is_empty()
                    && !entry.backup_servers.is_empty()
                {
                    existing[index].backup_servers = entry.backup_servers.clone();
                    report.updated += 1;
                } else {
                    report.skipped += 1;
                }
                continue;
            }
        }

        // 4. Append a new managed profile with safe TLS defaults.
        let mut candidate = ConnectionProfile::new_draft();
        candidate.id = unique_managed_profile_id(existing, &source_key, &entry.entry_key);
        candidate.name = entry.name.clone();
        candidate.server = entry.server.clone();
        candidate.group = entry.group.clone();
        candidate.backup_servers = entry.backup_servers.clone();
        candidate.strict_certificate_trust = true;
        candidate.block_untrusted_servers = true;
        candidate.allow_insecure_crypto = false;
        candidate.managed_by_server = (!source_key.is_empty()).then(|| source_key.clone());
        candidate.managed_entry_key = Some(entry.entry_key.clone());

        if candidate.validate().is_ok() {
            existing.push(candidate);
            report.added += 1;
        } else {
            report.skipped += 1;
        }
    }

    report
}

/// Parse, cache, and silently merge a server-pushed XML profile.
pub fn apply_downloaded_server_profile(
    home: &Path,
    source_server: &str,
    xml: &[u8],
    existing: &mut Vec<ConnectionProfile>,
    active_id: Option<&str>,
) -> CoreResult<ServerProfileMergeReport> {
    let entries = parse_anyconnect_server_profile(xml)?;
    // Cache after validating XML syntax so corrupt/truncated payloads are not
    // pinned in the SHA-1 cache.
    let _ = persist_server_xml(home, source_server, xml)?;
    Ok(merge_server_profiles(
        existing,
        source_server,
        &entries,
        active_id,
    ))
}

/// Canonicalize a gateway address for cross-profile deduplication.
///
/// Examples:
/// - `VPN.Example.com` -> `https://vpn.example.com`
/// - `https://vpn.example.com:443/` -> `https://vpn.example.com`
/// - `https://vpn.example.com:8443/group/` -> `https://vpn.example.com:8443/group`
pub fn canonical_server_key(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let (scheme, rest) = if let Some(rest) = strip_prefix_ignore_ascii_case(trimmed, "https://") {
        ("https", rest)
    } else if let Some(rest) = strip_prefix_ignore_ascii_case(trimmed, "http://") {
        ("http", rest)
    } else {
        ("https", trimmed)
    };
    let (authority_raw, path_raw) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, ""),
    };
    let authority_lower = authority_raw.to_ascii_lowercase();
    let authority = strip_default_port(&authority_lower, scheme);
    if authority.is_empty() {
        return String::new();
    }
    let path = path_raw.trim_end_matches('/');
    if path.is_empty() {
        format!("{scheme}://{authority}")
    } else {
        format!("{scheme}://{authority}{path}")
    }
}

fn canonical_entry_key(server: &str, group: &str) -> String {
    format!(
        "{}|{}",
        canonical_server_key(server),
        group.trim().to_ascii_lowercase()
    )
}

fn strip_prefix_ignore_ascii_case<'a>(value: &'a str, prefix: &str) -> Option<&'a str> {
    let head = value.get(..prefix.len())?;
    if head.eq_ignore_ascii_case(prefix) {
        Some(&value[prefix.len()..])
    } else {
        None
    }
}

fn strip_default_port<'a>(authority: &'a str, scheme: &str) -> &'a str {
    let default_suffix = match scheme {
        "https" => ":443",
        "http" => ":80",
        _ => return authority,
    };
    if let Some(stripped) = authority.strip_suffix(default_suffix) {
        // Ensure we don't strip part of an unbracketed IPv6 literal.
        if stripped.starts_with('[') && stripped.ends_with(']') {
            return stripped;
        }
        if !stripped.contains(':') {
            return stripped;
        }
    }
    authority
}

fn fallback_display_name(server: &str) -> String {
    let stripped = strip_prefix_ignore_ascii_case(server, "https://")
        .or_else(|| strip_prefix_ignore_ascii_case(server, "http://"))
        .unwrap_or(server);
    stripped.trim_end_matches('/').to_owned()
}

fn direct_child_text(parent: roxmltree::Node<'_, '_>, tag: &str) -> Option<String> {
    parent
        .children()
        .find(|node| node.is_element() && node.has_tag_name(tag))
        .and_then(element_trimmed_text)
}

fn element_trimmed_text(node: roxmltree::Node<'_, '_>) -> Option<String> {
    let mut combined = String::new();
    for child in node.children().filter(|child| child.is_text()) {
        if let Some(text) = child.text() {
            combined.push_str(text);
        }
    }
    let trimmed = combined.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

fn unique_managed_profile_id(
    existing: &[ConnectionProfile],
    source_key: &str,
    entry_key: &str,
) -> String {
    let digest = sha1_hex(format!("{source_key}\0{entry_key}").as_bytes());
    let base = format!("srv-{}", &digest[..12]);
    if !existing.iter().any(|profile| profile.id == base) {
        return base;
    }
    let mut suffix = 2u32;
    loop {
        let candidate = format!("{base}-{suffix}");
        if !existing.iter().any(|profile| profile.id == candidate) {
            return candidate;
        }
        suffix = suffix.saturating_add(1);
    }
}

fn load_cache_index(dir: &Path) -> CoreResult<ServerProfileCacheIndex> {
    let path: PathBuf = dir.join(SERVER_PROFILES_INDEX);
    if !path.is_file() {
        return Ok(ServerProfileCacheIndex::default());
    }
    let raw = fs::read_to_string(path)?;
    Ok(serde_json::from_str(&raw)?)
}

#[cfg_attr(not(feature = "native-anyconnect"), allow(dead_code))]
fn is_valid_sha1_hex(value: &str) -> bool {
    value.len() == 40 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// FIPS 180-4 SHA-1 lowercase hex digest for AnyConnect `<config-hash>` XML
/// cache validation (`openconnect_set_xmlsha1`).
pub fn sha1_hex(data: &[u8]) -> String {
    let mut h0: u32 = 0x6745_2301;
    let mut h1: u32 = 0xefcd_ab89;
    let mut h2: u32 = 0x98ba_dcfe;
    let mut h3: u32 = 0x1032_5476;
    let mut h4: u32 = 0xc3d2_e1f0;

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(((data.len() + 9 + 63) / 64) * 64);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 80];
    for chunk in padded.chunks_exact(64) {
        for (index, word) in w.iter_mut().take(16).enumerate() {
            let offset = index * 4;
            *word = u32::from_be_bytes([
                chunk[offset],
                chunk[offset + 1],
                chunk[offset + 2],
                chunk[offset + 3],
            ]);
        }
        for index in 16..80 {
            w[index] = (w[index - 3] ^ w[index - 8] ^ w[index - 14] ^ w[index - 16]).rotate_left(1);
        }

        let mut a = h0;
        let mut b = h1;
        let mut c = h2;
        let mut d = h3;
        let mut e = h4;

        for (index, &word) in w.iter().enumerate() {
            let (f, k) = match index {
                0..=19 => ((b & c) | ((!b) & d), 0x5a82_7999u32),
                20..=39 => (b ^ c ^ d, 0x6ed9_eba1u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8f1b_bcdc_u32),
                _ => (b ^ c ^ d, 0xca62_c1d6u32),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(word);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }

        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }

    format!("{h0:08x}{h1:08x}{h2:08x}{h3:08x}{h4:08x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    const SAMPLE_PROFILE_XML: &[u8] = br#"<?xml version="1.0" encoding="UTF-8"?>
<AnyConnectProfile xmlns="http://schemas.xmlsoap.org/encoding/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
  <ClientInitialization>
    <UseStartBeforeLogon>false</UseStartBeforeLogon>
  </ClientInitialization>
  <ServerList>
    <HostEntry>
      <HostName>Corp Primary</HostName>
      <HostAddress>vpn-primary.example.com:443</HostAddress>
      <UserGroup>Staff</UserGroup>
      <BackupServerList>
        <HostAddress>vpn-bak1.example.com</HostAddress>
        <HostAddress>vpn-bak2.example.com:8443</HostAddress>
        <HostAddress>vpn-primary.example.com</HostAddress>
      </BackupServerList>
    </HostEntry>
    <HostEntry>
      <HostName>Corp EU</HostName>
      <HostAddress>vpn-eu.example.com:8443</HostAddress>
    </HostEntry>
    <HostEntry>
      <HostName>Duplicate Primary</HostName>
      <HostAddress>https://VPN-PRIMARY.EXAMPLE.COM/</HostAddress>
      <UserGroup>staff</UserGroup>
    </HostEntry>
    <HostEntry>
      <HostName>Invalid Whitespace</HostName>
      <HostAddress>bad host.example.com</HostAddress>
    </HostEntry>
  </ServerList>
</AnyConnectProfile>"#;

    #[test]
    fn sha1_matches_rfc_3174_vectors() {
        assert_eq!(sha1_hex(b""), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(sha1_hex(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(
            sha1_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "84983e441c3bd26ebaae4aa1f95129e5e54670f1"
        );
    }

    #[test]
    fn canonical_server_key_normalizes_scheme_case_port_and_trailing_slash() {
        assert_eq!(
            canonical_server_key("VPN.Example.COM"),
            "https://vpn.example.com"
        );
        assert_eq!(
            canonical_server_key("https://vpn.example.com:443/"),
            "https://vpn.example.com"
        );
        assert_eq!(
            canonical_server_key("https://vpn.example.com:8443/team/"),
            "https://vpn.example.com:8443/team"
        );
        assert_eq!(
            canonical_server_key("http://10.0.0.1:80"),
            "http://10.0.0.1"
        );
        assert_eq!(
            canonical_server_key("https://[2001:db8::1]:443/"),
            "https://[2001:db8::1]"
        );
    }

    #[test]
    fn parses_namespaced_anyconnect_xml_and_deduplicates_entries() {
        let entries = parse_anyconnect_server_profile(SAMPLE_PROFILE_XML).unwrap();
        assert_eq!(entries.len(), 2);

        assert_eq!(entries[0].name, "Corp Primary");
        assert_eq!(entries[0].server, "vpn-primary.example.com:443");
        assert_eq!(entries[0].group, "Staff");
        assert_eq!(
            entries[0].backup_servers,
            "vpn-bak1.example.com\nvpn-bak2.example.com:8443"
        );

        assert_eq!(entries[1].name, "Corp EU");
        assert_eq!(entries[1].server, "vpn-eu.example.com:8443");
        assert_eq!(entries[1].group, "");
        assert_eq!(entries[1].backup_servers, "");
    }

    #[test]
    fn rejects_non_anyconnect_xml_root() {
        let err = parse_anyconnect_server_profile(b"<OtherRoot><ServerList/></OtherRoot>")
            .expect_err("non-AnyConnect root must fail");
        assert!(err.to_string().contains("unexpected XML profile root"));
    }

    #[test]
    fn merge_deduplicates_manual_profile_and_preserves_user_fields_on_update() {
        let mut manual = ConnectionProfile::new_draft();
        manual.id = "manual-1".to_owned();
        manual.name = "My Manual VPN".to_owned();
        manual.server = "https://vpn-primary.example.com".to_owned();
        manual.group = "Staff".to_owned();
        manual.username = "alice".to_owned();
        manual.favorite = true;
        manual.strict_certificate_trust = false;
        manual.block_untrusted_servers = false;

        let mut profiles = vec![manual];
        let entries = parse_anyconnect_server_profile(SAMPLE_PROFILE_XML).unwrap();
        let first = merge_server_profiles(
            &mut profiles,
            "https://vpn-primary.example.com",
            &entries,
            Some("manual-1"),
        );
        assert_eq!(
            first,
            ServerProfileMergeReport {
                added: 1,
                updated: 1,
                skipped: 0,
            }
        );
        assert_eq!(profiles.len(), 2);
        // Manual profile keeps its user-chosen name & credentials, only backfills empty backups.
        assert_eq!(profiles[0].name, "My Manual VPN");
        assert_eq!(profiles[0].username, "alice");
        assert_eq!(
            profiles[0].backup_servers,
            "vpn-bak1.example.com\nvpn-bak2.example.com:8443"
        );
        assert!(profiles[0].managed_by_server.is_none());

        // Newly imported profile has safe TLS defaults and managed metadata.
        assert_eq!(profiles[1].name, "Corp EU");
        assert_eq!(profiles[1].server, "vpn-eu.example.com:8443");
        assert!(profiles[1].strict_certificate_trust);
        assert!(profiles[1].block_untrusted_servers);
        assert!(!profiles[1].allow_insecure_crypto);
        assert_eq!(
            profiles[1].managed_by_server.as_deref(),
            Some("https://vpn-primary.example.com")
        );

        // User adds credentials & favorite to the imported profile, then server renames it.
        profiles[1].username = "bob".to_owned();
        profiles[1].password = "s3cr3t".to_owned();
        profiles[1].favorite = true;
        profiles[1].force_global = true;

        let updated_xml = br#"<AnyConnectProfile>
          <ServerList>
            <HostEntry>
              <HostName>Corp Europe (Frankfurt)</HostName>
              <HostAddress>vpn-eu.example.com:8443</HostAddress>
              <BackupServerList>
                <HostAddress>vpn-eu-bak.example.com</HostAddress>
              </BackupServerList>
            </HostEntry>
          </ServerList>
        </AnyConnectProfile>"#;
        let updated_entries = parse_anyconnect_server_profile(updated_xml).unwrap();
        let second = merge_server_profiles(
            &mut profiles,
            "https://vpn-primary.example.com:443/",
            &updated_entries,
            Some("manual-1"),
        );
        assert_eq!(
            second,
            ServerProfileMergeReport {
                added: 0,
                updated: 1,
                skipped: 0,
            }
        );
        assert_eq!(profiles.len(), 2);
        assert_eq!(profiles[1].name, "Corp Europe (Frankfurt)");
        assert_eq!(profiles[1].backup_servers, "vpn-eu-bak.example.com");
        assert_eq!(profiles[1].username, "bob");
        assert_eq!(profiles[1].password, "s3cr3t");
        assert!(profiles[1].favorite);
        assert!(profiles[1].force_global);
    }

    #[test]
    fn per_server_xml_cache_round_trips_and_self_heals_missing_xml_file() {
        let dir = tempdir().unwrap();
        assert_eq!(
            cached_xml_sha1(dir.path(), "https://vpn-a.example.com"),
            None
        );

        let mut profiles = Vec::new();
        let report = apply_downloaded_server_profile(
            dir.path(),
            "https://VPN-A.example.com:443/",
            SAMPLE_PROFILE_XML,
            &mut profiles,
            None,
        )
        .unwrap();
        assert_eq!(report.added, 2);

        let expected = sha1_hex(SAMPLE_PROFILE_XML);
        assert_eq!(
            cached_xml_sha1(dir.path(), "vpn-a.example.com"),
            Some(expected)
        );
        assert_eq!(cached_xml_sha1(dir.path(), "vpn-b.example.com"), None);

        // Removing the XML file causes cached_xml_sha1 to return None so the next
        // connection downloads fresh XML instead of skipping.
        for entry in fs::read_dir(dir.path().join(SERVER_PROFILES_DIR)).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().and_then(|ext| ext.to_str()) == Some("xml") {
                fs::remove_file(path).unwrap();
            }
        }
        assert_eq!(cached_xml_sha1(dir.path(), "vpn-a.example.com"), None);
    }
}
