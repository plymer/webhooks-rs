A small Rust implementation of my Hono `webhooks` project that doesn't need to consume 80mb of RAM to sit idle on my VPS.

Built using [warp](https://github.com/seanmonstar/warp) as the HTTP server, this acts as a trigger listener for rebuilding my blog when I publish a new article.
