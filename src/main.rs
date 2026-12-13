use warp::{Filter, Reply};

type Route = warp::filters::BoxedFilter<(warp::reply::Response,)>;

fn build_routes() -> Route {
    // GET /hello/warp => 200 OK with body "Hello, warp!"
    let hello = warp::path!("hello" / String)
        .map(|name| format!("Hello, {}!", name).into_response())
        .boxed();
    let ryan = warp::path("ryan")
        .and(warp::path::end())
        .map(|| "You have hit the /ryan endpoint, begin rebuilding the blog".into_response())
        .boxed();

    let dave = warp::path("dave")
        .and(warp::path::end())
        .map(|| "Hit the /dave endpoint, doing nothing yet".into_response())
        .boxed();

    let routes: Vec<Route> = vec![hello, ryan, dave];

    routes
        .into_iter()
        .reduce(|combined, route| combined.or(route).unify().boxed())
        .expect("at least one route must be configured")
}

#[tokio::main] // this allows async for main()
async fn main() {
    let routes = build_routes();

    let port = 3333;

    println!("Server running at http://localhost:{port}");
    warp::serve(routes).run(([127, 0, 0, 1], port)).await;
}
