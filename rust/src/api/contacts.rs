use anyhow::Result;
#[cfg(feature = "flutter")]
use flutter_rust_bridge::frb;

use crate::api::coin::Coin;
use crate::contacts;
use crate::with_context;

#[cfg_attr(feature = "flutter", frb(dart_metadata = ("freezed")))]
pub struct Contact {
    pub id: u32,
    pub name: String,
    pub addresses: Vec<String>,
    pub notes: String,
}

#[cfg_attr(feature = "flutter", frb(dart_metadata = ("freezed")))]
pub struct ContactMatch {
    pub contact: Contact,
    pub matched_address: String,
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn list_contacts(c: &Coin) -> Result<Vec<Contact>> {
    with_context("Cannot list the contacts", async {
        let mut connection = c.get_connection().await?;
        let result = contacts::list_contacts(&mut connection).await?;
        Ok(result.into_iter().map(|c| c.into()).collect())
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn create_contact(
    name: &str,
    addresses: Vec<String>,
    notes: &str,
    c: &Coin,
) -> Result<Contact> {
    with_context("Cannot create the contact", async {
        let mut connection = c.get_connection().await?;
        let network = c.network();
        let result =
            contacts::create_contact(&mut connection, name, &addresses, notes, &network).await?;
        Ok(result.into())
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn update_contact(
    id: u32,
    name: Option<String>,
    addresses: Option<Vec<String>>,
    notes: Option<String>,
    c: &Coin,
) -> Result<()> {
    with_context("Cannot update the contact", async {
        let mut connection = c.get_connection().await?;
        let network = c.network();
        contacts::update_contact(
            &mut connection,
            id,
            name.as_deref(),
            addresses.as_deref(),
            notes.as_deref(),
            &network,
        )
        .await
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn delete_contacts(ids: Vec<u32>, c: &Coin) -> Result<()> {
    with_context("Cannot delete the contacts", async {
        let mut connection = c.get_connection().await?;
        contacts::delete_contacts(&mut connection, &ids).await
    })
    .await
}

/// Find contacts whose stored addresses match the given address.
///
/// The input address can be either a unified address (which will be expanded
/// to its constituent receivers) or a single-pool receiver address.
/// Returns matching contacts with the original address that produced the match.
#[cfg_attr(feature = "flutter", frb)]
pub async fn find_contacts_for_address(address: &str, c: &Coin) -> Result<Vec<ContactMatch>> {
    with_context("Cannot look up the contacts for the address", async {
        let mut connection = c.get_connection().await?;
        let network = c.network();

        // Expand the input address to (receiver, pool) pairs
        let expanded = contacts::expand_address_to_receivers_with_pool(address, &network)?;

        let mut results: Vec<ContactMatch> = Vec::new();
        let mut seen_ids = std::collections::HashSet::new();

        for (receiver, pool) in &expanded {
            let matches = contacts::find_contacts_for_address(&mut connection, receiver, *pool).await?;
            for (contact, matched_address) in matches {
                if seen_ids.insert((contact.id, matched_address.clone())) {
                    results.push(ContactMatch {
                        contact: contact.into(),
                        matched_address,
                    });
                }
            }
        }

        Ok(results)
    })
    .await
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn export_contacts_vcard(c: &Coin) -> Result<String> {
    with_context("Cannot export the contacts", async {
        let mut connection = c.get_connection().await?;
        contacts::export_contacts_vcard(&mut connection).await
    })
    .await
}

/// Render one contact as a vCard 4.0 block, in the same format as
/// `export_contacts_vcard`. Does not touch the database.
#[cfg_attr(feature = "flutter", frb(sync))]
pub fn export_contact_vcard(name: &str, addresses: Vec<String>, notes: &str) -> String {
    contacts::contact_to_vcard(name, &addresses, notes)
}

/// Parse a vCard 4.0 string into contacts without storing them.
/// The returned contacts have id 0.
#[cfg_attr(feature = "flutter", frb(sync))]
pub fn parse_contacts_vcard(vcard_data: &str) -> Vec<Contact> {
    contacts::parse_contacts_vcard(vcard_data)
        .into_iter()
        .map(|c| c.into())
        .collect()
}

#[cfg_attr(feature = "flutter", frb)]
pub async fn import_contacts_vcard(vcard_data: &str, c: &Coin) -> Result<Vec<Contact>> {
    with_context("Cannot import the contacts", async {
        let mut connection = c.get_connection().await?;
        let network = c.network();
        let result = contacts::import_contacts_vcard(&mut connection, vcard_data, &network).await?;
        Ok(result.into_iter().map(|c| c.into()).collect())
    })
    .await
}

impl From<contacts::Contact> for Contact {
    fn from(c: contacts::Contact) -> Self {
        Contact {
            id: c.id,
            name: c.name,
            addresses: c.addresses,
            notes: c.notes,
        }
    }
}
