use std::{sync::Arc, time::Instant};

use axum::{
    Router,
    extract::{MatchedPath, Request, State},
    http::{HeaderValue, Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use prometheus::{
    Encoder, HistogramVec, IntCounterVec, Registry, TextEncoder, histogram_opts,
    register_histogram_vec_with_registry, register_int_counter_vec_with_registry,
};
use uuid::Uuid;

pub const REQUEST_LOG_TARGET: &str = module_path!();
pub(super) const REQUEST_ID_HEADER: &str = "x-request-id";

pub(super) fn instrument(app: Router) -> Router {
    let metrics = Arc::new(HttpMetrics::new());
    let scrape_metrics = Arc::clone(&metrics);
    app.route(
        "/metrics",
        get(move || async move { scrape_metrics.scrape() }),
    )
    .layer(middleware::from_fn_with_state(metrics, observe))
}

struct HttpMetrics {
    registry: Registry,
    requests: IntCounterVec,
    duration: HistogramVec,
    errors: IntCounterVec,
}

impl HttpMetrics {
    fn new() -> Self {
        let registry = Registry::new();
        let requests = register_int_counter_vec_with_registry!(
            "stadtconnect_http_requests_total",
            "HTTP responses by method, route and status code.",
            &["method", "route", "status"],
            registry
        )
        .expect("HTTP-Anfragezähler registrieren");
        let duration = register_histogram_vec_with_registry!(
            histogram_opts!(
                "stadtconnect_http_request_duration_seconds",
                "Time from HTTP middleware entry to response creation in seconds.",
                vec![0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 3.0, 5.0]
            ),
            &["method", "route"],
            registry
        )
        .expect("HTTP-Latenzhistogramm registrieren");
        let errors = register_int_counter_vec_with_registry!(
            "stadtconnect_http_errors_total",
            "HTTP error responses by method, route and status class.",
            &["method", "route", "status_class"],
            registry
        )
        .expect("HTTP-Fehlerzähler registrieren");

        Self {
            registry,
            requests,
            duration,
            errors,
        }
    }

    fn record(&self, method: &str, route: &str, status: StatusCode, seconds: f64) {
        self.requests
            .with_label_values(&[method, route, status.as_str()])
            .inc();
        self.duration
            .with_label_values(&[method, route])
            .observe(seconds);

        let error_class = match status {
            code if code.is_client_error() => "4xx",
            code if code.is_server_error() => "5xx",
            _ => return,
        };
        self.errors
            .with_label_values(&[method, route, error_class])
            .inc();
    }

    fn scrape(&self) -> Response {
        let encoder = TextEncoder::new();
        match encoder.encode_to_string(&self.registry.gather()) {
            Ok(body) => ([(header::CONTENT_TYPE, encoder.format_type())], body).into_response(),
            Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        }
    }
}

async fn observe(
    State(metrics): State<Arc<HttpMetrics>>,
    mut request: Request,
    next: Next,
) -> Response {
    let start = Instant::now();
    let method = normalized_method(request.method());
    let route = request.extensions().get::<MatchedPath>().cloned();
    let route = route.as_ref().map_or("unmatched", MatchedPath::as_str);
    let request_id = Uuid::new_v4().to_string();
    let request_id_header =
        HeaderValue::from_str(&request_id).expect("UUID ist ein HTTP-Headerwert");
    request
        .headers_mut()
        .insert(REQUEST_ID_HEADER, request_id_header.clone());

    let mut response = next.run(request).await;
    let seconds = start.elapsed().as_secs_f64();
    let status = response.status();
    response
        .headers_mut()
        .insert(REQUEST_ID_HEADER, request_id_header);
    metrics.record(method, route, status, seconds);
    tracing::info!(
        target: REQUEST_LOG_TARGET,
        method,
        route,
        status = status.as_u16(),
        duration_ms = seconds * 1_000.0,
        request_id,
        "HTTP request completed"
    );

    response
}

fn normalized_method(method: &Method) -> &'static str {
    match *method {
        Method::GET => "GET",
        Method::HEAD => "HEAD",
        Method::POST => "POST",
        Method::PUT => "PUT",
        Method::PATCH => "PATCH",
        Method::DELETE => "DELETE",
        Method::OPTIONS => "OPTIONS",
        Method::CONNECT => "CONNECT",
        Method::TRACE => "TRACE",
        _ => "OTHER",
    }
}
