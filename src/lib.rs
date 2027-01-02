//! akhuzan-market: the server of an open storefront built on Eravon.
//!
//! The binary (`main.rs`) parses the command line; everything it runs lives here so the
//! integration tests can start the same server in-process.

// The list of tools in `mcp` is one deep JSON literal.
#![recursion_limit = "256"]

pub mod accounts;
pub mod admin;
pub mod agents;
#[cfg(test)]
mod ai_sync;
pub mod app;
pub mod asked;
pub mod auth;
pub mod backup;
pub mod board;
pub mod bot_words;
pub mod buying;
pub mod config;
pub mod connect;
pub mod consts;
pub mod crypto;
pub mod db;
pub mod derive;
pub mod desk;
#[cfg(test)]
mod eravon_words;
pub mod error;
pub mod eth;
pub mod feedback;
pub mod fees;
pub mod goods;
pub mod help;
pub mod images;
pub mod inbox;
pub mod index;
pub mod keys;
pub mod listing;
pub mod lookup;
pub mod mail;
pub mod manual;
pub mod market;
pub mod mcp;
pub mod messages;
pub mod moderate;
pub mod notify;
pub mod num;
pub mod originals;
pub mod package;
pub mod parcels;
pub mod phone;
pub mod pictures;
pub mod places;
pub mod pledge;
pub mod preview;
pub mod proofs;
pub mod publish;
pub mod rank;
pub mod ranking;
pub mod ratelimit;
pub mod receipts;
pub mod records;
pub mod referrals;
pub mod referrers;
pub mod rehearsal;
pub mod reports;
pub mod returns;
pub mod review;
pub mod rpc;
pub mod rules;
pub mod selling;
pub mod share;
pub mod shares;
pub mod shell;
pub mod shop;
pub mod shots;
pub mod statics;
pub mod stock;
pub mod telegram;
pub mod templates;
pub mod tokens;
pub mod transcript;
pub mod verify;
pub mod wallet;
pub mod wants;
pub mod webpush;
pub mod words;
