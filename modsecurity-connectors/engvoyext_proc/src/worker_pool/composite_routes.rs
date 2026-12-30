// SPDX-License-Identifier: Apache-2.0
//! Route metadata identifies an existing child; only that child claims the lease.
#![forbid(unsafe_code)]

use super::*;
use envoy_types::pb::{
    envoy::service::{
        auth::v3::{check_response, CheckResponse},
        ext_proc::v3::processing_request,
    },
    google::protobuf::{value::Kind, Struct},
};

const SLOT: &str = "pool_slot";
const GENERATION: &str = "pool_generation";

#[derive(Clone)]
pub(super) struct Selected {
    pub(super) channel: Channel,
    slot: usize,
    generation: u64,
    io: io_gate::Gate,
}

impl Selected {
    pub(super) fn bind(&self, reservation: &io_gate::Reservation) -> Result<(), Status> {
        reservation.bind_worker(&self.io)
    }

    pub(super) fn associate(&self, mut response: CheckResponse) -> Result<CheckResponse, Status> {
        let status = response
            .status
            .as_ref()
            .ok_or_else(|| Status::internal("native authorization status is missing"))?;
        if status.code != 0 {
            return Ok(response);
        }
        if !matches!(
            response.http_response.as_ref(),
            Some(check_response::HttpResponse::OkResponse(_))
        ) {
            return Err(Status::internal("native authorization reply is incomplete"));
        }
        let metadata = response
            .dynamic_metadata
            .as_mut()
            .filter(|metadata| metadata.fields.contains_key("lease"))
            .ok_or_else(|| Status::internal("native authorization association is missing"))?;
        // Keep the native lease, version and lifetime unchanged. Public route
        // numbers add no native handle and are not an alternate claim path.
        for (key, value) in [
            (SLOT, self.slot.to_string()),
            (GENERATION, self.generation.to_string()),
        ] {
            metadata
                .fields
                .insert(key.to_owned(), crate::string_value(&value));
        }
        Ok(response)
    }
}

#[derive(Clone)]
pub(super) struct Routes(Arc<Vec<Selected>>);

impl Routes {
    pub(super) fn new(
        channels: &[Channel],
        generations: &[u64],
        limits: WorkerLimits,
        frame_budget: usize,
        lifetime: Duration,
    ) -> Result<Self, Error> {
        if channels.is_empty() || channels.len() != generations.len() || generations.contains(&0) {
            return Err(invalid("composite routes lack native readiness generations").into());
        }
        let routes = channels
            .iter()
            .zip(generations)
            .enumerate()
            .map(|(slot, (channel, generation))| {
                let (active, bytes) = limits.share(slot)?;
                Ok(Selected {
                    channel: channel.clone(),
                    slot,
                    generation: *generation,
                    io: io_gate::Gate::new(active, bytes, frame_budget, lifetime)?,
                })
            })
            .collect::<Result<Vec<_>, Error>>()?;
        Ok(Self(Arc::new(routes)))
    }

    pub(super) fn selected(&self, lease: &WorkerLease) -> Result<Selected, Status> {
        self.0
            .get(lease.worker_index())
            .filter(|route| route.generation == lease.generation())
            .cloned()
            .ok_or_else(invalid_route)
    }

    fn response_owner(&self, first: &ProcessingRequest) -> Result<Selected, Status> {
        if first.observability_mode
            || !matches!(
                first.request.as_ref(),
                Some(processing_request::Request::ResponseHeaders(_))
            )
        {
            return Err(Status::failed_precondition(
                "expected composite response headers",
            ));
        }
        if crate::authz::local_reply(first) {
            return Ok(self.0[0].clone());
        }
        let metadata = first.metadata_context.as_ref().and_then(|context| {
            if context
                .typed_filter_metadata
                .contains_key(crate::authz::METADATA_NAMESPACE)
            {
                None
            } else {
                context
                    .filter_metadata
                    .get(crate::authz::METADATA_NAMESPACE)
            }
        });
        let has_route = metadata.is_some_and(|metadata| {
            metadata.fields.contains_key(SLOT) || metadata.fields.contains_key(GENERATION)
        });
        // Existing singleton associations may omit both new fields. Native
        // version/lease/terminal validation still runs in the original child.
        if self.0.len() == 1 && !has_route {
            return Ok(self.0[0].clone());
        }
        let (slot, generation) = route_fields(metadata.ok_or_else(invalid_route)?)?;
        self.0
            .get(slot)
            .filter(|route| route.generation == generation)
            .cloned()
            .ok_or_else(invalid_route)
    }
}

