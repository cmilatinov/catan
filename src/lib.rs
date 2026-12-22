// wgpu's nested handle types exceed the default trait-solver depth when
// checking Send/Sync on assets and components that hold GPU resources.
#![recursion_limit = "256"]

//! Catan's project assembly: the game's components live here.

mod board_view;
pub mod orbit_camera;

use calyx_engine::reflect::type_registry::TypeRegistry;

pub mod dice;
pub mod online;
pub mod online_session;
pub mod rules;

#[no_mangle]
pub extern "C" fn plugin_main(registry: &mut TypeRegistry) {
    registry.register_crate(env!("CARGO_PKG_NAME"));
}
