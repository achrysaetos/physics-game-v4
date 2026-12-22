#[cfg(all(target_arch = "x86_64", target_feature = "avx512f"))]
pub mod batch;
pub mod air;
pub mod body;
pub mod contact;
pub mod damage;
pub mod debris;
pub mod events;
pub mod grid;
pub mod gun;
pub mod hand;
pub mod joint;
#[cfg(all(target_arch = "x86_64", target_feature = "avx512f"))]
pub mod learn;
#[cfg(all(target_arch = "x86_64", target_feature = "avx512f"))]
pub mod teach;
pub mod math;
pub mod person;
#[cfg(not(target_arch = "wasm32"))]
pub mod train;
#[cfg(not(target_arch = "wasm32"))]
pub mod film;
#[cfg(not(target_arch = "wasm32"))]
pub mod stage;
pub mod out;
pub mod play;
pub mod rods;
pub mod rub;
pub mod carton;
pub mod pinch;
pub mod scene;
pub mod four;
pub mod gas;
pub mod soft;
pub mod specks;
pub mod ffi;
pub mod view;
pub mod world;
