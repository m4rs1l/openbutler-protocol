//! What the host reports about itself: process status and the model runtime.
//!
//! [`status`] is the answer to a `status` request; [`view`] is the runtime
//! block every session patch carries.

pub mod status;
pub mod view;

pub use status::DaemonStatus;
pub use view::{
    ApprovalPolicy, ApprovalsReviewer, GranularPolicy, LocalClientKind, ReasoningLabel,
    ReasoningSupport, RuntimeViewData, SandboxMode,
};
