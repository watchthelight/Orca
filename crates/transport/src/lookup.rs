// <wtl> project: orca | file: crates/transport/src/lookup.rs | author: watchthelight </wtl>
//! An address lookup that drops relay addresses which are not on the configured list.
//!
//! iroh would dial any relay a lookup answer names. The lookup service is a public one, so an
//! answer is data from a stranger. A relay that is not on the list is removed from the answer
//! before iroh sees it, and the removal is counted for the inspector.

use iroh::{
    Endpoint, EndpointId, TransportAddr,
    address_lookup::{
        AddressLookup, AddressLookupBuilder, AddressLookupBuilderError, EndpointData, EndpointInfo,
        Error, Item,
    },
};
use n0_future::{StreamExt, boxed::BoxStream};

use crate::config::RelayAllow;

/// Wraps the builder of a lookup service so that its answers are filtered.
#[derive(Debug)]
pub(crate) struct AllowListed<B> {
    inner: B,
    allow: RelayAllow,
}

impl<B> AllowListed<B> {
    pub(crate) const fn new(inner: B, allow: RelayAllow) -> Self {
        Self { inner, allow }
    }
}

impl<B: AddressLookupBuilder> AddressLookupBuilder for AllowListed<B> {
    fn into_address_lookup(
        self,
        endpoint: &Endpoint,
    ) -> Result<impl AddressLookup, AddressLookupBuilderError> {
        let inner = self.inner.into_address_lookup(endpoint)?;
        Ok(Filtered { inner, allow: self.allow })
    }
}

#[derive(Debug)]
struct Filtered<L> {
    inner: L,
    allow: RelayAllow,
}

impl<L: AddressLookup> AddressLookup for Filtered<L> {
    fn publish(&self, data: &EndpointData) {
        self.inner.publish(data);
    }

    fn resolve(&self, endpoint_id: EndpointId) -> Option<BoxStream<Result<Item, Error>>> {
        let stream = self.inner.resolve(endpoint_id)?;
        let allow = self.allow.clone();
        Some(Box::pin(stream.map(move |item| item.map(|item| filter_item(item, &allow)))))
    }
}

fn filter_item(item: Item, allow: &RelayAllow) -> Item {
    let info = item.endpoint_info();
    let kept: Vec<TransportAddr> = info
        .data
        .addrs()
        .filter(|addr| match addr {
            TransportAddr::Relay(url) => allow.allows_counted(url),
            _ => true,
        })
        .cloned()
        .collect();
    let mut data = EndpointData::new(kept);
    if let Some(user_data) = info.data.user_data() {
        data = data.with_user_data(user_data.clone());
    }
    Item::new(
        EndpointInfo::from_parts(info.endpoint_id, data),
        item.provenance(),
        item.last_updated(),
    )
}
