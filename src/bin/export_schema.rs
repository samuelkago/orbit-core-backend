//! Prints the GraphQL SDL to stdout: `cargo run --bin export-schema > docs/schema.graphql`.
fn main() {
    println!("{}", learnquest::graphql::schema_builder().finish().sdl());
}
