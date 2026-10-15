use anyhow::{Context, Result};
use learnquest::{
    auth::JwtService,
    config::Config,
    db,
    graphql::build_schema,
    http::{router, AppState},
    services::Services,
};
use tokio::signal;
use tracing_subscriber::{fmt, layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

#[tokio::main]
async fn main() -> Result<()> {
    // .env is a local-development convenience; real environments set variables directly.
    let _ = dotenvy::dotenv();
    init_tracing();

    let cfg = Config::from_env()?;
    let pool = db::connect(&cfg.database_url, cfg.db_max_connections).await?;
    db::migrate(&pool).await?;
    tracing::info!("database migrations applied");

    let jwt = JwtService::new(&cfg.jwt_secret, cfg.access_token_ttl_secs, cfg.refresh_token_ttl_secs);
    let services = Services::new(pool.clone(), jwt.clone(), &cfg);
    let payments = services.payments.clone();
    let drafts = services.drafts.clone();
    let forge = services.forge.clone();

    if let (Some(email), Some(password)) = (&cfg.bootstrap_admin_email, &cfg.bootstrap_admin_password) {
        services
            .users
            .bootstrap_admin(email, password)
            .await
            .map_err(|e| anyhow::anyhow!("bootstrap admin failed: {e}"))?;
        tracing::info!(%email, "bootstrap admin ensured");
    }

    let schema = build_schema(services, &cfg);
    let state = AppState {
        schema,
        pool,
        jwt,
        payments,
        drafts,
        forge,
        forge_service_key: cfg.forge_service_key.clone(),
        enable_playground: cfg.enable_playground,
        web_app_url: cfg.web_app_url.clone(),
    };
    let app = router(state, &cfg);

    let listener = tokio::net::TcpListener::bind(cfg.bind_addr)
        .await
        .with_context(|| format!("could not bind {}", cfg.bind_addr))?;
    tracing::info!(addr = %cfg.bind_addr, playground = cfg.enable_playground, "listening; GraphQL at /graphql");

    axum::serve(listener, app).with_graceful_shutdown(shutdown_signal()).await.context("server error")
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,learnquest=debug,tower_http=info,sqlx=warn"));
    let registry = tracing_subscriber::registry().with(filter);
    if std::env::var("LOG_FORMAT").is_ok_and(|v| v == "json") {
        registry.with(fmt::layer().json()).init();
    } else {
        registry.with(fmt::layer()).init();
    }
}

async fn shutdown_signal() {
    let ctrl_c = async { signal::ctrl_c().await.expect("failed to install Ctrl+C handler") };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler")
            .recv()
            .await;
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("shutdown signal received, draining connections");
}
