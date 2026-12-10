//! Every catalog action must have a typed payload: the rollout ends
//! here, and a new action without a struct fails this pin.

#[test]
fn every_catalog_action_has_a_payload_schema() {
    for action in openbutler_protocol::action::ACTIONS.iter() {
        assert!(
            openbutler_protocol::payloads::schema_name(action.name).is_some(),
            "action {} has no typed payload - add it or register an empty-payload struct",
            action.name
        );
    }
}
