//! Work queue and health reporting for the orbit-forge AI service.
//!
//! ```text
//! admin panel ──enqueue──▶ forge_jobs ◀──claim / progress / finish── forge worker (outbound only)
//! admin panel ◀──status─── forge_worker ◀──────── heartbeat + metrics ─┘
//! ```
//!
//! The worker is never contacted by the API for jobs, so it needs no public (or even open) port.

pub mod model;
pub mod service;
