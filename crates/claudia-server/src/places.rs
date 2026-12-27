//! The places: this device, the other devices it knows, and what their people offer each other (E18.14, D3212). No socket
//! and no document is here.

mod address;
pub(crate) mod hex;
mod names;
mod this_device;

pub use address::{DEVICE_PORT, DeviceAddress, OwnAddress};
pub use this_device::ThisDevice;
