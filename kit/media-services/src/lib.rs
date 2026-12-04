//! Service hub core (plan G2): the registry of embedded services, their lifecycle with hard caps
//! and deadline eviction, and the one owner of "who may play" across embedded services and the
//! native player. Pure: surface work is the host's ([`ServiceHost`]), time is passed in.

pub mod hub;
pub mod registry;

pub use hub::{
    recordable, HubState, Hub, Opened, ServiceHost, ServiceInfo, ServiceState, Status,
    CLOSE_RETRY, MAX_BACKGROUND_AUDIO,
};
pub use registry::{
    host_matches, Backend, Background, Defaults, ExclusiveAudio, Kind, NavigationPolicy, Registry,
    Service, LABEL_PREFIX,
};
