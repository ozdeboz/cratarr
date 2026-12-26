//! Upgrades between releases, decided pure: whether a data folder may be opened (SRV-9). The steps that carried 0.16's and
//! 0.17's data onto 0.18's shapes are gone; a folder that has not been through them stops at start.

pub mod opening;
