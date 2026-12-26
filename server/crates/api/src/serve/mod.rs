//! The server's routes: serve's HTTP files (SP2), listening along and the guest portal here; the rest below, in cratarr-app
//! and cratarr-served (SPLIT-PLAN 5.2).


pub mod access;
pub mod accounts;
pub mod along;
pub mod auth_check;
pub mod guest;
pub mod import;
pub mod ldap;
pub mod library_api;
pub mod parts;
pub mod queues;
pub mod review;
pub mod routes;
pub mod signin;
// The objects' views (DC1a, decision 0104 point 5): one answer each, wherever it shows.
pub mod views;
#[cfg(test)]
mod served_tests_api;
