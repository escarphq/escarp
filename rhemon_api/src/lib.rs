// SPDX-License-Identifier: AGPL-3.0-only

pub mod accounts;
pub mod app;
pub mod articles;
mod audit;
mod caching;
pub mod client_ip;
pub mod config;
pub mod content_language;
pub mod database;
pub mod document_reads;
pub mod drafts;
mod error;
mod health;
pub mod licences;
pub mod mail;
pub mod media;
mod moderation;
mod pagination;
pub mod permissions;
mod query_parameters;
mod rate_limit;
pub mod redactions;
pub mod reports;
mod request_bodies;
pub mod server;
pub mod state;
pub mod telemetry;
