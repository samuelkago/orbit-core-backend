//! LearnQuest API: a modular monolith. Each domain module owns its models,
//! repository (SQL) and service (business rules); `graphql` and `http` are the
//! delivery layer on top.
//!
//! ```text
//! http ──> graphql (resolvers) ──> services ──> repositories ──> PostgreSQL
//!                                     └── pure logic: gamification::{xp,level}, learning::{mastery,streak}
//! ```

pub mod admin;
pub mod auth;
pub mod coaching;
pub mod config;
pub mod curriculum;
pub mod dashboard;
pub mod db;
pub mod draft;
pub mod email;
pub mod error;
pub mod forge;
pub mod gamification;
pub mod graphql;
pub mod http;
pub mod learning;
pub mod payment;
pub mod question;
pub mod quiz;
pub mod resource;
pub mod services;
pub mod storage;
pub mod user;
pub mod validation;
