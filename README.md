# ROCM - Rust osu! Collection Manager

## Show statistics

cargo run -- stats

## List missing beatmaps

cargo run -- list

## Download missing beatmaps

cargo run -- download --type novideo

## Custom concurrency and delay

cargo run -- -w 10 -d 500 download --type mini

TODO:

- [ ] Add more detailed output for the List command.
- [ ] Add command to remove missing beatmaps from collection.db.
