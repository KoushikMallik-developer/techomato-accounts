//! Tally migration: discovery (read-only) and source adapters that all produce one
//! canonical model ([`model::SourceData`]) consumed by the store's import engine.
pub mod detect;
pub mod model;
pub mod tally_xml;
