mod sanity_webhook;

use crate::sanity_webhook::{SIGNATURE_HEADER_NAME, assert_valid_request, resolve_webhook_secret};
use std::net::Ipv4Addr;
use tokio::process::Command;
use warp::http::StatusCode;
use warp::{Filter, Reply};

type Route = warp::filters::BoxedFilter<(warp::reply::Response,)>;
const DEFAULT_PORT: u16 = 3333;
const DEFAULT_HOST: &str = "127.0.0.1";
const DEFAULT_BLOG_PATH: &str = "/var/www/ryanpimiskern.com";

fn resolve_port() -> u16 {
    // use match to check if the env var key exists
    match std::env::var("WEBHOOK_PORT") {
        // if it exists, try to parse it as a u16 port number
        Ok(raw_port) => match raw_port.parse::<u16>() {
            Ok(port) => port, // return the value as a valid port number
            Err(error) => {
                eprintln!(
                    "Invalid PORT value '{raw_port}' ({error}); falling back to {DEFAULT_PORT}"
                );
                DEFAULT_PORT // fallback to the default port if parsing fails
            }
        },
        Err(_) => {
            eprintln!("Missing WEBHOOK_PORT env var, falling back to {DEFAULT_PORT}");
            DEFAULT_PORT
        } // fallback to the default port if the environment variable is not set
    }
}

fn resolve_host() -> String {
    match std::env::var("WEBHOOK_HOST") {
        Ok(resolved_host) => resolved_host,
        Err(_) => {
            eprintln!("Missing WEBHOOK_HOST env var, falling back to {DEFAULT_HOST}");
            DEFAULT_HOST.to_string()
        }
    }
}

async fn build_blog() {
    let blog_path = match std::env::var("DEFAULT_BLOG_PATH") {
        Ok(resolved_path) => resolved_path,
        Err(_) => {
            eprintln!("Missing DEFAULT_BLOG_PATH env var, falling back to {DEFAULT_BLOG_PATH}");
            DEFAULT_BLOG_PATH.to_string()
        }
    };

    let output = Command::new("pnpm")
        .arg("build")
        .current_dir(blog_path)
        .output()
        .await;

    match output {
        Ok(completed) if completed.status.success() => {
            println!("Blog successfully rebuilt");
        }
        Ok(completed) => {
            eprintln!(
                "Build failed: {}",
                String::from_utf8_lossy(&completed.stderr)
            )
        }
        Err(error) => {
            eprintln!("Failed to execute pnpm: {error}");
        }
    }
}

fn build_routes() -> (Route, Vec<String>) {
    // GET /hello/warp => 200 OK with body "Hello, warp!"
    let ryan_webhook_secret = resolve_webhook_secret();

    let hello = warp::path!("hello" / String)
        .map(|name| format!("Hello, {}!", name).into_response())
        .boxed();
    let ryan = warp::post()
        .and(warp::path("ryan"))
        .and(warp::path::end())
        .and(warp::header::optional::<String>(SIGNATURE_HEADER_NAME))
        .and(warp::body::bytes())
        .then(move |signature: Option<String>, body: bytes::Bytes| {
            let ryan_webhook_secret = ryan_webhook_secret.clone();
            async move {
                let payload = String::from_utf8_lossy(body.as_ref()).into_owned();
                match assert_valid_request(&payload, signature.as_deref(), &ryan_webhook_secret) {
                    Ok(()) => {
                        build_blog().await;
                        warp::reply::with_status("Valid webhook signature", StatusCode::OK)
                            .into_response()
                    }
                    Err(error) => {
                        let status_code = error.status_code();
                        warp::reply::with_status(error.into_message(), status_code).into_response()
                    }
                }
            }
        })
        .boxed();

    // let dave = warp::post()
    //     .and(warp::path("dave"))
    //     .and(warp::path::end())
    //     .and(warp::header::optional::<String>(SIGNATURE_HEADER_NAME))
    //     .and(warp::body::bytes())
    //     .map(|| "Hit the /dave endpoint, doing nothing yet".into_response())
    //     .boxed();

    let routes: Vec<(Route, &str)> = vec![
        (hello, "/hello/:name"),
        (ryan, "/ryan"),
        // (dave, "/dave")
    ];
    let route_paths = routes
        .iter()
        .map(|(_, path)| (*path).to_string())
        .collect::<Vec<_>>();

    let combined_routes = routes
        .into_iter()
        .map(|(route, _)| route)
        .reduce(|acc, route| acc.or(route).unify().boxed())
        .expect("at least one route must be configured");

    (combined_routes, route_paths)
}

#[tokio::main] // this allows async for main()
async fn main() {

    dotenvy::dotenv().ok();
    let (routes, route_paths) = build_routes();
    let port = resolve_port();
    let host = resolve_host();
    let ip: Ipv4Addr = host
        .parse()
        .expect("WEBHOOK_HOST must be a valid IPv4 address");

    println!(
        "Server running at http://localhost:{port} | routes: {}",
        route_paths.join(", ")
    );
    warp::serve(routes).run((ip.octets(), port)).await;
}
