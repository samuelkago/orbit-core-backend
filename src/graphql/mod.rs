//! GraphQL delivery layer: schema wiring, API types, inputs and resolvers.
//! Resolvers stay thin: authorise, parse input, call a service, map to API types.

pub mod inputs;
pub mod mutation;
pub mod query;
pub mod types;

use async_graphql::{EmptySubscription, Schema, SchemaBuilder, ID};
use uuid::Uuid;

use crate::{
    config::Config,
    error::{AppError, AppResult},
    services::Services,
};

pub use mutation::MutationRoot;
pub use query::QueryRoot;

pub type AppSchema = Schema<QueryRoot, MutationRoot, EmptySubscription>;

/// Schema without runtime data. Used by `export-schema` and tests.
pub fn schema_builder() -> SchemaBuilder<QueryRoot, MutationRoot, EmptySubscription> {
    Schema::build(QueryRoot::default(), MutationRoot::default(), EmptySubscription)
}

pub fn build_schema(services: Services, cfg: &Config) -> AppSchema {
    let mut builder = schema_builder()
        .data(services)
        .limit_depth(cfg.graphql_depth_limit)
        .limit_complexity(cfg.graphql_complexity_limit);
    if !cfg.enable_introspection {
        builder = builder.disable_introspection();
    }
    builder.finish()
}

/// Parse a GraphQL `ID` into a UUID with a friendly error.
pub(crate) fn parse_id(id: &ID) -> AppResult<Uuid> {
    id.parse::<Uuid>().map_err(|_| AppError::validation(format!("'{}' is not a valid ID", id.as_str())))
}

pub(crate) fn parse_ids(ids: &[ID]) -> AppResult<Vec<Uuid>> {
    ids.iter().map(parse_id).collect()
}

pub(crate) fn services<'a>(ctx: &'a async_graphql::Context<'_>) -> &'a Services {
    ctx.data_unchecked::<Services>()
}