fn invalid_route() -> Status {
    Status::failed_precondition("composite worker association is unavailable")
}

fn route_fields(metadata: &Struct) -> Result<(usize, u64), Status> {
    let number = |name| -> Result<u64, Status> {
        let Some(Kind::StringValue(raw)) = metadata
            .fields
            .get(name)
            .and_then(|value| value.kind.as_ref())
        else {
            return Err(invalid_route());
        };
        let value: u64 = raw.parse().map_err(|_| invalid_route())?;
        if raw != &value.to_string() {
            return Err(invalid_route());
        }
        Ok(value)
    };
    let slot = usize::try_from(number(SLOT)?).map_err(|_| invalid_route())?;
    let generation = number(GENERATION)?;
    if generation == 0 {
        return Err(invalid_route());
    }
    Ok((slot, generation))
}

pub(super) async fn open(
    mut input: Input,
    routes: Routes,
    shutdown: &CancellationToken,
    sender: &mpsc::Sender<RelayReply>,
    opening_idle: Duration,
) -> Result<(Channel, Input), Status> {
    let deadline = input.deadline.min(Instant::now() + opening_idle);
    let first = tokio::select! {
        biased;
        () = shutdown.cancelled() => return Err(Status::unavailable("native relay shutting down")),
        () = sender.closed() => return Err(Status::cancelled("native relay response closed")),
        message = timeout_at(deadline, input.inbound.message()) => message
            .map_err(|_| Status::deadline_exceeded("Envoy response association timed out"))??,
    }
    .ok_or_else(|| Status::failed_precondition("missing Envoy composite response"))?;
    let selected = routes.response_owner(&first)?;
    match input._reservation.as_ref() {
        Reservation::Composite { _io } => selected.bind(_io)?,
        Reservation::Direct { .. } => {
            return Err(Status::internal("composite IO reservation is missing"))
        }
    }
    input.first = Some(first);
    Ok((selected.channel, input))
}

#[cfg(test)]
mod tests {
    use super::*;
    use envoy_types::pb::google::protobuf::Value;

    fn metadata(slot: &str, generation: &str) -> Struct {
        let mut metadata = Struct::default();
        metadata.fields = [
            (SLOT.to_owned(), crate::string_value(slot)),
            (GENERATION.to_owned(), crate::string_value(generation)),
        ]
        .into();
        metadata
    }

    #[test]
    fn route_fields_are_canonical_unsigned_strings_with_a_live_generation() {
        assert_eq!(route_fields(&metadata("0", "1")).unwrap(), (0, 1));
        assert_eq!(
            route_fields(&metadata("127", "18446744073709551615")).unwrap(),
            (127, u64::MAX)
        );
        for (slot, generation) in [
            ("00", "1"),
            ("+1", "1"),
            ("-1", "1"),
            ("0", "0"),
            ("0", "01"),
            ("0", "18446744073709551616"),
            ("", "1"),
        ] {
            assert!(route_fields(&metadata(slot, generation)).is_err());
        }
        assert!(route_fields(&Struct::default()).is_err());
        let mut numeric = metadata("0", "1");
        let mut number = Value::default();
        number.kind = Some(Kind::NumberValue(0.0));
        numeric.fields.insert(SLOT.to_owned(), number);
        assert!(route_fields(&numeric).is_err());
    }
}
