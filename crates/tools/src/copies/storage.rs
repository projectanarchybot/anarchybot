//! A storage service known by its name: from the two keys of the person, where it is asked, which
//! bucket of theirs takes the copies and in which region that one is.

use hyper::{Method, body::Bytes};
use ring::rand::{SecureRandom, SystemRandom};
use serde::Deserialize;
use zeroize::Zeroizing;

use super::{LONGEST_ANSWER, Place, PlaceError, hex};
use crate::{Address, Http, caldav};

/// How every bucket made here starts its name.
const BUCKET: &str = "anarchy-backup-";
/// Where Amazon and Wasabi are asked about an account, whatever region its buckets are in.
const FIRST_REGION: &str = "us-east-1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StorageService {
    Amazon,
    Backblaze,
    Wasabi,
}

impl StorageService {
    /// The region the account is first asked in. Backblaze writes the one of an account at the
    /// start of each of its key names; none for a key that tells no region known here.
    #[must_use]
    pub fn entry_region(self, access_key: &str) -> Option<&'static str> {
        match self {
            Self::Amazon | Self::Wasabi => Some(FIRST_REGION),
            Self::Backblaze => match access_key.get(..3)? {
                "000" => Some("us-west-000"),
                "001" => Some("us-west-001"),
                "002" => Some("us-west-002"),
                "003" => Some("eu-central-003"),
                "004" => Some("us-west-004"),
                "005" => Some("us-east-005"),
                _ => None,
            },
        }
    }

    /// Where the buckets of a region are.
    #[must_use]
    pub fn endpoint(self, region: &str) -> String {
        match self {
            Self::Amazon => format!("https://s3.{region}.amazonaws.com"),
            Self::Backblaze => format!("https://s3.{region}.backblazeb2.com"),
            Self::Wasabi => format!("https://s3.{region}.wasabisys.com"),
        }
    }
}

/// The name and the region of the bucket that takes the copies: the one made here before, or a new
/// one. A key that may make none, and sees a single bucket, was made for that one.
///
/// # Errors
///
/// Fails when the service does not answer, refuses the keys or leaves no bucket to use.
pub async fn find_bucket(
    http: Http,
    service: &Address,
    region: &str,
    access_key: &str,
    secret: Zeroizing<String>,
) -> Result<(String, String), PlaceError> {
    let place = Place::bucket(
        http,
        service.clone(),
        region.to_owned(),
        access_key.to_owned(),
        secret,
    );
    let mut buckets = place.buckets().await?;
    let ours = buckets.iter().position(|name| name.starts_with(BUCKET));
    let name = match ours {
        Some(at) => buckets.swap_remove(at),
        None => {
            let name = new_name()?;
            let path = format!("/{name}");
            let made = place.ask(Method::PUT, &path, "", Bytes::new(), 0);
            match made.await {
                Ok(_) => name,
                Err(error) => match <[String; 1]>::try_from(buckets) {
                    Ok([only]) => only,
                    Err(_) => return Err(error),
                },
            }
        }
    };
    let root = place.read(&format!("/{name}"), "location=").await?;
    let told = match root.text_of("LocationConstraint") {
        // What the oldest region and one of its neighbours are called in this answer.
        None => FIRST_REGION,
        Some("EU") => "eu-west-1",
        Some(region) => region,
    };
    Ok((name, told.to_owned()))
}

impl Place {
    /// What the service says of its buckets.
    async fn read(&self, path: &str, query: &str) -> Result<caldav::Node, PlaceError> {
        let asked = self.ask(Method::GET, path, query, Bytes::new(), LONGEST_ANSWER);
        let text = String::from_utf8(asked.await?).map_err(|_| PlaceError::Unreadable)?;
        caldav::parse(&text).ok_or(PlaceError::Unreadable)
    }

    /// Every bucket the keys see.
    async fn buckets(&self) -> Result<Vec<String>, PlaceError> {
        let root = self.read("/", "").await?;
        let buckets = root.find("Buckets").ok_or(PlaceError::Unreadable)?;
        let names = buckets
            .all("Bucket")
            .filter_map(|bucket| bucket.text_of("Name"));
        Ok(names.map(str::to_owned).collect())
    }
}

/// A name no one else has taken, since those of Amazon are shared by everyone.
fn new_name() -> Result<String, PlaceError> {
    let mut bytes = [0; 8];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| PlaceError::Unreadable)?;
    Ok(format!("{BUCKET}{}", hex(&bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_of_backblaze_tells_its_region() {
        let entry = |key| StorageService::Backblaze.entry_region(key);

        assert_eq!(entry("005example"), Some("us-east-005"));
        assert_eq!(entry("003example"), Some("eu-central-003"));
        // One that says nothing is not guessed about.
        assert_eq!(entry("AKEXAMPLE"), None);
        assert_eq!(entry("é"), None);
    }

    #[test]
    fn each_service_has_the_address_of_a_region_built_for_it() {
        let built = StorageService::Wasabi.endpoint("eu-central-1");

        assert_eq!(built, "https://s3.eu-central-1.wasabisys.com");
        assert!(Address::parse(&built).is_ok());
    }
}
