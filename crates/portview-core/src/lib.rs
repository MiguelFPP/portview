//! Núcleo de `portview`: dominio, saneamiento, puertos, adaptadores y configuración.
//!
//! El módulo [`fuzz`] expone wrappers mínimos y estables para los harnesses de
//! `cargo-fuzz` de `fuzz/`; no forman parte de la API pública de la aplicación.

pub mod adapters;
pub mod config;
pub mod domain;
pub mod fuzz;
pub mod keymap;
pub mod ports;
pub mod textsafe;
